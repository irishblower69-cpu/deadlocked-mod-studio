//! Tests the window by really pressing its buttons: `--press SCRIPT FOLDER` moves the pointer to a named button and clicks.
//! Lines: click NAME | rclick/type TEXT | drag NAME DX | pick FILE (answers the next file question) | wait SECONDS | idle | shot NAME | quit
use eframe::egui::{self, Event, Pos2, Rect};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

thread_local! {
    static PLACES: RefCell<HashMap<String, (Rect, bool)>> = RefCell::new(HashMap::new());
    static PICKS: RefCell<VecDeque<PathBuf>> = RefCell::new(VecDeque::new());
    static WANTED: RefCell<String> = const { RefCell::new(String::new()) };
    static SCRIPTED: RefCell<bool> = const { RefCell::new(false) };
}
/// Remembers where a control is, for the test.
pub fn at(name: &str, r: &egui::Response) {
    if !scripted() { return }
    if WANTED.with(|w| *w.borrow() == name) { r.scroll_to_me(Some(egui::Align::Center)) }
    PLACES.with(|p| p.borrow_mut().insert(name.to_string(), (r.rect, r.enabled()))); }
/// A button with its explanation.
pub fn button(ui: &mut egui::Ui, on: bool, name: &str, tip: &str) -> bool {
    let r = ui.add_enabled(on, egui::Button::new(name)).on_hover_text(tip);
    at(name, &r);
    r.clicked()
}
pub fn scripted() -> bool { SCRIPTED.with(|s| *s.borrow()) }
/// The scripted answer to a file question, if a test runs.
pub fn picked() -> Option<PathBuf> { PICKS.with(|p| p.borrow_mut().pop_front()) }

pub struct Script { lines: VecDeque<String>, out: PathBuf, until: f64, down: Option<(Pos2, Pos2, u8)>, shot: Option<String>, tries: u32, settle: u8 }
impl Script {
    pub fn new(file: &str, out: &str) -> Script {
        SCRIPTED.with(|s| *s.borrow_mut() = true);
        let _ = std::fs::create_dir_all(out);
        let text = std::fs::read_to_string(file).unwrap_or_default();
        Script { lines: text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect(), out: out.into(), until: 1.0, down: None, shot: None, tries: 0, settle: 0 }
    }
    fn say(&self, s: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.out.join("report.txt")) { let _ = writeln!(f, "{s}"); }
    }
    pub fn feed(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput, busy: bool, last: &str) {
        ctx.request_repaint();
        let now = ctx.input(|i| i.time);
        for e in &raw.events { if let Event::Screenshot { image, .. } = e { if let Some(name) = self.shot.take() {
            let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let _ = image::save_buffer(self.out.join(format!("{name}.png")), &bytes, image.size[0] as u32, image.size[1] as u32, image::ColorType::Rgba8);
        } } }
        raw.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerGone | Event::PointerButton { .. } | Event::MouseMoved(_)));
        if let Some((from, to, step)) = self.down {
            let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            match step {
                0 => raw.events.push(Event::PointerMoved(from)),
                1 => raw.events.push(button(from, true)),
                2..=5 => raw.events.push(Event::PointerMoved(from + (to - from) * ((step - 1) as f32 / 4.0))),
                6 => raw.events.push(button(to, false)),
                _ => { self.down = None; self.until = now + 0.35; return }
            }
            self.down = Some((from, to, step + 1));
            return;
        }
        if now < self.until || self.shot.is_some() { return }
        let Some(line) = self.lines.front().cloned() else { ctx.send_viewport_cmd(egui::ViewportCommand::Close); return };
        let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
        match word {
            "click" | "drag" => {
                let (name, dx) = if word == "drag" { rest.rsplit_once(' ').map(|(n, d)| (n, d.parse().unwrap_or(0.0))).unwrap_or((rest, 0.0)) } else { (rest, 0.0) };
                // Two frames, so that a place from a page that was left is not used.
                WANTED.with(|w| *w.borrow_mut() = name.to_string());
                if self.settle < 12 { if matches!(self.settle, 0 | 9) { PLACES.with(|p| p.borrow_mut().clear()) } self.settle += 1; return }
                self.settle = 0;
                match PLACES.with(|p| p.borrow().get(name).copied()) {
                    Some((r, true)) => { WANTED.with(|w| w.borrow_mut().clear()); let c = r.center(); self.down = Some((c, c + egui::vec2(dx, 0.0), 0)); self.tries = 0; self.say(&format!("ok    {line}")) }
                    other => {
                        self.tries += 1;
                        if self.tries < 40 { self.until = now + 0.1; return }
                        self.tries = 0;
                        self.say(&format!("FAIL  {line}: {}", if other.is_some() { "switched off" } else { "not on the page" }))
                    }
                }
            }
            "type" => raw.events.push(Event::Text(rest.to_string())),
            "clear" => { raw.events.push(Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }); raw.events.push(Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }) }
            "pick" => PICKS.with(|p| p.borrow_mut().push_back(rest.into())),
            "wait" => self.until = now + rest.parse().unwrap_or(1.0),
            "idle" => { if busy { self.until = now + 0.1; return } self.say(&format!("      now: {last}")) }
            "shot" => { self.shot = Some(rest.to_string()); ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default())) }
            "quit" => { ctx.send_viewport_cmd(egui::ViewportCommand::Close); return }
            _ => self.say(&format!("FAIL  {line}: unknown line")),
        }
        self.lines.pop_front();
    }
}
