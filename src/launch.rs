use crate::base::*;
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::Path, process::{Command, Stdio}, sync::mpsc::Sender, thread, time::Duration};

pub struct Session { pub name: String, uuid: String, token: String }

pub fn account_name() -> String {
    fs::read_to_string("account.json").ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map_or(String::new(), |v| text(&v, "name").into())
}

// ID d'application par défaut (laisse vide : l'ID se saisit dans Réglages)
const DEFAULT_CLIENT: &str = "";
const MS: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";

fn form(url: &str, data: &[(&str, &str)]) -> Res<Value> {
    // Microsoft répond en 400 tant que la connexion est en attente : on lit quand même le corps
    match agent().post(url).send_form(data) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => Ok(r.into_json()?),
        Err(e) => Err(e.into()),
    }
}

fn post(url: &str, body: Value) -> Res<Value> {
    Ok(agent().post(url).send_json(body)?.into_json()?)
}

// Jeton Microsoft -> Xbox -> XSTS -> Minecraft
fn finish(ms: &Value) -> Res<Session> {
    let xbl = post("https://user.auth.xboxlive.com/user/authenticate", json!({
        "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={}", text(ms, "access_token"))},
        "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"}))?;
    let xsts = post("https://xsts.auth.xboxlive.com/xsts/authorize", json!({
        "Properties": {"SandboxId": "RETAIL", "UserTokens": [text(&xbl, "Token")]},
        "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"}))?;
    let identity = format!("XBL3.0 x={};{}", text(&xsts["DisplayClaims"]["xui"][0], "uhs"), text(&xsts, "Token"));
    let mc = post("https://api.minecraftservices.com/authentication/login_with_xbox", json!({"identityToken": identity}))
        .map_err(|e| format!("Minecraft refuse la connexion (ID d'application non approuvé par Mojang ?) : {e}"))?;
    let token = text(&mc, "access_token").to_string();
    let profile: Value = agent().get("https://api.minecraftservices.com/minecraft/profile")
        .set("Authorization", &format!("Bearer {token}")).call()
        .map_err(|_| "ce compte ne possède pas Minecraft Java")?.into_json()?;
    let s = Session { name: text(&profile, "name").into(), uuid: text(&profile, "id").into(), token };
    fs::write("account.json", json!({"name": s.name, "refresh": text(ms, "refresh_token")}).to_string())?;
    Ok(s)
}

pub fn login(client: &str, tx: &Sender<Msg>) -> Res<()> {
    let client = if client.trim().is_empty() { DEFAULT_CLIENT } else { client.trim() };
    if client.is_empty() { return Err("renseigne l'ID d'application dans Réglages".into()); }
    let d = form(&format!("{MS}/devicecode"), &[("client_id", client), ("scope", "XboxLive.signin offline_access")])?;
    let code = d["user_code"].as_str().ok_or_else(|| text(&d, "error_description").to_string())?;
    tx.send(Msg::Code(code.into()))?;
    let _ = Command::new("explorer").arg(text(&d, "verification_uri")).spawn();
    let wait = d["interval"].as_u64().unwrap_or(5);
    for _ in 0..d["expires_in"].as_u64().unwrap_or(900) / wait {
        thread::sleep(Duration::from_secs(wait));
        let t = form(&format!("{MS}/token"), &[("client_id", client), ("device_code", text(&d, "device_code")),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")])?;
        if t["access_token"].is_string() {
            tx.send(Msg::Account(finish(&t)?.name))?;
            return Ok(());
        }
        if t["error"] != "authorization_pending" { return Err(text(&t, "error_description").into()); }
    }
    Err("code expiré".into())
}

fn session(client: &str) -> Res<Session> {
    let client = if client.trim().is_empty() { DEFAULT_CLIENT } else { client.trim() };
    let a: Value = serde_json::from_str(&fs::read_to_string("account.json").map_err(|_| "connecte ton compte Minecraft dans Réglages")?)?;
    let t = form(&format!("{MS}/token"), &[("client_id", client), ("refresh_token", text(&a, "refresh")),
        ("grant_type", "refresh_token"), ("scope", "XboxLive.signin offline_access")])?;
    if !t["access_token"].is_string() { return Err("session expirée, reconnecte-toi".into()); }
    finish(&t)
}

fn fetch(url: &str, path: &Path) -> Res<()> {
    if path.is_file() { return Ok(()); }
    if let Some(p) = path.parent() { fs::create_dir_all(p)?; }
    download(url, path)
}

fn allowed(v: &Value) -> bool {
    let Some(rules) = v["rules"].as_array() else { return true };
    let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
    let mut ok = false;
    for r in rules {
        let matches = r["features"].is_null() && r["os"]["name"].as_str().map_or(true, |n| n == os)
            && r["os"]["arch"].as_str().map_or(true, |a| a != "x86" || cfg!(target_arch = "x86"));
        if matches { ok = r["action"] == "allow"; }
    }
    ok
}

fn arguments(list: &Value, out: &mut Vec<String>) {
    for a in list.as_array().into_iter().flatten() {
        if let Some(s) = a.as_str() {
            out.push(s.into());
        } else if allowed(a) {
            match &a["value"] {
                Value::String(s) => out.push(s.clone()),
                v => out.extend(v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from))),
            }
        }
    }
}

pub struct Opts { pub java: String, pub ram: u64, pub client: String, pub jvm: String, pub width: u32, pub height: u32, pub fullscreen: bool }

pub fn launch(game: &Path, o: &Opts, tx: &Sender<Msg>) -> Res<()> {
    let conf: Value = serde_json::from_str(&fs::read_to_string(game.join("launcher.json"))?)?;
    let (version, loader) = (text(&conf, "version"), text(&conf, "loader"));
    if loader != "fabric" && loader != "vanilla" { return Err("seuls Fabric et Vanilla peuvent être lancés pour l'instant".into()); }
    let s = session(&o.client)?;
    let cwd = std::env::current_dir()?;
    let (data, game) = (cwd.join("data"), cwd.join(game));
    let manifest = get_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json", &[])?;
    let entry = manifest["versions"].as_array().and_then(|a| a.iter().find(|e| e["id"] == version)).ok_or("version inconnue")?;
    let v = get_json(text(entry, "url"), &[])?;

    let libs = data.join("libraries");
    let jar = data.join("versions").join(format!("{version}.jar"));
    fetch(text(&v["downloads"]["client"], "url"), &jar)?;
    let mut cp = vec![];
    for lib in v["libraries"].as_array().into_iter().flatten().filter(|l| allowed(l)) {
        let a = &lib["downloads"]["artifact"];
        if let Some(p) = a["path"].as_str() {
            fetch(text(a, "url"), &libs.join(p))?;
            cp.push(libs.join(p));
        }
    }
    let (mut jvm, mut args) = (vec![format!("-Xmx{}G", o.ram)], vec![]);
    jvm.extend(o.jvm.split_whitespace().map(String::from));
    arguments(&v["arguments"]["jvm"], &mut jvm);
    arguments(&v["arguments"]["game"], &mut args);
    let mut main = text(&v, "mainClass").to_string();

    if loader == "fabric" {
        let l = get_json("https://meta.fabricmc.net/v2/versions/loader", &[])?;
        let l = l.as_array().and_then(|a| a.iter().find(|e| e["stable"] == true)).ok_or("Fabric introuvable")?;
        let p = get_json(&format!("https://meta.fabricmc.net/v2/versions/loader/{version}/{}/profile/json", text(l, "version")), &[])?;
        for lib in p["libraries"].as_array().into_iter().flatten() {
            let parts: Vec<&str> = text(lib, "name").split(':').collect();
            let [group, art, ver] = parts[..] else { continue };
            let path = format!("{}/{art}/{ver}/{art}-{ver}.jar", group.replace('.', "/"));
            fetch(&format!("{}{path}", text(lib, "url")), &libs.join(&path))?;
            cp.push(libs.join(path));
        }
        arguments(&p["arguments"]["jvm"], &mut jvm);
        main = text(&p, "mainClass").into();
    }
    cp.push(jar);

    tx.send(Msg::Status("Téléchargement des ressources…".into()))?;
    let assets = data.join("assets");
    let id = text(&v["assetIndex"], "id");
    let index_path = assets.join("indexes").join(format!("{id}.json"));
    fetch(text(&v["assetIndex"], "url"), &index_path)?;
    let index: Value = serde_json::from_str(&fs::read_to_string(index_path)?)?;
    let hashes: HashSet<&str> = index["objects"].as_object().into_iter().flatten().map(|(_, o)| text(o, "hash")).collect();
    let hashes: Vec<&str> = hashes.into_iter().filter(|h| h.len() > 2).collect();
    thread::scope(|scope| -> Res<()> {
        let jobs: Vec<_> = hashes.chunks(hashes.len() / 8 + 1).map(|chunk| {
            let assets = &assets;
            scope.spawn(move || -> Res<()> {
                for h in chunk {
                    fetch(&format!("https://resources.download.minecraft.net/{}/{h}", &h[..2]), &assets.join("objects").join(&h[..2]).join(h))?;
                }
                Ok(())
            })
        }).collect();
        for j in jobs { j.join().map_err(|_| "téléchargement interrompu")??; }
        Ok(())
    })?;

    let classpath = std::env::join_paths(&cp)?.to_string_lossy().into_owned();
    let natives = data.join("natives").join(version);
    fs::create_dir_all(&natives)?;
    let vars: [(&str, String); 17] = [
        ("auth_player_name", s.name), ("version_name", version.into()), ("game_directory", game.display().to_string()),
        ("assets_root", assets.display().to_string()), ("assets_index_name", id.into()), ("auth_uuid", s.uuid),
        ("auth_access_token", s.token), ("clientid", String::new()), ("auth_xuid", "0".into()), ("user_type", "msa".into()),
        ("version_type", text(&v, "type").into()), ("natives_directory", natives.display().to_string()),
        ("launcher_name", "roxy-launcher".into()), ("launcher_version", "0.5".into()), ("classpath", classpath),
        ("library_directory", libs.display().to_string()), ("classpath_separator", if cfg!(windows) { ";" } else { ":" }.into()),
    ];
    let fill = |a: &String| vars.iter().fold(a.clone(), |a, (k, v)| a.replace(&format!("${{{k}}}"), v));
    let log = fs::File::create(game.join("game.log"))?;
    let mut extra: Vec<String> = vec![];
    if o.fullscreen { extra.push("--fullscreen".into()); } else if o.width > 0 && o.height > 0 {
        extra.extend(["--width".to_string(), o.width.to_string(), "--height".to_string(), o.height.to_string()]);
    }
    crate::profile::record_play(&game, 0);
    let start = std::time::Instant::now();
    let mut child = { let mut c = Command::new(&o.java); hide(&mut c); c }.args(jvm.iter().map(fill)).arg(main).args(args.iter().map(fill)).args(&extra)
        .current_dir(&game).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log)).spawn()
        .map_err(|e| format!("Java introuvable : {e}"))?;
    tx.send(Msg::Status("Jeu lancé".into()))?;
    let status = child.wait()?;
    crate::profile::record_play(&game, start.elapsed().as_secs());
    if !status.success() { return Err("le jeu a planté, voir game.log dans le dossier de l'instance".into()); }
    Ok(())
}

pub fn apply_skin(path: &Path, slim: bool, client: &str) -> Res<()> {
    let s = session(client)?;
    let b = "----roxylauncherskin";
    let variant = if slim { "slim" } else { "classic" };
    let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes();
    body.extend(fs::read(path)?);
    body.extend(format!("\r\n--{b}--\r\n").into_bytes());
    agent().post("https://api.minecraftservices.com/minecraft/profile/skins")
        .set("Authorization", &format!("Bearer {}", s.token))
        .set("Content-Type", &format!("multipart/form-data; boundary={b}"))
        .send_bytes(&body)?;
    Ok(())
}
