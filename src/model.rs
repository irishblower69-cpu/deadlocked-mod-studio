//! Reads the game's exported models (.glb) and edited ones (.gltf/.glb), in the game's axes (Z up).
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type V3 = [f32; 3];
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn mul(a: V3, k: f32) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn len(a: V3) -> f32 { dot(a, a).sqrt() }
pub fn norm(a: V3) -> V3 { let l = len(a); if l > 1e-12 { mul(a, 1.0 / l) } else { [0.0, 0.0, 1.0] } }

#[derive(Clone)]
pub struct Texture { pub name: String, pub w: u32, pub h: u32, pub rgba: Arc<Vec<u8>>, pub path: Option<PathBuf> }
#[derive(Clone)]
pub struct Part { pub tris: Vec<u32>, pub texture: Option<usize>, pub blend: bool, pub colour: [f32; 4] }
#[derive(Clone)]
pub struct Bone { pub name: String, pub parent: Option<usize>, pub pos: V3 }
#[derive(Clone, Default)]
pub struct Model {
    pub pos: Vec<V3>, pub nor: Vec<V3>, pub uv: Vec<[f32; 2]>, pub col: Vec<[f32; 4]>,
    pub joints: Vec<[u16; 4]>, pub weights: Vec<[f32; 4]>,
    pub parts: Vec<Part>, pub textures: Vec<Texture>, pub bones: Vec<Bone>,
    /// Where each vertex's position is in the .bin file, and whether the file may be changed in place.
    pub at: Vec<usize>, pub in_place: bool, pub min: V3, pub max: V3,
}

type M4 = [f32; 16];
const ID: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
pub fn mm(a: &M4, b: &M4) -> M4 {
    let mut o = [0.0; 16];
    for c in 0..4 { for r in 0..4 { o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum(); } }
    o
}
fn at_point(m: &M4, p: V3) -> V3 { std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]) }
fn at_vector(m: &M4, p: V3) -> V3 { std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2]) }
/// Where a bone stands: the point its inverse bind matrix takes to the origin.
fn bind_origin(m: &M4) -> V3 {
    let (a, b, c) = ([m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]);
    let t = [-m[12], -m[13], -m[14]];
    let d = dot(a, cross(b, c));
    if d.abs() < 1e-20 { return [0.0; 3]; }
    [dot(t, cross(b, c)) / d, dot(a, cross(t, c)) / d, dot(a, cross(b, t)) / d]
}

struct Doc { json: Value, bin: Vec<Vec<u8>>, dir: PathBuf }
fn n(v: &Value, k: &str) -> usize { v[k].as_u64().unwrap_or(0) as usize }
fn plain(uri: &str) -> String {
    let b = uri.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%' && i + 2 < b.len()).then(|| std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        if let Some(h) = hex { out.push(h); i += 3 } else { out.push(b[i]); i += 1 }
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn glb_parts(b: &[u8]) -> Result<(Value, Vec<u8>), String> {
    let u = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize).ok_or("the .glb file is cut short");
    if b.get(..4) != Some(b"glTF") { return Err("not a .glb file".into()); }
    if u(4)? != 2 { return Err("only version 2 .glb files can be read".into()); }
    if u(8)? > b.len() { return Err("the .glb file is cut short".into()); }
    let (mut i, mut json, mut bin) = (12, None, vec![]);
    while i + 8 <= b.len() {
        let (size, kind) = (u(i)?, u(i + 4)?);
        let data = b.get(i + 8..i + 8 + size).ok_or("the .glb file is cut short")?;
        if kind == 0x4E4F534A { json = Some(serde_json::from_slice(data).map_err(|e| e.to_string())?) }
        else if kind == 0x004E4942 && bin.is_empty() { bin = data.to_vec() }
        i += 8 + size.div_ceil(4) * 4;
    }
    Ok((json.ok_or("the .glb file has no description in it")?, bin))
}
impl Doc {
    fn open(path: &Path) -> Result<Doc, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        if bytes.starts_with(b"glTF") {
            let (json, bin) = glb_parts(&bytes)?;
            return Ok(Doc { json, bin: vec![bin], dir });
        }
        let json: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let mut bin = vec![];
        for b in json["buffers"].as_array().into_iter().flatten() {
            let uri = b["uri"].as_str().unwrap_or("");
            if uri.starts_with("data:") { return Err("this .gltf has its data inside the text: save it as .glb".into()); }
            bin.push(std::fs::read(dir.join(plain(uri))).map_err(|e| format!("{uri}: {e}"))?);
        }
        Ok(Doc { json, bin, dir })
    }
    fn view(&self, i: usize) -> Option<(usize, &[u8], usize)> {
        let v = self.json["bufferViews"].get(i)?;
        let b = self.bin.get(n(v, "buffer"))?;
        let from = n(v, "byteOffset");
        Some((from, b.get(from..from + n(v, "byteLength"))?, n(v, "byteStride")))
    }
    /// An accessor's rows as numbers (joints and indices stay whole; the rest are scaled when normalized), and where they start.
    fn rows(&self, i: usize) -> Result<(Vec<f32>, usize, usize, usize), String> {
        let bad = || "the model's data is cut short".to_string();
        let a = self.json["accessors"].get(i).ok_or_else(bad)?;
        let wide = match a["type"].as_str().unwrap_or("") { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, "MAT4" => 16, t => return Err(format!("data of type {t} cannot be read")) };
        let kind = n(a, "componentType");
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => return Err("unknown number type in the model".into()) };
        let (start, data, stride) = self.view(n(a, "bufferView")).ok_or_else(bad)?;
        let stride = if stride == 0 { wide * size } else { stride };
        let from = n(a, "byteOffset");
        let count = n(a, "count");
        if count > 0 && from + (count - 1) * stride + wide * size > data.len() { return Err(bad()); }
        let scaled = a["normalized"].as_bool().unwrap_or(false);
        let mut out = Vec::with_capacity(count * wide);
        for r in 0..count { for c in 0..wide {
            let p = &data[from + r * stride + c * size..];
            out.push(match kind {
                5120 => p[0] as i8 as f32 / if scaled { 127.0 } else { 1.0 },
                5121 => p[0] as f32 / if scaled { 255.0 } else { 1.0 },
                5122 => i16::from_le_bytes([p[0], p[1]]) as f32 / if scaled { 32767.0 } else { 1.0 },
                5123 => u16::from_le_bytes([p[0], p[1]]) as f32 / if scaled { 65535.0 } else { 1.0 },
                5125 => u32::from_le_bytes([p[0], p[1], p[2], p[3]]) as f32,
                _ => f32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            });
        } }
        Ok((out, wide, start + from, stride))
    }
    fn indices(&self, i: usize) -> Result<Vec<u32>, String> {
        let a = &self.json["accessors"][i];
        if n(a, "componentType") != 5125 { return Ok(self.rows(i)?.0.into_iter().map(|v| v as u32).collect()); }
        let (_, data, _) = self.view(n(a, "bufferView")).ok_or("the model's data is cut short")?;
        let from = n(a, "byteOffset");
        let data = data.get(from..from + n(a, "count") * 4).ok_or("the model's data is cut short")?;
        Ok(data.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect())
    }
    fn local(&self, i: usize) -> M4 {
        let node = &self.json["nodes"][i];
        let list = |k: &str, d: &[f32]| -> Vec<f32> { node[k].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()).filter(|v: &Vec<f32>| v.len() == d.len()).unwrap_or(d.to_vec()) };
        if node["matrix"].is_array() { return list("matrix", &ID).try_into().unwrap(); }
        let (t, q, s) = (list("translation", &[0.; 3]), list("rotation", &[0., 0., 0., 1.]), list("scale", &[1.; 3]));
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        [(1. - 2. * (y * y + z * z)) * s[0], 2. * (x * y + z * w) * s[0], 2. * (x * z - y * w) * s[0], 0.,
         2. * (x * y - z * w) * s[1], (1. - 2. * (x * x + z * z)) * s[1], 2. * (y * z + x * w) * s[1], 0.,
         2. * (x * z + y * w) * s[2], 2. * (y * z - x * w) * s[2], (1. - 2. * (x * x + y * y)) * s[2], 0., t[0], t[1], t[2], 1.]
    }
}

fn picture(doc: &Doc, index: usize) -> Option<Texture> {
    let image = doc.json["images"].get(index)?;
    let (bytes, name, path) = if let Some(uri) = image["uri"].as_str() {
        if uri.starts_with("data:") { return None; }
        let path = doc.dir.join(plain(uri));
        (std::fs::read(&path).ok()?, path.file_stem()?.to_string_lossy().into_owned(), Some(path))
    } else { (doc.view(n(image, "bufferView"))?.1.to_vec(), image["name"].as_str().unwrap_or("picture").to_string(), None) };
    let p = image::load_from_memory(&bytes).ok()?.to_rgba8();
    Some(Texture { name, w: p.width(), h: p.height(), rgba: Arc::new(p.into_raw()), path })
}

impl Model {
    /// The game's own .glb files are Z up; what the tools export for Blender, and Blender's files, are Y up.
    pub fn load(path: &Path, y_up: bool) -> Result<Model, String> {
        let doc = Doc::open(path)?;
        let j = &doc.json;
        let turn = |v: V3| if y_up { [v[0], -v[2], v[1]] } else { v };
        let mut m = Model { in_place: doc.bin.len() == 1, ..Default::default() };
        let empty = vec![];
        let nodes = j["nodes"].as_array().unwrap_or(&empty);
        let mut parent = vec![None; nodes.len()];
        for (i, node) in nodes.iter().enumerate() { for c in node["children"].as_array().into_iter().flatten() {
            if let Some(p) = parent.get_mut(c.as_u64().unwrap_or(u64::MAX) as usize) { *p = Some(i) }
        } }
        let mut pictures: Vec<Option<usize>> = vec![];
        for i in 0..j["images"].as_array().map_or(0, |a| a.len()) {
            pictures.push(picture(&doc, i).map(|t| { m.textures.push(t); m.textures.len() - 1 }));
        }
        if let Some(skin) = j["skins"].get(0) {
            let list: Vec<usize> = skin["joints"].as_array().unwrap_or(&empty).iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
            let binds = skin["inverseBindMatrices"].as_u64().map(|i| doc.rows(i as usize)).transpose()?.map(|r| r.0).unwrap_or_default();
            for (slot, node) in list.iter().enumerate() {
                let bind: M4 = binds.get(slot * 16..slot * 16 + 16).and_then(|b| b.try_into().ok()).unwrap_or(ID);
                let mut up = parent.get(*node).copied().flatten();
                let mut found = None;
                let mut guard = 0;
                while let Some(p) = up { found = list.iter().position(|x| *x == p); guard += 1; if found.is_some() || guard > 500 { break } up = parent[p]; }
                m.bones.push(Bone { name: nodes.get(*node).and_then(|n| n["name"].as_str()).unwrap_or("bone").into(), parent: found, pos: turn(bind_origin(&bind)) });
            }
        }
        for (i, node) in nodes.iter().enumerate() {
            let Some(mesh) = node["mesh"].as_u64() else { continue };
            let skinned = node["skin"].is_u64();
            let mut world = ID;
            if !skinned {
                let (mut at, mut guard) = (Some(i), 0);
                while let Some(k) = at { world = mm(&doc.local(k), &world); at = parent[k]; guard += 1; if guard > 500 { break } }
                if world.iter().zip(ID).any(|(a, b)| (a - b).abs() > 1e-6) { m.in_place = false }
            }
            for p in j["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
                if p["mode"].as_u64().unwrap_or(4) != 4 { continue }
                let a = &p["attributes"];
                let get = |k: &str| a[k].as_u64().map(|i| doc.rows(i as usize)).transpose();
                let Some((pos, _, start, stride)) = get("POSITION")? else { continue };
                let base = m.pos.len() as u32;
                let count = pos.len() / 3;
                for v in pos.chunks_exact(3) { m.pos.push(turn(at_point(&world, [v[0], v[1], v[2]]))) }
                m.at.extend((0..count).map(|r| start + r * stride));
                let nor = get("NORMAL")?;
                let uv = get("TEXCOORD_0")?;
                let col = get("COLOR_0")?;
                let (jo, we) = (get("JOINTS_0")?, get("WEIGHTS_0")?);
                for r in 0..count {
                    let row = |d: &Option<(Vec<f32>, usize, usize, usize)>, c: usize, or: f32| d.as_ref().and_then(|d| if c < d.1 { d.0.get(r * d.1 + c).copied() } else { None }).unwrap_or(or);
                    m.nor.push(if nor.is_some() { norm(turn(at_vector(&world, [row(&nor, 0, 0.), row(&nor, 1, 0.), row(&nor, 2, 1.)]))) } else { [0.0; 3] });
                    m.uv.push([row(&uv, 0, 0.), row(&uv, 1, 0.)]);
                    m.col.push(std::array::from_fn(|c| row(&col, c, 1.0)));
                    m.joints.push(std::array::from_fn(|c| row(&jo, c, 0.0) as u16));
                    m.weights.push(std::array::from_fn(|c| row(&we, c, 0.0)));
                }
                let tris: Vec<u32> = match p["indices"].as_u64() { Some(i) => doc.indices(i as usize)?, None => (0..count as u32).collect() };
                if tris.iter().any(|t| *t as usize >= count) { return Err("a triangle names a point that is not there".into()); }
                let tris: Vec<u32> = tris[..tris.len() / 3 * 3].iter().map(|t| t + base).collect();
                if nor.is_none() { for t in tris.chunks_exact(3) {
                    let q = [t[0] as usize, t[1] as usize, t[2] as usize];
                    let f = cross(sub(m.pos[q[1]], m.pos[q[0]]), sub(m.pos[q[2]], m.pos[q[0]]));
                    for k in q { m.nor[k] = add(m.nor[k], f) }
                } for k in base as usize..m.nor.len() { m.nor[k] = norm(m.nor[k]) } }
                let mat = p["material"].as_u64().map(|i| &j["materials"][i as usize]).unwrap_or(&Value::Null);
                let pbr = &mat["pbrMetallicRoughness"];
                let texture = pbr["baseColorTexture"]["index"].as_u64().and_then(|t| j["textures"][t as usize]["source"].as_u64()).and_then(|s| pictures.get(s as usize).copied().flatten());
                let c = &pbr["baseColorFactor"];
                m.parts.push(Part { tris, texture, blend: mat["alphaMode"] == "BLEND", colour: std::array::from_fn(|i| c[i].as_f64().unwrap_or(1.0) as f32) });
            }
        }
        if m.pos.is_empty() { return Err("there is no model in the file".into()); }
        m.measure();
        Ok(m)
    }
    pub fn measure(&mut self) {
        (self.min, self.max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &self.pos { for k in 0..3 { self.min[k] = self.min[k].min(p[k]); self.max[k] = self.max[k].max(p[k]); } }
    }
    /// The bones that hold points, each with how much it holds.
    pub fn held(&self) -> Vec<f32> {
        let mut sum = vec![0.0; self.bones.len()];
        for (j, w) in self.joints.iter().zip(&self.weights) { for k in 0..4 { if let Some(s) = sum.get_mut(j[k] as usize) { *s += w[k] } } }
        sum
    }
    pub fn heaviest(&self) -> Option<usize> { let h = self.held(); (0..h.len()).max_by(|a, b| h[*a].total_cmp(&h[*b])) }
    /// Which bones move something: they hold points, or a bone below them does.
    pub fn moving(&self) -> Vec<bool> {
        let mut on: Vec<bool> = self.held().iter().map(|h| *h > 0.01).collect();
        for i in 0..on.len() { if !on[i] { continue } let (mut at, mut guard) = (self.bones[i].parent, 0); while let Some(k) = at { on[k] = true; at = self.bones[k].parent; guard += 1; if guard > 500 { break } } }
        on
    }
    pub fn centre(&self) -> V3 { mul(add(self.min, self.max), 0.5) }
    pub fn radius(&self) -> f32 { (len(sub(self.max, self.min)) * 0.5).max(1e-4) }
    pub fn triangles(&self) -> usize { self.parts.iter().map(|p| p.tris.len() / 3).sum() }
    /// The first triangle a ray meets: how far, the point, the way it faces, and its part.
    pub fn hit(&self, from: V3, way: V3) -> Option<(f32, V3, V3, usize, [u32; 3])> {
        let mut best: Option<(f32, V3, V3, usize, [u32; 3])> = None;
        for (i, part) in self.parts.iter().enumerate() { for t in part.tris.chunks_exact(3) {
            let (a, b, c) = (self.pos[t[0] as usize], self.pos[t[1] as usize], self.pos[t[2] as usize]);
            let (e, f) = (sub(b, a), sub(c, a));
            let h = cross(way, f);
            let d = dot(e, h);
            if d.abs() < 1e-12 { continue }
            let s = sub(from, a);
            let u = dot(s, h) / d;
            if !(0.0..=1.0).contains(&u) { continue }
            let q = cross(s, e);
            let v = dot(way, q) / d;
            if v < 0.0 || u + v > 1.0 { continue }
            let far = dot(f, q) / d;
            if far > 1e-6 && best.as_ref().is_none_or(|b| far < b.0) { best = Some((far, add(from, mul(way, far)), norm(cross(e, f)), i, [t[0], t[1], t[2]])) }
        } }
        best
    }
}

/// The app's own quick changes of a model's shape.
#[derive(Clone, Copy, PartialEq)]
pub struct Shape { pub size: V3, pub puff: f32, pub bone: Option<usize> }
impl Default for Shape { fn default() -> Self { Shape { size: [1.0; 3], puff: 0.0, bone: None } } }
impl Shape {
    pub fn apply(&self, m: &Model) -> Model {
        let mut out = m.clone();
        let under: Vec<bool> = (0..m.bones.len()).map(|i| {
            let (mut at, mut guard) = (Some(i), 0);
            while let Some(k) = at { if Some(k) == self.bone { return true } at = m.bones[k].parent; guard += 1; if guard > 500 { break } }
            false
        }).collect();
        let pivot = self.bone.and_then(|b| m.bones.get(b)).map_or([0.0; 3], |b| b.pos);
        let puff = self.puff * m.radius();
        for i in 0..m.pos.len() {
            let w = if self.bone.is_none() { 1.0 } else { (0..4).filter(|k| under.get(m.joints[i][*k] as usize).copied().unwrap_or(false)).map(|k| m.weights[i][k]).sum::<f32>().min(1.0) };
            let p = m.pos[i];
            out.pos[i] = std::array::from_fn(|k| p[k] + w * ((p[k] - pivot[k]) * (self.size[k] - 1.0) + m.nor[i][k] * puff));
        }
        out.measure();
        out
    }
}
/// Writes changed positions into an export's .bin (a copy of the untouched one stays beside it).
pub fn save_shape(gltf: &Path, m: &Model) -> Result<(), String> {
    if !m.in_place { return Err("this model has moved parts: change its shape in Blender".into()); }
    let mut json: Value = serde_json::from_slice(&std::fs::read(gltf).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let bin = gltf.with_file_name(plain(json["buffers"][0]["uri"].as_str().ok_or("not a .gltf with a .bin file")?));
    let mut bytes = std::fs::read(&bin).map_err(|e| e.to_string())?;
    for (at, p) in m.at.iter().zip(&m.pos) { for (k, v) in [p[0], p[2], -p[1]].iter().enumerate() {
        bytes.get_mut(at + k * 4..at + k * 4 + 4).ok_or("the .bin file is cut short")?.copy_from_slice(&v.to_le_bytes());
    } }
    let mut seen = vec![];
    for mesh in json["meshes"].as_array().into_iter().flatten() { for p in mesh["primitives"].as_array().into_iter().flatten() { seen.push(n(&p["attributes"], "POSITION")) } }
    for i in seen {
        let a = &json["accessors"][i];
        let v = &json["bufferViews"][n(a, "bufferView")];
        let stride = n(v, "byteStride").max(12);
        let from = n(v, "byteOffset") + n(a, "byteOffset");
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for r in 0..n(a, "count") { for k in 0..3 {
            let x = f32::from_le_bytes(bytes[from + r * stride + k * 4..][..4].try_into().unwrap());
            low[k] = low[k].min(x); high[k] = high[k].max(x);
        } }
        json["accessors"][i]["min"] = serde_json::json!(low);
        json["accessors"][i]["max"] = serde_json::json!(high);
    }
    let kept = untouched(gltf);
    if !kept.exists() { std::fs::copy(&bin, &kept).map_err(|e| e.to_string())?; }
    std::fs::write(&bin, bytes).map_err(|e| e.to_string())?;
    std::fs::write(gltf, serde_json::to_vec_pretty(&json).unwrap()).map_err(|e| e.to_string())
}
pub fn untouched(gltf: &Path) -> PathBuf { gltf.with_extension("bin.untouched") }
