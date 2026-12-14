// Accueil, Profils, détail d'un profil (contenu avec images, partage par code), création
use super::*;

fn stat(ui: &mut egui::Ui, appear: f32, icon: char, value: String, label: &str) {
    u::card(ui, appear, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let a = u::accent(ui);
            ui.label(u::icon_text(icon, 30.0, a));
            ui.vertical(|ui| {
                ui.label(RichText::new(value).size(22.0).strong());
                ui.weak(label);
            });
        });
    });
}

fn weak_icon(ui: &egui::Ui, icon: char) -> RichText {
    u::icon_text(icon, 15.0, u::fg(ui).gamma_multiply(0.6))
}

impl App {
    // carte verticale d'un profil (Accueil)
    pub(crate) fn profile_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Profile, appear: f32) {
        u::card(ui, appear, |ui| {
            ui.set_width(220.0);
            ui.vertical(|ui| {
                self.picture(ui, text(&p.conf, "image"), 220.0);
                ui.add_space(4.0);
                ui.label(RichText::new(&p.name).size(16.0).strong());
                ui.horizontal(|ui| {
                    u::pill(ui, text(&p.conf, "loader"));
                    u::pill(ui, text(&p.conf, "version"));
                });
                ui.weak(format!("{} · {}", pf::ago(p.last), pf::dur(p.played)));
                ui.horizontal(|ui| {
                    if u::primary(ui, ic::PLAY, "Jouer") { self.play(ctx, p.dir.clone()); }
                    if u::btn(ui, ic::WRENCH, "Gérer") { self.opened = p.dir.clone(); self.go(ctx, Page::Profile); }
                });
            });
        });
    }

    pub(crate) fn home_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let profs = self.recent();
        let who = if self.account.is_empty() { "joueur".to_string() } else { self.account.clone() };
        let a = self.appear(&ctx, 0);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("Salut, {who}")).size(28.0).strong());
                    ui.weak("Content de te revoir. Prêt à jouer ?");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if u::primary(ui, ic::PLUS, "Nouveau profil") { self.name.clear(); self.image.clear(); self.go(&ctx, Page::NewProfile); }
                    if u::btn(ui, ic::LINK, "Rejoindre avec un code") { self.join_open = true; }
                });
            });
        });
        if let Some(p) = profs.iter().find(|p| p.last > 0) {
            let a = self.appear(&ctx, 1);
            u::card(ui, a, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    self.picture(ui, text(&p.conf, "image"), 96.0);
                    ui.vertical(|ui| {
                        ui.weak("Reprendre");
                        ui.label(RichText::new(&p.name).size(22.0).strong());
                        ui.horizontal(|ui| {
                            u::pill(ui, text(&p.conf, "loader"));
                            u::pill(ui, text(&p.conf, "version"));
                        });
                        ui.weak(format!("{} · {} de jeu", pf::ago(p.last), pf::dur(p.played)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if u::primary(ui, ic::PLAY, "Jouer") { self.play(&ctx, p.dir.clone()); }
                        if u::btn(ui, ic::WRENCH, "Gérer") { self.opened = p.dir.clone(); self.go(&ctx, Page::Profile); }
                    });
                });
            });
        }
        let total: u64 = profs.iter().map(|p| p.played).sum();
        let servers = list("servers").len();
        let skins = fs::read_dir("skins").map_or(0, |d| d.count());
        let a = self.appear(&ctx, 2);
        ui.columns(4, |cols| {
            stat(&mut cols[0], a, ic::BOOKS, profs.len().to_string(), "Profils");
            stat(&mut cols[1], a, ic::CLOCK, pf::dur(total), "Temps de jeu");
            stat(&mut cols[2], a, ic::SERVER, servers.to_string(), "Serveurs");
            stat(&mut cols[3], a, ic::SHIRT, skins.to_string(), "Skins");
        });
        ui.add_space(6.0);
        u::section(ui, ic::HISTORY, "Profils récents");
        if profs.is_empty() {
            let a = self.appear(&ctx, 3);
            u::card(ui, a, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Aucun profil pour l'instant. Crée le tien ou rejoins celui d'un ami avec son code.");
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                for (i, p) in profs.iter().take(6).enumerate() {
                    let a = self.appear(&ctx, 3 + i);
                    self.profile_card(ui, &ctx, p, a);
                }
            });
        }
        let a = self.appear(&ctx, 9);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                self.picture(ui, "cache/discord.png", 48.0);
                ui.vertical(|ui| { ui.strong("Rejoins notre Discord"); ui.weak("discord.gg/J4ZBWHVNH"); });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if u::primary(ui, ic::DISCORD, "Rejoindre") { browse(DISCORD); }
                });
            });
        });
    }

    pub(crate) fn profiles_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            u::title(ui, ic::BOOKS, "Profils");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if u::primary(ui, ic::PLUS, "Nouveau profil") { self.name.clear(); self.image.clear(); self.go(&ctx, Page::NewProfile); }
                if u::btn(ui, ic::LINK, "Rejoindre avec un code") { self.join_open = true; }
            });
        });
        ui.horizontal_wrapped(|ui| {
            u::search_box(ui, &mut self.search_lib, "Chercher un profil", 260.0);
            ui.label("Trier par");
            for (i, l) in ["Dernière utilisation", "Temps joué", "Nom", "Création"].iter().enumerate() {
                if u::chip(ui, l, self.sort_prof == i).clicked() { self.sort_prof = i; }
            }
        });
        let mut profs = self.recent();
        match self.sort_prof {
            1 => profs.sort_by(|a, b| b.played.cmp(&a.played)),
            2 => profs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            3 => profs.sort_by(|a, b| b.created.cmp(&a.created)),
            _ => {}
        }
        let q = self.search_lib.to_lowercase();
        let mut i = 0;
        for p in profs.iter().filter(|p| p.name.to_lowercase().contains(&q)) {
            let a = self.appear(&ctx, i);
            i += 1;
            u::card(ui, a, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    self.picture(ui, text(&p.conf, "image"), 64.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&p.name).size(17.0).strong());
                            u::pill(ui, text(&p.conf, "loader"));
                            u::pill(ui, text(&p.conf, "version"));
                            match text(&p.conf["share"], "role") {
                                "owner" => u::pill(ui, "Partagé"),
                                "member" => u::pill(ui, "Reçu"),
                                _ => {}
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(weak_icon(ui, ic::HISTORY));
                            ui.weak(pf::ago(p.last));
                            ui.add_space(10.0);
                            ui.label(weak_icon(ui, ic::CLOCK));
                            ui.weak(format!("Temps joué : {}", pf::dur(p.played)));
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if u::primary(ui, ic::PLAY, "Jouer") { self.play(&ctx, p.dir.clone()); }
                        if u::btn(ui, ic::WRENCH, "Gérer") { self.opened = p.dir.clone(); self.go(&ctx, Page::Profile); }
                    });
                });
            });
        }
        if profs.is_empty() { ui.weak("Aucun profil. Crée-en un ou rejoins un profil partagé avec son code."); }
        if u::ghost(ui, ic::FOLDER, "Gérer le contenu de .minecraft") { self.opened = minecraft(); self.go(&ctx, Page::Profile); }
    }

    fn share_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, dir: &Path, c: &Value) {
        let role = text(&c["share"], "role").to_string();
        let code = text(&c["share"], "code").to_string();
        let a = self.appear(ctx, 2);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            if role == "owner" || role == "member" {
                let owner = role == "owner";
                u::section(ui, ic::SHARE, if owner { "Profil partagé" } else { "Profil reçu" });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&code).monospace().size(20.0).strong());
                    if u::icon_btn(ui, ic::COPY, "Copier le code", u::Kind::Ghost) {
                        ui.output_mut(|o| o.copied_text = code.clone());
                        self.toast = Some(("Code copié".into(), ctx.input(|i| i.time)));
                    }
                });
                if owner {
                    ui.weak("Tes changements de mods sont envoyés automatiquement à ceux qui ont ce code.");
                } else {
                    ui.weak(format!("Dernière synchronisation : {}. Tes propres mods ne sont jamais supprimés.", pf::ago(c["share"]["synced"].as_u64().unwrap_or(0))));
                }
                ui.horizontal(|ui| {
                    if !owner && u::btn(ui, ic::SYNC, "Synchroniser maintenant") {
                        let d = dir.to_path_buf();
                        self.task(ctx, "Synchronisation", move |_| pf::pull(&d).map(|_| ()));
                    }
                    if u::danger(ui, ic::CLOSE, if owner { "Arrêter le partage" } else { "Quitter ce partage" }) {
                        let _ = pf::unshare(dir);
                        self.profs_t = -100.0;
                    }
                });
            } else {
                u::section(ui, ic::SHARE, "Partager ce profil");
                ui.weak("Crée un code : tes amis rejoignent ton profil et reçoivent tes mises à jour automatiquement.");
                if u::primary(ui, ic::LINK, "Créer un code de partage") {
                    let d = dir.to_path_buf();
                    self.task(ctx, "Création du code", move |_| pf::share_start(&d).map(|_| ()));
                }
            }
        });
    }

    pub(crate) fn profile_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let dir = self.opened.clone();
        let c = pf::read(&dir);
        let is_profile = !c.is_null();
        let name = dir.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        if u::ghost(ui, ic::BACK, "Profils") { self.go(&ctx, Page::Profiles); }
        let a = self.appear(&ctx, 0);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                self.picture(ui, text(&c, "image"), 84.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&name).size(24.0).strong());
                    if is_profile {
                        ui.horizontal(|ui| {
                            u::pill(ui, text(&c, "loader"));
                            u::pill(ui, text(&c, "version"));
                        });
                        ui.weak(format!("Dernière partie : {} · Temps joué : {}", pf::ago(c["last_played"].as_u64().unwrap_or(0)), pf::dur(c["playtime"].as_u64().unwrap_or(0))));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if is_profile && u::primary(ui, ic::PLAY, "Jouer") { self.play(&ctx, dir.clone()); }
                    if u::btn(ui, ic::PLUS, "Ajouter du contenu") {
                        self.filter.kind = [0, 2, 3][self.ctab];
                        self.filter.page = 0;
                        if is_profile {
                            self.filter.version = text(&c, "version").into();
                            if c["loader"] != "vanilla" { self.filter.loader = text(&c, "loader").into(); }
                            self.target = Some(dir.clone());
                        } else {
                            self.target = None;
                        }
                        self.go(&ctx, Page::Discover);
                    }
                    if u::btn(ui, ic::FOLDER, "Dossier") { open(&dir); }
                });
            });
        });
        if is_profile {
            ui.horizontal_wrapped(|ui| {
                if u::btn(ui, ic::UP, "Mettre à jour les mods") {
                    let (d, mut f) = (dir.clone(), self.filter.clone());
                    f.kind = 0;
                    f.version = text(&c, "version").into();
                    f.loader = text(&c, "loader").into();
                    self.task(&ctx, "Mise à jour des mods", move |_| update_all(&d, &f).map(|_| ()));
                }
                if u::btn(ui, ic::FILES, "Dupliquer") {
                    let d = dir.clone();
                    self.task(&ctx, "Copie", move |_| {
                        let mut copy = d.clone().into_os_string();
                        copy.push(" copie");
                        let copy = PathBuf::from(copy);
                        if copy.exists() { return Err("la copie existe déjà".into()); }
                        share::copy_dir(&d, &copy)
                    });
                }
                if u::btn(ui, ic::UPLOAD, "Exporter (.zip)") {
                    if let Some(dest) = rfd::FileDialog::new().set_file_name("profil.zip").save_file() {
                        let d = dir.clone();
                        self.task(&ctx, "Export", move |_| share::export(&d, &dest));
                    }
                }
                let sure = self.confirm.as_ref() == Some(&dir);
                if u::button(ui, Some(ic::TRASH), if sure { "Confirmer la suppression" } else { "Supprimer" }, u::Kind::Danger, true).clicked() {
                    if !sure {
                        self.confirm = Some(dir.clone());
                    } else {
                        if let Err(e) = fs::remove_dir_all(&dir) { self.status = format!("Erreur : {e}"); }
                        self.confirm = None;
                        self.target = None;
                        self.go(&ctx, Page::Profiles);
                    }
                }
            });
            self.share_panel(ui, &ctx, &dir, &c);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (i, (icon, label)) in [(ic::PUZZLE, "Mods"), (ic::IMAGE, "Resource packs"), (ic::SPARKLE, "Shaders")].iter().enumerate() {
                if u::tab(ui, *icon, label, self.ctab == i).clicked() { self.ctab = i; self.scan.1 = -100.0; }
            }
        });
        self.content(ui, &dir, ["mods", "resourcepacks", "shaderpacks"][self.ctab]);
    }

    // liste (avec cache d'une seconde et demie) des fichiers d'un dossier de profil
    fn entries(&mut self, ctx: &egui::Context, root: &Path, sub: &str) -> Vec<Entry> {
        let dir = root.join(sub);
        let now = ctx.input(|i| i.time);
        if self.scan.0 != dir || now - self.scan.1 > 1.5 {
            let meta = pf::meta(root);
            let mut v = vec![];
            for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let file = e.file_name().to_string_lossy().into_owned();
                let base = file.trim_end_matches(".disabled").to_string();
                if !(base.ends_with(".jar") || base.ends_with(".zip")) { continue; }
                let size = e.metadata().map_or(0, |m| m.len());
                let m = &meta[format!("{sub}/{base}").as_str()];
                let (title, icon, icon_url, local) = if m["id"].is_string() {
                    (text(m, "title").to_string(), icon_path(m["src"] == "cf", text(m, "id")), text(m, "icon").to_string(), false)
                } else {
                    let plain = base.trim_end_matches(".jar").trim_end_matches(".zip").to_string();
                    (plain, format!("cache/jar-{}", pf::hash(&format!("{base}{size}"))), String::new(), true)
                };
                let title = if title.is_empty() { base.clone() } else { title };
                v.push(Entry { on: file == base, file, base, title, icon, icon_url, path: e.path(), size, local });
            }
            v.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
            self.scan = (dir, now, v);
        }
        self.scan.2.clone()
    }

    // télécharge ou extrait l'image d'un mod en arrière-plan
    fn want_icon(&mut self, ctx: &egui::Context, e: &Entry) {
        if Path::new(&e.icon).is_file() || self.icon_req.contains(&e.icon) { return; }
        self.icon_req.insert(e.icon.clone());
        let (icon, url, path, local, c) = (e.icon.clone(), e.icon_url.clone(), e.path.clone(), e.local, ctx.clone());
        thread::spawn(move || {
            let _ = fs::create_dir_all("cache");
            let ok = if local { pf::jar_icon(&path, Path::new(&icon)).is_ok() } else if !url.is_empty() { download(&url, Path::new(&icon)).is_ok() } else { false };
            if ok { c.request_repaint(); }
        });
    }

    pub(crate) fn content(&mut self, ui: &mut egui::Ui, root: &Path, sub: &str) {
        let ctx = ui.ctx().clone();
        let dir = root.join(sub);
        ui.horizontal_wrapped(|ui| {
            u::search_box(ui, &mut self.local, "Filtrer le contenu", 260.0);
            if u::btn(ui, ic::PLUS, "Importer des fichiers") {
                for p in rfd::FileDialog::new().add_filter("Contenu", &["jar", "zip"]).pick_files().unwrap_or_default() {
                    let Some(n) = p.file_name() else { continue };
                    if let Err(e) = fs::create_dir_all(&dir).and_then(|_| fs::copy(&p, dir.join(n))) { self.status = format!("Erreur : {e}"); }
                }
                self.scan.1 = -100.0;
            }
        });
        ui.horizontal(|ui| {
            ui.label(weak_icon(ui, ic::UPLOAD));
            ui.weak("Glisse des fichiers .jar ou .zip dans la fenêtre pour les ajouter à ce profil");
        });
        let entries = self.entries(&ctx, root, sub);
        let q = self.local.to_lowercase();
        let mut i = 0;
        for e in entries.iter().filter(|e| e.title.to_lowercase().contains(&q) || e.base.to_lowercase().contains(&q)) {
            self.want_icon(&ctx, e);
            let a = self.appear(&ctx, i + 3);
            i += 1;
            u::card(ui, a, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    self.picture(ui, &e.icon, 46.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&e.title).size(15.0).strong());
                        ui.weak(format!("{} · {}", e.base, size_str(e.size)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if u::icon_btn(ui, ic::TRASH, "Supprimer", u::Kind::Danger) {
                            if let Err(err) = fs::remove_file(&e.path) { self.status = format!("Erreur : {err}"); }
                            pf::meta_remove(root, &format!("{sub}/{}", e.base));
                            self.scan.1 = -100.0;
                        }
                        let mut on = e.on;
                        if u::toggle(ui, &mut on).changed() {
                            let to = dir.join(if on { e.base.clone() } else { format!("{}.disabled", e.base) });
                            if let Err(err) = fs::rename(&e.path, to) { self.status = format!("Erreur : {err}"); }
                            self.scan.1 = -100.0;
                        }
                    });
                });
            });
        }
        if entries.is_empty() { ui.weak("Rien ici pour l'instant."); }
    }

    pub(crate) fn new_page(&mut self, ui: &mut egui::Ui, server: bool) {
        let ctx = ui.ctx().clone();
        if u::ghost(ui, ic::BACK, "Retour") { self.go(&ctx, if server { Page::Servers } else { Page::Profiles }); }
        u::title(ui, if server { ic::SERVER } else { ic::PLUS }, if server { "Nouveau serveur local" } else { "Nouveau profil" });
        let a = self.appear(&ctx, 0);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let img = self.image.clone();
                self.picture(ui, &img, 64.0);
                if u::btn(ui, ic::IMAGE, "Choisir une image") {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg"]).pick_file() {
                        self.image = p.display().to_string();
                    }
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("Nom"));
            ui.horizontal(|ui| {
                ui.label("Version");
                ui.add(egui::TextEdit::singleline(&mut self.version).desired_width(80.0));
                if server {
                    u::switch_row(ui, "Fabric", &mut self.fabric);
                    ui.add(egui::Slider::new(&mut self.ram, 1..=16).text("Go RAM"));
                } else {
                    egui::ComboBox::from_id_salt("nl").selected_text(&self.loader).show_ui(ui, |ui| {
                        for l in LOADERS.into_iter().chain(["vanilla"]) { ui.selectable_value(&mut self.loader, l.into(), l); }
                    });
                }
            });
            if server { u::switch_row(ui, "J'accepte l'EULA Minecraft (aka.ms/MinecraftEULA)", &mut self.eula); }
            let dir = Path::new(if server { "servers" } else { "instances" }).join(&self.name);
            let valid = !self.name.is_empty() && self.name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c));
            if u::btn_if(ui, valid && (!server || self.eula), ic::CHECK, "Créer") {
                let (v, l, img, f, ram) = (self.version.clone(), self.loader.clone(), self.image.clone(), self.fabric, self.ram);
                self.task(&ctx, "Création", move |_| {
                    let conf = if server {
                        create_server(&dir, &v, f, ram)?;
                        let mut c = pf::read(&dir);
                        c["image"] = json!(img);
                        c
                    } else {
                        if dir.exists() { return Err("ce profil existe déjà".into()); }
                        fs::create_dir_all(dir.join("mods"))?;
                        json!({"version": v, "loader": l, "image": img, "created": pf::now()})
                    };
                    fs::write(dir.join("launcher.json"), conf.to_string())?;
                    Ok(())
                });
                self.go(&ctx, if server { Page::Servers } else { Page::Profiles });
            }
        });
    }
}
