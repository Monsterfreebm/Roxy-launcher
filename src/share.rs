use crate::base::*;
use serde_json::{json, Value};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};
use zip::write::SimpleFileOptions;

const FOLDERS: [&str; 4] = ["mods", "resourcepacks", "shaderpacks", "config"];

fn add(zip: &mut zip::ZipWriter<fs::File>, root: &Path, dir: &Path) -> Res<()> {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            add(zip, root, &p)?;
        } else {
            let name = p.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(&fs::read(p)?)?;
        }
    }
    Ok(())
}

pub fn export(dir: &Path, dest: &Path) -> Res<()> {
    let conf: Value = serde_json::from_str(&fs::read_to_string(dir.join("launcher.json"))?)?;
    let name = dir.file_name().ok_or("instance invalide")?.to_string_lossy();
    let mut zip = zip::ZipWriter::new(fs::File::create(dest)?);
    zip.start_file("share.json", SimpleFileOptions::default())?;
    zip.write_all(json!({"name": name, "version": conf["version"], "loader": conf["loader"]}).to_string().as_bytes())?;
    for f in FOLDERS { add(&mut zip, dir, &dir.join(f))?; }
    zip.finish()?;
    Ok(())
}

// source : chemin local ou lien direct https ; target : instance à mettre à jour
pub fn import(source: &str, target: Option<PathBuf>) -> Res<()> {
    let path = if source.starts_with("https://") {
        fs::create_dir_all("cache")?;
        let p = PathBuf::from("cache/share.zip");
        download(source, &p)?;
        p
    } else {
        PathBuf::from(source)
    };
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    let mut text_info = String::new();
    zip.by_name("share.json").map_err(|_| "ce fichier n'est pas un partage d'instance")?.read_to_string(&mut text_info)?;
    let info: Value = serde_json::from_str(&text_info)?;
    let dir = match target {
        Some(d) => d,
        None => {
            let n: String = text(&info, "name").chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
            if n.trim().is_empty() { return Err("nom invalide".into()); }
            let d = Path::new("instances").join(n.trim());
            if d.exists() { return Err("cette instance existe déjà : utilise Mettre à jour".into()); }
            d
        }
    };
    let mut conf: Value = fs::read_to_string(dir.join("launcher.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    // on ne retire que les fichiers venus du partage, pas ceux ajoutés par le joueur
    for old in conf["shared"].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
        let p = dir.join(old);
        if p.is_file() { fs::remove_file(p)?; }
    }
    fs::create_dir_all(dir.join("mods"))?;
    let mut files = vec![];
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(rel) = entry.enclosed_name() else { continue };
        if !FOLDERS.iter().any(|f| rel.starts_with(f)) || entry.is_dir() { continue; }
        let dest = dir.join(&rel);
        if let Some(p) = dest.parent() { fs::create_dir_all(p)?; }
        std::io::copy(&mut entry, &mut fs::File::create(dest)?)?;
        files.push(rel.to_string_lossy().replace('\\', "/"));
    }
    conf["version"] = info["version"].clone();
    conf["loader"] = info["loader"].clone();
    conf["source"] = json!(source);
    conf["shared"] = json!(files);
    fs::write(dir.join("launcher.json"), conf.to_string())?;
    Ok(())
}

// vue de face 16x32 d'un skin 64x64
pub fn preview(path: &Path, slim: bool) -> Option<image::RgbaImage> {
    let skin = image::open(path).ok()?.to_rgba8();
    if skin.dimensions() != (64, 64) { return None; }
    let mut out = image::RgbaImage::new(16, 32);
    let arm = if slim { 3 } else { 4 };
    for (x, y, w, h, dx, dy) in [(8, 8, 8, 8, 4, 0), (40, 8, 8, 8, 4, 0), (20, 20, 8, 12, 4, 8), (44, 20, arm, 12, 4 - arm as i64, 8),
        (36, 52, arm, 12, 12, 8), (4, 20, 4, 12, 4, 20), (20, 52, 4, 12, 8, 20)] {
        let part = image::imageops::crop_imm(&skin, x, y, w, h).to_image();
        image::imageops::overlay(&mut out, &part, dx, dy);
    }
    Some(out)
}

pub fn copy_dir(src: &Path, dst: &Path) -> Res<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.path().is_dir() { copy_dir(&e.path(), &to)?; } else { fs::copy(e.path(), to)?; }
    }
    Ok(())
}

pub fn backup(server: &Path) -> Res<()> {
    if !server.join("world").is_dir() { return Err("aucun monde à sauvegarder".into()); }
    fs::create_dir_all("backups")?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let name = server.file_name().ok_or("serveur invalide")?.to_string_lossy();
    let mut zip = zip::ZipWriter::new(fs::File::create(format!("backups/{name}-{now}.zip"))?);
    add(&mut zip, server, &server.join("world"))?;
    zip.finish()?;
    Ok(())
}

// skin depuis un lien SkinMC ou le pseudo d'un joueur
pub fn fetch_skin(input: &str) -> Res<()> {
    let input = input.trim();
    let (url, name) = if input.contains("skinmc.net") {
        let id = input.split(['/', '?', '#']).find(|p| p.len() == 36 && p.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
            .ok_or("ce lien ne contient pas d'identifiant de skin")?;
        (format!("https://skinmc.net/api/v1/renders/skins/{id}/skin"), id.to_string())
    } else {
        if input.is_empty() || !input.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err("pseudo invalide".into()); }
        let v = get_json(&format!("https://api.mojang.com/users/profiles/minecraft/{input}"), &[])?;
        let id = text(&v, "id");
        if id.len() != 32 { return Err("joueur introuvable".into()); }
        let uuid = format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]);
        (format!("https://skinmc.net/api/v1/skins/uuid/{uuid}"), input.to_string())
    };
    fs::create_dir_all("skins")?;
    let path = Path::new("skins").join(format!("{name}.png"));
    download(&url, &path)?;
    if preview(&path, false).is_none() {
        fs::remove_file(path)?;
        return Err("SkinMC n'a pas renvoyé un skin 64x64".into());
    }
    Ok(())
}

pub fn discord_icon(invite: &str) -> Res<()> {
    let code = invite.rsplit('/').next().ok_or("invitation invalide")?;
    let v = get_json(&format!("https://discord.com/api/v10/invites/{code}"), &[])?;
    let (id, icon) = (text(&v["guild"], "id"), text(&v["guild"], "icon"));
    if icon.is_empty() { return Err("serveur sans image".into()); }
    fs::create_dir_all("cache")?;
    download(&format!("https://cdn.discordapp.com/icons/{id}/{icon}.png?size=128"), Path::new("cache/discord.png"))
}
