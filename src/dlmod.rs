//! .dlmod files: a zip with a manifest.json for people and programs, and one of the game's packs under pack/.
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
pub const TARGET: &str = "SCUS-97465-PC";
const MOST: u64 = 2 << 30;

fn walk(dir: &Path, out: &mut Vec<PathBuf>) { for e in fs::read_dir(dir).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else { out.push(p) } } out.sort() }
/// Why a file cannot go in a mod, if it cannot.
fn wrong(name: &str, data: &[u8]) -> Option<String> {
    let low = name.to_lowercase();
    let ext = low.rsplit('.').next().unwrap_or("");
    let bad = match ext {
        "glb" => data.len() < 12 || &data[..4] != b"glTF" || data[4..8] != [2, 0, 0, 0] || u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize != data.len(),
        "dds" => !data.starts_with(b"DDS "),
        "png" => !data.starts_with(b"\x89PNG\r\n\x1a\n"),
        "wav" => !data.starts_with(b"RIFF"),
        "json" => serde_json::from_slice::<Value>(data).is_err(),
        "txt" | "md" | "tsv" => false,
        "exe" | "dll" | "cmd" | "bat" | "ps1" | "py" => return Some(format!("{name}: programs are not taken from a .dlmod")),
        _ => return Some(format!("{name}: not a kind of file a mod uses")),
    };
    bad.then(|| format!("{name}: damaged, or not really a .{ext} file"))
}
fn skipped(name: &str) -> bool { let l = name.to_lowercase(); l.ends_with(".bvhbin") || l.ends_with(".tmp") }

pub fn save(pack: &Path, id: &str, priority: i64, to: &Path) -> Result<usize, String> {
    let info: Value = serde_json::from_slice(&fs::read(pack.join("openrac-mod.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut files = vec![];
    walk(pack, &mut files);
    let mut list = vec![];
    for f in files {
        let name = f.strip_prefix(pack).unwrap().to_string_lossy().replace('\\', "/");
        if skipped(&name) { continue }
        let data = fs::read(&f).map_err(|e| e.to_string())?;
        if let Some(why) = wrong(&name, &data) { return Err(why) }
        list.push((name, data));
    }
    let text = |k: &str, or: &str| info[k].as_str().filter(|s| !s.is_empty()).unwrap_or(or).to_string();
    let manifest = json!({"id": id, "name": text("name", id), "author": text("author", "unknown"), "version": "1.0.0", "priority": priority,
        "description": text("description", ""), "game_target": TARGET, "file_count": list.len()});
    let part = to.with_extension("dlmod.part");
    let mut z = zip::ZipWriter::new(fs::File::create(&part).map_err(|e| e.to_string())?);
    let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let count = list.len();
    let mut put = |name: String, data: &[u8]| -> Result<(), String> { z.start_file(name, how).map_err(|e| e.to_string())?; z.write_all(data).map_err(|e| e.to_string()) };
    put("manifest.json".into(), &serde_json::to_vec_pretty(&manifest).unwrap())?;
    for (name, data) in list { put(format!("pack/{name}"), &data)? }
    z.finish().map_err(|e| e.to_string())?;
    fs::rename(&part, to).map_err(|e| e.to_string())?;
    Ok(count)
}
/// Checks a .dlmod and unpacks its pack into INTO (a new folder).
pub fn open(from: &Path, into: &Path) -> Result<Value, String> {
    let mut z = zip::ZipArchive::new(fs::File::open(from).map_err(|e| e.to_string())?).map_err(|_| "not a .dlmod file (it is not a zip)".to_string())?;
    let (mut manifest, mut files, mut total) = (None, vec![], 0u64);
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() { continue }
        let Some(name) = f.enclosed_name().map(|p| p.to_string_lossy().replace('\\', "/")) else { return Err(format!("{}: an unsafe file name", f.name())) };
        if skipped(&name) { continue }
        let mut data = vec![];
        f.by_ref().take(MOST - total + 1).read_to_end(&mut data).map_err(|_| format!("{name}: damaged"))?;
        total += data.len() as u64;
        if total > MOST { return Err("larger than 2 GB".into()) }
        if let Some(why) = wrong(&name, &data) { return Err(why) }
        if name == "manifest.json" { manifest = serde_json::from_slice::<Value>(&data).ok() } else { files.push((name, data)) }
    }
    let manifest = manifest.ok_or("it has no manifest.json")?;
    if manifest["game_target"].as_str().is_some_and(|t| t != TARGET) { return Err(format!("made for {}, not for this game ({TARGET})", manifest["game_target"])) }
    if manifest["file_count"].as_u64().is_some_and(|n| n as usize != files.len()) { return Err("files are missing from it".into()) }
    if !files.iter().any(|(n, _)| n == "pack/openrac-mod.json") {
        return Err("it does not say which of the game's models or pictures it replaces (no pack/openrac-mod.json), so the game cannot use it. Bring its model or picture in on the Models or Textures tab instead".into());
    }
    for (name, data) in files { if let Some(rel) = name.strip_prefix("pack/") {
        let to = into.join(rel);
        fs::create_dir_all(to.parent().unwrap()).and_then(|_| fs::write(&to, data)).map_err(|e| e.to_string())?;
    } }
    Ok(manifest)
}
