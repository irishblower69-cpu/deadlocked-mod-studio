//! The window: the tab list, the Play buttons, the log, and what the tabs share.
use crate::{bridge, data::*, model::*, press::{self, button, Script}, thumbs::*, viewer::*};
use eframe::egui::{self, Color32, RichText};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{mpsc, Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab { Models, Projects, Maps, Textures, Sounds, Packs, Share, Code, Live, Blender, Guide, Settings }
pub const TABS: [(Tab, &str); 12] = [(Tab::Models, "Models"), (Tab::Projects, "My projects"), (Tab::Maps, "Level maps"), (Tab::Textures, "Textures"), (Tab::Sounds, "Sounds"), (Tab::Packs, "Packs"),
    (Tab::Share, "Share"), (Tab::Code, "Code mods"), (Tab::Live, "Live game"), (Tab::Blender, "Blender"), (Tab::Guide, "How to use"), (Tab::Settings, "Settings")];

/// What the game answered last; one thread asks, so the window never waits.
#[derive(Default, Clone)]
pub struct Live { pub open: bool, pub ping: Option<Value>, pub why: String, pub objects: Vec<(i64, i64, V3)>, pub weapons: Vec<Value>, pub want: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum Into { Models, Maps }
type Loaded = (Into, u64, bool, Result<Model, String>);

pub struct Studio {
    pub paths: Paths, pub levels: BTreeMap<u32, Level>, pub jobs: Jobs, pub thumbs: Thumbs, pub tab: Tab, pub level: u32,
    pub names: Value, pub kind: usize, pub search: String,
    pub viewer: Viewer, pub test: bool, pub said: String, pub shape: Shape, pub plain: Option<Model>, pub opened: Option<(usize, u32, PathBuf)>, pub project: Option<Project>, pub new_name: String,
    pub map: Viewer, pub map_part: usize, pub map_open: Option<(u32, usize)>, pub map_said: String,
    pub picture: Option<String>, pub tint: Tint, pub other: Option<PathBuf>, pub shown: Option<(String, egui::TextureHandle)>,
    pub sounds: Vec<(PathBuf, f32, u32)>, pub sound: Option<PathBuf>, pub new_sound: Option<PathBuf>, pub longest: bool,
    pub projects: Vec<Project>, pub packs: Vec<Pack>, pub pack: Option<String>, pub sure: Option<String>,
    pub code: Vec<(String, bool)>, pub code_name: String,
    pub live: Arc<Mutex<Live>>, pub place: [String; 3], pub place_name: String, pub near: Option<i64>, pub gun: usize, pub gun_level: i32, pub gun_ammo: i32, pub health: f32,
    pub starter: bool, pub topic: usize, tx: mpsc::Sender<Loaded>, rx: mpsc::Receiver<Loaded>, asked: [u64; 2], pub loading: [bool; 2], script: Option<Script>, wake: f64,
}
/// Asks for a file, or takes the test's answer.
pub fn ask_file(title: &str, kind: &str, ends: &[&str]) -> Option<PathBuf> {
    if press::scripted() { return press::picked() }
    rfd::FileDialog::new().set_title(title).add_filter(kind, ends).pick_file()
}
pub fn ask_save(title: &str, kind: &str, end: &str, name: &str) -> Option<PathBuf> {
    if press::scripted() { return press::picked() }
    rfd::FileDialog::new().set_title(title).add_filter(kind, &[end]).set_file_name(name).save_file()
}
pub fn title(ui: &mut egui::Ui, t: &str) { ui.label(RichText::new(t).size(20.0).strong()); ui.add_space(4.0); }
pub fn head(ui: &mut egui::Ui, t: &str) { ui.add_space(8.0); ui.label(RichText::new(t).strong().color(Color32::from_rgb(255, 170, 70))); }

impl Studio {
    pub fn new(ctx: &egui::Context, script: Option<(String, String)>) -> Studio {
        ctx.set_theme(egui::Theme::Dark);
        ctx.style_mut(|s| { for f in s.text_styles.values_mut() { f.size *= 1.12 } s.spacing.item_spacing = egui::vec2(8.0, 6.0); s.spacing.button_padding = egui::vec2(9.0, 4.0); s.visuals.selection.bg_fill = Color32::from_rgb(170, 80, 20); });
        let paths = Paths::find();
        let (tx, rx) = mpsc::channel();
        let levels = read_levels(&paths);
        let live: Arc<Mutex<Live>> = Default::default();
        {
            let (live, ctx) = (live.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let want = live.lock().unwrap().want;
                let mut now = Live { want, open: game_open(), ..Default::default() };
                if now.open {
                    match bridge::ask(1, "") { Ok(v) => now.ping = Some(v), Err(e) => now.why = e }
                    if want && now.ping.as_ref().is_some_and(|p| p["playing"] == true) {
                        if let Ok(v) = bridge::ask(9, "") { now.objects = v["objects"].as_array().into_iter().flatten().map(|o| (o[0].as_i64().unwrap_or(0), o[1].as_i64().unwrap_or(0), [1, 2, 3].map(|i| o[i + 1].as_f64().unwrap_or(0.0) as f32))).collect() }
                        if let Ok(v) = bridge::ask(10, "") { now.weapons = v["weapons"].as_array().cloned().unwrap_or_default() }
                    }
                }
                { let mut l = live.lock().unwrap(); now.want = l.want; *l = now }
                ctx.request_repaint();
                std::thread::sleep(std::time::Duration::from_millis(if want { 700 } else { 2000 }));
            });
        }
        let mut names = read_json(&paths.root.join("names.json"));
        if !names.is_object() { names = json!({"moby": {"9207": "Ratchet's body", "247322": "Ratchet's head", "247324": "Ratchet's helmet", "10": "Clank"}}) }
        let level = if levels.contains_key(&1) { 1 } else { levels.keys().next().copied().unwrap_or(1) };
        let mut s = Studio {
            levels, jobs: Jobs::new(), thumbs: Thumbs::new(ctx), tab: Tab::Models, level, names, kind: 0, search: String::new(), viewer: Viewer::default(), test: false, said: String::new(), shape: Shape::default(), plain: None,
            opened: None, project: None, new_name: String::new(), map: Viewer::default(), map_part: 0, map_open: None, map_said: String::new(), picture: None, tint: Tint::default(), other: None, shown: None, sounds: vec![], sound: None, new_sound: None,
            longest: true, projects: vec![], packs: vec![], pack: None, sure: None, code: vec![], code_name: String::new(), live, place: Default::default(), place_name: String::new(), near: None, gun: 0, gun_level: 0, gun_ammo: 100, health: 50.0, starter: false, topic: 0,
            tx, rx, asked: [0; 2], loading: [false; 2], script: script.map(|(f, o)| Script::new(&f, &o)), wake: 0.0, paths,
        };
        s.map.look.colours = true;
        s.refresh();
        s
    }
    pub fn refresh(&mut self) {
        self.projects = projects(&self.paths);
        self.packs = packs(&self.paths);
        self.read_sounds();
        self.read_code();
        if let Some(p) = &self.project { let dir = p.asset.clone(); self.project = self.projects.iter().find(|p| p.asset == dir).cloned() }
    }
    pub fn read_sounds(&mut self) {
        self.sounds.clear();
        for kind in ["effects", "streams"] { for e in std::fs::read_dir(self.paths.sounds().join(kind)).into_iter().flatten().flatten() { if let Some((long, rate)) = wav_length(&e.path()) { self.sounds.push((e.path(), long, rate)) } } }
        let longest = self.longest;
        self.sounds.sort_by(|a, b| if longest { b.1.total_cmp(&a.1) } else { a.1.total_cmp(&b.1) });
    }
    pub fn read_code(&mut self) {
        let said: BTreeMap<String, bool> = std::fs::read_to_string(self.paths.mods().join("on-off.txt")).unwrap_or_default().lines().filter_map(|l| l.trim().split_once(' ').map(|(o, n)| (n.trim().to_string(), o == "1"))).collect();
        let mut all: BTreeSet<String> = std::fs::read_dir(self.paths.mods()).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".dll")).collect();
        self.code = std::mem::take(&mut all).into_iter().map(|n| { let on = said.get(&n).copied().unwrap_or(true); (n, on) }).collect();
    }
    pub fn say(&mut self, s: impl std::string::ToString) { self.jobs.log.push(s.to_string()) }
    pub fn try_say(&mut self, what: &str, r: Result<(), String>) { match r { Ok(()) => self.say(what), Err(e) => self.say(format!("It did not work: {e}")) } }
    pub fn name_of(&self, kind: &str, class: u32) -> String { self.names[kind][class.to_string()].as_str().map(String::from).unwrap_or_default() }
    pub fn free(&self) -> bool { self.jobs.busy.is_none() }
    pub fn load(&mut self, into: Into, path: PathBuf, y_up: bool, refit: bool, ctx: &egui::Context) {
        let k = into as usize;
        self.asked[k] += 1;
        self.loading[k] = true;
        let (tx, id, ctx) = (self.tx.clone(), self.asked[k], ctx.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| Model::load(&path, y_up)).unwrap_or_else(|_| Err("this file is damaged".into()));
            let _ = tx.send((into, id, refit, r));
            ctx.request_repaint();
        });
    }
    pub fn open_class(&mut self, kind: usize, class: u32, mesh: &str, ctx: &egui::Context) {
        let path = self.paths.level(self.level).join(mesh);
        self.opened = Some((kind, class, path.clone()));
        self.project = None;
        self.shape = Shape::default();
        self.said.clear();
        self.load(Into::Models, path, false, true, ctx);
    }
    pub fn open_project(&mut self, p: Project, ctx: &egui::Context) {
        self.tab = Tab::Models;
        self.shape = Shape::default();
        self.said.clear();
        self.opened = None;
        self.load(Into::Models, p.newest(), true, true, ctx);
        self.project = Some(p);
    }
    /// The step that makes the game's stacked folder new, then has the running game read it.
    pub fn stack_now(&mut self, title: &str, mut before: Vec<Step>, ctx: &egui::Context) {
        before.push(stack(&self.paths));
        self.jobs.run(title, before, Some(self.paths.stacked()), ctx);
    }
    pub fn play_game(&mut self, extra: &[&str], collect: bool) {
        if self.live.lock().unwrap().open { self.say("The game is already open. Close it first."); return }
        let cmd = self.paths.port.join("Play Deadlocked.cmd");
        if !cmd.is_file() { self.say(format!("{} is not there", cmd.display())); return }
        let mut c = Command::new("cmd");
        // A console of its own that starts small, as the shortcut's does.
        use std::os::windows::process::CommandExt;
        // Written out raw: "start" takes only a quoted first word as the title, else as the program.
        c.raw_arg(format!("/c start \"Deadlocked\" /min cmd /c call \".\\Play Deadlocked.cmd\" {}", extra.join(" "))).current_dir(&self.paths.port);
        if collect { let _ = std::fs::create_dir_all(self.paths.sounds()); c.env("OPENRAC_SOUND_DUMP", self.paths.sounds()).env("DEADRAC_SOUND_DUMP", self.paths.sounds()); }
        match c.creation_flags(NO_WINDOW).spawn() { Ok(_) => self.say(if collect { "The game starts and keeps a copy of each sound it plays." } else { "The game starts." }), Err(e) => self.say(format!("The game did not start: {e}")) }
    }
    /// Sends one command to the running game and says what came back.
    pub fn command(&mut self, n: u16, text: &str, done: &str) { match bridge::ask(n, text) { Ok(_) => self.say(done), Err(e) => self.say(format!("The game did not do it: {e}")) } }
    pub fn pick_level(&mut self, ui: &mut egui::Ui) -> bool {
        let before = self.level;
        let r = egui::ComboBox::from_id_salt("level").width(270.0).height(500.0).selected_text(level_name(self.level)).show_ui(ui, |ui| for n in self.levels.keys() { let r = ui.selectable_value(&mut self.level, *n, level_name(*n)); press::at(&format!("level {n}"), &r); });
        press::at("Level", &r.response);
        before != self.level
    }
    pub fn look(ui: &mut egui::Ui, v: &mut Viewer, prefix: &str) {
        if let Some(m) = v.model.clone() {
            for (n, az, el) in [("Fit", v.camera.az, v.camera.el), ("Front", 0.0, 0.0), ("Side", 1.5708, 0.0), ("Top", 0.0, 1.55)] { if button(ui, true, n, "Turns the view this way") { v.camera = Camera { az, el, ..Camera::fit(&m) } } }
            ui.separator();
        }
        let l = &mut v.look;
        for (on, n, tip) in [(&mut l.textures, "Pictures", "The model's textures"), (&mut l.colours, "Colours", "The colours stored in the points"), (&mut l.light, "Light", "Shading, so that round parts look round"), (&mut l.wires, "Wires", "The edge of each triangle"), (&mut l.bones, "Bones", "The skeleton"), (&mut l.grid, "Floor grid", "The floor below the model")] {
            let r = ui.checkbox(on, n).on_hover_text(tip);
            press::at(&format!("{prefix}{n}"), &r);
        }
        ui.color_edit_button_rgb(&mut l.background).on_hover_text("The colour behind the model");
    }
    fn top(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Deadlocked Mod Studio").strong().size(17.0));
            ui.separator();
            let live = self.live.lock().unwrap().clone();
            if button(ui, !live.open, "Play", "Starts the game the way your shortcut does") { self.play_game(&[], false) }
            let level = self.level.to_string();
            if button(ui, !live.open, "Play this level", "Starts the game straight in the level chosen on the tabs") { self.play_game(&["--level", &level], false) }
            ui.separator();
            let (dot, text) = match (&live.ping, live.open) {
                (Some(p), _) if p["playing"] == true => (Color32::GREEN, format!("Linked: playing level {}", p["level"])),
                (Some(_), _) => (Color32::YELLOW, "Linked: no level is being played".into()),
                (None, true) => (Color32::from_rgb(255, 140, 40), "The game is open without the live link".into()),
                _ => (Color32::GRAY, "The game is not open".to_string()),
            };
            let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover()); ui.painter().circle_filled(r.center(), 5.5, dot);
            ui.label(text);
            if let Some(b) = &self.jobs.busy { ui.separator(); ui.spinner(); ui.label(b); }
        });
    }
}
impl eframe::App for Studio {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let busy = !self.free() || self.loading.contains(&true) || self.thumbs.waiting() > 0;
        let last = self.jobs.log.last().cloned().unwrap_or_default();
        if let Some(s) = &mut self.script { s.feed(ctx, raw, busy, &last) }
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.thumbs.collect(ctx);
        while let Ok(s) = self.jobs.rx.try_recv() {
            match s {
                Said::Line(l) => self.jobs.log.push(l),
                Said::Done(t, good) => { self.jobs.busy = None; self.jobs.log.push(format!("{} {t}: {}", if good { "✔" } else { "✖" }, if good { "done" } else { "it did not work, the lines above say why" })); self.after_job(&t, good, ctx) }
            }
        }
        while let Ok((into, id, refit, r)) = self.rx.try_recv() {
            let k = into as usize;
            if id != self.asked[k] { continue }
            self.loading[k] = false;
            match r {
                Ok(m) if into == Into::Models => {
                    self.plain = Some(m.clone());
                    self.viewer.show(m, refit);
                    if std::mem::take(&mut self.starter) && self.project.is_some() { if let Some(m) = &self.plain {
                        self.shape = Shape { size: [1.8; 3], puff: 0.0, bone: m.heaviest() };
                        let big = self.shape.apply(m);
                        self.viewer.show(big, true);
                    } }
                }
                Ok(m) => self.map.show(m, refit),
                Err(e) => self.say(format!("This model could not be opened: {e}")),
            }
        }
        for v in [&self.viewer, &self.map] { if let Some(e) = v.error() { let e = format!("The 3D view cannot draw on this PC: {e}"); if self.jobs.log.last() != Some(&e) { self.jobs.log.push(e) } } }
        self.live.lock().unwrap().want = self.tab == Tab::Live;
        let now = ctx.input(|i| i.time);
        if now > self.wake { self.wake = now + 2.0; self.read_code(); if self.tab == Tab::Sounds && self.live.lock().unwrap().open { self.read_sounds() } }
        egui::TopBottomPanel::top("top").show(ctx, |ui| { ui.add_space(5.0); self.top(ui); ui.add_space(5.0) });
        egui::SidePanel::left("tabs").resizable(false).exact_width(140.0).show(ctx, |ui| { ui.add_space(8.0); for (t, n) in TABS {
            let r = ui.add_sized([124.0, 30.0], egui::SelectableLabel::new(self.tab == t, n));
            press::at(&format!("tab {n}"), &r);
            if r.clicked() { self.tab = t; self.sure = None; self.refresh() }
        } });
        egui::TopBottomPanel::bottom("log").resizable(true).default_height(84.0).height_range(40.0..=400.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                if self.jobs.log.is_empty() { ui.weak("What the tools say appears here."); }
                let from = self.jobs.log.len().saturating_sub(400);
                for l in &self.jobs.log[from..] { ui.add(egui::Label::new(RichText::new(l).monospace().size(12.5)).wrap()); }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if let (Some(why), false) = (self.paths.missing(), matches!(self.tab, Tab::Settings | Tab::Guide)) { title(ui, "The game was not found"); ui.label(why); ui.label("Choose the game's folder on the Settings tab."); return }
            ui.push_id(self.tab as usize, |ui| self.page(ui, ctx));
        });
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
}
pub fn show(p: &Path) { open(p) }
