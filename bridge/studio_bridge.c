/* The live link of Deadlocked Mod Studio: the studio (or the Blender add-on) sends a command through the
 * pipe \\.\pipe\DeadlockedModBridge and this mod does it between two ticks of the game.
 *
 * A message is a 16-bit command number and a text; the answer is one line of JSON:
 *   1 ping                         2 reload the models and textures ("" or "folder=PATH")
 *   5 "weapon:SLOT[,LEVEL[,AMMO]]" 7 teleport "X,Y,Z"
 *   8 place an object "CLASS,X,Y,Z" (only a class that the level has loaded; it stands there, without a mind)
 *   9 list the live objects        10 list the weapons      11 "health:N"
 *   12 watch: the player, his pad, the camera and what can be hurt near him (reads only; game-tests/tools/watch_play.py)
 *   13 go to a level "N", as the game's own menu asks for it (for tests: game-tests/mock-play/play.py's VIA)
 * 3, 4 and 6 (new weapon slots, new skins, custom maps) are answered with an error: the game has no room for them.
 *
 * Only programs of this computer can connect. In online co-op leave it off: the other PC would not follow. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "weapons.h"

#define PIPE_NAME L"\\\\.\\pipe\\DeadlockedModBridge"

/* The engine's functions start with deadrac_ in the newer builds and with openrac_ in the older ones. */
static void* engine_symbol(const Rac4HostApi* api, const char* name) {
    char full[96];
    snprintf(full, sizeof full, "deadrac_%s", name);
    void* f = api->get_symbol(full);
    if (f) return f;
    snprintf(full, sizeof full, "openrac_%s", name);
    return api->get_symbol(full);
}

/* DEADLOCKED_BRIDGE=NAME: this game answers under a name of its own, so that a test reaches its own game when several run. */
static const wchar_t* pipe_name(void) {
    static wchar_t name[128];
    wchar_t own[64];
    const DWORD n = GetEnvironmentVariableW(L"DEADLOCKED_BRIDGE", own, 64);

    if (n == 0 || n >= 64) {
        return PIPE_NAME;
    }
    _snwprintf_s(name, 128, _TRUNCATE, L"\\\\.\\pipe\\%ls", own);
    return name;
}
#define ANSWER 60000
#define L0_MOBYS_BEGIN 0x00222454u
#define MOBY_LIMIT 2048u /* a guard only: the list ends at a slot in state 0xFF, behind the objects made while playing */
#define PLAYER_MOBY 0x2EF0u
#define PLAYER_HEALTH 0x2E20u

static const Rac4HostApi* api;
static uint32_t (*level_data)(int from, uint32_t address);
static uint32_t (*stack_take)(uint32_t size, uint32_t* before);
static void (*stack_give_back)(uint32_t before);
static void (*reload_mods)(const char* folder);

/* One request at a time, handed from the pipe's thread to the game's. */
static CRITICAL_SECTION lock;
static HANDLE done;
static int waiting; /* 1: asked, 0: none or answered */
static uint16_t command;
static char text[4096];
static char answer[ANSWER];

static uint32_t player;
static int player_level = -1;
static float place[3], health;
static int since_player = 1000;

static uint32_t word(uint32_t at) {
    uint32_t v = 0;
    api->read_guest(at, &v, sizeof v);
    return v;
}

static int playing(void) {
    return since_player < 30 && player != 0 && api->loaded_level() == player_level;
}

static void fail(const char* why) {
    snprintf(answer, sizeof answer, "{\"status\":\"error\",\"error\":\"%s\"}", why);
}

static int finite3(const float* v) {
    return isfinite(v[0]) && isfinite(v[1]) && isfinite(v[2]) && fabsf(v[0]) < 1e5f && fabsf(v[1]) < 1e5f
           && fabsf(v[2]) < 1e5f;
}

static void ping(void) {
    if (playing()) {
        snprintf(answer, sizeof answer,
                 "{\"status\":\"ok\",\"game\":\"rac4-ntsc\",\"level\":%d,\"playing\":true,\"position\":[%.3f,%.3f,%.3f],"
                 "\"health\":%.1f,\"reload\":%s}",
                 player_level, place[0], place[1], place[2], health, reload_mods ? "true" : "false");
    } else {
        snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"game\":\"rac4-ntsc\",\"level\":%d,\"playing\":false,\"reload\":%s}",
                 api->loaded_level(), reload_mods ? "true" : "false");
    }
}

static void teleport(void) {
    typedef void (*Place)(uint32_t, uint32_t, uint32_t, int, int, int, int, int);
    const Place put = (Place)api->get_symbol("func_L00_006C6AA8");
    float to[4] = {0, 0, 0, 1};
    uint32_t before, at, moby;
    float turn[4] = {0};

    if (sscanf(text, "%f , %f , %f", &to[0], &to[1], &to[2]) != 3 || !finite3(to)) {
        fail("give X,Y,Z");
        return;
    }
    if (put == NULL || !stack_take || !stack_give_back) {
        fail("this game build cannot place the player");
        return;
    }
    /* The game holds the place inside 2 to 1021 itself. */
    moby = word(player + PLAYER_MOBY);
    api->read_guest(moby + 0xF0u, turn, sizeof turn);
    at = stack_take(32, &before);
    memcpy((char*)api->guest_to_host(0, 1) + at, to, sizeof to);
    memcpy((char*)api->guest_to_host(0, 1) + at + 16, turn, sizeof turn);
    put(player, at, at + 16, 0, 1, 1, 0, 1);
    stack_give_back(before);
    snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"position\":[%.3f,%.3f,%.3f]}", to[0], to[1], to[2]);
}

static int each_moby(uint32_t* at, uint32_t end, uint8_t* moby) {
    for (; *at < end; *at += 0x100) {
        if (!api->read_guest(*at, moby, 0x100) || moby[0x20] == 0xFF) {
            return 0;
        }
        if (moby[0x20] < 0xFD) {
            *at += 0x100;
            return 1;
        }
    }
    return 0;
}

static void objects(void) {
    uint32_t at = word(level_data(0, L0_MOBYS_BEGIN));
    const uint32_t end = at + MOBY_LIMIT * 0x100u;
    uint8_t moby[0x100];
    size_t n = (size_t)snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"level\":%d,\"objects\":[", player_level);
    int first = 1;

    while (each_moby(&at, end, moby)) {
        float p[3], scale;
        int16_t oclass;

        memcpy(p, moby + 0x10, sizeof p);
        memcpy(&scale, moby + 0x70, sizeof scale);
        memcpy(&oclass, moby + 0xBC, sizeof oclass);
        if (!finite3(p) || !isfinite(scale)) {
            continue;
        }
        if (n + 200 > sizeof answer) {
            break;
        }
        n += (size_t)snprintf(answer + n, sizeof answer - n, "%s[%u,%d,%.2f,%.2f,%.2f]", first ? "" : ",", at - 0x100u,
                              oclass, p[0], p[1], p[2]);
        first = 0;
    }
    snprintf(answer + n, sizeof answer - n, "]}");
}

/* Where a moby's hit points are (func_00476690), or 0: the health, the most at +4, the kinds of target it is at
 * +0x2C and its team at +0x2E. */
static uint32_t damage_record(const uint8_t* moby) {
    uint32_t data;
    uint16_t bits;

    memcpy(&data, moby + 0xAC, sizeof data);
    memcpy(&bits, moby + 0x34, sizeof bits);
    return data != 0 && (bits & 0x20u) != 0 ? word(data) : 0;
}

static void watch(void) {
    const uint32_t rows = level_data(0, 0x0022C9E0u), pad = word(player + 0x2F00u), self = word(player + PLAYER_MOBY);
    uint32_t at = word(level_data(0, L0_MOBYS_BEGIN));
    const uint32_t end = at + MOBY_LIMIT * 0x100u;
    float eye[3] = {0}, look[3] = {0}, axes[4] = {0};
    uint8_t moby[0x100];
    static unsigned count;
    size_t n;
    int first = 1;

    api->read_guest(rows - 0x20u, eye, sizeof eye);
    api->read_guest(rows, look, sizeof look);
    api->read_guest(pad + 0x100u, axes, sizeof axes);
    if (!finite3(eye) || !finite3(look) || !finite3(axes) || !finite3(axes + 1)) {
        fail("no camera");
        return;
    }
    n = (size_t)snprintf(answer, sizeof answer,
                         "{\"status\":\"ok\",\"n\":%u,\"level\":%d,\"mode\":%u,\"pos\":[%.2f,%.2f,%.2f],\"health\":%.1f,\"team\":%d,"
                         "\"held\":%u,\"axes\":[%.2f,%.2f,%.2f,%.2f],\"eye\":[%.2f,%.2f,%.2f],\"look\":[%.4f,%.4f,%.4f],\"near\":[",
                         ++count, player_level, word(0x0021DDB4u), place[0], place[1], place[2], health,
                         (int)word(player + 0x2F14u), word(pad + 0x1A0u), axes[0], axes[1], axes[2], axes[3], eye[0],
                         eye[1], eye[2], look[0], look[1], look[2]);
    while (each_moby(&at, end, moby) && n + 200 < sizeof answer) {
        const uint32_t record = damage_record(moby);
        float p[3], hits = 0, d;
        int16_t oclass, team = 0;
        uint16_t kinds = 0;

        memcpy(p, moby + 0x10, sizeof p);
        memcpy(&oclass, moby + 0xBC, sizeof oclass);
        if (!finite3(p) || at - 0x100u == self) {
            continue;
        }
        d = sqrtf((p[0] - place[0]) * (p[0] - place[0]) + (p[1] - place[1]) * (p[1] - place[1])
                  + (p[2] - place[2]) * (p[2] - place[2]));
        /* What can be hurt, and what he holds or stands at. */
        if (d > (record ? 100.0f : 2.5f)) {
            continue;
        }
        if (record) {
            api->read_guest(record, &hits, sizeof hits);
            api->read_guest(record + 0x2Cu, &kinds, sizeof kinds);
            api->read_guest(record + 0x2Eu, &team, sizeof team);
        }
        n += (size_t)snprintf(answer + n, sizeof answer - n, "%s[%u,%d,%d,%.2f,%.2f,%.2f,%.1f,%u,%d]", first ? "" : ",",
                              at - 0x100u, oclass, moby[0x20], p[0], p[1], p[2], isfinite(hits) ? hits : 0.0f, kinds, team);
        first = 0;
    }
    snprintf(answer + n, sizeof answer - n, "]}");
}

static void place_object(void) {
    typedef uint32_t (*Spawn)(int, int);
    const Spawn spawn = (Spawn)api->get_symbol("func_L00_005DD000");
    uint32_t at = word(level_data(0, L0_MOBYS_BEGIN));
    const uint32_t end = at + MOBY_LIMIT * 0x100u;
    uint8_t moby[0x100];
    int oclass, found = 0;
    float p[4] = {0, 0, 0, 1};
    uint32_t made;

    if (sscanf(text, "%i , %f , %f , %f", &oclass, &p[0], &p[1], &p[2]) != 4 || !finite3(p)) {
        fail("give CLASS,X,Y,Z");
        return;
    }
    /* A class that one of the level's objects has now is loaded; asking for another one could stop the game. */
    while (!found && each_moby(&at, end, moby)) {
        int16_t has;
        memcpy(&has, moby + 0xBC, sizeof has);
        found = has == oclass;
    }
    if (!found || spawn == NULL) {
        fail("no object of that class is in this level now");
        return;
    }
    made = spawn(oclass, 0);
    if (made == 0) {
        fail("the level has no room for another object");
        return;
    }
    {
        const uint8_t always = 0xFF, solid = 0x80;
        const int16_t far_away = 0x7FFF;
        const uint32_t none = 0;
        api->write_guest(made + 0x10, p, sizeof p);
        api->write_guest(made + 0x30, &always, 1);
        api->write_guest(made + 0x32, &far_away, 2);
        api->write_guest(made + 0x23, &solid, 1);
        api->write_guest(made + 0xA8, &none, 4); /* no update function: it has none of the data that one reads */
    }
    snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"slot\":%u}", made);
}

static void list_weapons(void) {
    size_t n = (size_t)snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"weapons\":[");
    int i;

    for (i = 0; i < WEAPONS; ++i) {
        Weapon w = {-1, 0, 0};
        const int has = read_weapon(api, i, &w);
        n += (size_t)snprintf(answer + n, sizeof answer - n, "%s{\"slot\":%d,\"owned\":%s,\"level\":%d,\"ammo\":%d,\"xp\":%d}",
                              i ? "," : "", i, has ? "true" : "false", w.level, w.ammo, w.experience);
    }
    snprintf(answer + n, sizeof answer - n, "]}");
}

static void equip(void) {
    int slot, level = -1, ammo = -1;
    Weapon w;

    if (sscanf(text, "weapon:%d,%d,%d", &slot, &level, &ammo) < 1) {
        fail("give weapon:SLOT,LEVEL,AMMO (skins are chosen in the game's own menu)");
        return;
    }
    if (slot < 0 || slot >= WEAPONS || level > 98 || ammo > 9999) {
        fail("no such weapon slot, level or amount");
        return;
    }
    if (!read_weapon(api, slot, &w)) {
        fail("Ratchet does not have that weapon yet");
        return;
    }
    if (level >= 0) {
        w.level = (int16_t)level;
    }
    if (ammo >= 0) {
        w.ammo = (int16_t)ammo;
    }
    api->write_guest(weapon_address(slot), &w, 4);
    snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"slot\":%d,\"level\":%d,\"ammo\":%d}", slot, w.level, w.ammo);
}

static void run_command(void) {
    switch (command) {
    case 1:
        ping();
        return;
    case 2:
        if (reload_mods == NULL) {
            fail("this game build has no live reload: update the game");
            return;
        }
        reload_mods(strncmp(text, "folder=", 7) == 0 ? text + 7 : NULL);
        snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"event\":\"reloaded\",\"level\":%d}", api->loaded_level());
        return;
    case 3:
    case 4:
        fail("the game has no room for new weapon or skin slots: replace an existing model instead");
        return;
    case 6:
        fail("a level cannot be changed from outside: start the game at the level instead");
        return;
    }
    if (!playing()) {
        fail("no level is being played");
        return;
    }
    switch (command) {
    case 5:
        equip();
        return;
    case 7:
        teleport();
        return;
    case 8:
        place_object();
        return;
    case 9:
        objects();
        return;
    case 10:
        list_weapons();
        return;
    case 12:
        watch();
        return;
    case 13: {
        /* rac4RequestLevelChange (the level's copy of func_0045CA60), called as the mission menu does: (level, now, the first challenge) */
        void (*const go)(int, int, int) = (void (*)(int, int, int))api->get_symbol("func_L00_005C87D0");
        const int to = atoi(text);
        if (go == NULL || to < 1 || to > 15 || to == player_level) {
            fail("give another level, 1 to 15");
            return;
        }
        /* its first challenge exists and is available, or the level stops at the planet menu (host/program.c does the same) */
        {
            const uint32_t first = 0x001F87F0u + (uint32_t)(to - 1) * 0x304u + 8u;
            uint8_t flags = 0;
            api->read_guest(first, &flags, 1);
            flags |= 3;
            api->write_guest(first, &flags, 1);
        }
        go(to, 1, 0);
        snprintf(answer, sizeof answer, "{\"status\":\"ok\",\"to\":%d}", to);
        return;
    }
    case 11: {
        float to;
        if (sscanf(text, "health:%f", &to) != 1 || !(to >= 1.0f && to <= 1000.0f)) {
            fail("give health:N, 1 to 1000");
            return;
        }
        api->write_guest(player + PLAYER_HEALTH, &to, sizeof to);
        snprintf(answer, sizeof answer, "{\"status\":\"ok\"}");
        return;
    }
    }
    fail("unknown command");
}

static void on_player_tick(void* event_data, void* user_data) {
    const Rac4PlayerEvent* e = event_data;

    (void)user_data;
    player = e->player;
    player_level = e->level;
    memcpy(place, e->position, sizeof place);
    health = e->health;
    since_player = 0;
}

static void on_frame_start(void* event_data, void* user_data) {
    (void)event_data;
    (void)user_data;
    if (since_player < 1000) {
        ++since_player;
    }
    EnterCriticalSection(&lock);
    if (waiting) {
        run_command();
        waiting = 0;
        SetEvent(done);
    }
    LeaveCriticalSection(&lock);
}

static DWORD WINAPI serve(void* unused) {
    static char in[sizeof text + 2];
    static char out[ANSWER];

    (void)unused;
    for (;;) {
        DWORD got = 0, put = 0;
        HANDLE pipe = CreateNamedPipeW(pipe_name(), PIPE_ACCESS_DUPLEX,
                                       PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                                       1, ANSWER, sizeof in, 0, NULL);
        if (pipe == INVALID_HANDLE_VALUE) {
            Sleep(2000); /* another game has it */
            continue;
        }
        if ((ConnectNamedPipe(pipe, NULL) || GetLastError() == ERROR_PIPE_CONNECTED)
            && ReadFile(pipe, in, sizeof in - 1, &got, NULL) && got >= 2) {
            in[got] = 0;
            ResetEvent(done);
            EnterCriticalSection(&lock);
            memcpy(&command, in, 2);
            snprintf(text, sizeof text, "%s", in + 2);
            waiting = 1;
            LeaveCriticalSection(&lock);
            WaitForSingleObject(done, 5000);
            EnterCriticalSection(&lock);
            if (waiting) {
                waiting = 0;
                fail("the game is paused, loading, or the bridge is off in its Mods tab");
            }
            memcpy(out, answer, sizeof out);
            LeaveCriticalSection(&lock);
            WriteFile(pipe, out, (DWORD)strlen(out), &put, NULL);
            FlushFileBuffers(pipe);
        }
        DisconnectNamedPipe(pipe);
        CloseHandle(pipe);
    }
    return 0;
}

static const Rac4ModInfo info = {RAC4_MOD_ABI_VERSION, "Mod Studio live link", "1.0", NULL, "For mod makers", 1, NULL};

RAC4_MOD_EXPORT const Rac4ModInfo* rac4_mod_init(const Rac4HostApi* host) {
    HANDLE thread;

    api = host;
    level_data = (uint32_t(*)(int, uint32_t))engine_symbol(api, "relocate_level_data");
    stack_take = (uint32_t(*)(uint32_t, uint32_t*))engine_symbol(api, "guest_stack_take");
    stack_give_back = (void (*)(uint32_t))engine_symbol(api, "guest_stack_give_back");
    reload_mods = (void (*)(const char*))engine_symbol(api, "reload_mods");
    if (level_data == NULL) {
        return NULL;
    }
    InitializeCriticalSection(&lock);
    done = CreateEventW(NULL, TRUE, FALSE, NULL);
    api->register_hook(RAC4_HOOK_PLAYER_TICK, on_player_tick, NULL);
    api->register_hook(RAC4_HOOK_FRAME_START, on_frame_start, NULL);
    thread = CreateThread(NULL, 0, serve, NULL, 0, NULL);
    if (thread != NULL) {
        CloseHandle(thread);
    }
    return &info;
}
