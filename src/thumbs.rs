//! Small pictures of models, drawn by the processor on a few threads and kept in the cache folder.
use crate::model::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Condvar, Mutex};

pub fn draw(m: &Model, size: usize) -> Vec<u8> {
    let (az, el) = (0.6f32, 0.3f32);
    let back = [el.cos() * az.cos(), el.cos() * az.sin(), el.sin()];
    let right = norm(cross([0.0, 0.0, 1.0], back));
    let up = cross(back, right);
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    let flat: Vec<V3> = m.pos.iter().map(|p| {
        let q = [dot(*p, right), dot(*p, up), dot(*p, back)];
        for k in 0..2 { lo[k] = lo[k].min(q[k]); hi[k] = hi[k].max(q[k]) }
        q
    }).collect();
    let k = size as f32 * 0.92 / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-6);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let half = size as f32 / 2.0;
    let mut depth = vec![f32::MIN; size * size];
    let mut out = vec![0u8; size * size * 4];
    let sun = norm([0.5, 0.35, 0.8]);
    for part in &m.parts {
        let tex = part.texture.map(|t| &m.textures[t]);
        for t in part.tris.chunks_exact(3) {
            let i = [t[0] as usize, t[1] as usize, t[2] as usize];
            let p = i.map(|i| [(flat[i][0] - mid[0]) * k + half, half - (flat[i][1] - mid[1]) * k, flat[i][2]]);
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if area.abs() < 1e-9 { continue }
            let span = |c: usize| { let v = p.map(|q| q[c]); (v.iter().cloned().fold(f32::MAX, f32::min).max(0.0) as usize, (v.iter().cloned().fold(f32::MIN, f32::max).max(0.0) as usize).min(size - 1)) };
            let ((x0, x1), (y0, y1)) = (span(0), span(1));
            for y in y0..=y1 { for x in x0..=x1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let e = |a: usize, b: usize| ((p[b][0] - p[a][0]) * (fy - p[a][1]) - (fx - p[a][0]) * (p[b][1] - p[a][1])) / area;
                let w = [e(1, 2), e(2, 0), e(0, 1)];
                if w.iter().any(|v| *v < 0.0) { continue }
                let z = w[0] * p[0][2] + w[1] * p[1][2] + w[2] * p[2][2];
                let at = y * size + x;
                if z <= depth[at] { continue }
                let mix = |f: &dyn Fn(usize) -> f32| w[0] * f(i[0]) + w[1] * f(i[1]) + w[2] * f(i[2]);
                let mut c: [f32; 4] = std::array::from_fn(|k| (part.colour[k] * mix(&|v| m.col[v][k])).min(1.0));
                if let Some(tex) = tex {
                    let u = ((mix(&|v| m.uv[v][0]).rem_euclid(1.0) * tex.w as f32) as usize).min(tex.w as usize - 1);
                    let v = ((mix(&|v| m.uv[v][1]).rem_euclid(1.0) * tex.h as f32) as usize).min(tex.h as usize - 1);
                    let s = &tex.rgba[(v * tex.w as usize + u) * 4..][..4];
                    for k in 0..4 { c[k] *= s[k] as f32 / 255.0 }
                    if c[3] < 0.1 { continue }
                }
                let nor: V3 = std::array::from_fn(|k| mix(&|v| m.nor[v][k]));
                let light = 0.5 + 0.6 * dot(norm(nor), sun).abs();
                depth[at] = z;
                for k in 0..3 { out[at * 4 + k] = (c[k] * light * 255.0).min(255.0) as u8 }
                out[at * 4 + 3] = 255;
            } }
        }
    }
    out
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Want { Model(PathBuf, PathBuf), Picture(PathBuf) } // a model and the file its picture is kept in; a picture
pub type Small = (Want, Option<(usize, usize, Vec<u8>)>);
type Shared = Arc<(Mutex<Vec<Want>>, Condvar)>;
pub struct Thumbs { queue: Shared, back: mpsc::Receiver<Small>, asked: HashSet<Want>, pub ready: HashMap<Want, Option<eframe::egui::TextureHandle>> }

fn make(want: &Want) -> Option<(usize, usize, Vec<u8>)> {
    let read = |p: &Path| image::open(p).ok().map(|i| i.thumbnail(128, 128).to_rgba8()).map(|i| (i.width() as usize, i.height() as usize, i.into_raw()));
    match want {
        Want::Picture(p) => read(p),
        Want::Model(from, kept) => {
            if let Some(p) = read(kept) { return Some(p) }
            let out = draw(&Model::load(from, false).ok()?, 128);
            let _ = std::fs::create_dir_all(kept.parent()?);
            let _ = image::save_buffer(kept, &out, 128, 128, image::ColorType::Rgba8);
            Some((128, 128, out))
        }
    }
}
impl Thumbs {
    pub fn new(ctx: &eframe::egui::Context) -> Thumbs {
        let queue: Shared = Default::default();
        let (tx, back) = mpsc::channel();
        for _ in 0..4 {
            let (queue, tx, ctx) = (queue.clone(), tx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let want = { let mut q = queue.0.lock().unwrap(); loop { if let Some(w) = q.pop() { break w } q = queue.1.wait(q).unwrap(); } };
                let made = std::panic::catch_unwind(|| make(&want)).unwrap_or(None);
                if tx.send((want, made)).is_err() { return }
                ctx.request_repaint();
            });
        }
        Thumbs { queue, back, asked: HashSet::new(), ready: HashMap::new() }
    }
    pub fn collect(&mut self, ctx: &eframe::egui::Context) {
        while let Ok((want, made)) = self.back.try_recv() {
            let texture = made.map(|(w, h, rgba)| ctx.load_texture("small", eframe::egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), Default::default()));
            self.ready.insert(want, texture);
        }
    }
    /// None while it is being made; Some(None) when it could not be.
    pub fn get(&mut self, want: Want) -> Option<Option<eframe::egui::TextureHandle>> {
        if let Some(t) = self.ready.get(&want) { return Some(t.clone()) }
        if self.asked.insert(want.clone()) { self.queue.0.lock().unwrap().push(want); self.queue.1.notify_one(); }
        None
    }
    pub fn forget(&mut self, want: &Want) { self.ready.remove(want); self.asked.remove(want); }
    pub fn waiting(&self) -> usize { self.asked.len().saturating_sub(self.ready.len()) }
}
