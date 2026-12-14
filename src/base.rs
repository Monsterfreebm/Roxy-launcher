use eframe::egui;
use serde_json::{json, Value};
use std::{error::Error, fs, io::{BufRead, BufReader, Read}, path::Path, sync::mpsc::Sender, thread};

pub type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub enum Msg {
    Status(String),
    Code(String),
    Account(String),
    Console(String),
    Results(String, Vec<Hit>),
    Done,
    Toast(String),
}

#[derive(Clone)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub desc: String,
    pub author: String,
    pub downloads: u64,
    pub icon: String,
}

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().user_agent("roxy-launcher/0.1").build()
}

pub fn get_json(url: &str, query: &[(&str, &str)]) -> Res<Value> {
    let mut r = agent().get(url);
    for (k, v) in query {
        r = r.query(k, v);
    }
    Ok(r.call()?.into_json()?)
}

pub fn download(url: &str, dest: &Path) -> Res<()> {
    let tmp = dest.with_extension("part");
    let mut reader = agent().get(url).call()?.into_reader();
    std::io::copy(&mut reader, &mut fs::File::create(&tmp)?)?;
    fs::rename(tmp, dest)?;
    Ok(())
}

pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

pub fn create_server(dir: &Path, version: &str, fabric: bool, ram: u32) -> Res<()> {
    if dir.join("server.jar").exists() {
        return Err("ce serveur existe déjà".into());
    }
    let url = if fabric {
        let stable = |kind: &str| -> Res<String> {
            let v = get_json(&format!("https://meta.fabricmc.net/v2/versions/{kind}"), &[])?;
            let e = v.as_array().and_then(|a| a.iter().find(|e| e["stable"] == true)).ok_or("Fabric introuvable")?;
            Ok(text(e, "version").to_string())
        };
        format!(
            "https://meta.fabricmc.net/v2/versions/loader/{version}/{}/{}/server/jar",
            stable("loader")?,
            stable("installer")?
        )
    } else {
        let m = get_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json", &[])?;
        let e = m["versions"]
            .as_array()
            .and_then(|a| a.iter().find(|e| e["id"] == version))
            .ok_or("version inconnue")?;
        let d = get_json(text(e, "url"), &[])?;
        text(&d["downloads"]["server"], "url").to_string()
    };
    fs::create_dir_all(dir)?;
    download(&url, &dir.join("server.jar"))?;
    fs::write(dir.join("eula.txt"), "eula=true\n")?;
    fs::write(dir.join("launcher.json"), json!({"version": version, "fabric": fabric, "ram": ram}).to_string())?;
    Ok(())
}

pub fn pipe(r: impl Read + Send + 'static, tx: Sender<Msg>, ctx: egui::Context) {
    thread::spawn(move || {
        for line in BufReader::new(r).split(b'\n').map_while(Result::ok) {
            let _ = tx.send(Msg::Console(String::from_utf8_lossy(&line).trim_end().to_string()));
            ctx.request_repaint();
        }
    });
}


// évite l'ouverture d'une fenêtre console pour les processus lancés (Windows)
pub fn hide(c: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}
