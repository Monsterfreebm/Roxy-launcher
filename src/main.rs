#![windows_subsystem = "windows"]
mod base;
mod mods;
mod launch;
mod share;
mod profile;
mod ui;
mod pages;
mod pages2;
use crate::base::*;
use crate::profile::{self as pf, Profile};
use crate::ui::{self as u, ic};
use eframe::egui::{self, vec2, Color32, RichText, ViewportCommand as Vc};
use mods::*;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, fs, io::Write, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, mpsc::{channel, Receiver, Sender}, Arc}, thread};

#[derive(PartialEq, Clone, Copy)]
enum Page { Home, Profiles, Profile, Discover, Servers, Skins, NewProfile, NewServer, Settings }

const NAV: [(Page, char, &str); 5] = [
    (Page::Home, ic::HOUSE, "Accueil"), (Page::Profiles, ic::BOOKS, "Profils"), (Page::Discover, ic::SEARCH, "Découvrir"),
    (Page::Servers, ic::SERVER, "Serveurs"), (Page::Skins, ic::SHIRT, "Skins"),
];

const DISCORD: &str = "https://discord.gg/J4ZBWHVNH";

// fichier d'un profil (mod, resource pack, shader) affiché avec son image
#[derive(Clone)]
#[allow(dead_code)]
struct Entry { file: String, base: String, on: bool, title: String, icon: String, icon_url: String, path: PathBuf, size: u64, local: bool }

struct App {
    page: Page, changed: f64,
    tx: Sender<Msg>, rx: Receiver<Msg>, status: String, busy: usize, toast: Option<(String, f64)>,
    cfg: Value, filter: Filter, query: String, local: String, target: Option<PathBuf>,
    results: Vec<Hit>, opened: PathBuf, search_lib: String, sort_prof: usize, skin_input: String,
    sized: bool, promo: bool, alert: String, skin: Option<PathBuf>, slim: bool,
    code: String, account: String, join_open: bool, join_code: String,
    last: String, confirm: Option<PathBuf>, ctab: usize,
    name: String, version: String, loader: String, image: String, fabric: bool, ram: u32, eula: bool,
    selected: Option<String>, props: String, command: String, console: Vec<String>,
    running: Option<(String, Child)>,
    textures: HashMap<String, Option<egui::TextureHandle>>, logo: Option<egui::TextureHandle>,
    profs: Vec<Profile>, profs_t: f64, scan: (PathBuf, f64, Vec<Entry>), icon_req: HashSet<String>,
    push_t: f64, pull_t: f64, syncing: Arc<AtomicBool>,
}

fn list(root: &str) -> Vec<(String, PathBuf, Value)> {
    let mut v: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten()
        .filter(|e| e.path().join("launcher.json").exists())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path(), pf::read(&e.path())))
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn minecraft() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join(".minecraft")
}

fn icon_path(curse: bool, id: &str) -> String {
    format!("cache/{}-{id}", if curse { "cf" } else { "mr" })
}

fn short(n: u64) -> String {
    match n {
        1_000_000.. => format!("{:.1} M", n as f64 / 1e6),
        1_000.. => format!("{:.1} k", n as f64 / 1e3),
        _ => n.to_string(),
    }
}

fn size_str(n: u64) -> String {
    match n {
        1_048_576.. => format!("{:.1} Mo", n as f64 / 1_048_576.0),
        _ => format!("{} Ko", n / 1024),
    }
}

fn browse(url: &str) {
    let _ = Command::new("explorer").arg(url).spawn();
}

fn open(dir: &Path) {
    let _ = Command::new("explorer").arg(dir).spawn();
}

fn nav_of(p: Page) -> Page {
    match p {
        Page::Profile | Page::NewProfile => Page::Profiles,
        Page::NewServer => Page::Servers,
        other => other,
    }
}

impl App {
    fn new() -> Self {
        let (tx, rx) = channel();
        let cfg: Value = fs::read_to_string("settings.json").ok().and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({"claude": false, "scale": 1.0, "round": 10.0, "anim": true, "key": "", "autosync": true, "interval": 120}));
        Self {
            page: Page::Home, changed: 0.0, tx, rx, status: String::new(), busy: 0, toast: None, cfg,
            filter: Filter {
                curse: false, version: "26.3".into(), loader: "fabric".into(), sort: 1, key: String::new(), kind: 0, page: 0,
                cats: vec![], env: 0, open: false, min_dl: 0, limit: 1, author: String::new(), hide_installed: false,
            },
            query: String::new(), local: String::new(), target: None, results: vec![], opened: PathBuf::new(), search_lib: String::new(), sort_prof: 0,
            skin_input: String::new(), sized: false, promo: true, alert: String::new(), skin: None, slim: false,
            code: String::new(), account: launch::account_name(), join_open: false, join_code: String::new(),
            last: String::new(), confirm: None, ctab: 0,
            name: String::new(), version: "26.3".into(), loader: "fabric".into(), image: String::new(), fabric: true, ram: 4, eula: false,
            selected: None, props: String::new(), command: String::new(), console: vec![], running: None,
            textures: HashMap::new(), logo: None,
            profs: vec![], profs_t: -100.0, scan: (PathBuf::new(), -100.0, vec![]), icon_req: HashSet::new(),
            push_t: 0.0, pull_t: -1.0e9, syncing: Arc::new(AtomicBool::new(false)),
        }
    }

    fn go(&mut self, ctx: &egui::Context, p: Page) {
        if self.page != p { self.page = p; self.changed = ctx.input(|i| i.time); self.scan.1 = -100.0; }
    }

    // fondu d'apparition échelonné des éléments d'une page
    fn appear(&self, ctx: &egui::Context, i: usize) -> f32 {
        if self.cfg["anim"] != true { return 1.0; }
        let delay = 0.035 * (i as f64).min(14.0);
        let t = ((ctx.input(|x| x.time) - self.changed - delay) / 0.26).clamp(0.0, 1.0) as f32;
        if t < 1.0 { ctx.request_repaint(); }
        t * t * (3.0 - 2.0 * t)
    }

    fn theme(&self, ctx: &egui::Context) {
        let claude = self.cfg["claude"] == true;
        let c = Color32::from_rgb;
        let (mut v, bg, panel, fg, accent) = if claude {
            (egui::Visuals::light(), c(250, 249, 245), c(240, 238, 230), c(20, 20, 19), c(217, 119, 87))
        } else {
            (egui::Visuals::dark(), c(13, 13, 17), c(23, 23, 30), c(232, 232, 240), c(139, 108, 246))
        };
        let (bg, panel, accent) = match text(&self.cfg, "preset") {
            _ if claude => (bg, panel, accent),
            "ocean" => (c(8, 20, 32), c(14, 34, 52), c(34, 160, 200)),
            "foret" => (c(12, 22, 16), c(22, 38, 28), c(72, 170, 98)),
            "discord" => (c(30, 31, 34), c(43, 45, 49), c(88, 101, 242)),
            "rose" => (c(24, 12, 20), c(40, 20, 34), c(236, 72, 153)),
            _ => (bg, panel, accent),
        };
        let accent = serde_json::from_value::<[u8; 3]>(self.cfg["accent"].clone()).map_or(accent, |a| c(a[0], a[1], a[2]));
        v.panel_fill = bg;
        v.window_fill = panel;
        v.faint_bg_color = panel;
        v.extreme_bg_color = if claude { Color32::WHITE } else { c(12, 13, 15) };
        v.override_text_color = Some(fg);
        v.selection.bg_fill = accent.gamma_multiply(0.45);
        v.hyperlink_color = accent;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, accent);
        let r = egui::Rounding::same(self.cfg["round"].as_f64().unwrap_or(10.0) as f32);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.rounding = r;
        }
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.button_padding = egui::vec2(12.0, 6.0);
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.animation_time = if self.cfg["anim"] == true { 0.18 } else { 0.0 };
        });
    }

    fn refresh_profs(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if now - self.profs_t > 1.5 {
            self.profs = pf::profiles();
            self.profs_t = now;
        }
    }

    // profils triés du plus récemment utilisé au plus ancien
    fn recent(&self) -> Vec<Profile> {
        let mut v = self.profs.clone();
        v.sort_by(|a, b| b.last.cmp(&a.last).then(b.created.cmp(&a.created)).then(a.name.cmp(&b.name)));
        v
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        if self.logo.is_none() {
            if let Ok(i) = image::load_from_memory(include_bytes!("../assets/icon.png")) {
                let i = i.to_rgba8();
                let ci = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
                self.logo = Some(ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR));
            }
        }
        let narrow = ctx.screen_rect().width() < 900.0;
        let w = ctx.animate_value_with_time(egui::Id::new("sidebar_w"), if narrow { 72.0 } else { 232.0 }, 0.2);
        let collapsed = w < 150.0;
        let panel = ctx.style().visuals.faint_bg_color;
        let current = nav_of(self.page);
        egui::SidePanel::left("nav").exact_width(w).resizable(false)
            .frame(egui::Frame::none().fill(panel).inner_margin(egui::Margin::symmetric(12.0, 14.0))).show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if let Some(t) = &self.logo { ui.add(egui::Image::new((t.id(), vec2(38.0, 38.0)))); }
                        if !collapsed { ui.label(RichText::new("Roxy Launcher").size(18.0).strong()); }
                    });
                    ui.add_space(16.0);
                    for (p, icon, label) in NAV {
                        if u::nav_item(ui, icon, label, current == p, collapsed).clicked() { self.go(ctx, p); }
                    }
                });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if u::nav_item(ui, ic::GEAR, "Paramètres", self.page == Page::Settings, collapsed).clicked() { self.go(ctx, Page::Settings); }
                    if u::nav_item(ui, ic::DISCORD, "Discord", false, collapsed).clicked() { browse(DISCORD); }
                    let who = if self.account.is_empty() { "Se connecter".to_string() } else { self.account.clone() };
                    if u::nav_item(ui, ic::USER, &who, false, collapsed).clicked() { self.go(ctx, Page::Settings); }
                    ui.separator();
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.busy > 0 { ui.spinner(); }
                ui.weak(&self.status);
            });
        });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        let Some((msg, t0)) = self.toast.clone() else { return };
        let age = ctx.input(|i| i.time) - t0;
        if age > 3.6 { self.toast = None; return; }
        let a = ((age / 0.25).min(1.0).min((3.6 - age) / 0.4)).clamp(0.0, 1.0) as f32;
        let (panel, accent) = (ctx.style().visuals.window_fill, ctx.style().visuals.hyperlink_color);
        egui::Area::new("toast".into()).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -44.0 + 16.0 * (1.0 - a)]).show(ctx, |ui| {
            ui.set_opacity(a);
            egui::Frame::none().fill(panel).stroke(egui::Stroke::new(1.0_f32, accent)).inner_margin(12.0).rounding(10.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(u::icon_text(ic::CHECK, 18.0, accent));
                    ui.label(msg);
                });
            });
        });
        ctx.request_repaint();
    }

    fn play(&mut self, ctx: &egui::Context, dir: PathBuf) {
        let c = &self.cfg;
        let o = launch::Opts {
            java: c["java"].as_str().filter(|j| !j.is_empty()).unwrap_or("java").to_string(),
            ram: c["ram"].as_u64().unwrap_or(4), client: text(c, "client").to_string(), jvm: text(c, "jvm").to_string(),
            width: c["gw"].as_u64().unwrap_or(0) as u32, height: c["gh"].as_u64().unwrap_or(0) as u32, fullscreen: c["full"] == true,
        };
        if c["minimize"] == true { ctx.send_viewport_cmd(Vc::Minimized(true)); }
        self.task(ctx, "Préparation du jeu", move |tx| {
            let _ = pf::pull(&dir); // dernière version du profil partagé avant de jouer
            launch::launch(&dir, &o, tx)
        });
    }

    fn task(&mut self, ctx: &egui::Context, label: &str, f: impl FnOnce(&Sender<Msg>) -> Res<()> + Send + 'static) {
        self.status = format!("{label}…");
        self.busy += 1;
        let (tx, ctx, label) = (self.tx.clone(), ctx.clone(), label.to_string());
        thread::spawn(move || {
            match f(&tx) {
                Ok(()) => {
                    let _ = tx.send(Msg::Status(format!("{label} : terminé")));
                    let _ = tx.send(Msg::Toast(format!("{label} terminé")));
                }
                Err(e) => { let _ = tx.send(Msg::Status(format!("Erreur : {e}"))); }
            }
            let _ = tx.send(Msg::Done);
            ctx.request_repaint();
        });
    }

    fn picture(&mut self, ui: &mut egui::Ui, path: &str, size: f32) {
        let ctx = ui.ctx().clone();
        if !self.textures.contains_key(path) && Path::new(path).is_file() {
            let load = || {
                let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?.thumbnail(256, 256).to_rgba8();
                let dim = [img.width() as usize, img.height() as usize];
                Some(ctx.load_texture(path, egui::ColorImage::from_rgba_unmultiplied(dim, &img), Default::default()))
            };
            self.textures.insert(path.to_string(), load());
        }
        match self.textures.get(path).and_then(|t| t.as_ref()) {
            Some(t) => { ui.add(egui::Image::new(t).fit_to_exact_size(vec2(size, size)).rounding(8.0)); }
            None => u::placeholder(ui, size, ic::CUBE),
        }
    }

    // Synchronisation des profils partagés : le propriétaire publie ses changements, les autres les récupèrent
    fn sync_tick(&mut self, ctx: &egui::Context) {
        if self.cfg["autosync"] == false || self.syncing.load(Ordering::SeqCst) { return; }
        let now = ctx.input(|i| i.time);
        let interval = self.cfg["interval"].as_f64().unwrap_or(120.0).max(20.0);
        let owners: Vec<PathBuf> = if now - self.push_t > 3.0 {
            self.push_t = now;
            self.profs.iter().filter(|p| p.conf["share"]["role"] == "owner").map(|p| p.dir.clone()).collect()
        } else { vec![] };
        let members: Vec<(String, PathBuf)> = if now - self.pull_t > interval {
            self.pull_t = now;
            self.profs.iter().filter(|p| p.conf["share"]["role"] == "member").map(|p| (p.name.clone(), p.dir.clone())).collect()
        } else { vec![] };
        if owners.is_empty() && members.is_empty() { return; }
        let (flag, tx, c) = (self.syncing.clone(), self.tx.clone(), ctx.clone());
        flag.store(true, Ordering::SeqCst);
        thread::spawn(move || {
            let pushed = owners.iter().filter(|d| matches!(pf::push_if_changed(d), Ok(true))).count();
            if pushed > 0 { let _ = tx.send(Msg::Toast("Profil partagé mis à jour".into())); }
            for (name, dir) in members {
                if matches!(pf::pull(&dir), Ok(true)) { let _ = tx.send(Msg::Toast(format!("Profil « {name} » synchronisé"))); }
            }
            flag.store(false, Ordering::SeqCst);
            let _ = tx.send(Msg::Done);
            c.request_repaint();
        });
    }

    // Glisser-déposer de mods locaux dans le profil ouvert
    fn drops(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) && self.page == Page::Profile {
            let accent = ctx.style().visuals.hyperlink_color;
            let r = ctx.screen_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop_overlay")));
            p.rect_filled(r, 0.0, Color32::from_black_alpha(175));
            p.text(r.center() - vec2(0.0, 26.0), egui::Align2::CENTER_CENTER, ic::UPLOAD.to_string(), u::icon_font(60.0), accent);
            p.text(r.center() + vec2(0.0, 36.0), egui::Align2::CENTER_CENTER, "Dépose tes mods ici", egui::FontId::proportional(24.0), Color32::WHITE);
        }
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if files.is_empty() { return; }
        if self.page != Page::Profile {
            self.toast = Some(("Ouvre un profil pour y déposer des mods".into(), now));
            return;
        }
        let mut n = 0;
        for f in files {
            let Some(path) = f.path else { continue };
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let lower = name.to_lowercase();
            let sub = if lower.ends_with(".jar") { "mods" } else if lower.ends_with(".zip") { if self.ctab == 2 { "shaderpacks" } else { "resourcepacks" } } else { continue };
            let dir = self.opened.join(sub);
            match fs::create_dir_all(&dir).and_then(|_| fs::copy(&path, dir.join(&name))) {
                Ok(_) => n += 1,
                Err(e) => self.alert = format!("Erreur : {e}"),
            }
        }
        if n > 0 {
            self.toast = Some((format!("{n} fichier(s) ajouté(s) au profil"), now));
            self.scan.1 = -100.0;
        }
    }

    fn background(&mut self, ui: &mut egui::Ui) {
        let path = text(&self.cfg, "bg").to_string();
        if path.is_empty() { return; }
        let ctx = ui.ctx().clone();
        let tex = self.textures.entry(format!("bg:{path}")).or_insert_with(|| {
            let img = image::open(&path).ok()?.thumbnail(1920, 1920).to_rgba8();
            let dim = [img.width() as usize, img.height() as usize];
            Some(ctx.load_texture(&path, egui::ColorImage::from_rgba_unmultiplied(dim, &img), Default::default()))
        });
        if let Some(t) = tex {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            let alpha = (self.cfg["bgop"].as_f64().unwrap_or(0.24).clamp(0.0, 1.0) * 255.0) as u8;
            ui.painter().image(t.id(), ui.max_rect(), uv, Color32::from_white_alpha(alpha));
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(m) = self.rx.try_recv() {
            let now = ctx.input(|i| i.time);
            match m {
                Msg::Status(s) => {
                    if s.starts_with("Erreur") { self.alert = s.clone(); }
                    if s == "Jeu lancé" { self.toast = Some(("Bon jeu !".into(), now)); }
                    self.status = s;
                }
                Msg::Toast(t) => self.toast = Some((t, now)),
                Msg::Done => { self.busy = self.busy.saturating_sub(1); self.profs_t = -100.0; self.scan.1 = -100.0; }
                Msg::Code(c) => { ctx.output_mut(|o| o.copied_text = c.clone()); self.code = c; }
                Msg::Account(a) => { self.account = a; self.code.clear(); }
                Msg::Results(k, r) => if k == self.last { self.results = r },
                Msg::Console(l) => { self.console.push(l); if self.console.len() > 500 { self.console.remove(0); } }
            }
        }
        if let Some((_, child)) = &mut self.running {
            if matches!(child.try_wait(), Ok(Some(_))) { self.running = None; self.status = "Serveur arrêté".into(); }
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        // fenêtre à 70 % de l'écran, centrée, au premier affichage
        if !self.sized {
            if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
                ctx.send_viewport_cmd(Vc::InnerSize(screen * 0.7));
                ctx.send_viewport_cmd(Vc::OuterPosition((screen * 0.15).to_pos2()));
                self.sized = true;
            }
        }
        self.theme(ctx);
        self.refresh_profs(ctx);
        self.sync_tick(ctx);
        self.drops(ctx);
        // appliqué au relâchement, sinon le curseur saute pendant le réglage
        if !ctx.input(|i| i.pointer.any_down()) { ctx.set_zoom_factor(self.cfg["scale"].as_f64().unwrap_or(1.0) as f32); }
        self.sidebar(ctx);
        self.status_bar(ctx);
        if self.page == Page::Discover {
            egui::SidePanel::right("filters").resizable(false).exact_width(250.0).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.filters(ui));
            });
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            self.background(ui);
            let t = ((ctx.input(|i| i.time) - self.changed) / 0.2).clamp(0.0, 1.0) as f32;
            if self.cfg["anim"] == true && t < 1.0 {
                ui.add_space((1.0 - t) * 12.0);
                ctx.request_repaint();
            }
            egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink(false).show(ui, |ui| {
                ui.add_space(4.0);
                match self.page {
                    Page::Home => self.home_page(ui),
                    Page::Profiles => self.profiles_page(ui),
                    Page::Profile => self.profile_page(ui),
                    Page::Discover => self.discover_page(ui),
                    Page::Servers => self.servers_page(ui),
                    Page::Skins => self.skins_page(ui),
                    Page::NewProfile => self.new_page(ui, false),
                    Page::NewServer => self.new_page(ui, true),
                    Page::Settings => self.settings_page(ui),
                }
            });
        });
        self.popups(ctx);
        self.toasts(ctx);
    }
}

// Arrêt propre du serveur à la fermeture (sauvegarde du monde)
impl Drop for App {
    fn drop(&mut self) {
        self.send("stop");
        if let Some((_, child)) = &mut self.running { let _ = child.wait(); }
    }
}

fn main() -> eframe::Result<()> {
    let icon = image::load_from_memory(include_bytes!("../assets/icon.png")).ok().map(|i| { let i = i.to_rgba8(); egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() } });
    let mut viewport = egui::ViewportBuilder::default().with_title("Roxy Launcher").with_inner_size([1180.0, 760.0])
        .with_min_inner_size([640.0, 460.0]).with_drag_and_drop(true);
    if let Some(i) = icon { viewport = viewport.with_icon(std::sync::Arc::new(i)); }
    eframe::run_native("Roxy Launcher", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(|cc| {
        u::setup_fonts(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        // image du serveur Discord ; sans réseau on garde l'icône par défaut
        thread::spawn(move || { if share::discord_icon(DISCORD).is_ok() { ctx.request_repaint(); } });
        Ok(Box::new(App::new()))
    }))
}
