//! Where everything is, what the game's levels hold, and the jobs that run the game's own tools.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;

pub const KINDS: [(&str, &str); 3] = [("moby", "Characters and objects"), ("tie", "Buildings"), ("shrub", "Plants and small scenery")];
pub const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone)]
pub struct Paths { pub root: PathBuf, pub port: PathBuf, pub blender: String }
pub fn read_json(p: &Path) -> Value { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
pub fn write_json(p: &Path, v: &Value) -> Result<(), String> {
    let part = p.with_extension("json.part");
    std::fs::write(&part, serde_json::to_vec_pretty(v).unwrap()).and_then(|_| std::fs::rename(&part, p)).map_err(|e| format!("{}: {e}", p.display()))
}
const ENGINES: [&str; 2] = ["DeadRAC-merged", "OpenRAC-merged"];
const START: &str = "Play Deadlocked.cmd";
fn folders(p: &Path) -> Vec<PathBuf> { let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(); v.sort(); v }
/// The game folder: one that Mod Studio lies in, else one beside it. One with its levels taken from the disc comes first.
fn find_game(root: &Path) -> PathBuf {
    let mut all: Vec<PathBuf> = root.ancestors().skip(1).take(2).map(Path::to_path_buf).collect();
    all.extend(root.parent().map(folders).unwrap_or_default());
    all.retain(|p| p.join(START).is_file());
    let ready = all.iter().find(|p| ENGINES.iter().any(|e| p.join(e).join("assets/port/rac4/ntsc").is_dir())).cloned();
    ready.or(all.into_iter().next()).unwrap_or(root.parent().unwrap_or(root).join("deadlocked"))
}
fn program_files() -> Vec<PathBuf> { ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect() }
/// A program in one of the PATH's folders. Windows' own placeholder, which only opens the Store, does not count.
fn on_path(exe: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|p| !p.to_string_lossy().contains("WindowsApps")).map(|p| p.join(exe)).find(|p| p.is_file())
}
/// Python 3: from the PATH, else where its installer puts it (a program just installed is not on a running program's PATH).
pub fn python() -> Option<PathBuf> {
    let mut at = program_files();
    at.extend(std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs/Python")));
    at.extend(std::env::var_os("SystemDrive").map(|p| PathBuf::from(format!("{}\\", p.to_string_lossy()))));
    on_path("python.exe").or_else(|| at.iter().flat_map(|p| folders(p)).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Python3"))).map(|p| p.join("python.exe")).filter(|p| p.is_file()).last())
}
/// LLVM's C compiler, for code mods.
pub fn clang() -> Option<PathBuf> { on_path("clang.exe").or_else(|| program_files().into_iter().map(|p| p.join("LLVM/bin/clang.exe")).find(|p| p.is_file())) }
pub fn find_blender() -> String {
    program_files().iter().flat_map(|p| folders(&p.join("Blender Foundation"))).map(|p| p.join("blender.exe")).filter(|p| p.is_file()).last().map_or(String::new(), |p| p.to_string_lossy().into_owned())
}
impl Paths {
    pub fn find() -> Paths {
        let exe = std::env::current_exe().unwrap_or_default();
        let root = exe.ancestors().skip(1).find(|p| p.join("tools/studio_worker.py").is_file()).map(Path::to_path_buf).unwrap_or(std::env::current_dir().unwrap_or_default());
        let saved = read_json(&root.join("settings.json"));
        let port = std::env::var("STUDIO_PORT").ok().map(PathBuf::from).or(saved["game"].as_str().map(PathBuf::from).filter(|p| p.is_dir())).unwrap_or_else(|| find_game(&root));
        let blender = saved["blender"].as_str().filter(|p| Path::new(p).is_file()).map(String::from).unwrap_or_else(find_blender);
        Paths { root, port, blender }
    }
    pub fn save(&self) -> Result<(), String> { write_json(&self.root.join("settings.json"), &json!({"game": self.port, "blender": self.blender})) }
    /// The engine's folder in the game folder: DeadRAC-merged in the newer builds, OpenRAC-merged in the older ones.
    pub fn engine(&self) -> PathBuf { ENGINES.iter().map(|n| self.port.join(n)).find(|p| p.is_dir()).unwrap_or(self.port.join(ENGINES[0])) }
    pub fn levels(&self) -> PathBuf { self.engine().join("assets/port/rac4/ntsc") }
    pub fn level(&self, n: u32) -> PathBuf { self.levels().join(format!("level_{n:02}")) }
    /// The user's packs. A test names another folder, so that it never touches these.
    pub fn mods(&self) -> PathBuf { std::env::var_os("STUDIO_MODS").map(PathBuf::from).unwrap_or(self.port.join("mods")) }
    pub fn packs(&self) -> PathBuf { self.mods().join("packs") }
    pub fn stacked(&self) -> PathBuf { self.mods().join("in-game") }
    pub fn projects(&self) -> PathBuf { std::env::var_os("STUDIO_PROJECTS").map(PathBuf::from).unwrap_or(self.root.join("projects")) }
    pub fn sounds(&self) -> PathBuf { std::env::var_os("STUDIO_SOUNDS").map(PathBuf::from).unwrap_or(self.root.join("sounds")) }
    pub fn cache(&self) -> PathBuf { self.root.join("cache") }
    pub fn missing(&self) -> Option<String> {
        if !self.levels().is_dir() { return Some(format!("The game's levels are not in {}", self.levels().display())) }
        if !self.engine().join("extractor/assets.py").is_file() { return Some(format!("The game's tools are not in {}", self.engine().display())) }
        None
    }
}

#[derive(Default, Clone)]
pub struct Level { pub classes: [Vec<(u32, String)>; 3], pub textures: Vec<String>, pub has: [bool; 3] }
pub const MAP_PARTS: [(&str, &str); 3] = [("terrain", "Ground"), ("collision", "Collision"), ("sky", "Sky")];
pub fn read_levels(paths: &Paths) -> BTreeMap<u32, Level> {
    let mut out = BTreeMap::new();
    for e in std::fs::read_dir(paths.levels()).into_iter().flatten().flatten() {
        let Some(n) = e.file_name().to_str().and_then(|s| s.strip_prefix("level_")).and_then(|s| s.parse::<u32>().ok()) else { continue };
        let m = read_json(&e.path().join("manifest.json"));
        if m.is_null() { continue }
        let classes = KINDS.map(|(k, _)| {
            let mut v: Vec<(u32, String)> = m["classes"][k].as_object().into_iter().flatten().filter_map(|(c, d)| Some((c.parse().ok()?, d["mesh"].as_str()?.to_string()))).collect();
            v.sort();
            v
        });
        let textures = m["textures"].as_array().into_iter().flatten().filter_map(|t| Some(t.as_str()?.strip_prefix("textures/")?.strip_suffix(".png")?.to_string())).collect();
        out.insert(n, Level { classes, textures, has: MAP_PARTS.map(|(p, _)| e.path().join(format!("{p}.glb")).is_file()) });
    }
    out
}
pub fn level_name(n: u32) -> String {
    let one = |n: u32| match n { 0 => "Multiplayer Menu", 1 => "DreadZone Station", 2 => "Catacrom Graveyard", 4 => "Sarathos Swamp", 5 => "Dark Cathedral", 6 => "Temple of Shaar", 7 => "Valix Lighthouse", 8 => "Mining Facility", 10 => "Torval Ruins", 11 => "Tempus Station", 13 => "Maraxus Prison", 14 => "Ghost Station", 15 => "Control Level", _ => "" };
    let name = match n { 0..=19 => one(n).to_string(), 20..=39 => format!("{} (split screen)", one(n - 20)), 40..=60 => "multiplayer map".into(), _ => "multiplayer map (split screen)".into() };
    format!("{n:02} {name}")
}

#[derive(Clone)]
pub struct Project { pub dir: PathBuf, pub name: String, pub level: u32, pub kind: String, pub class: Option<u64>, pub asset: PathBuf }
impl Project {
    pub fn info(&self) -> Value { read_json(&self.asset.join("asset.json")) }
    pub fn exported(&self) -> PathBuf { self.asset.join(self.info()["model"].as_str().unwrap_or("model.gltf")) }
    /// The model the import takes: the newest .gltf or .glb in the project.
    pub fn newest(&self) -> PathBuf {
        std::fs::read_dir(&self.asset).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "gltf" || x == "glb"))
            .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok()).unwrap_or(self.exported())
    }
    pub fn textures(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.dir.join(format!("level_{:02}/textures", self.level))).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "png")).collect();
        v.sort();
        v
    }
}
pub fn projects(paths: &Paths) -> Vec<Project> {
    let mut out = vec![];
    for e in std::fs::read_dir(paths.projects()).into_iter().flatten().flatten() {
        let dir = e.path();
        for level in read_json(&dir.join("export.json"))["levels"].as_array().into_iter().flatten().filter_map(|l| l.as_u64()) {
            let base = dir.join(format!("level_{level:02}"));
            let mut spots = vec![base.join("terrain")];
            for (k, _) in KINDS { spots.extend(std::fs::read_dir(base.join(format!("{k}s"))).into_iter().flatten().flatten().map(|e| e.path())) }
            for asset in spots { if asset.join("asset.json").is_file() {
                let a = read_json(&asset.join("asset.json"));
                out.push(Project { name: e.file_name().to_string_lossy().into_owned(), dir: dir.clone(), level: level as u32, kind: a["kind"].as_str().unwrap_or("").into(), class: a["class"].as_u64(), asset });
            } }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[derive(Clone)]
pub struct Pack { pub id: String, pub on: bool, pub name: String, pub author: String, pub about: String, pub what: String }
pub fn packs(paths: &Paths) -> Vec<Pack> {
    read_json(&paths.packs().join("overrides.json"))["packs"].as_array().into_iter().flatten().map(|p| {
        let id = p["id"].as_str().unwrap_or("").to_string();
        let m = read_json(&paths.packs().join("packs").join(&id).join("openrac-mod.json"));
        let (mut models, mut pictures) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let mut levels = 0;
        for (l, r) in m["replaces"].as_object().into_iter().flatten() {
            if l.starts_with("level_") { levels += 1 }
            for (k, v) in r.as_object().into_iter().flatten() { for x in v.as_array().into_iter().flatten().filter_map(|x| x.as_str()) { if k == "models" { models.insert(x.to_string()) } else if k == "textures" { pictures.insert(x.to_string()) } else { false }; } }
        }
        let sounds = std::fs::read_dir(paths.packs().join("packs").join(&id).join("audio")).into_iter().flatten().count();
        let mut what = vec![];
        if !models.is_empty() { what.push(format!("{} model(s): {}", models.len(), models.iter().take(4).cloned().collect::<Vec<_>>().join(", "))) }
        if !pictures.is_empty() { what.push(format!("{} picture(s)", pictures.len())) }
        if sounds > 0 { what.push(format!("{sounds} sound(s)")) }
        if levels > 0 { what.push(format!("in {levels} level(s)")) }
        Pack { on: p["enabled"].as_bool().unwrap_or(true), name: m["name"].as_str().unwrap_or(&id).into(), author: m["author"].as_str().unwrap_or("").into(), about: m["description"].as_str().unwrap_or("").into(), what: what.join(", "), id }
    }).collect()
}

pub struct Step { pub program: String, pub args: Vec<String>, pub env: Vec<(String, String)> }
pub enum Said { Line(String), Done(String, bool) }
pub struct Jobs { tx: mpsc::Sender<Said>, pub rx: mpsc::Receiver<Said>, pub busy: Option<String>, pub log: Vec<String> }
impl Jobs {
    pub fn new() -> Jobs { let (tx, rx) = mpsc::channel(); Jobs { tx, rx, busy: None, log: vec![] } }
    /// Runs the steps one after another until one fails; RELOAD then has the running game read the packs again.
    pub fn run(&mut self, title: &str, steps: Vec<Step>, reload: Option<PathBuf>, ctx: &eframe::egui::Context) {
        if let Some(b) = &self.busy { self.log.push(format!("Wait: {b} is still running.")); return }
        self.busy = Some(title.into());
        self.log.push(format!("— {title}"));
        let (tx, ctx, title) = (self.tx.clone(), ctx.clone(), title.to_string());
        std::thread::spawn(move || {
            let say = |s: String| { let _ = tx.send(Said::Line(s)); ctx.request_repaint() };
            let mut good = true;
            for s in steps {
                let started = Command::new(&s.program).args(&s.args).envs(s.env).env("PYTHONUTF8", "1").env("PYTHONDONTWRITEBYTECODE", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_WINDOW).spawn();
                let mut child = match started { Ok(c) => c, Err(e) => { say(format!("{} could not be started: {e}. Settings tab: \"Install what is missing\".", s.program)); good = false; break } };
                let errors = child.stderr.take().unwrap();
                let tx2 = tx.clone();
                let other = std::thread::spawn(move || for l in BufReader::new(errors).lines().map_while(Result::ok) { let _ = tx2.send(Said::Line(l)); });
                for l in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) { if !l.starts_with("openrac-output:") && !l.starts_with("deadrac-output:") { say(l) } }
                let _ = other.join();
                if !child.wait().is_ok_and(|c| c.success()) { good = false; break }
            }
            if good { if let Some(folder) = reload { match crate::bridge::ask(2, &format!("folder={}", folder.display())) {
                Ok(_) => say("The running game has read it: look at the game.".into()),
                Err(e) if e.contains("not running") => say("It is in the game from the next start (the game is not running now).".into()),
                Err(e) => say(format!("It is ready, but the running game did not take it: {e}")),
            } } }
            let _ = tx.send(Said::Done(title, good));
            ctx.request_repaint();
        });
    }
}
pub fn worker(paths: &Paths, tool: &str, args: &[&str]) -> Step {
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    let mut a = vec![s(paths.root.join("tools/studio_worker.py")), "--engine".into(), s(paths.engine()), "--cache".into(), s(paths.cache().join("pictures.json")), tool.into()];
    a.extend(args.iter().map(|x| x.to_string()));
    Step { program: python().map_or("python".into(), s), args: a, env: vec![] }
}
pub fn stack(paths: &Paths) -> Step {
    worker(paths, "overrides", &["stack", "--into", &paths.packs().to_string_lossy(), "--out", &paths.stacked().to_string_lossy(), "--levels", &paths.levels().to_string_lossy()])
}
/// Checks an edited project, puts it among the packs and stacks them for the game.
pub fn import_steps(paths: &Paths, project: &Path, name: &str) -> Vec<Step> {
    let _ = std::fs::create_dir_all(paths.packs());
    vec![worker(paths, "assets", &["import", "--levels", &paths.levels().to_string_lossy(), "--into", &paths.packs().to_string_lossy(), "--name", name, "--strict", &project.to_string_lossy()]), stack(paths)]
}
/// Whether the game is open, seen by its program's name.
pub fn game_open() -> bool {
    if crate::bridge::own_link().is_some() { return crate::bridge::ask(1, "").is_ok() }
    Command::new("tasklist").args(["/NH", "/FO", "CSV"]).creation_flags(NO_WINDOW).output().is_ok_and(|o| { let s = String::from_utf8_lossy(&o.stdout).to_lowercase(); s.contains("\"openrac-rac4-ntsc.exe\"") || s.contains("\"deadrac-rac4-ntsc.exe\"") })
}
/// Opens a file, a folder or a page with the program Windows has for it.
pub fn open(what: &Path) { let _ = Command::new("explorer").arg(what.as_os_str().to_string_lossy().replace('/', "\\")).spawn(); }

#[link(name = "winmm")]
extern "system" { fn PlaySoundW(name: *const u16, module: usize, flags: u32) -> i32; }
/// Plays a WAV without waiting for its end; None stops the one playing.
pub fn play(path: Option<&Path>) -> bool {
    use std::os::windows::ffi::OsStrExt;
    match path {
        Some(p) => { let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect(); unsafe { PlaySoundW(w.as_ptr(), 0, 0x0002_0003) != 0 } } // a file, no default sound, do not wait
        None => unsafe { PlaySoundW(std::ptr::null(), 0, 0) != 0 },
    }
}
/// Seconds and samples a second of a 16-bit WAV.
pub fn wav_length(p: &Path) -> Option<(f32, u32)> {
    use std::io::Read;
    let mut head = [0; 44];
    std::fs::File::open(p).ok()?.read_exact(&mut head).ok()?;
    let rate = u32::from_le_bytes(head[24..28].try_into().ok()?);
    let each = u32::from_le_bytes(head[28..32].try_into().ok()?).max(1);
    Some(((p.metadata().ok()?.len() - 44) as f32 / each as f32, rate))
}

/// The colour sliders: hue turned by degrees, the rest 1 for no change.
#[derive(Clone, Copy, PartialEq)]
pub struct Tint { pub hue: f32, pub strength: f32, pub bright: f32, pub contrast: f32 }
impl Default for Tint { fn default() -> Self { Tint { hue: 0.0, strength: 1.0, bright: 1.0, contrast: 1.0 } } }
impl Tint {
    pub fn apply(&self, rgba: &mut [u8]) {
        let (s, c) = self.hue.to_radians().sin_cos();
        let k = 1.0 / 3.0;
        let r = 3f32.sqrt().recip() * s;
        let turn = [[c + (1. - c) * k, (1. - c) * k - r, (1. - c) * k + r], [(1. - c) * k + r, c + (1. - c) * k, (1. - c) * k - r], [(1. - c) * k - r, (1. - c) * k + r, c + (1. - c) * k]];
        for p in rgba.chunks_exact_mut(4) {
            let v = [p[0] as f32, p[1] as f32, p[2] as f32];
            let t: [f32; 3] = std::array::from_fn(|i| turn[i][0] * v[0] + turn[i][1] * v[1] + turn[i][2] * v[2]);
            let grey = 0.299 * t[0] + 0.587 * t[1] + 0.114 * t[2];
            for i in 0..3 { p[i] = (((grey + (t[i] - grey) * self.strength) * self.bright - 127.5) * self.contrast + 127.5).round().clamp(0.0, 255.0) as u8 }
        }
    }
}
