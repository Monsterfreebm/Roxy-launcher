// Profils : métadonnées, temps de jeu, métadonnées des mods (images) et partage par code avec synchronisation
use crate::base::*;
use serde_json::{json, Value};
use std::{collections::hash_map::DefaultHasher, fs, hash::{Hash, Hasher}, io::Read, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub const DIRS: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];
const BLOB: &str = "https://jsonblob.com/api/jsonBlob";
// seuls ces hôtes sont acceptés pour les téléchargements d'un profil partagé
const HOSTS: [&str; 3] = ["cdn.modrinth.com", "edge.forgecdn.net", "mediafilez.forgecdn.net"];

#[derive(Clone)]
pub struct Profile { pub name: String, pub dir: PathBuf, pub conf: Value, pub last: u64, pub played: u64, pub created: u64 }

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

pub fn hash(s: &str) -> String {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    format!("{:x}", h.finish())
}

pub fn read(dir: &Path) -> Value {
    fs::read_to_string(dir.join("launcher.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

fn write(dir: &Path, v: &Value) -> Res<()> {
    fs::write(dir.join("launcher.json"), v.to_string())?;
    Ok(())
}

// lecture-modification-écriture ; ne fait rien si le dossier n'est pas un profil
pub fn update(dir: &Path, f: impl FnOnce(&mut Value)) -> Res<()> {
    let mut c = read(dir);
    if c.is_null() { return Ok(()); }
    f(&mut c);
    write(dir, &c)
}

pub fn profiles() -> Vec<Profile> {
    fs::read_dir("instances").into_iter().flatten().flatten()
        .filter(|e| e.path().join("launcher.json").exists())
        .map(|e| {
            let conf = read(&e.path());
            Profile {
                name: e.file_name().to_string_lossy().into_owned(), dir: e.path(),
                last: conf["last_played"].as_u64().unwrap_or(0), played: conf["playtime"].as_u64().unwrap_or(0),
                created: conf["created"].as_u64().unwrap_or(0), conf,
            }
        }).collect()
}

// appelé au lancement (secs = 0) puis à la fin de la partie
pub fn record_play(dir: &Path, secs: u64) {
    let _ = update(dir, |c| {
        c["last_played"] = json!(now());
        c["playtime"] = json!(c["playtime"].as_u64().unwrap_or(0) + secs);
    });
}

pub fn dur(secs: u64) -> String {
    let (h, m) = (secs / 3600, (secs % 3600) / 60);
    if h > 0 { format!("{h} h {m:02} min") } else if m > 0 { format!("{m} min") } else if secs > 0 { "< 1 min".into() } else { "0 min".into() }
}

pub fn ago(ts: u64) -> String {
    if ts == 0 { return "Jamais".into(); }
    let d = now().saturating_sub(ts);
    match d {
        0..=59 => "À l'instant".into(),
        60..=3599 => format!("Il y a {} min", d / 60),
        3600..=86399 => format!("Il y a {} h", d / 3600),
        _ => format!("Il y a {} j", d / 86400),
    }
}

// ---------- métadonnées des mods installés (nom, image, lien) ----------

fn meta_path(root: &Path) -> PathBuf { root.join(".launcher").join("mods.json") }

pub fn meta(root: &Path) -> Value {
    fs::read_to_string(meta_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}))
}

pub fn meta_set(root: &Path, key: &str, entry: Value) -> Res<()> {
    fs::create_dir_all(root.join(".launcher"))?;
    let mut m = meta(root);
    m[key] = entry;
    fs::write(meta_path(root), m.to_string())?;
    Ok(())
}

pub fn meta_remove(root: &Path, key: &str) {
    let mut m = meta(root);
    if let Some(o) = m.as_object_mut() { o.remove(key); }
    let _ = fs::write(meta_path(root), m.to_string());
}

// extrait l'image d'un mod local (fabric.mod.json, mods.toml ou pack.png)
pub fn jar_icon(jar: &Path, out: &Path) -> Res<()> {
    let mut z = zip::ZipArchive::new(fs::File::open(jar)?)?;
    let mut candidates: Vec<String> = vec![];
    if let Ok(mut f) = z.by_name("fabric.mod.json") {
        let mut s = String::new();
        f.read_to_string(&mut s)?;
        if let Ok(v) = serde_json::from_str::<Value>(&s) {
            match &v["icon"] {
                Value::String(p) => candidates.push(p.clone()),
                Value::Object(o) => {
                    let best = o.iter().filter_map(|(k, v)| Some((k.parse::<u32>().ok()?, v.as_str()?.to_string()))).max_by_key(|b| b.0);
                    if let Some((_, p)) = best { candidates.push(p); }
                }
                _ => {}
            }
        }
    }
    if let Ok(mut f) = z.by_name("META-INF/mods.toml") {
        let mut s = String::new();
        if f.read_to_string(&mut s).is_ok() {
            if let Some(line) = s.lines().find(|l| l.trim_start().starts_with("logoFile")) {
                if let Some(p) = line.split('"').nth(1) { candidates.push(p.to_string()); }
            }
        }
    }
    candidates.extend(["pack.png", "icon.png", "logo.png"].map(String::from));
    for c in candidates {
        if let Ok(mut f) = z.by_name(c.trim_start_matches('/')) {
            let mut buf = vec![];
            f.read_to_end(&mut buf)?;
            if image::load_from_memory(&buf).is_ok() {
                fs::write(out, &buf)?;
                return Ok(());
            }
        }
    }
    Err("aucune image dans ce fichier".into())
}

// ---------- partage par code ----------

fn blob_headers(r: ureq::Request) -> ureq::Request {
    r.set("Content-Type", "application/json").set("Accept", "application/json")
}

fn blob_post(body: &Value) -> Res<String> {
    let r = blob_headers(agent().post(BLOB)).send_string(&body.to_string())?;
    let loc = r.header("Location").ok_or("réponse inattendue du service de partage")?;
    Ok(loc.rsplit('/').next().unwrap_or("").to_string())
}

fn blob_put(id: &str, body: &Value) -> Res<()> {
    blob_headers(agent().put(&format!("{BLOB}/{id}"))).send_string(&body.to_string())?;
    Ok(())
}

fn blob_get(id: &str) -> Res<Value> {
    Ok(blob_headers(agent().get(&format!("{BLOB}/{id}"))).call()?.into_json()?)
}

fn code_to_id(code: &str) -> Res<String> {
    let c = code.trim();
    let id = c.strip_prefix("RX-").or_else(|| c.strip_prefix("rx-")).unwrap_or(c);
    if id.len() < 8 || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') { return Err("code invalide".into()); }
    Ok(id.to_string())
}

fn code_of(id: &str) -> String { format!("RX-{id}") }

// contenu partageable : uniquement ce qui vient de Modrinth / CurseForge (les mods locaux restent chez toi)
pub fn manifest(dir: &Path) -> Value {
    let conf = read(dir);
    let m = meta(dir);
    let mut mods = vec![];
    for d in DIRS {
        let mut files: Vec<String> = fs::read_dir(dir.join(d)).into_iter().flatten().flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        files.sort();
        for f in files {
            if f.ends_with(".disabled") { continue; }
            let key = format!("{d}/{f}");
            let e = &m[key.as_str()];
            if e["url"].is_string() {
                mods.push(json!({"dir": d, "file": f, "id": e["id"], "src": e["src"], "title": e["title"], "url": e["url"]}));
            }
        }
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    json!({"v": 1, "name": name, "version": conf["version"], "loader": conf["loader"], "mods": mods})
}

fn fingerprint(m: &Value) -> String { hash(&m.to_string()) }

pub fn share_start(dir: &Path) -> Res<String> {
    let conf = read(dir);
    if conf.is_null() { return Err("profil invalide".into()); }
    if let Some(c) = conf["share"]["code"].as_str() { return Ok(c.to_string()); }
    let mut m = manifest(dir);
    let hash = fingerprint(&m);
    let rev = now_ms();
    m["rev"] = json!(rev);
    let id = blob_post(&m)?;
    let code = code_of(&id);
    let c2 = code.clone();
    update(dir, move |c| c["share"] = json!({"code": c2, "role": "owner", "rev": rev, "hash": hash}))?;
    Ok(code)
}

// envoie les changements du propriétaire ; true si quelque chose a été publié
pub fn push_if_changed(dir: &Path) -> Res<bool> {
    let conf = read(dir);
    let s = &conf["share"];
    if s["role"] != "owner" { return Ok(false); }
    let id = code_to_id(text(s, "code"))?;
    let m = manifest(dir);
    let h = fingerprint(&m);
    if h == text(s, "hash") { return Ok(false); }
    let rev = now_ms();
    let mut body = m;
    body["rev"] = json!(rev);
    blob_put(&id, &body)?;
    update(dir, move |c| { c["share"]["rev"] = json!(rev); c["share"]["hash"] = json!(h); })?;
    Ok(true)
}

pub fn unshare(dir: &Path) -> Res<()> {
    update(dir, |c| { if let Some(o) = c.as_object_mut() { o.remove("share"); } })
}

fn safe_file(f: &str) -> bool {
    let p = Path::new(f);
    p.file_name().is_some_and(|n| n == p.as_os_str()) && (f.ends_with(".jar") || f.ends_with(".zip")) && !f.contains("..")
}

fn safe_url(u: &str) -> bool {
    u.strip_prefix("https://").and_then(|r| r.split('/').next()).is_some_and(|h| HOSTS.contains(&h))
}

// aligne le profil reçu sur le manifeste : télécharge ce qui manque, retire ce que le propriétaire a retiré
fn apply(dir: &Path, m: &Value) -> Res<()> {
    let conf = read(dir);
    let old: Vec<String> = conf["share"]["managed"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let (mut keep, mut ok) = (vec![], true);
    for e in m["mods"].as_array().into_iter().flatten() {
        let (d, f, url) = (text(e, "dir"), text(e, "file"), text(e, "url"));
        if !DIRS.contains(&d) || !safe_file(f) || !safe_url(url) { continue; }
        let dest = dir.join(d).join(f);
        if !dest.exists() && !dir.join(d).join(format!("{f}.disabled")).exists() {
            fs::create_dir_all(dir.join(d))?;
            if download(url, &dest).is_err() { ok = false; continue; }
        }
        let key = format!("{d}/{f}");
        let _ = meta_set(dir, &key, json!({"id": e["id"], "src": e["src"], "title": e["title"], "url": url}));
        keep.push(key);
    }
    for key in old.iter().filter(|k| !keep.contains(k) && !k.contains("..")) {
        let p = dir.join(key);
        let _ = fs::remove_file(&p);
        let _ = fs::remove_file(format!("{}.disabled", p.display()));
        meta_remove(dir, key);
    }
    let (version, loader, rev) = (m["version"].clone(), m["loader"].clone(), m["rev"].clone());
    update(dir, move |c| {
        c["version"] = version;
        c["loader"] = loader;
        c["share"]["managed"] = json!(keep);
        if ok { c["share"]["rev"] = rev; }
        c["share"]["synced"] = json!(now());
    })?;
    if ok { Ok(()) } else { Err("certains mods n'ont pas pu être téléchargés".into()) }
}

// récupère les changements d'un profil reçu ; true si le profil a changé
pub fn pull(dir: &Path) -> Res<bool> {
    let conf = read(dir);
    let s = &conf["share"];
    if s["role"] != "member" { return Ok(false); }
    let m = blob_get(&code_to_id(text(s, "code"))?)?;
    if m["rev"] == s["rev"] { return Ok(false); }
    apply(dir, &m)?;
    Ok(true)
}

// rejoint un profil à partir de son code ; renvoie le nom du profil créé
pub fn join(code: &str) -> Res<String> {
    let id = code_to_id(code)?;
    let code = code_of(&id);
    if profiles().iter().any(|p| p.conf["share"]["code"] == code.as_str()) { return Err("tu as déjà ce profil".into()); }
    let m = blob_get(&id)?;
    if m["v"] != 1 { return Err("ce code ne correspond pas à un profil Roxy".into()); }
    let clean: String = text(&m, "name").chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let base = if clean.trim().is_empty() { "Profil reçu".to_string() } else { clean.trim().to_string() };
    let mut dir = Path::new("instances").join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = Path::new("instances").join(format!("{base} {n}"));
        n += 1;
    }
    fs::create_dir_all(dir.join("mods"))?;
    write(&dir, &json!({"version": m["version"], "loader": m["loader"], "image": "", "created": now(),
        "share": {"code": code, "role": "member", "rev": 0, "managed": []}}))?;
    if let Err(e) = apply(&dir, &m) { return Err(format!("profil créé mais incomplet : {e}").into()); }
    Ok(dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(base))
}
