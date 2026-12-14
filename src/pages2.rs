// Découvrir (filtres de recherche), Serveurs, Skins, Réglages et fenêtres flottantes
use super::*;

impl App {
    pub(crate) fn filters(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        u::section(ui, ic::FILTER, "Filtres");
        ui.add_space(4.0);
        if self.filter.kind != 1 {
            ui.strong("Installer dans");
            let shown = self.target.as_ref().and_then(|p| p.file_name()).map_or(".minecraft".into(), |n| n.to_string_lossy().into_owned());
            egui::ComboBox::from_id_salt("target").width(200.0).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.target, None, ".minecraft");
                for (n, dir, c) in list("instances").into_iter().chain(list("servers")) {
                    let server = dir.starts_with("servers");
                    if self.filter.kind == 0 && (c["loader"] == "vanilla" || c["fabric"] == false) || self.filter.kind > 1 && server { continue; }
                    let kind = if server { "Serveur" } else { "Profil" };
                    if ui.selectable_label(self.target.as_ref() == Some(&dir), format!("{kind} : {n}")).clicked() {
                        self.filter.version = text(&c, "version").into();
                        if c["loader"] != "vanilla" { self.filter.loader = c["loader"].as_str().unwrap_or("fabric").into(); }
                        self.target = Some(dir);
                    }
                }
            });
            ui.separator();
        }
        ui.strong("Source");
        ui.horizontal(|ui| {
            if u::chip(ui, "Modrinth", !self.filter.curse).clicked() { self.filter.curse = false; }
            if u::chip(ui, "CurseForge", self.filter.curse).clicked() { self.filter.curse = true; }
        });
        ui.separator();
        ui.strong("Version du jeu");
        ui.text_edit_singleline(&mut self.filter.version);
        if self.filter.kind < 2 {
            ui.separator();
            ui.strong("Loader");
            ui.horizontal_wrapped(|ui| {
                for l in LOADERS { if u::chip(ui, l, self.filter.loader == l).clicked() { self.filter.loader = l.to_string(); } }
            });
        }
        if !self.filter.curse && self.filter.kind == 0 {
            ui.separator();
            ui.strong("Catégories");
            ui.horizontal_wrapped(|ui| {
                for (i, (label, _)) in CATEGORIES.iter().enumerate() {
                    let on = self.filter.cats.contains(&i);
                    if u::chip(ui, label, on).clicked() {
                        if on { self.filter.cats.retain(|c| *c != i); } else { self.filter.cats.push(i); }
                    }
                }
            });
            ui.separator();
            ui.strong("Environnement");
            ui.horizontal_wrapped(|ui| {
                for (i, e) in ENVS.iter().enumerate() { if u::chip(ui, e, self.filter.env == i).clicked() { self.filter.env = i; } }
            });
            ui.add_space(4.0);
            u::switch_row(ui, "Source ouverte uniquement", &mut self.filter.open);
        }
        ui.separator();
        ui.strong("Téléchargements minimum");
        ui.horizontal_wrapped(|ui| {
            for (i, (label, _)) in MIN_DL.iter().enumerate() { if u::chip(ui, label, self.filter.min_dl == i).clicked() { self.filter.min_dl = i; } }
        });
        ui.separator();
        ui.strong("Trier par");
        ui.horizontal_wrapped(|ui| {
            for (i, s) in SORTS.iter().enumerate() { if u::chip(ui, s, self.filter.sort == i).clicked() { self.filter.sort = i; } }
        });
        ui.separator();
        ui.strong("Résultats par page");
        ui.horizontal(|ui| {
            for (i, n) in LIMITS.iter().enumerate() { if u::chip(ui, &n.to_string(), self.filter.limit == i).clicked() { self.filter.limit = i; } }
        });
        ui.separator();
        ui.strong("Auteur");
        ui.add(egui::TextEdit::singleline(&mut self.filter.author).hint_text("Nom de l'auteur"));
        ui.add_space(4.0);
        u::switch_row(ui, "Masquer les déjà installés", &mut self.filter.hide_installed);
        ui.add_space(8.0);
        if u::btn(ui, ic::REFRESH, "Réinitialiser les filtres") {
            let f = &mut self.filter;
            f.cats.clear();
            (f.env, f.open, f.min_dl, f.sort, f.limit, f.page, f.hide_installed) = (0, false, 0, 1, 1, 0, false);
            f.author.clear();
        }
        ui.add_space(12.0);
    }

    fn state(&self) -> String {
        let f = &self.filter;
        format!("{}|{}|{}|{}|{}|{}|{:?}|{}|{}|{}", f.curse, f.kind, f.version, f.loader, f.sort, f.page, f.cats, f.env, f.open, f.limit)
    }

    fn run_search(&mut self, ctx: &egui::Context) {
        self.last = self.state();
        self.results.clear();
        let (q, mut f, c, k) = (self.query.clone(), self.filter.clone(), ctx.clone(), self.last.clone());
        f.key = text(&self.cfg, "key").into();
        self.task(ctx, "Chargement", move |tx| {
            let hits = search(&q, &f)?;
            tx.send(Msg::Results(k, hits.clone()))?;
            c.request_repaint();
            fs::create_dir_all("cache")?;
            for h in hits {
                let p = PathBuf::from(icon_path(f.curse, &h.id));
                // une icône manquante ne doit pas bloquer la recherche
                if !p.exists() && !h.icon.is_empty() { let _ = download(&h.icon, &p); c.request_repaint(); }
            }
            Ok(())
        });
    }

    pub(crate) fn discover_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        u::title(ui, ic::SEARCH, "Découvrir");
        ui.horizontal_wrapped(|ui| {
            for (i, k) in KINDS.iter().enumerate() {
                if u::chip(ui, k.0, self.filter.kind == i).clicked() { self.filter.kind = i; self.filter.page = 0; }
            }
        });
        let mut go = false;
        ui.horizontal(|ui| {
            let w = ui.available_width() - 150.0;
            let r = u::search_box(ui, &mut self.query, "Rechercher des mods, modpacks, shaders…", w);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            go = u::primary(ui, ic::SEARCH, "Rechercher") || enter;
        });
        if go { self.filter.page = 0; }
        // recharge seul quand un filtre change, mais pas pendant la saisie
        if go || (self.state() != self.last && ctx.memory(|m| m.focused().is_none())) { self.run_search(&ctx); }
        if self.query.is_empty() { ui.weak("Suggestions populaires"); }
        let root = self.target.clone().unwrap_or_else(minecraft);
        let (kind, curse) = (self.filter.kind, self.filter.curse);
        let packs = if kind == 1 { list("instances") } else { vec![] };
        let min = MIN_DL[self.filter.min_dl.min(4)].1;
        let author = self.filter.author.to_lowercase();
        let mut shown = 0;
        for h in self.results.clone() {
            if h.downloads < min || (!author.is_empty() && !h.author.to_lowercase().contains(&author)) { continue; }
            let done = if kind == 1 { packs.iter().any(|p| p.2["pack"] == h.id.as_str()) } else { installed(&root, kind, curse, &h.id) };
            if self.filter.hide_installed && done { continue; }
            let a = self.appear(&ctx, shown + 2);
            shown += 1;
            u::card(ui, a, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    self.picture(ui, &icon_path(curse, &h.id), 64.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&h.title).size(16.0).strong());
                            ui.weak(format!("par {}", h.author));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if done {
                                    u::btn_if(ui, false, ic::CHECK, "Installé");
                                } else if kind == 1 && curse {
                                    ui.weak("Modpacks : Modrinth seulement");
                                } else if u::primary(ui, ic::DOWNLOAD, "Installer") {
                                    let (d, mut f, h) = (root.clone(), self.filter.clone(), h.clone());
                                    f.key = text(&self.cfg, "key").into();
                                    self.task(&ctx, "Installation", move |_| if f.kind == 1 {
                                        install_pack(&h.id, &h.title, &icon_path(false, &h.id), &f)
                                    } else {
                                        install(&h.id, &f, &d, &mut HashSet::new(), Some(&h))
                                    });
                                }
                            });
                        });
                        ui.label(&h.desc);
                        ui.horizontal(|ui| {
                            let c = u::fg(ui).gamma_multiply(0.6);
                            ui.label(u::icon_text(ic::DOWNLOAD, 14.0, c));
                            ui.weak(short(h.downloads));
                        });
                    });
                });
            });
        }
        if shown == 0 && !self.results.is_empty() { ui.weak("Aucun résultat avec ces filtres."); }
        ui.horizontal(|ui| {
            if u::btn_if(ui, self.filter.page > 0, ic::LEFT, "Précédent") { self.filter.page -= 1; }
            ui.label(format!("Page {}", self.filter.page + 1));
            if u::btn_if(ui, self.results.len() == self.filter.size(), ic::RIGHT, "Suivant") { self.filter.page += 1; }
        });
    }

    fn start(&mut self, name: &str, ctx: &egui::Context) -> Res<()> {
        let dir = Path::new("servers").join(name);
        let ram = pf::read(&dir)["ram"].as_u64().unwrap_or(4);
        let mut child = { let mut c = Command::new("java"); hide(&mut c); c }.args([&format!("-Xmx{ram}G"), "-jar", "server.jar", "nogui"])
            .current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        pipe(child.stdout.take().ok_or("stdout")?, self.tx.clone(), ctx.clone());
        pipe(child.stderr.take().ok_or("stderr")?, self.tx.clone(), ctx.clone());
        self.console.clear();
        self.running = Some((name.to_string(), child));
        Ok(())
    }

    pub(crate) fn send(&mut self, cmd: &str) {
        if let Some(stdin) = self.running.as_mut().and_then(|r| r.1.stdin.as_mut()) {
            if let Err(e) = writeln!(stdin, "{cmd}") { self.status = format!("Erreur : {e}"); }
        }
    }

    pub(crate) fn servers_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            u::title(ui, ic::SERVER, "Serveurs");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if u::primary(ui, ic::PLUS, "Nouveau serveur") { self.image.clear(); self.name.clear(); self.go(&ctx, Page::NewServer); }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (i, (n, dir, c)) in list("servers").into_iter().enumerate() {
                let a = self.appear(&ctx, i);
                u::card(ui, a, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        self.picture(ui, text(&c, "image"), 64.0);
                        if u::chip(ui, &format!("{n} · {}", text(&c, "version")), self.selected.as_ref() == Some(&n)).clicked() {
                            self.props = fs::read_to_string(dir.join("server.properties")).unwrap_or_default();
                            self.selected = Some(n.clone());
                        }
                    });
                });
            }
        });
        let Some(name) = self.selected.clone() else { return };
        let dir = Path::new("servers").join(&name);
        ui.horizontal_wrapped(|ui| {
            if self.running.is_none() && u::primary(ui, ic::PLAY, "Démarrer") {
                if let Err(e) = self.start(&name, &ctx) { self.status = format!("Erreur : {e} (Java installé ?)"); }
            }
            if self.running.as_ref().is_some_and(|r| r.0 == name) && u::danger(ui, ic::STOP, "Arrêter") { self.send("stop"); }
            if u::btn(ui, ic::FOLDER, "Dossier") { open(&dir); }
            if self.running.as_ref().map_or(true, |r| r.0 != name) && u::btn(ui, ic::SAVE, "Sauvegarder le monde") {
                let d = dir.clone();
                self.task(&ctx, "Sauvegarde", move |_| share::backup(&d));
            }
        });
        ui.collapsing("Mods du serveur", |ui| self.content(ui, &dir, "mods"));
        ui.collapsing("server.properties", |ui| {
            egui::ScrollArea::vertical().id_salt("props").max_height(180.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.props).desired_width(f32::INFINITY));
            });
            if u::btn_if(ui, !self.props.is_empty(), ic::SAVE, "Enregistrer") {
                self.status = match fs::write(dir.join("server.properties"), &self.props) { Ok(()) => "Enregistré".into(), Err(e) => format!("Erreur : {e}") };
            }
        });
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.command).hint_text("Commande"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if u::btn(ui, ic::TERMINAL, "Envoyer") || enter { let c = std::mem::take(&mut self.command); self.send(&c); }
        });
        u::card(ui, 1.0, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().id_salt("console").stick_to_bottom(true).max_height(260.0).auto_shrink(false).show(ui, |ui| {
                for l in &self.console { ui.monospace(l); }
            });
        });
    }

    pub(crate) fn skins_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        u::title(ui, ic::SHIRT, "Skins");
        ui.horizontal_wrapped(|ui| {
            if u::primary(ui, ic::PLUS, "Ajouter un skin") {
                if let Some(p) = rfd::FileDialog::new().add_filter("Skin 64x64", &["png"]).pick_file() {
                    let done = if share::preview(&p, false).is_none() {
                        Err("il faut un PNG de 64x64".to_string())
                    } else {
                        fs::create_dir_all("skins")
                            .and_then(|_| fs::copy(&p, Path::new("skins").join(p.file_name().unwrap_or_default())))
                            .map_err(|e| e.to_string())
                    };
                    if let Err(e) = done { self.alert = format!("Erreur : {e}"); }
                }
            }
            if u::btn(ui, ic::GLOBE, "Idées sur SkinMC") { browse("https://skinmc.net"); }
            if u::chip(ui, "Classique", !self.slim).clicked() { self.slim = false; }
            if u::chip(ui, "Fin", self.slim).clicked() { self.slim = true; }
            if u::btn_if(ui, self.skin.is_some(), ic::CHECK, "Appliquer au compte") {
                if let Some(p) = self.skin.clone() {
                    let (slim, client) = (self.slim, text(&self.cfg, "client").to_string());
                    self.task(&ctx, "Envoi du skin", move |_| launch::apply_skin(&p, slim, &client));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Suggestions :");
            for (label, tag) in [("Cheveux longs", "long-hair"), ("Maid", "maid"), ("Animaux", "animal"), ("Garçon", "boy"), ("Steve", "steve")] {
                if u::chip(ui, label, false).clicked() { browse(&format!("https://skinmc.net/skins/tagged/{tag}")); }
            }
        });
        let a = self.appear(&ctx, 0);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Importer depuis SkinMC");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.skin_input).hint_text("Pseudo ou lien d'un skin SkinMC").desired_width(360.0));
                if u::primary(ui, ic::DOWNLOAD, "Importer") {
                    let s = self.skin_input.clone();
                    self.task(&ctx, "Import du skin", move |_| share::fetch_skin(&s));
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (i, p) in fs::read_dir("skins").into_iter().flatten().flatten().map(|e| e.path()).enumerate() {
                let key = format!("skin:{}:{}", self.slim, p.display());
                if !self.textures.contains_key(&key) {
                    let tex = share::preview(&p, self.slim).map(|i| ctx.load_texture(&key, egui::ColorImage::from_rgba_unmultiplied([16, 32], &i), egui::TextureOptions::NEAREST));
                    self.textures.insert(key.clone(), tex);
                }
                let a = self.appear(&ctx, i + 1);
                u::card(ui, a, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        if let Some(Some(t)) = self.textures.get(&key) { ui.add(egui::Image::new(t).fit_to_exact_size(vec2(128.0, 256.0))); }
                        let n = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                        if u::chip(ui, &n, self.skin.as_ref() == Some(&p)).clicked() { self.skin = Some(p.clone()); }
                    });
                });
            }
        });
    }

    pub(crate) fn popups(&mut self, ctx: &egui::Context) {
        let center = egui::Align2::CENTER_CENTER;
        if self.promo {
            egui::Window::new("Bienvenue").collapsible(false).resizable(false).anchor(center, [0.0, 0.0]).show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    self.picture(ui, "cache/discord.png", 96.0);
                    ui.heading("Rejoins notre Discord !");
                    ui.label(DISCORD);
                    if u::primary(ui, ic::DISCORD, "Rejoindre") { browse(DISCORD); self.promo = false; }
                    if u::ghost(ui, ic::CLOSE, "Plus tard") { self.promo = false; }
                });
            });
        }
        if !self.alert.is_empty() {
            egui::Window::new("Un problème est survenu").collapsible(false).anchor(center, [0.0, 60.0]).show(ctx, |ui| {
                ui.label(&self.alert);
                ui.horizontal(|ui| {
                    if u::btn(ui, ic::COPY, "Copier") { ui.output_mut(|o| o.copied_text = self.alert.clone()); }
                    if u::btn(ui, ic::CLOSE, "Fermer") { self.alert.clear(); }
                });
            });
        }
        if !self.code.is_empty() {
            egui::Window::new("Connexion Microsoft").collapsible(false).anchor(center, [0.0, 0.0]).show(ctx, |ui| {
                ui.label("Saisis ce code dans la page ouverte par le navigateur :");
                ui.label(RichText::new(&self.code).size(30.0).strong());
                ui.horizontal(|ui| {
                    if u::btn(ui, ic::COPY, "Copier") { ui.output_mut(|o| o.copied_text = self.code.clone()); }
                    if u::btn(ui, ic::CLOSE, "Fermer") { self.code.clear(); }
                });
            });
        }
        if self.join_open {
            let mut open_win = true;
            egui::Window::new("Rejoindre un profil").open(&mut open_win).collapsible(false).resizable(false).anchor(center, [0.0, 0.0]).show(ctx, |ui| {
                ui.label("Colle le code de partage de ton ami :");
                ui.add(egui::TextEdit::singleline(&mut self.join_code).hint_text("RX-…").desired_width(340.0));
                ui.horizontal(|ui| {
                    if u::btn_if(ui, !self.join_code.trim().is_empty(), ic::LOGIN, "Rejoindre") {
                        let code = self.join_code.clone();
                        self.join_code.clear();
                        self.join_open = false;
                        self.task(ctx, "Import du profil", move |_| pf_join(&code));
                    }
                    if u::btn(ui, ic::FILES, "Importer un .zip") {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Partage", &["zip"]).pick_file() {
                            let s = p.display().to_string();
                            self.join_open = false;
                            self.task(ctx, "Import du profil", move |_| share::import(&s, None));
                        }
                    }
                });
                ui.weak("Les mods sont téléchargés depuis Modrinth / CurseForge, puis ton profil se met à jour tout seul.");
            });
            if !open_win { self.join_open = false; }
        }
    }

    pub(crate) fn settings_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        u::title(ui, ic::GEAR, "Paramètres");
        let before = self.cfg.clone();
        let mut claude = self.cfg["claude"] == true;
        let mut anim = self.cfg["anim"] == true;
        let mut scale = self.cfg["scale"].as_f64().unwrap_or(1.0);
        let mut round = self.cfg["round"].as_f64().unwrap_or(10.0);
        let mut key = text(&self.cfg, "key").to_string();
        let mut accent = self.cfg["accent"].clone();
        let mut java = text(&self.cfg, "java").to_string();
        let mut client = text(&self.cfg, "client").to_string();
        let mut ram = self.cfg["ram"].as_u64().unwrap_or(4);
        let mut preset = text(&self.cfg, "preset").to_string();
        let mut bg = text(&self.cfg, "bg").to_string();
        let mut bgop = self.cfg["bgop"].as_f64().unwrap_or(0.24) as f32;
        let mut jvm = text(&self.cfg, "jvm").to_string();
        let mut gw = self.cfg["gw"].as_u64().unwrap_or(0) as u32;
        let mut gh = self.cfg["gh"].as_u64().unwrap_or(0) as u32;
        let mut full = self.cfg["full"] == true;
        let mut minimize = self.cfg["minimize"] == true;
        let mut autosync = self.cfg["autosync"] != false;
        let mut interval = self.cfg["interval"].as_f64().unwrap_or(120.0);
        let mut reset = false;

        let a = self.appear(&ctx, 0);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::USER, "Compte Minecraft");
            ui.label("ID d'application (masqué)");
            ui.add(egui::TextEdit::singleline(&mut client).password(true).desired_width(320.0));
            if self.account.is_empty() {
                if u::primary(ui, ic::LOGIN, "Se connecter avec Microsoft") {
                    let id = client.clone();
                    self.task(&ctx, "Connexion", move |tx| launch::login(&id, tx));
                }
            } else {
                ui.label(format!("Connecté : {}", self.account));
                if u::danger(ui, ic::POWER, "Déconnecter") {
                    match fs::remove_file("account.json") { Ok(()) => self.account.clear(), Err(e) => self.status = format!("Erreur : {e}") }
                }
            }
        });
        let a = self.appear(&ctx, 1);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::ROCKET, "Jeu");
            ui.label("Chemin de Java 25 (vide : java du système)");
            ui.text_edit_singleline(&mut java);
            ui.add(egui::Slider::new(&mut ram, 2..=16).text("Go de RAM"));
            ui.label("Arguments JVM supplémentaires");
            ui.add(egui::TextEdit::singleline(&mut jvm).hint_text("-XX:+UseG1GC").desired_width(360.0));
            u::switch_row(ui, "Plein écran", &mut full);
            if !full {
                ui.label("Taille de la fenêtre du jeu (0 = par défaut)");
                ui.add(egui::Slider::new(&mut gw, 0..=3840).text("Largeur"));
                ui.add(egui::Slider::new(&mut gh, 0..=2160).text("Hauteur"));
            }
            u::switch_row(ui, "Réduire le launcher au lancement du jeu", &mut minimize);
        });
        let a = self.appear(&ctx, 2);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::PALETTE, "Apparence");
            ui.label("Thème");
            ui.horizontal_wrapped(|ui| {
                for (id, label) in [("", "Sombre"), ("ocean", "Océan"), ("foret", "Forêt"), ("discord", "Blurple"), ("rose", "Rose")] {
                    if u::chip(ui, label, !claude && preset == id).clicked() { claude = false; preset = id.to_string(); }
                }
                if u::chip(ui, "Claude", claude).clicked() { claude = true; }
            });
            ui.horizontal(|ui| {
                ui.label("Couleur d'accent");
                let h = ui.visuals().hyperlink_color;
                let mut rgb = [h.r(), h.g(), h.b()];
                if ui.color_edit_button_srgb(&mut rgb).changed() { accent = json!(rgb); }
                if u::ghost(ui, ic::REFRESH, "Par défaut") { accent = Value::Null; }
            });
            u::switch_row(ui, "Animations et transitions", &mut anim);
            ui.add(egui::Slider::new(&mut scale, 0.8..=1.5).step_by(0.1).text("Taille de l'interface"));
            ui.add(egui::Slider::new(&mut round, 0.0..=16.0).text("Arrondi"));
            ui.label("Image de fond");
            ui.horizontal(|ui| {
                if u::btn(ui, ic::IMAGE, "Choisir une image") {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() { bg = p.display().to_string(); }
                }
                if u::ghost(ui, ic::CLOSE, "Aucune") { bg.clear(); }
            });
            ui.add(egui::Slider::new(&mut bgop, 0.05..=1.0).text("Visibilité du fond"));
        });
        let a = self.appear(&ctx, 3);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::SHARE, "Partage de profils");
            u::switch_row(ui, "Synchronisation automatique des profils partagés", &mut autosync);
            ui.add(egui::Slider::new(&mut interval, 20.0..=900.0).step_by(10.0).text("Vérifier les mises à jour (secondes)"));
            ui.weak("Le propriétaire publie ses changements en quelques secondes ; les autres les reçoivent à chaque vérification et avant de jouer.");
        });
        let a = self.appear(&ctx, 4);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::KEY, "Clé API CurseForge");
            ui.label("console.curseforge.com");
            ui.add(egui::TextEdit::singleline(&mut key).password(true).desired_width(320.0));
        });
        let a = self.appear(&ctx, 5);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::WRENCH, "Données");
            ui.horizontal_wrapped(|ui| {
                if u::btn(ui, ic::FOLDER, "Ouvrir le dossier du launcher") { open(Path::new(".")); }
                if u::btn(ui, ic::TRASH, "Vider le cache d'images") {
                    let _ = fs::remove_dir_all("cache");
                    self.textures.clear();
                    self.icon_req.clear();
                    self.toast = Some(("Cache vidé".into(), ctx.input(|i| i.time)));
                }
                if u::danger(ui, ic::REFRESH, "Réinitialiser les réglages") { reset = true; }
            });
        });
        let a = self.appear(&ctx, 6);
        u::card(ui, a, |ui| {
            ui.set_width(ui.available_width());
            u::section(ui, ic::INFO, "À propos");
            ui.label("Roxy Launcher 0.1 · launcher Minecraft Java écrit en Rust");
            ui.weak("Icônes : Phosphor Icons (licence MIT)");
            if u::btn(ui, ic::DISCORD, "Discord") { browse(DISCORD); }
        });
        if reset {
            self.cfg = json!({"claude": false, "scale": 1.0, "round": 10.0, "anim": true, "key": "", "autosync": true, "interval": 120});
            let _ = fs::remove_file("settings.json");
            return;
        }
        self.cfg = json!({"claude": claude, "anim": anim, "scale": scale, "round": round, "key": key, "accent": accent, "java": java, "client": client,
            "ram": ram, "preset": preset, "bg": bg, "bgop": bgop, "jvm": jvm, "gw": gw, "gh": gh, "full": full, "minimize": minimize,
            "autosync": autosync, "interval": interval});
        if self.cfg != before {
            if let Err(e) = fs::write("settings.json", self.cfg.to_string()) { self.status = format!("Erreur : {e}"); }
        }
    }
}

fn pf_join(code: &str) -> Res<()> {
    pf::join(code).map(|_| ())
}
