#![windows_subsystem = "windows"]
//! Deadlocked Mod Studio: one app to look at, change and test Ratchet: Deadlocked's models, pictures, sounds and mods.
mod app;
mod bridge;
mod data;
mod dlmod;
mod guide;
mod model;
mod press;
mod tabs;
mod thumbs;
mod viewer;

/// studio --send PROJECT: puts a project in the game without the window (the Blender add-on calls it).
fn send(project: &str) -> i32 {
    let paths = data::Paths::find();
    let dir = std::path::PathBuf::from(project.trim_end_matches(['/', '\\', '"']));
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut jobs = data::Jobs::new();
    jobs.run(&format!("Putting {name} in the game"), data::import_steps(&paths, &dir, &name), Some(paths.stacked()), &eframe::egui::Context::default());
    let mut last = String::new();
    while let Ok(s) = jobs.rx.recv() {
        match s {
            data::Said::Line(l) => { println!("{l}"); last = l }
            data::Said::Done(_, good) => { if !good && last.is_empty() { println!("It did not work.") } return !good as i32 }
        }
    }
    1
}
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--send" { std::process::exit(send(&args[2])) }
    let script = (args.len() == 4 && args[1] == "--press").then(|| (args[2].clone(), args[3].clone()));
    let mut window = eframe::egui::ViewportBuilder::default().with_inner_size([1360.0, 860.0]).with_min_inner_size([900.0, 600.0]).with_title("Deadlocked Mod Studio");
    if script.is_some() { window = window.with_position([-3000.0, 50.0]).with_active(false).with_taskbar(false) }
    let options = eframe::NativeOptions { viewport: window, depth_buffer: 24, multisampling: 4, renderer: eframe::Renderer::Glow, persist_window: false, ..Default::default() };
    eframe::run_native("Deadlocked Mod Studio", options, Box::new(move |cc| Ok(Box::new(app::Studio::new(&cc.egui_ctx, script)))))
}
