use crate::base::*;
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::{Component, Path, PathBuf}};

pub const LOADERS: [&str; 4] = ["fabric", "forge", "neoforge", "quilt"];
pub const SORTS: [&str; 5] = ["Pertinence", "Téléchargements", "Mis à jour", "Nouveautés", "Populaires"];
pub const MIN_DL: [(&str, u64); 5] = [("Tous", 0), ("1 k+", 1_000), ("10 k+", 10_000), ("100 k+", 100_000), ("1 M+", 1_000_000)];
pub const LIMITS: [usize; 3] = [20, 30, 50];
// libellé, type Modrinth, classe CurseForge, dossier
pub const KINDS: [(&str, &str, &str, &str); 4] = [("Mods", "mod", "6", "mods"), ("Modpacks", "modpack", "4471", ""),
    ("Resource packs", "resourcepack", "12", "resourcepacks"), ("Shaders", "shader", "6552", "shaderpacks")];

// catégories de mods Modrinth : libellé, identifiant
pub const CATEGORIES: [(&str, &str); 15] = [("Aventure", "adventure"), ("Décoration", "decoration"), ("Équipement", "equipment"),
    ("Nourriture", "food"), ("Mécaniques", "game-mechanics"), ("Bibliothèque", "library"), ("Magie", "magic"), ("Gestion", "management"),
    ("Monstres", "mobs"), ("Optimisation", "optimization"), ("Stockage", "storage"), ("Technologie", "technology"),
    ("Transport", "transportation"), ("Utilitaire", "utility"), ("Monde", "worldgen")];
pub const ENVS: [&str; 3] = ["Tous", "Côté client", "Côté serveur"];

#[derive(Clone)]
pub struct Filter {
    pub curse: bool, pub version: String, pub loader: String, pub sort: usize, pub key: String, pub kind: usize, pub page: usize,
    pub cats: Vec<usize>, pub env: usize, pub open: bool, pub min_dl: usize, pub limit: usize, pub author: String, pub hide_installed: bool,
}

impl Filter {
    fn loaded(&self) -> bool { self.kind < 2 } // seuls mods et modpacks dépendent du loader
    pub fn size(&self) -> usize { LIMITS[self.limit.min(2)] }
}

fn curse(path: &str, query: &[(&str, &str)], key: &str) -> Res<Value> {
    if key.is_empty() { return Err("ajoute ta clé API CurseForge dans Réglages".into()); }
    let mut r = agent().get(&format!("https://api.curseforge.com/v1/{path}")).set("x-api-key", key);
    for (k, v) in query { r = r.query(k, v); }
    Ok(r.call()?.into_json()?)
}

fn loader_id(l: &str) -> &'static str {
    match l { "forge" => "1", "quilt" => "5", "neoforge" => "6", _ => "4" }
}

pub fn search(q: &str, f: &Filter) -> Res<Vec<Hit>> {
    let (offset, size) = ((f.page * f.size()).to_string(), f.size().to_string());
    let v = if f.curse {
        let mut p = vec![("gameId", "432"), ("classId", KINDS[f.kind].2), ("searchFilter", q), ("gameVersion", f.version.as_str()),
            ("sortField", ["2", "6", "3", "11", "2"][f.sort.min(4)]), ("sortOrder", "desc"), ("pageSize", size.as_str()), ("index", offset.as_str())];
        if f.loaded() { p.push(("modLoaderType", loader_id(&f.loader))); }
        curse("mods/search", &p, &f.key)?["data"].clone()
    } else {
        let mut facets = vec![vec![format!("project_type:{}", KINDS[f.kind].1)], vec![format!("versions:{}", f.version)]];
        if f.loaded() { facets.push(vec![format!("categories:{}", f.loader)]); }
        if f.kind == 0 {
            for c in f.cats.iter().filter(|c| **c < CATEGORIES.len()) { facets.push(vec![format!("categories:{}", CATEGORIES[*c].1)]); }
            if f.open { facets.push(vec!["open_source:true".into()]); }
            match f.env {
                1 => facets.push(vec!["client_side:required".into(), "client_side:optional".into()]),
                2 => facets.push(vec!["server_side:required".into(), "server_side:optional".into()]),
                _ => {}
            }
        }
        get_json("https://api.modrinth.com/v2/search", &[("query", q), ("facets", &json!(facets).to_string()),
            ("index", ["relevance", "downloads", "updated", "newest", "follows"][f.sort.min(4)]), ("limit", &size), ("offset", &offset)])?["hits"].clone()
    };
    Ok(v.as_array().into_iter().flatten().map(|h| {
        let (id, title, desc, author, icon, n) = if f.curse {
            (h["id"].to_string(), "name", "summary", text(&h["authors"][0], "name"), text(&h["logo"], "thumbnailUrl"), &h["downloadCount"])
        } else {
            (text(h, "project_id").to_string(), "title", "description", text(h, "author"), text(h, "icon_url"), &h["downloads"])
        };
        Hit { id, title: text(h, title).into(), desc: text(h, desc).into(), author: author.into(), downloads: n.as_f64().unwrap_or(0.0) as u64, icon: icon.into() }
    }).collect())
}

fn project_info(id: &str, f: &Filter) -> Res<(String, String)> {
    if f.curse {
        let v = curse(&format!("mods/{id}"), &[], &f.key)?;
        Ok((text(&v["data"], "name").into(), text(&v["data"]["logo"], "thumbnailUrl").into()))
    } else {
        let v = get_json(&format!("https://api.modrinth.com/v2/project/{id}"), &[])?;
        Ok((text(&v, "title").into(), text(&v, "icon_url").into()))
    }
}

fn marker(root: &Path, curse: bool, id: &str) -> PathBuf {
    root.join(".launcher").join(format!("{}-{id}", if curse { "cf" } else { "mr" }))
}

pub fn installed(root: &Path, kind: usize, curse: bool, id: &str) -> bool {
    fs::read_to_string(marker(root, curse, id)).is_ok_and(|n| {
        let dir = root.join(KINDS[kind].3);
        dir.join(&n).is_file() || dir.join(format!("{n}.disabled")).is_file()
    })
}

fn latest(id: &str, f: &Filter) -> Res<Value> {
    let versions = json!([f.version]).to_string();
    let loaders = json!([f.loader]).to_string();
    let mut q = vec![("game_versions", versions.as_str())];
    if f.loaded() { q.push(("loaders", loaders.as_str())); }
    let list = get_json(&format!("https://api.modrinth.com/v2/project/{id}/version"), &q)?;
    Ok(list.get(0).ok_or("aucune version compatible")?.clone())
}

fn primary(v: &Value) -> Res<&Value> {
    let files = v["files"].as_array().ok_or("aucun fichier")?;
    Ok(files.iter().find(|x| x["primary"] == true).or(files.first()).ok_or("aucun fichier")?)
}

// Installe le contenu et ses dépendances obligatoires
pub fn install(id: &str, f: &Filter, root: &Path, seen: &mut HashSet<String>, hit: Option<&Hit>) -> Res<()> {
    if !seen.insert(id.to_string()) || installed(root, f.kind, f.curse, id) { return Ok(()); }
    let (url, name, deps): (String, String, Vec<String>) = if f.curse {
        let mut q = vec![("gameVersion", f.version.as_str()), ("pageSize", "1")];
        if f.loaded() { q.push(("modLoaderType", loader_id(&f.loader))); }
        let v = curse(&format!("mods/{id}/files"), &q, &f.key)?;
        let file = v["data"].get(0).ok_or("aucune version compatible")?;
        let url = file["downloadUrl"].as_str().ok_or("l'auteur interdit le téléchargement hors CurseForge")?;
        let deps = file["dependencies"].as_array().into_iter().flatten()
            .filter(|d| d["relationType"] == 3).map(|d| d["modId"].to_string()).collect();
        (url.into(), text(file, "fileName").into(), deps)
    } else {
        let v = latest(id, f)?;
        let file = primary(&v)?;
        let deps = v["dependencies"].as_array().into_iter().flatten()
            .filter(|d| d["dependency_type"] == "required").filter_map(|d| d["project_id"].as_str().map(String::from)).collect();
        (text(file, "url").into(), text(file, "filename").into(), deps)
    };
    let dir = root.join(KINDS[f.kind].3);
    fs::create_dir_all(&dir)?;
    let name = Path::new(&name).file_name().ok_or("nom invalide")?.to_string_lossy().into_owned();
    download(&url, &dir.join(&name))?;
    fs::create_dir_all(root.join(".launcher"))?;
    fs::write(marker(root, f.curse, id), &name)?;
    let (title, icon) = match hit { Some(h) => (h.title.clone(), h.icon.clone()), None => project_info(id, f).unwrap_or_default() };
    let _ = crate::profile::meta_set(root, &format!("{}/{name}", KINDS[f.kind].3), json!({"id": id, "src": if f.curse { "cf" } else { "mr" }, "title": title, "icon": icon, "url": url}));
    for d in deps { install(&d, f, root, seen, None)?; }
    Ok(())
}

// Modpack Modrinth (.mrpack) : crée une nouvelle instance
pub fn install_pack(id: &str, title: &str, image: &str, f: &Filter) -> Res<()> {
    let name: String = title.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    if name.trim().is_empty() { return Err("nom de modpack invalide".into()); }
    let root = Path::new("instances").join(name.trim());
    if root.exists() { return Err("cette instance existe déjà".into()); }
    let v = latest(id, f)?;
    fs::create_dir_all("cache")?;
    let pack = Path::new("cache").join("pack.mrpack");
    download(text(primary(&v)?, "url"), &pack)?;
    let mut zip = zip::ZipArchive::new(fs::File::open(&pack)?)?;
    let index: Value = serde_json::from_reader(zip.by_name("modrinth.index.json")?)?;
    fs::create_dir_all(root.join("mods"))?;
    for file in index["files"].as_array().into_iter().flatten() {
        if file["env"]["client"] == "unsupported" { continue; }
        let path = Path::new(text(file, "path"));
        // refuse les chemins qui sortiraient de l'instance
        if !path.components().all(|c| matches!(c, Component::Normal(_))) { return Err("chemin dangereux dans le modpack".into()); }
        let url = file["downloads"][0].as_str().filter(|u| u.starts_with("https://")).ok_or("lien invalide")?;
        let dest = root.join(path);
        if let Some(p) = dest.parent() { fs::create_dir_all(p)?; }
        download(url, &dest)?;
    }
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(path) = entry.enclosed_name() else { continue };
        let Ok(rel) = path.strip_prefix("overrides").or_else(|_| path.strip_prefix("client-overrides")) else { continue };
        let dest = root.join(rel);
        if entry.is_dir() { fs::create_dir_all(dest)?; continue; }
        if let Some(p) = dest.parent() { fs::create_dir_all(p)?; }
        std::io::copy(&mut entry, &mut fs::File::create(dest)?)?;
    }
    let deps = &index["dependencies"];
    fs::write(root.join("launcher.json"), json!({"version": text(deps, "minecraft"), "loader": f.loader, "image": image, "pack": id}).to_string())?;
    Ok(())
}

// met à jour les mods installés depuis Modrinth dans cette instance
pub fn update_all(root: &Path, f: &Filter) -> Res<usize> {
    let mut count = 0;
    for e in fs::read_dir(root.join(".launcher"))?.flatten() {
        let marker_name = e.file_name().to_string_lossy().into_owned();
        let Some(id) = marker_name.strip_prefix("mr-") else { continue };
        let old = root.join("mods").join(fs::read_to_string(e.path())?);
        if !old.is_file() { continue; }
        let Ok(v) = latest(id, f) else { continue };
        let file = primary(&v)?;
        let name = Path::new(text(file, "filename")).file_name().ok_or("nom invalide")?.to_string_lossy().into_owned();
        let new = root.join("mods").join(&name);
        if new == old { continue; }
        download(text(file, "url"), &new)?;
        let old_name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let m = crate::profile::meta(root);
        let prev = m[format!("mods/{old_name}").as_str()].clone();
        crate::profile::meta_remove(root, &format!("mods/{old_name}"));
        let _ = crate::profile::meta_set(root, &format!("mods/{name}"), json!({"id": id, "src": "mr", "title": prev["title"], "icon": prev["icon"], "url": text(file, "url")}));
        fs::remove_file(old)?;
        fs::write(e.path(), name)?;
        count += 1;
    }
    Ok(count)
}
