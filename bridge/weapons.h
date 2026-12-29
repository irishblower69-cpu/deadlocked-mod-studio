/* Ratchet's weapons in the game's memory, for the mods beside this file: 16 places of 0x44 bytes,
 * each with the weapon's level, its ammo and its experience. */
#ifndef WEAPONS_H
#define WEAPONS_H

#include "rac4/mod_api.h"

#define WEAPONS 16

typedef struct Weapon {
    int16_t level; /* below 0: Ratchet does not have it */
    int16_t ammo;
    int32_t experience;
} Weapon;

static uint32_t weapon_address(int index) {
    return 0x001D49C0u + (uint32_t)index * 0x44u;
}

/* Whether he has it, and then what it holds. */
static int read_weapon(const Rac4HostApi* api, int index, Weapon* out) {
    return api->read_guest(weapon_address(index), out, sizeof *out) && out->level >= 0 && out->level < 100;
}

#endif
