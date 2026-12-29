//! The 3D view: draws a model with OpenGL inside the app's window.
use crate::model::*;
use eframe::egui;
use eframe::glow::{self, HasContext};
use std::sync::{Arc, Mutex};

const VS: &str = "#version 330 core
layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec2 t; layout(location=3) in vec4 c;
uniform mat4 m; out vec3 vn; out vec2 vt; out vec4 vc;
void main(){ gl_Position = m*vec4(p,1.0); vn=n; vt=t; vc=c; }";
const FS: &str = "#version 330 core
in vec3 vn; in vec2 vt; in vec4 vc; out vec4 o;
uniform sampler2D s; uniform int tex, col, lit; uniform vec4 k; uniform vec3 eye;
void main(){ vec4 c=k; if(col==1) c*=vc; if(tex==1) c*=texture(s,vt); if(c.a<0.05) discard;
 if(lit==1){ vec3 n=normalize(vn+vec3(1e-6)); c.rgb*=0.35+0.45*abs(dot(n,normalize(vec3(0.5,0.35,0.8))))+0.35*abs(dot(n,eye)); }
 o=vec4(min(c.rgb,vec3(1.0)),c.a); }";

#[derive(Clone, PartialEq)]
pub struct Look { pub textures: bool, pub colours: bool, pub light: bool, pub wires: bool, pub bones: bool, pub grid: bool, pub background: [f32; 3] }
impl Default for Look { fn default() -> Self { Look { textures: true, colours: true, light: true, wires: false, bones: false, grid: true, background: [0.11, 0.12, 0.15] } } }

#[derive(Clone, Copy)]
pub struct Camera { pub az: f32, pub el: f32, pub far: f32, pub at: V3 }
impl Camera {
    pub fn fit(m: &Model) -> Camera { Camera { az: 0.6, el: 0.25, far: m.radius() * 2.6, at: m.centre() } }
    pub fn back(&self) -> V3 { [self.el.cos() * self.az.cos(), self.el.cos() * self.az.sin(), self.el.sin()] }
    pub fn sides(&self) -> (V3, V3) { let r = norm(cross([0.0, 0.0, 1.0], self.back())); (r, cross(self.back(), r)) }
    pub fn eye(&self) -> V3 { add(self.at, mul(self.back(), self.far)) }
    const TAN: f32 = 0.414;
    fn matrix(&self, aspect: f32, reach: f32) -> [f32; 16] {
        let (r, u) = self.sides();
        let (b, e) = (self.back(), self.eye());
        let view = [r[0], u[0], b[0], 0., r[1], u[1], b[1], 0., r[2], u[2], b[2], 0., -dot(r, e), -dot(u, e), -dot(b, e), 1.];
        let (near, far) = ((self.far * 0.01).max(reach * 1e-5), self.far * 4.0 + reach * 4.0);
        let f = 1.0 / Self::TAN;
        mm(&[f / aspect, 0., 0., 0., 0., f, 0., 0., 0., 0., (far + near) / (near - far), -1., 0., 0., 2. * far * near / (near - far), 0.], &view)
    }
    /// The way a ray goes from the eye through a place of the view (each -1 to 1, up is +).
    pub fn ray(&self, x: f32, y: f32, aspect: f32) -> V3 {
        let (r, u) = self.sides();
        norm(add(add(mul(r, x * Self::TAN * aspect), mul(u, y * Self::TAN)), mul(self.back(), -1.0)))
    }
}

struct Draw { from: i32, count: i32, texture: Option<glow::Texture>, blend: bool, colour: [f32; 4] }
#[derive(Default)]
struct Gpu { program: Option<glow::Program>, vao: Option<glow::VertexArray>, vbo: Option<glow::Buffer>, ibo: Option<glow::Buffer>, lines: Option<(glow::VertexArray, glow::Buffer)>, textures: Vec<glow::Texture>, draws: Vec<Draw>, made: u64, error: Option<String> }

pub struct Viewer { gpu: Arc<Mutex<Gpu>>, pub model: Option<Arc<Model>>, made: u64, pub look: Look, pub camera: Camera, pub bone: Option<usize>, pub hit: Option<(V3, V3)> }

fn floats(v: &[f32]) -> Vec<u8> { v.iter().flat_map(|f| f.to_ne_bytes()).collect() }
impl Gpu {
    unsafe fn setup(&mut self, gl: &glow::Context) -> Result<(), String> {
        let program = gl.create_program()?;
        for (kind, text) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, text);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) { return Err(gl.get_shader_info_log(s)); }
            gl.attach_shader(program, s);
            gl.delete_shader(s);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) { return Err(gl.get_program_info_log(program)); }
        self.program = Some(program);
        let (a, b) = (gl.create_vertex_array()?, gl.create_buffer()?);
        gl.bind_vertex_array(Some(a));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 28, 0);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, 28, 12);
        self.lines = Some((a, b));
        Ok(())
    }
    unsafe fn upload(&mut self, gl: &glow::Context, m: &Model) -> Result<(), String> {
        for t in self.textures.drain(..) { gl.delete_texture(t) }
        for b in [self.vbo.take(), self.ibo.take()].into_iter().flatten() { gl.delete_buffer(b) }
        if let Some(v) = self.vao.take() { gl.delete_vertex_array(v) }
        self.draws.clear();
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        self.vao = Some(vao);
        let mut v = Vec::with_capacity(m.pos.len() * 12);
        for i in 0..m.pos.len() { v.extend(m.pos[i]); v.extend(m.nor[i]); v.extend(m.uv[i]); v.extend(m.col[i]); }
        let vbo = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &floats(&v), glow::STATIC_DRAW);
        self.vbo = Some(vbo);
        for (i, n, at) in [(0, 3, 0), (1, 3, 12), (2, 2, 24), (3, 4, 32)] { gl.enable_vertex_attrib_array(i); gl.vertex_attrib_pointer_f32(i, n, glow::FLOAT, false, 48, at); }
        for t in &m.textures {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, t.w as i32, t.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&t.rgba)));
            gl.generate_mipmap(glow::TEXTURE_2D);
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::REPEAT), (glow::TEXTURE_WRAP_T, glow::REPEAT)] { gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32) }
            self.textures.push(id);
        }
        let mut index: Vec<u32> = vec![];
        for p in &m.parts {
            self.draws.push(Draw { from: index.len() as i32 * 4, count: p.tris.len() as i32, texture: p.texture.map(|t| self.textures[t]), blend: p.blend, colour: p.colour });
            index.extend(&p.tris);
        }
        let ibo = gl.create_buffer()?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &index.iter().flat_map(|i| i.to_ne_bytes()).collect::<Vec<u8>>(), glow::STATIC_DRAW);
        self.ibo = Some(ibo);
        Ok(())
    }
    unsafe fn paint(&mut self, gl: &glow::Context, m: &Model, made: u64, look: &Look, matrix: [f32; 16], back: V3, lines: &[f32], over: &[f32]) {
        let ready = (|| { if self.program.is_none() { self.setup(gl)? } if self.made != made { self.upload(gl, m)?; self.made = made } Ok::<(), String>(()) })();
        if let Err(e) = ready { self.error = Some(e); return }
        let program = self.program.unwrap();
        gl.clear_color(look.background[0], look.background[1], look.background[2], 1.0);
        gl.depth_mask(true);
        gl.clear_depth_f32(1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        gl.disable(glow::CULL_FACE);
        gl.disable(glow::FRAMEBUFFER_SRGB);
        gl.use_program(Some(program));
        let u = |name: &str| gl.get_uniform_location(program, name);
        gl.uniform_matrix_4_f32_slice(u("m").as_ref(), false, &matrix);
        gl.uniform_3_f32(u("eye").as_ref(), back[0], back[1], back[2]);
        gl.uniform_1_i32(u("s").as_ref(), 0);
        gl.active_texture(glow::TEXTURE0);
        let set = |tex: bool, col: bool, lit: bool, k: [f32; 4]| {
            gl.uniform_1_i32(u("tex").as_ref(), tex as i32);
            gl.uniform_1_i32(u("col").as_ref(), col as i32);
            gl.uniform_1_i32(u("lit").as_ref(), lit as i32);
            gl.uniform_4_f32(u("k").as_ref(), k[0], k[1], k[2], k[3]);
        };
        gl.bind_vertex_array(self.vao);
        for blend in [false, true] {
            if blend { gl.enable(glow::BLEND); gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA); gl.depth_mask(false) } else { gl.disable(glow::BLEND) }
            for d in self.draws.iter().filter(|d| d.blend == blend) {
                set(look.textures && d.texture.is_some(), look.colours, look.light, d.colour);
                gl.bind_texture(glow::TEXTURE_2D, d.texture);
                gl.draw_elements(glow::TRIANGLES, d.count, glow::UNSIGNED_INT, d.from);
            }
        }
        gl.depth_mask(true);
        if look.wires {
            gl.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
            gl.enable(glow::POLYGON_OFFSET_LINE);
            gl.polygon_offset(-1.0, -1.0);
            set(false, false, false, [0.2, 0.9, 1.0, 0.5]);
            for d in &self.draws { gl.draw_elements(glow::TRIANGLES, d.count, glow::UNSIGNED_INT, d.from) }
            gl.polygon_offset(0.0, 0.0);
            gl.disable(glow::POLYGON_OFFSET_LINE);
            gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
        }
        let (vao, vbo) = self.lines.unwrap();
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        set(false, true, false, [1.0; 4]);
        for (list, front) in [(lines, false), (over, true)] {
            if list.is_empty() { continue }
            if front { gl.disable(glow::DEPTH_TEST) }
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &floats(list), glow::STREAM_DRAW);
            gl.draw_arrays(glow::LINES, 0, list.len() as i32 / 7);
        }
        gl.disable(glow::DEPTH_TEST);
        gl.bind_vertex_array(None);
    }
}

fn line(out: &mut Vec<f32>, a: V3, b: V3, c: [f32; 4]) { out.extend(a); out.extend(c); out.extend(b); out.extend(c); }
impl Default for Viewer { fn default() -> Self { Viewer { gpu: Default::default(), model: None, made: 0, look: Look::default(), camera: Camera { az: 0.6, el: 0.25, far: 5.0, at: [0.0; 3] }, bone: None, hit: None } } }
impl Viewer {
    pub fn show(&mut self, m: Model, refit: bool) {
        if refit { self.camera = Camera::fit(&m); self.bone = None }
        self.hit = None;
        self.model = Some(Arc::new(m));
        self.made += 1;
    }
    pub fn error(&self) -> Option<String> { self.gpu.lock().unwrap().error.clone() }
    /// Draws the view; Some(what was clicked) after a click with the ray test on.
    pub fn ui(&mut self, ui: &mut egui::Ui, size: egui::Vec2, test: bool) -> Option<String> {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let Some(m) = self.model.clone() else {
            ui.painter().rect_filled(rect, 4.0, egui::Color32::from_rgb(28, 30, 38));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Pick a model on the left", egui::FontId::proportional(18.0), egui::Color32::GRAY);
            return None;
        };
        let c = &mut self.camera;
        let shift = ui.input(|i| i.modifiers.shift);
        let d = response.drag_delta();
        if response.dragged_by(egui::PointerButton::Primary) && !shift { c.az -= d.x * 0.01; c.el = (c.el + d.y * 0.01).clamp(-1.55, 1.55) }
        else if response.dragged() { let (r, u) = c.sides(); let k = c.far * 2.0 * Camera::TAN / rect.height(); c.at = add(c.at, add(mul(r, -d.x * k), mul(u, d.y * k))) }
        if response.hovered() { let s = ui.input(|i| i.smooth_scroll_delta.y); if s != 0.0 { c.far = (c.far * (-s * 0.002).exp()).clamp(m.radius() * 0.002, m.radius() * 20.0) } }
        if response.double_clicked() { *c = Camera { az: c.az, el: c.el, ..Camera::fit(&m) } }
        let aspect = rect.width() / rect.height().max(1.0);
        let mut said = None;
        if test && response.clicked() { if let Some(p) = response.interact_pointer_pos() {
            let way = c.ray((p.x - rect.center().x) / rect.width() * 2.0, (rect.center().y - p.y) / rect.height() * 2.0, aspect);
            let found = m.hit(c.eye(), way);
            self.hit = found.map(|h| (h.1, h.2));
            said = Some(found.map_or("Nothing there: the ray met no triangle.".into(), |(far, at, face, part, _)| {
                let slope = face[2].abs().min(1.0).acos().to_degrees();
                format!("Hit at X {:.2}, Y {:.2}, Z {:.2} · {far:.2} away · slope {slope:.0}° from flat{}", at[0], at[1], at[2], m.parts[part].texture.map_or(String::new(), |t| format!(" · picture {}", m.textures[t].name)))
            }));
        } }
        let (mut lines, mut over) = (vec![], vec![]);
        if self.look.grid {
            let step = 10f32.powf((m.radius() * 0.5).log10().floor());
            let z = if m.min[2] <= 0.0 && m.max[2] >= 0.0 { 0.0 } else { m.min[2] };
            let mid = [(m.centre()[0] / step).round() * step, (m.centre()[1] / step).round() * step];
            for i in -20..=20 { let (k, e) = (i as f32 * step, 20.0 * step); let g = [0.5, 0.55, 0.65, if i % 10 == 0 { 0.6 } else { 0.25 }];
                line(&mut lines, [mid[0] + k, mid[1] - e, z], [mid[0] + k, mid[1] + e, z], g); line(&mut lines, [mid[0] - e, mid[1] + k, z], [mid[0] + e, mid[1] + k, z], g) }
        }
        if self.look.bones || self.bone.is_some() { for (i, b) in m.bones.iter().enumerate() {
            let on = self.bone == Some(i);
            if !self.look.bones && !on { continue }
            if let Some(p) = b.parent { line(&mut over, m.bones[p].pos, b.pos, [1.0, 0.8, 0.2, 0.9]) }
            let k = m.radius() * if on { 0.06 } else { 0.012 };
            let colour = if on { [1.0, 0.25, 0.25, 1.0] } else { [1.0, 1.0, 1.0, 0.9] };
            for a in 0..3 { let mut e = [0.0; 3]; e[a] = k; line(&mut over, sub(b.pos, e), add(b.pos, e), colour) }
        } }
        if let Some((at, face)) = self.hit { let k = self.camera.far * 0.05; line(&mut over, at, add(at, mul(face, k * 2.0)), [0.2, 1.0, 0.3, 1.0]);
            for a in 0..3 { let mut e = [0.0; 3]; e[a] = k * 0.4; line(&mut over, sub(at, e), add(at, e), [0.2, 1.0, 0.3, 1.0]) } }
        let (gpu, look, made, matrix, back) = (self.gpu.clone(), self.look.clone(), self.made, self.camera.matrix(aspect, m.radius()), self.camera.back());
        ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).add(egui::PaintCallback { rect, callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_, painter| unsafe { gpu.lock().unwrap().paint(painter.gl(), &m, made, &look, matrix, back, &lines, &over) })) });
        said
    }
}
