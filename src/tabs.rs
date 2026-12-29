//! One page for each tool.
use crate::{app::*, bridge, data::*, dlmod, guide, model::*, press::{self, button, at}, thumbs::Want};
use eframe::egui::{self, Color32, RichText, ScrollArea};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::os::windows::process::CommandExt;

fn slug(s: &str) -> String { let t: String = s.trim().chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '-' }).collect(); t.trim().chars().take(60).collect() }
fn field(ui: &mut egui::Ui, name: &str, text: &mut String, hint: &str, width: f32) { let r = ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(width)); at(name, &r); }
fn slide(ui: &mut egui::Ui, name: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, end: &str) -> bool { let r = ui.add(egui::Slider::new(v, range).text(name).suffix(end)); at(name, &r); r.changed() }

impl Studio {
    pub fn page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.tab {
            Tab::Models => self.models(ui, ctx), Tab::Projects => self.my_projects(ui, ctx), Tab::Maps => self.maps(ui, ctx), Tab::Textures => self.textures(ui, ctx), Tab::Sounds => self.sound_page(ui, ctx), Tab::Packs => self.pack_page(ui, ctx),
            Tab::Share => self.share(ui, ctx), Tab::Code => self.code_page(ui, ctx), Tab::Live => self.live_page(ui), Tab::Blender => self.blender(ui), Tab::Guide => self.guide(ui), Tab::Settings => self.settings(ui),
        }
    }
    pub fn after_job(&mut self, title: &str, good: bool, ctx: &egui::Context) {
        let before: Vec<PathBuf> = self.projects.iter().map(|p| p.asset.clone()).collect();
        self.refresh();
        if good && title.starts_with("Making the project") { if let Some(p) = self.projects.iter().find(|p| !before.contains(&p.asset)).cloned() { self.open_project(p, ctx) } }
    }
    fn small(&mut self, ui: &mut egui::Ui, want: Want, on: bool, name: &str, under: &str) -> egui::Response {
        let picture = if ui.is_rect_visible(egui::Rect::from_min_size(ui.cursor().min, egui::vec2(104.0, 126.0))) { self.thumbs.get(want) } else { None };
        let (rect, r) = ui.allocate_exact_size(egui::vec2(104.0, 126.0), egui::Sense::click());
        let back = if on { Color32::from_rgb(150, 72, 20) } else if r.hovered() { Color32::from_gray(62) } else { Color32::from_gray(38) };
        ui.painter().rect_filled(rect, 5.0, back);
        let spot = egui::Rect::from_min_size(rect.min + egui::vec2(4.0, 4.0), egui::vec2(96.0, 96.0));
        match picture {
            Some(Some(t)) => { let s = t.size_vec2(); let s = s * (96.0 / s.x.max(s.y)); ui.painter().image(t.id(), egui::Rect::from_center_size(spot.center(), s), egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)), Color32::WHITE); }
            Some(None) => { ui.painter().text(spot.center(), egui::Align2::CENTER_CENTER, "no picture", egui::FontId::proportional(12.0), Color32::GRAY); }
            None => { ui.painter().text(spot.center(), egui::Align2::CENTER_CENTER, "…", egui::FontId::proportional(18.0), Color32::GRAY); }
        }
        ui.painter().with_clip_rect(rect).text(rect.center_bottom() - egui::vec2(0.0, 5.0), egui::Align2::CENTER_BOTTOM, under, egui::FontId::proportional(12.5), Color32::WHITE);
        at(name, &r);
        r
    }

    fn models(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::SidePanel::left("classes").resizable(true).default_width(355.0).show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| for (i, (_, n)) in KINDS.iter().enumerate() { let r = ui.selectable_value(&mut self.kind, i, *n); at(n, &r) });
            self.pick_level(ui);
            field(ui, "Search models", &mut self.search, "Search by number or name", 250.0);
            let kind = KINDS[self.kind].0;
            let find = self.search.to_lowercase();
            let list: Vec<(u32, String)> = self.levels.get(&self.level).map(|l| l.classes[self.kind].clone()).unwrap_or_default().into_iter().filter(|(c, _)| find.is_empty() || c.to_string().contains(&find) || self.name_of(kind, *c).to_lowercase().contains(&find)).collect();
            ui.weak(format!("{} models", list.len()));
            let wide = ((ui.available_width() / 112.0) as usize).max(1);
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 126.0, list.len().div_ceil(wide), |ui, rows| for row in rows { ui.horizontal(|ui| for (class, mesh) in list.iter().skip(row * wide).take(wide) {
                let from = self.paths.level(self.level).join(mesh);
                let kept = self.paths.cache().join(format!("models/{:02}-{kind}-{class}.png", self.level));
                let on = self.opened.as_ref().is_some_and(|o| o.0 == self.kind && o.1 == *class);
                let name = self.name_of(kind, *class);
                let under = if name.is_empty() { class.to_string() } else { name };
                if self.small(ui, Want::Model(from, kept), on, &format!("model {class}"), &under).clicked() { self.open_class(self.kind, *class, mesh, ctx) }
            }); });
        });
        let has = self.viewer.model.is_some();
        egui::SidePanel::right("shape").resizable(false).exact_width(270.0).show_inside(ui, |ui| ScrollArea::vertical().show(ui, |ui| {
            let mut save_names = false;
            if let Some((k, class, _)) = self.opened.clone() {
                let kind = KINDS[k].0;
                title(ui, &format!("Class {class}"));
                let mut name = self.name_of(kind, class);
                ui.horizontal(|ui| { ui.label("Your name for it"); let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0)); at("Name of the model", &r); if r.changed() { if !self.names[kind].is_object() { self.names[kind] = json!({}) } self.names[kind][class.to_string()] = json!(name); save_names = true } });
                let places: Vec<String> = self.levels.iter().filter(|(_, l)| l.classes[k].iter().any(|(c, _)| *c == class)).map(|(n, _)| n.to_string()).collect();
                ui.weak(format!("In {} level(s): {}", places.len(), places.iter().take(14).cloned().collect::<Vec<_>>().join(", ")));
                head(ui, "MAKE IT YOURS");
                field(ui, "New project name", &mut self.new_name, "Project name", 220.0);
                if button(ui, self.free(), "Make a project", "Copies this model out of the game so that you can change the copy") {
                    let name = slug(&self.new_name); let name = if name.is_empty() { format!("{} {class}", if kind == "moby" { "Model" } else { "Scenery" }) } else { name };
                    let out = self.paths.projects().join(&name);
                    let _ = std::fs::create_dir_all(self.paths.projects());
                    let step = worker(&self.paths, "assets", &["export", "--level", &self.level.to_string(), "--what", if kind == "moby" { "mobys" } else { "scenery" }, "--class", &class.to_string(), "--unique", &self.paths.levels().to_string_lossy(), &out.to_string_lossy()]);
                    self.jobs.run(&format!("Making the project {name}"), vec![step], None, ctx);
                    self.new_name.clear();
                }
            }
            if save_names { let r = write_json(&self.paths.root.join("names.json"), &self.names); if let Err(e) = r { self.say(e) } }
            if let Some(p) = self.project.clone() {
                title(ui, &p.name);
                ui.weak(format!("{} · level {}", p.class.map_or("Ground".into(), |c| format!("class {c}")), p.level));
                head(ui, "SHAPE");
                let own = p.newest() == p.exported();
                if !own { ui.label("This project has a model from Blender. Change its shape there, or press Undo all to go back to the game's own."); }
                let mut changed = false;
                ui.add_enabled_ui(own && has, |ui| {
                    let mut pc = self.shape.size.map(|v| v * 100.0);
                    for (i, n) in ["Length", "Width", "Height"].iter().enumerate() { changed |= slide(ui, n, &mut pc[i], 25.0..=300.0, " %") }
                    self.shape.size = pc.map(|v| v / 100.0);
                    let mut puff = self.shape.puff * 100.0;
                    changed |= slide(ui, "Puff up", &mut puff, -10.0..=20.0, " %");
                    self.shape.puff = puff / 100.0;
                    if let Some(m) = &self.plain { if !m.bones.is_empty() {
                        let text = self.shape.bone.map_or("The whole model".into(), |b| format!("{b} {}", m.bones[b].name));
                        let r = egui::ComboBox::from_label("Only bone").selected_text(text).height(420.0).show_ui(ui, |ui| { changed |= ui.selectable_value(&mut self.shape.bone, None, "The whole model").changed(); let moving = m.moving(); for (i, b) in m.bones.iter().enumerate().filter(|(i, _)| moving[*i]) { let r = ui.selectable_value(&mut self.shape.bone, Some(i), format!("{i} {}", b.name)); at(&format!("bone {i}"), &r); changed |= r.changed(); } });
                        at("Only bone", &r.response);
                    } }
                });
                if changed { if let Some(m) = &self.plain { let look = self.shape.apply(m); self.viewer.bone = self.shape.bone; let (bone, hit) = (self.viewer.bone, self.viewer.hit); self.viewer.show(look, false); self.viewer.bone = bone; self.viewer.hit = hit } }
                ui.horizontal(|ui| {
                    if button(ui, own && self.shape != Shape::default(), "Save shape", "Writes the change into your project") {
                        let r = self.viewer.model.clone().ok_or("no model is open".to_string()).and_then(|m| save_shape(&p.exported(), &m));
                        if r.is_ok() { self.shape = Shape::default(); self.viewer.bone = None; self.load(Into::Models, p.newest(), true, false, ctx) }
                        self.try_say("The shape is saved in your project. Press \"Put it in the game\" to see it there.", r);
                    }
                    if button(ui, self.shape != Shape::default() || untouched(&p.exported()).exists() || !own, "Undo all", "Puts the project's shape back to the game's own; a model from Blender is kept beside it") {
                        let kept = untouched(&p.exported());
                        let mut r = Ok(());
                        if kept.exists() { r = std::fs::copy(&kept, p.exported().with_extension("bin")).map(|_| ()).map_err(|e| e.to_string()) }
                        // Models that Blender sent are renamed, not deleted.
                        for f in std::fs::read_dir(&p.asset).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|x| x == "glb")) { let to = f.with_extension("glb.off"); let _ = std::fs::remove_file(&to); if let Err(e) = std::fs::rename(&f, &to) { r = Err(e.to_string()) } }
                        self.shape = Shape::default(); self.viewer.bone = None;
                        self.load(Into::Models, p.newest(), true, true, ctx);
                        self.try_say("The project has the game's own shape again.", r);
                    }
                });
                head(ui, "PUT IT IN THE GAME");
                if button(ui, self.free(), "Put it in the game", "Checks the model, adds it to your packs and has the running game show it") { self.put(&p, ctx) }
                if button(ui, true, "Paint its pictures", "Opens the folder with this model's textures (.png)") { show(&p.dir.join(format!("level_{:02}/textures", p.level))) }
                if button(ui, !self.paths.blender.is_empty(), "Open in Blender", "Opens the model in Blender (choose Blender on the Settings tab)") { self.to_blender(&p) }
                if button(ui, true, "Close project", "Back to looking at the game's own models") { self.project = None }
            }
            if self.opened.is_none() && self.project.is_none() { ui.weak("Pick a model on the left. Its buttons appear here."); }
        }));
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| { Self::look(ui, &mut self.viewer, ""); let r = ui.checkbox(&mut self.test, "Ray test"); at("Ray test", &r) });
            let below = 50.0;
            let size = egui::vec2(ui.available_width(), (ui.available_height() - below).max(100.0));
            if let Some(s) = self.viewer.ui(ui, size, self.test) { self.said = s }
            let last = ui.min_rect(); let r = ui.interact(egui::Rect::from_center_size(last.center() + egui::vec2(0.0, 12.0), egui::vec2(4.0, 4.0)), ui.id().with("mid"), egui::Sense::hover()); at("view", &r);
            if self.loading[0] { ui.horizontal(|ui| { ui.spinner(); ui.label("Opening the model...") }); }
            else if let Some(m) = &self.viewer.model { let s = sub(m.max, m.min); ui.label(format!("{} points · {} triangles · {} bones · {} pictures · size {:.2} × {:.2} × {:.2}", m.pos.len(), m.triangles(), m.bones.len(), m.textures.len(), s[0], s[1], s[2])); }
            if !self.said.is_empty() { ui.label(RichText::new(&self.said).color(Color32::LIGHT_GREEN)); }
        });
    }
    fn put(&mut self, p: &Project, ctx: &egui::Context) { self.jobs.run(&format!("Putting {} in the game", p.name), import_steps(&self.paths, &p.dir, &p.name), Some(self.paths.stacked()), ctx) }
    fn to_blender(&mut self, p: &Project) {
        let file = p.newest().to_string_lossy().replace('\\', "/");
        let text = format!("import bpy\nbpy.ops.object.select_all(action='SELECT')\nbpy.ops.object.delete()\nbpy.ops.import_scene.gltf(filepath={file:?})\nif hasattr(bpy.types.Scene, 'deadlocked_project'): bpy.context.scene.deadlocked_project = {:?}\n", p.dir.to_string_lossy().replace('\\', "/"));
        match std::process::Command::new(&self.paths.blender).args(["--python-expr", &text]).spawn() { Ok(_) => self.say("Blender opens with the model."), Err(e) => self.say(format!("Blender did not start: {e}")) }
    }

    fn my_projects(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        title(ui, "My projects");
        ui.label("Your own copies of the game's models. Nothing here touches the game until you put it in.");
        ui.horizontal(|ui| {
            if button(ui, true, "Open the projects folder", "Shows the folder in Windows") { let _ = std::fs::create_dir_all(self.paths.projects()); show(&self.paths.projects()) }
            if button(ui, self.free(), "Make the starter example", "Copies Ratchet's helmet and makes it nearly twice as big, to see how all of it works") {
                let out = self.paths.projects().join("Starter - big helmet");
                let _ = std::fs::create_dir_all(self.paths.projects());
                let step = worker(&self.paths, "assets", &["export", "--level", "1", "--what", "mobys", "--class", "247324", "--unique", &self.paths.levels().to_string_lossy(), &out.to_string_lossy()]);
                self.jobs.run("Making the project Starter", vec![step], None, ctx);
                self.starter = true;
                self.say("The big helmet is only shown so far. Press Save shape, then Put it in the game.");
            }
        });
        if self.projects.is_empty() { ui.add_space(10.0); ui.label("None yet. Open a model on the Models tab and press \"Make a project\"."); }
        ScrollArea::vertical().show(ui, |ui| for p in self.projects.clone() { ui.group(|ui| { ui.set_width(ui.available_width()); ui.horizontal(|ui| {
            let kept = self.paths.cache().join(format!("models/{:02}-{}-{}.png", p.level, p.kind, p.class.unwrap_or(0)));
            let mesh = p.class.and_then(|c| KINDS.iter().position(|k| k.0 == p.kind).and_then(|k| self.levels.get(&p.level)?.classes[k].iter().find(|x| x.0 as u64 == c).map(|x| x.1.clone())));
            if let Some(m) = mesh { let from = self.paths.level(p.level).join(m); self.small(ui, Want::Model(from, kept), false, &format!("picture {}", p.name), ""); }
            ui.vertical(|ui| {
                ui.label(RichText::new(&p.name).strong().size(16.0));
                ui.weak(format!("{} · {} · {} picture(s)", p.class.map_or("ground".into(), |c| format!("{} class {c}", p.kind)), level_name(p.level), p.textures().len()));
                ui.horizontal(|ui| {
                    if button(ui, true, "Open", "Shows it on the Models tab, with the shape sliders") { self.open_project(p.clone(), ctx) }
                    if button(ui, self.free(), "Into the game", "Checks it, adds it to your packs and has the running game show it") { self.put(&p, ctx) }
                    if button(ui, !self.paths.blender.is_empty(), "Blender", "Opens it in Blender (choose Blender on the Settings tab)") { self.to_blender(&p) }
                    if button(ui, true, "Folder", "Shows its files in Windows") { show(&p.dir) }
                });
            });
        }) }); });
    }

    fn maps(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            self.pick_level(ui);
            for (i, (_, n)) in MAP_PARTS.iter().enumerate() { let has = self.levels.get(&self.level).is_some_and(|l| l.has[i]); let r = ui.add_enabled(has, egui::SelectableLabel::new(self.map_part == i, *n)); at(n, &r); if r.clicked() { self.map_part = i } }
            if self.loading[1] { ui.spinner(); ui.label("Opening the map..."); }
        });
        if self.map_open != Some((self.level, self.map_part)) && self.levels.get(&self.level).is_some_and(|l| l.has[self.map_part]) {
            let refit = self.map_open.is_none_or(|o| o.0 != self.level || o.1 == 2 || self.map_part == 2);
            self.map_open = Some((self.level, self.map_part)); self.map_said.clear();
            let path = self.paths.level(self.level).join(format!("{}.glb", MAP_PARTS[self.map_part].0));
            self.load(Into::Maps, path, false, refit, ctx);
        }
        ui.horizontal_wrapped(|ui| Self::look(ui, &mut self.map, "map "));
        let live = self.live.lock().unwrap().ping.clone();
        let here = live.as_ref().is_some_and(|p| p["playing"] == true && p["level"].as_u64() == Some(self.level as u64));
        ui.horizontal_wrapped(|ui| {
            if button(ui, here && self.map.hit.is_some(), "Send Ratchet here", "Puts Ratchet on the place you clicked, in the running game") { if let Some((p, _)) = self.map.hit { self.command(7, &format!("{},{},{}", p[0], p[1], p[2] + 0.5), "Ratchet is there now.") } }
            if button(ui, here, "Look at Ratchet", "Moves this view to where Ratchet stands in the running game") { if let Some(p) = &live { let v: V3 = std::array::from_fn(|i| p["position"][i].as_f64().unwrap_or(0.0) as f32); self.map.camera.at = v; self.map.camera.far = 25.0; self.map.camera.el = 0.6 } }
            if button(ui, self.map.hit.is_some(), "Keep this place", "Adds the clicked place to the saved places of the Live game tab") { if let Some((p, _)) = self.map.hit { self.place = [p[0], p[1], p[2] + 0.5].map(|v| format!("{v:.2}")); self.keep_place(format!("Place on the map of level {}", self.level)) } }
            if button(ui, self.free() && self.map_part == 0, "Make a ground project", "Copies this level's ground out of the game so that you can repaint or edit it") {
                let out = self.paths.projects().join(format!("Ground of level {:02}", self.level)); let _ = std::fs::create_dir_all(self.paths.projects());
                let step = worker(&self.paths, "assets", &["export", "--level", &self.level.to_string(), "--what", "terrain", "--unique", &self.paths.levels().to_string_lossy(), &out.to_string_lossy()]);
                self.jobs.run("Making the project Ground", vec![step], None, ctx);
            }
            ui.label(if self.map_said.is_empty() { "Click the map to test a place." } else { &self.map_said });
        });
        let size = ui.available_size();
        if let Some(s) = self.map.ui(ui, size, true) { self.map_said = s }
        let r = ui.interact(egui::Rect::from_center_size(ui.min_rect().center() + egui::vec2(0.0, 60.0), egui::vec2(4.0, 4.0)), ui.id().with("mid"), egui::Sense::hover()); at("map view", &r);
    }

    fn textures(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::SidePanel::right("picture").resizable(false).exact_width(390.0).show_inside(ui, |ui| ScrollArea::vertical().show(ui, |ui| {
            let Some(name) = self.picture.clone() else { ui.weak("Pick a picture on the left."); return };
            let from = self.paths.level(self.level).join(format!("textures/{name}.png"));
            title(ui, &name);
            let key = format!("{name} {} {:?} {:?} {:?}", self.level, self.other, [self.tint.hue, self.tint.strength], [self.tint.bright, self.tint.contrast]);
            if self.shown.as_ref().is_none_or(|s| s.0 != key) { match image::open(self.other.as_ref().unwrap_or(&from)) {
                Ok(i) => { let mut i = i.to_rgba8(); self.tint.apply(&mut i); let t = ctx.load_texture("picture", egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i), Default::default()); self.shown = Some((key, t)) }
                Err(e) => { self.say(format!("This picture could not be opened: {e}")); self.other = None; if !from.exists() { self.picture = None } }
            } }
            if let Some((_, t)) = &self.shown { let s = t.size_vec2(); ui.image((t.id(), s * (240.0 / s.x.max(s.y)).min(4.0))); ui.weak(format!("{} × {}{}", s.x, s.y, if self.other.is_some() { " · your picture" } else { "" })); }
            head(ui, "COLOURS");
            slide(ui, "Hue", &mut self.tint.hue, -180.0..=180.0, "°");
            slide(ui, "Strength", &mut self.tint.strength, 0.0..=3.0, "");
            slide(ui, "Brightness", &mut self.tint.bright, 0.0..=3.0, "");
            slide(ui, "Contrast", &mut self.tint.contrast, 0.0..=3.0, "");
            ui.horizontal(|ui| {
                if button(ui, self.tint != Tint::default() || self.other.is_some(), "Start over", "Shows the game's own picture again") { self.tint = Tint::default(); self.other = None }
                if button(ui, true, "Use another picture", "Takes a .png, .jpg, .dds, .tga or .bmp of yours in its place") { if let Some(f) = ask_file("Your picture", "Pictures", &["png", "jpg", "jpeg", "dds", "tga", "bmp"]) { self.other = Some(f) } }
            });
            head(ui, "PUT IT IN THE GAME");
            if button(ui, self.free() && (self.tint != Tint::default() || self.other.is_some()), "Put this picture in the game", "Everywhere the game uses this same picture, in every level") {
                let to = self.paths.cache().join("new-picture.png");
                let r = image::open(self.other.as_ref().unwrap_or(&from)).map_err(|e| e.to_string()).and_then(|i| { let mut i = i.to_rgba8(); self.tint.apply(&mut i); let _ = std::fs::create_dir_all(self.paths.cache()); i.save(&to).map_err(|e| e.to_string()) });
                match r { Ok(()) => { let _ = std::fs::create_dir_all(self.paths.packs()); let step = worker(&self.paths, "picture", &[&self.paths.levels().to_string_lossy(), &self.paths.packs().to_string_lossy(), &self.level.to_string(), &name, &to.to_string_lossy()]); self.stack_now(&format!("Putting the picture {name} in the game"), vec![step], ctx) } Err(e) => self.say(format!("It did not work: {e}")) }
            }
            if button(ui, true, "Save a copy to paint", "Writes this picture as a .png where you choose; paint it, then use \"Use another picture\"") { if let Some(to) = ask_save("Save the picture", "PNG picture", "png", &format!("{name}.png")) {
                let r = image::open(self.other.as_ref().unwrap_or(&from)).map_err(|e| e.to_string()).and_then(|i| { let mut i = i.to_rgba8(); self.tint.apply(&mut i); i.save(&to).map_err(|e| e.to_string()) });
                self.try_say(&format!("Saved {}", to.display()), r);
            } }
            let mine = self.my_picture(&name);
            if button(ui, self.free() && mine.is_some(), "Take my picture out", "Gives the game its own picture back") {
                let r = self.drop_from("My pictures", &format!("textures/{name}.png"), true); self.try_say("Your picture was taken out.", r); self.stack_now("Giving the game its picture back", vec![], ctx);
            }
            if mine.is_some() { ui.weak("The game shows your own picture here."); }
        }));
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.horizontal(|ui| { if self.pick_level(ui) { self.picture = None } field(ui, "Search pictures", &mut self.search, "Search by name", 200.0) });
            let find = self.search.to_lowercase();
            let list: Vec<String> = self.levels.get(&self.level).map(|l| l.textures.clone()).unwrap_or_default().into_iter().filter(|t| t.to_lowercase().contains(&find)).collect();
            ui.weak(format!("{} pictures", list.len()));
            let wide = ((ui.available_width() / 112.0) as usize).max(1);
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 126.0, list.len().div_ceil(wide), |ui, rows| for row in rows { ui.horizontal(|ui| for t in list.iter().skip(row * wide).take(wide) {
                let from = self.paths.level(self.level).join(format!("textures/{t}.png"));
                if self.small(ui, Want::Picture(from), self.picture.as_ref() == Some(t), &format!("picture {t}"), t).clicked() { self.picture = Some(t.clone()); self.other = None; self.tint = Tint::default() }
            }); });
        });
    }
    fn own_pack(&self, name: &str) -> Option<PathBuf> { self.packs.iter().find(|p| p.name == name).map(|p| self.paths.packs().join("packs").join(&p.id)) }
    fn my_picture(&self, name: &str) -> Option<PathBuf> { self.own_pack("My pictures").map(|p| p.join(format!("level_{:02}/textures/{name}.png", self.level))).filter(|p| p.is_file()) }
    /// Takes files out of one of the studio's own packs: the file END, and for a picture its copies in the other levels.
    fn drop_from(&mut self, pack: &str, end: &str, copies: bool) -> Result<(), String> {
        let root = self.own_pack(pack).ok_or("there is no such pack")?;
        let mut gone = vec![];
        if copies {
            let mine = std::fs::read(root.join(format!("level_{:02}/{end}", self.level))).map_err(|e| e.to_string())?;
            for l in std::fs::read_dir(&root).map_err(|e| e.to_string())?.flatten().filter(|l| l.path().is_dir()) { for f in std::fs::read_dir(l.path().join("textures")).into_iter().flatten().flatten() { if std::fs::read(f.path()).is_ok_and(|b| b == mine) { gone.push(f.path()) } } }
        } else { gone.push(root.join(end)) }
        let place = root.join("openrac-mod.json");
        let mut m = read_json(&place);
        for f in gone {
            std::fs::remove_file(&f).map_err(|e| e.to_string())?;
            let level = f.strip_prefix(&root).ok().and_then(|r| r.iter().next()).map(|l| l.to_string_lossy().into_owned()).unwrap_or_default();
            let stem = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if let Some(list) = m["replaces"][&level]["textures"].as_array_mut() { list.retain(|t| t.as_str() != Some(&stem)) }
        }
        write_json(&place, &m)
    }

    fn sound_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        title(ui, "Sounds");
        ui.label("The game's sounds are packed in its disc, so the game itself hands them over: start it with the button, play, and each sound it loads appears here.");
        let open = self.live.lock().unwrap().open;
        ui.horizontal_wrapped(|ui| {
            if button(ui, !open, "Play and collect sounds", "Starts the game; every sound it loads is copied to this list") { self.play_game(&[], true) }
            if button(ui, true, "Look again", "Reads the list again") { self.read_sounds() }
            if button(ui, true, "Stop the sound", "Stops what is playing") { play(None); }
            let r = ui.checkbox(&mut self.longest, "Longest first"); at("Longest first", &r); if r.changed() { self.read_sounds() }
            if button(ui, true, "Open the sounds folder", "Shows the .wav files in Windows") { let _ = std::fs::create_dir_all(self.paths.sounds()); show(&self.paths.sounds()) }
        });
        egui::SidePanel::right("sound").resizable(false).exact_width(330.0).show_inside(ui, |ui| {
            let Some(s) = self.sound.clone() else { ui.weak("Pick a sound on the left."); return };
            let key = s.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            title(ui, &key);
            let mut name = self.name_of("sound", 0); let _ = &mut name;
            let mut label = self.names["sound"][&key].as_str().unwrap_or("").to_string();
            ui.horizontal(|ui| { ui.label("Your name for it"); let r = ui.text_edit_singleline(&mut label); at("Name of the sound", &r); if r.changed() { if !self.names["sound"].is_object() { self.names["sound"] = json!({}) } self.names["sound"][&key] = json!(label); let r = write_json(&self.paths.root.join("names.json"), &self.names); if let Err(e) = r { self.say(e) } } });
            if button(ui, true, "Listen", "Plays the game's own sound") && !play(Some(&s)) { self.say("Windows could not play it.") }
            head(ui, "YOUR SOUND");
            if button(ui, true, "Choose my sound", "A .wav file, mono or stereo, any rate") { if let Some(f) = ask_file("Your sound", "WAV sound", &["wav"]) { self.new_sound = Some(f) } }
            if let Some(n) = self.new_sound.clone() {
                ui.label(n.file_name().unwrap_or_default().to_string_lossy());
                if let (Some((a, _)), Some((b, _))) = (wav_length(&n), wav_length(&s)) { ui.weak(format!("{a:.2} s; the game's own is {b:.2} s")); }
                if button(ui, true, "Listen to mine", "Plays your file") && !play(Some(&n)) { self.say("Windows could not play it.") }
                if button(ui, self.free(), "Put my sound in the game", "The game plays yours wherever it played this one") { let _ = std::fs::create_dir_all(self.paths.packs()); let step = worker(&self.paths, "sound", &[&self.paths.levels().to_string_lossy(), &self.paths.packs().to_string_lossy(), &key, &n.to_string_lossy()]); self.stack_now(&format!("Putting the sound {key} in the game"), vec![step], ctx); self.say("The game reads sounds when it starts: start it again to hear yours."); }
            }
            let has = self.own_pack("My sounds").is_some_and(|p| p.join(format!("audio/{key}.wav")).is_file());
            if button(ui, self.free() && has, "Take my sound out", "Gives the game its own sound back") { let r = self.drop_from("My sounds", &format!("audio/{key}.wav"), false); self.try_say("Your sound was taken out.", r); self.stack_now("Giving the game its sound back", vec![], ctx) }
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.weak(format!("{} sounds", self.sounds.len()));
            let mut pick = None;
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 24.0, self.sounds.len(), |ui, rows| for i in rows { let (p, long, rate) = &self.sounds[i]; let key = p.file_stem().unwrap_or_default().to_string_lossy();
                let name = self.names["sound"][key.as_ref()].as_str().unwrap_or("");
                let r = ui.selectable_label(self.sound.as_ref() == Some(p), format!("{long:7.2} s   {rate:5} Hz   {}   {}", if p.parent().is_some_and(|d| d.ends_with("streams")) { "voice or music" } else { "effect" }, if name.is_empty() { &key } else { name }));
                at(&format!("sound {i}"), &r); if r.clicked() { pick = Some(p.clone()) } });
            if let Some(p) = pick { play(Some(&p)); self.sound = Some(p) }
        });
    }

    fn pack_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        title(ui, "Packs");
        ui.label("Everything of yours that the game shows. When two packs change the same thing, the one higher up wins.");
        ui.horizontal(|ui| {
            if button(ui, self.free(), "Add a pack", "Takes a pack: a .zip or a .dlmod file") { if let Some(f) = ask_file("A pack", "Packs", &["zip", "dlmod"]) { self.add_pack(&f, ctx) } }
            if button(ui, self.free(), "Show it in the game now", "Puts the packs together again and has the running game read them") { self.stack_now("Putting the packs together", vec![], ctx) }
            if button(ui, true, "Open the packs folder", "Shows it in Windows") { show(&self.paths.packs()) }
        });
        if self.packs.is_empty() { ui.add_space(10.0); ui.label("None yet. Put a project, a picture or a sound in the game and it appears here."); }
        let n = self.packs.len();
        ScrollArea::vertical().show(ui, |ui| for (i, p) in self.packs.clone().into_iter().enumerate().rev() { ui.group(|ui| { ui.set_width(ui.available_width()); ui.horizontal(|ui| {
            let run = |s: &mut Studio, title: String, args: &[&str]| { let step = worker(&s.paths, "overrides", args); s.stack_now(&title, vec![step], ctx) };
            let into = self.paths.packs().to_string_lossy().into_owned();
            let mut on = p.on;
            let r = ui.add_enabled(self.free(), egui::Checkbox::without_text(&mut on)); at(&format!("on {}", p.name), &r);
            if r.changed() { run(self, format!("Switching {} {}", p.name, if on { "on" } else { "off" }), &[if on { "enable" } else { "disable" }, "--into", &into, &p.id]) }
            ui.vertical(|ui| { ui.label(RichText::new(&p.name).strong()); ui.weak(&p.what); if !p.about.is_empty() { ui.weak(&p.about); } });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = ui.add_enabled(self.free(), egui::Button::new(if self.sure.as_ref() == Some(&p.id) { "Really remove it" } else { "Remove" })); at(&format!("remove {}", p.name), &r);
                if r.clicked() { if self.sure.as_ref() == Some(&p.id) { self.sure = None; run(self, format!("Removing {}", p.name), &["remove", "--into", &into, &p.id]) } else { self.sure = Some(p.id.clone()) } }
                let r = ui.add_enabled(self.free() && i > 0, egui::Button::new("Down")); at(&format!("down {}", p.name), &r); if r.clicked() { run(self, format!("Moving {} down", p.name), &["move", "--into", &into, &p.id, "up"]) }
                let r = ui.add_enabled(self.free() && i + 1 < n, egui::Button::new("Up")); at(&format!("up {}", p.name), &r); if r.clicked() { run(self, format!("Moving {} up", p.name), &["move", "--into", &into, &p.id, "down"]) }
            });
        }) }); });
    }
    fn add_pack(&mut self, f: &Path, ctx: &egui::Context) {
        let _ = std::fs::create_dir_all(self.paths.packs());
        let mut from = f.to_path_buf();
        if f.extension().is_some_and(|x| x.eq_ignore_ascii_case("dlmod")) {
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
            from = self.paths.cache().join(format!("opened/{stamp}/{}", slug(&f.file_stem().unwrap_or_default().to_string_lossy())));
            match dlmod::open(f, &from) { Ok(m) => self.say(format!("{} by {}: the file is sound.", m["name"].as_str().unwrap_or("A mod"), m["author"].as_str().unwrap_or("unknown"))), Err(e) => { self.say(format!("{} was not added: {e}", f.display())); return } }
        }
        let step = worker(&self.paths, "overrides", &["add", "--into", &self.paths.packs().to_string_lossy(), &from.to_string_lossy()]);
        self.stack_now(&format!("Adding {}", f.file_name().unwrap_or_default().to_string_lossy()), vec![step], ctx);
    }

    fn share(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        title(ui, "Share");
        ui.label("Makes one file of a pack that another person can add with their own Mod Studio, and takes such files.");
        ui.label("Send only your own work: a model or picture you changed a little still holds the game's own art.");
        head(ui, "MAKE A FILE");
        let text = self.packs.iter().find(|p| Some(&p.id) == self.pack.as_ref()).map_or("Choose a pack".to_string(), |p| p.name.clone());
        for p in self.packs.clone() { let r = ui.radio(self.pack.as_ref() == Some(&p.id), &p.name); at(&format!("share {}", p.name), &r); if r.clicked() { self.pack = Some(p.id.clone()) } }
        if self.packs.is_empty() { ui.weak("You have no packs yet."); }
        let p = self.packs.iter().position(|p| Some(&p.id) == self.pack.as_ref());
        ui.horizontal(|ui| {
            if button(ui, p.is_some(), "Save as .dlmod", "One file with a description, checked piece by piece") { let k = p.unwrap(); if let Some(to) = ask_save("Save the mod", "Deadlocked mod", "dlmod", &format!("{}.dlmod", slug(&text))) {
                let r = dlmod::save(&self.paths.packs().join("packs").join(&self.packs[k].id), &self.packs[k].id, k as i64, &to);
                self.say(match r { Ok(n) => format!("Saved {} with {n} file(s).", to.display()), Err(e) => format!("It was not saved: {e}") })
            } }
            if button(ui, p.is_some() && self.free(), "Save as .zip", "The game's own kind of pack, for people without Mod Studio") { let k = p.unwrap(); if let Some(to) = ask_save("Save the pack", "Pack", "zip", &format!("{}.zip", slug(&text))) {
                let step = worker(&self.paths, "overrides", &["zip", "--into", &self.paths.packs().to_string_lossy(), &self.packs[k].id, &to.to_string_lossy()]); self.jobs.run("Saving the zip", vec![step], None, ctx)
            } }
        });
        head(ui, "TAKE A FILE");
        if button(ui, self.free(), "Add a .dlmod or .zip", "Checks the file and adds it to your packs. Programs inside a mod are refused") { if let Some(f) = ask_file("A mod", "Mods", &["dlmod", "zip"]) { self.add_pack(&f, ctx) } }
    }

    fn code_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        title(ui, "Code mods");
        ui.label("Small programs that change how the game plays. Only switch on ones you trust: they can do anything on your PC.");
        let open = self.live.lock().unwrap().open;
        if open { ui.colored_label(Color32::from_rgb(255, 170, 70), "The game is open: switch them in its own menu now (Mods page), or close the game first."); }
        let mut new = None;
        ScrollArea::vertical().max_height((ui.available_height() - 190.0).max(120.0)).show(ui, |ui| for (n, on) in self.code.clone() { let mut v = on; let r = ui.add_enabled(!open, egui::Checkbox::new(&mut v, n.trim_end_matches(".dll").replace('_', " "))); at(&format!("mod {n}"), &r); if r.changed() { new = Some((n, v)) } });
        if let Some((n, v)) = new { let r = self.switch(&n, v); self.try_say(&format!("{n} is {} from the next start.", if v { "on" } else { "off" }), r); self.read_code() }
        head(ui, "MAKE ONE");
        let src = self.paths.port.join("mods_src");
        ui.horizontal(|ui| {
            field(ui, "New mod name", &mut self.code_name, "name, such as big_jump", 200.0);
            let name: String = self.code_name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
            let to = src.join(format!("{name}.c"));
            if button(ui, !name.is_empty() && !to.exists(), "New mod from the example", "Copies example_mod.c under this name and opens it") {
                let r = std::fs::copy(src.join("example_mod.c"), &to).map(|_| ()).map_err(|e| e.to_string());
                if r.is_ok() && !press::scripted() { let _ = std::process::Command::new("notepad").arg(&to).spawn(); }
                self.try_say(&format!("Made {}", to.display()), r); self.code_name.clear();
            }
        });
        ui.horizontal(|ui| {
            if button(ui, self.free() && !open, "Build all code mods", "Turns every .c file in mods_src into a mod; the lines below say what is wrong if one fails") {
                let step = Step { program: "cmd".into(), args: vec!["/c".into(), self.paths.port.join("Build code mods.cmd").to_string_lossy().into_owned()], env: vec![("NO_PAUSE".into(), "1".into())] };
                self.jobs.run("Building the code mods", vec![step], None, ctx)
            }
            if button(ui, true, "Open the source folder", "Shows mods_src in Windows") { show(&src) }
        });
    }
    pub fn switch(&self, name: &str, on: bool) -> Result<(), String> {
        let p = self.paths.mods().join("on-off.txt");
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        let line = format!("{} {name}", on as u8);
        let mut out: Vec<String> = old.lines().map(|l| if l.trim().split_once(' ').is_some_and(|(_, n)| n.trim() == name) { line.clone() } else { l.to_string() }).collect();
        if !out.contains(&line) { out.push(line) }
        std::fs::write(&p, out.join("\n") + "\n").map_err(|e| e.to_string())
    }

    fn places(&self) -> Vec<(String, u64, V3)> { read_json(&self.paths.root.join("places.json")).as_array().into_iter().flatten().map(|p| (p["name"].as_str().unwrap_or("").into(), p["level"].as_u64().unwrap_or(0), std::array::from_fn(|i| p["at"][i].as_f64().unwrap_or(0.0) as f32))).collect() }
    fn write_places(&mut self, v: Vec<(String, u64, V3)>) { let all: Vec<_> = v.iter().map(|p| json!({"name": p.0, "level": p.1, "at": p.2})).collect(); if let Err(e) = write_json(&self.paths.root.join("places.json"), &json!(all)) { self.say(e) } }
    fn keep_place(&mut self, name: String) {
        let at: Vec<f32> = self.place.iter().filter_map(|t| t.trim().parse().ok()).collect();
        if at.len() != 3 { self.say("Give three numbers: X, Y and Z."); return }
        let level = if self.tab == Tab::Maps { self.level as u64 } else { self.live.lock().unwrap().ping.as_ref().and_then(|p| p["level"].as_u64()).unwrap_or(self.level as u64) };
        let mut v = self.places(); self.say(format!("Kept: {name}")); v.push((name, level, [at[0], at[1], at[2]])); self.write_places(v);
    }
    fn live_page(&mut self, ui: &mut egui::Ui) {
        title(ui, "Live game");
        let live = self.live.lock().unwrap().clone();
        let there = self.paths.mods().join("studio_bridge.dll").is_file();
        if !there { ui.horizontal(|ui| { ui.label("The live link is not installed."); if button(ui, !live.open, "Install the live link", "Builds the studio_bridge code mod and switches it on") { let step = self.bridge_step(); self.jobs.run("Installing the live link", vec![step], None, ui.ctx()); let r = self.switch("studio_bridge.dll", true); if let Err(e) = r { self.say(e) } } }); }
        else if live.open && live.ping.is_none() { ui.label(format!("The game does not answer: {}. Switch \"studio bridge\" on (Code mods tab) and start the game again.", live.why)); }
        else if !live.open { ui.label("Start the game with Play at the top. This page works while you play."); }
        let playing = live.ping.as_ref().is_some_and(|p| p["playing"] == true);
        let level = live.ping.as_ref().and_then(|p| p["level"].as_u64()).unwrap_or(0);
        let me: V3 = live.ping.as_ref().map_or([0.0; 3], |p| std::array::from_fn(|i| p["position"][i].as_f64().unwrap_or(0.0) as f32));
        if button(ui, live.ping.is_some() && self.free(), "Read my packs again", "Has the running game load your models and pictures again") { let to = format!("folder={}", self.paths.stacked().display()); self.command(2, &to, "The game has read your packs again.") }
        ui.separator();
        ui.columns(2, |c| {
            let ui = &mut c[0];
            head(ui, "RATCHET");
            if playing { ui.label(format!("X {:.2}   Y {:.2}   Z {:.2}   health {}", me[0], me[1], me[2], live.ping.as_ref().unwrap()["health"])); } else { ui.weak("No level is being played."); }
            ui.horizontal(|ui| { slide(ui, "Health", &mut self.health, 1.0..=200.0, ""); if button(ui, playing, "Set health", "Changes Ratchet's health now") { let t = format!("health:{:.0}", self.health); self.command(11, &t, "Health is set.") } });
            head(ui, "GO TO A PLACE");
            ui.horizontal(|ui| { for (i, n) in ["X", "Y", "Z"].iter().enumerate() { ui.label(*n); field(ui, &format!("Place {n}"), &mut self.place[i], "0", 62.0) } });
            ui.horizontal(|ui| {
                if button(ui, playing, "Where I am", "Fills in Ratchet's place") { self.place = me.map(|v| format!("{v:.2}")) }
                if button(ui, playing, "Go there", "Puts Ratchet on this place; a place over a pit lets him fall") { let t = self.place.join(","); self.command(7, &t, "Ratchet is there now.") }
            });
            ui.horizontal(|ui| { field(ui, "Place name", &mut self.place_name, "name of the place", 150.0); if button(ui, true, "Remember it", "Adds it to the list below") { let n = if self.place_name.trim().is_empty() { "A place".into() } else { self.place_name.trim().to_string() }; self.keep_place(n); self.place_name.clear() } });
            let all = self.places();
            let mut drop = None;
            for (i, (n, l, p)) in all.iter().enumerate() { ui.horizontal(|ui| {
                if ui.add_enabled(playing && *l == level, egui::Button::new("Go")).on_hover_text("Only while that level is being played").clicked() { self.command(7, &format!("{},{},{}", p[0], p[1], p[2]), "Ratchet is there now.") }
                if ui.button("✖").on_hover_text("Forget this place").clicked() { drop = Some(i) }
                ui.label(format!("{n} · level {l}"));
            }); }
            if let Some(i) = drop { let mut v = all; v.remove(i); self.write_places(v) }
            head(ui, "WEAPONS HE HAS");
            let have: Vec<_> = live.weapons.iter().filter(|w| w["owned"] == true).collect();
            if have.is_empty() { ui.weak("None to change."); }
            for w in &have { let s = w["slot"].as_u64().unwrap_or(0) as usize; let r = ui.radio(self.gun == s, format!("Slot {s}: level {}, {} shots", w["level"].as_i64().unwrap_or(0) + 1, w["ammo"])); at(&format!("weapon {s}"), &r); if r.clicked() { self.gun = s; self.gun_level = w["level"].as_i64().unwrap_or(0) as i32; self.gun_ammo = w["ammo"].as_i64().unwrap_or(0) as i32 } }
            if !have.is_empty() { ui.horizontal(|ui| {
                let mut shown = self.gun_level + 1; ui.label("Level"); ui.add(egui::DragValue::new(&mut shown).range(1..=99)); self.gun_level = shown - 1;
                ui.label("Shots"); ui.add(egui::DragValue::new(&mut self.gun_ammo).range(0..=9999));
                let owned = have.iter().any(|w| w["slot"].as_u64() == Some(self.gun as u64));
                if button(ui, playing && owned, "Set weapon", "Gives the chosen weapon this level and this many shots") { let t = format!("weapon:{},{},{}", self.gun, self.gun_level, self.gun_ammo); self.command(5, &t, "The weapon is changed.") }
            }); }
            let ui = &mut c[1];
            head(ui, "OBJECTS NEAR RATCHET");
            let mut near: Vec<(f32, i64, V3)> = live.objects.iter().map(|o| (len(sub(o.2, me)), o.1, o.2)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            if near.is_empty() { ui.weak("They are listed while a level is being played."); }
            if button(ui, playing && self.near.is_some(), "Place one beside Ratchet", "Puts a still copy of the chosen object two steps from him; it is gone when the level starts again") { if let Some(k) = self.near { let t = format!("{k},{},{},{}", me[0] + 3.0, me[1], me[2]); self.command(8, &t, "Placed.") } }
            ScrollArea::vertical().id_salt("near").max_height(ui.available_height()).show(ui, |ui| { let mut seen = 0; let wide = ((ui.available_width() / 112.0) as usize).max(1); let mut row: Vec<(f32, i64)> = vec![];
                let mut shown = std::collections::BTreeSet::new();
                for (d, k, _) in near { if shown.insert(k) && self.levels.get(&(level as u32)).is_some_and(|l| l.classes[0].iter().any(|c| c.0 as i64 == k)) { row.push((d, k)); seen += 1; if seen >= 60 { break } } }
                for r in row.chunks(wide) { ui.horizontal(|ui| for (d, k) in r {
                    let Some(mesh) = self.levels.get(&(level as u32)).and_then(|l| l.classes[0].iter().find(|c| c.0 as i64 == *k)).map(|c| c.1.clone()) else { continue };
                    let from = self.paths.level(level as u32).join(mesh); let kept = self.paths.cache().join(format!("models/{level:02}-moby-{k}.png"));
                    let name = self.name_of("moby", *k as u32); let under = format!("{} · {d:.0}", if name.is_empty() { k.to_string() } else { name });
                    if self.small(ui, Want::Model(from, kept), self.near == Some(*k), &format!("near {k}"), &under).clicked() { self.near = Some(*k) }
                }); }
            });
        });
    }
    /// Builds the live link's code mod alone.
    fn bridge_step(&self) -> Step {
        let s = |p: PathBuf| p.to_string_lossy().into_owned();
        Step { program: clang().map_or("clang".into(), s), args: vec!["-shared".into(), "-O2".into(), "-Wall".into(), "-D_CRT_SECURE_NO_WARNINGS".into(), "-I".into(), s(self.paths.engine().join("sdk/include")), s(self.paths.root.join("bridge/studio_bridge.c")), "-o".into(), s(self.paths.mods().join("studio_bridge.dll"))], env: vec![] }
    }

    fn blender(&mut self, ui: &mut egui::Ui) {
        title(ui, "Blender");
        ui.label("Blender is the free 3D editor (blender.org) for real changes to a model. The add-on gives it two buttons: Open project and Send to the game.");
        if self.paths.blender.is_empty() { ui.colored_label(Color32::from_rgb(255, 170, 70), "Blender was not found on this PC. Install it, then choose blender.exe here."); } else { ui.label(format!("Blender: {}", self.paths.blender)); }
        ui.horizontal(|ui| {
            if button(ui, true, "Choose Blender", "Finds blender.exe") { if let Some(f) = ask_file("blender.exe", "Program", &["exe"]) { self.paths.blender = f.to_string_lossy().into_owned(); let r = self.paths.save(); self.try_say("Blender is chosen.", r) } }
            if button(ui, !self.paths.blender.is_empty(), "Install the add-on", "Copies it into Blender and switches it on") { let r = self.add_on(); self.try_say("The add-on is in Blender: press N in its 3D view and open the Deadlocked tab.", r) }
            if button(ui, true, "Show the add-on file", "To install it by hand: Blender > Edit > Preferences > Add-ons > Install") { show(&self.paths.root.join("blender")) }
        });
        head(ui, "YOUR PROJECTS");
        if self.projects.is_empty() { ui.weak("None yet: make one on the Models tab."); }
        for p in self.projects.clone() { ui.horizontal(|ui| { if ui.add_enabled(!self.paths.blender.is_empty(), egui::Button::new("Open in Blender")).clicked() { self.to_blender(&p) } ui.label(&p.name); }); }
    }
    fn add_on(&self) -> Result<(), String> {
        let file = self.paths.root.join("blender/deadlocked_mod_studio.py");
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let text = format!("import bpy, addon_utils, json, pathlib, sys\nbpy.ops.preferences.addon_install(filepath={:?}, overwrite=True)\nbpy.ops.preferences.addon_enable(module='deadlocked_mod_studio')\nbpy.ops.wm.save_userpref()\nm = sys.modules['deadlocked_mod_studio']\n(pathlib.Path(m.__file__).parent / 'deadlocked_mod_studio.json').write_text(json.dumps({{'studio': {:?}}}), encoding='utf-8')\nprint('ADD-ON READY')\n", file.to_string_lossy().replace('\\', "/"), exe.to_string_lossy().replace('\\', "/"));
        let o = std::process::Command::new(&self.paths.blender).args(["--background", "--python-expr", &text]).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
        let said = String::from_utf8_lossy(&o.stdout);
        if said.contains("ADD-ON READY") { Ok(()) } else { Err(format!("Blender said: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("nothing"))) }
    }

    fn guide(&mut self, ui: &mut egui::Ui) {
        title(ui, "How to use");
        egui::SidePanel::left("topics").resizable(false).exact_width(170.0).show_inside(ui, |ui| for (i, (n, _)) in guide::TOPICS.iter().enumerate() { let r = ui.selectable_label(self.topic == i, *n); at(&format!("guide {n}"), &r); if r.clicked() { self.topic = i } });
        egui::CentralPanel::default().show_inside(ui, |ui| ScrollArea::vertical().id_salt(self.topic).auto_shrink([false, false]).show(ui, |ui| {
            let (n, text) = guide::TOPICS[self.topic];
            title(ui, n);
            ui.set_max_width(760.0);
            for l in text.trim().lines() {
                if let Some(h) = l.strip_prefix("# ") { head(ui, h) }
                else if let Some((k, v)) = l.split_once(" = ") { ui.horizontal_wrapped(|ui| { ui.label(RichText::new(k).strong()); ui.label(v) }); }
                else if l.is_empty() { ui.add_space(4.0) } else { ui.label(l); }
            }
        }));
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        title(ui, "Settings");
        ui.label(format!("Game folder: {}", self.paths.port.display()));
        ui.label(self.paths.missing().unwrap_or_else(|| format!("Found: {} levels.", self.levels.len())));
        ui.horizontal(|ui| {
            if button(ui, true, "Choose the game folder", "The folder with Play Deadlocked.cmd in it") {
                let f = if press::scripted() { press::picked() } else { rfd::FileDialog::new().set_title("The folder with Play Deadlocked.cmd in it").pick_folder() };
                if let Some(f) = f { self.paths.port = f; self.levels = read_levels(&self.paths); let r = self.paths.save(); self.refresh(); self.try_say("The game folder is chosen.", r) }
            }
            if button(ui, true, "Choose blender.exe", "Finds Blender") { if let Some(f) = ask_file("blender.exe", "Program", &["exe"]) { self.paths.blender = f.to_string_lossy().into_owned(); let r = self.paths.save(); self.try_say("Blender is chosen.", r) } }
        });
        head(ui, "CHECK EVERYTHING");
        if button(ui, true, "Check this PC", "Looks for all that the tools need") {
            if !Path::new(&self.paths.blender).is_file() { self.paths.blender = find_blender() }
            let lines = [("Game levels", self.paths.missing().is_none(), "choose the game folder"), ("Python", python().is_some(), "install Python 3: the game's own tools need it"),
                ("LLVM (clang), for code mods", clang().is_some(), "install LLVM to build code mods"), ("Live link", self.paths.mods().join("studio_bridge.dll").is_file(), "install it on the Live game tab"),
                ("Blender", Path::new(&self.paths.blender).is_file(), "only for editing models in Blender")];
            for (n, ok, fix) in lines { self.say(if ok { format!("✔ {n}") } else { format!("✖ {n}: {fix}") }) }
        }
        if button(ui, true, "Install what is missing", "Opens a window that lists each program and asks before it downloads one") {
            let r = std::process::Command::new("cmd").raw_arg("/c start \"Dependencies\" \".\\Get dependencies.cmd\"").current_dir(&self.paths.root).creation_flags(NO_WINDOW).spawn();
            match r { Ok(_) => self.say("Answer in the window that opened, then press \"Check this PC\"."), Err(e) => self.say(format!("It did not open: {e}")) }
        }
        if button(ui, live_ok(), "Test the live link", "Asks the running game if it hears us") { match bridge::ask(1, "") { Ok(v) => self.say(format!("The game answers: level {}, playing {}.", v["level"], v["playing"])), Err(e) => self.say(format!("No answer: {e}")) } }
    }
}
fn live_ok() -> bool { true }
