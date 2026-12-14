// Widgets maison : boutons animés, navigation, puces, interrupteurs, cartes, icônes (police Phosphor, licence MIT)
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Response, RichText, Sense, Stroke, Ui};

const ICON_FONT: &[u8] = include_bytes!("../assets/Phosphor.ttf");

#[allow(dead_code)]
pub mod ic {
    pub const HOUSE: char = '\u{e2c2}';
    pub const BOOKS: char = '\u{e758}';
    pub const SEARCH: char = '\u{e30c}';
    pub const SERVER: char = '\u{e2a0}';
    pub const SHIRT: char = '\u{e670}';
    pub const GEAR: char = '\u{e270}';
    pub const PLAY: char = '\u{e3d0}';
    pub const STOP: char = '\u{e46c}';
    pub const TRASH: char = '\u{e4a6}';
    pub const FOLDER: char = '\u{e256}';
    pub const PLUS: char = '\u{e3d4}';
    pub const REFRESH: char = '\u{e036}';
    pub const SHARE: char = '\u{e408}';
    pub const DOWNLOAD: char = '\u{e20c}';
    pub const USER: char = '\u{e4c4}';
    pub const LOGIN: char = '\u{e428}';
    pub const PUZZLE: char = '\u{e596}';
    pub const CLOCK: char = '\u{e19a}';
    pub const BACK: char = '\u{e058}';
    pub const CHECK: char = '\u{e182}';
    pub const CLOSE: char = '\u{e4f6}';
    pub const LEFT: char = '\u{e138}';
    pub const RIGHT: char = '\u{e13a}';
    pub const COPY: char = '\u{e1ca}';
    pub const LINK: char = '\u{e2e2}';
    pub const UPLOAD: char = '\u{e4c0}';
    pub const PACKAGE: char = '\u{e390}';
    pub const FILTER: char = '\u{e266}';
    pub const STAR: char = '\u{e46a}';
    pub const DISCORD: char = '\u{e61a}';
    pub const HISTORY: char = '\u{e1a0}';
    pub const ROCKET: char = '\u{e3fc}';
    pub const CUBE: char = '\u{e1da}';
    pub const PALETTE: char = '\u{e6c8}';
    pub const SYNC: char = '\u{e094}';
    pub const UP: char = '\u{e08e}';
    pub const GLOBE: char = '\u{e288}';
    pub const IMAGE: char = '\u{e2ca}';
    pub const SAVE: char = '\u{e248}';
    pub const TERMINAL: char = '\u{eae8}';
    pub const KEY: char = '\u{e2d6}';
    pub const SLIDERS: char = '\u{e434}';
    pub const INFO: char = '\u{e2ce}';
    pub const WARNING: char = '\u{e4e0}';
    pub const SPARKLE: char = '\u{e6a2}';
    pub const EDIT: char = '\u{e3b4}';
    pub const POWER: char = '\u{e3da}';
    pub const FILES: char = '\u{e710}';
    pub const CLOUD: char = '\u{e1ac}';
    pub const WRENCH: char = '\u{e5d4}';
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Primary, Normal, Ghost, Danger }

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("icons".to_owned(), egui::FontData::from_static(ICON_FONT).into());
    fonts.families.insert(FontFamily::Name("icons".into()), vec!["icons".to_owned()]);
    ctx.set_fonts(fonts);
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub fn icon_text(icon: char, size: f32, color: Color32) -> RichText {
    RichText::new(icon.to_string()).font(icon_font(size)).color(color)
}

pub fn accent(ui: &Ui) -> Color32 { ui.visuals().hyperlink_color }

pub fn fg(ui: &Ui) -> Color32 { ui.visuals().override_text_color.unwrap_or_else(|| ui.visuals().text_color()) }

fn round(ui: &Ui) -> egui::Rounding { ui.visuals().widgets.inactive.rounding }

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

fn smooth(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }

fn anim(ui: &Ui, id: egui::Id, on: bool, secs: f32) -> f32 {
    smooth(ui.ctx().animate_bool_with_time(id, on, secs))
}

// Bouton animé (survol, appui), avec icône optionnelle
pub fn button(ui: &mut Ui, icon: Option<char>, label: &str, kind: Kind, enabled: bool) -> Response {
    let (accent, fg) = (accent(ui), fg(ui));
    let galley = (!label.is_empty()).then(|| ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(14.5), Color32::PLACEHOLDER));
    let (tw, th) = galley.as_ref().map_or((0.0, 0.0), |g| (g.size().x, g.size().y));
    let isz = 17.0;
    let (iw, gap) = if icon.is_some() { (isz, if label.is_empty() { 0.0 } else { 8.0 }) } else { (0.0, 0.0) };
    let padx = if label.is_empty() { 9.0 } else { 14.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(padx * 2.0 + iw + gap + tw, 34.0), if enabled { Sense::click() } else { Sense::hover() });
    let h = anim(ui, resp.id.with("h"), enabled && resp.hovered(), 0.14);
    let p = ui.ctx().animate_bool_with_time(resp.id.with("p"), enabled && resp.is_pointer_button_down_on(), 0.08);
    let r = rect.shrink(p * 1.5);
    let danger = Color32::from_rgb(224, 72, 84);
    let (fill, stroke, txt) = match kind {
        Kind::Primary => (mix(accent, Color32::WHITE, h * 0.18), Color32::TRANSPARENT, Color32::WHITE),
        Kind::Normal => (fg.gamma_multiply(0.08 + 0.08 * h), mix(fg.gamma_multiply(0.14), accent, h), fg),
        Kind::Ghost => (fg.gamma_multiply(0.10 * h), Color32::TRANSPARENT, mix(fg.gamma_multiply(0.75), fg, h)),
        Kind::Danger => (mix(fg.gamma_multiply(0.08), danger, h), mix(fg.gamma_multiply(0.14), danger, h), mix(fg, Color32::WHITE, h)),
    };
    let fade = if enabled { 1.0 } else { 0.4 };
    let rd = round(ui);
    let painter = ui.painter();
    if kind == Kind::Primary && h > 0.0 {
        painter.rect_stroke(r.expand(2.0 * h), rd, Stroke::new(2.0_f32, accent.gamma_multiply(0.35 * h)));
    }
    painter.rect_filled(r, rd, fill.gamma_multiply(fade));
    if stroke != Color32::TRANSPARENT { painter.rect_stroke(r, rd, Stroke::new(1.0_f32, stroke.gamma_multiply(fade))); }
    let (cy, mut x) = (r.center().y, r.min.x + padx);
    if let Some(c) = icon {
        painter.text(pos2(x + iw / 2.0, cy), Align2::CENTER_CENTER, c.to_string(), icon_font(isz), txt.gamma_multiply(fade));
        x += iw + gap;
    }
    if let Some(g) = galley { painter.galley(pos2(x, cy - th / 2.0), g, txt.gamma_multiply(fade)); }
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

pub fn btn(ui: &mut Ui, icon: char, label: &str) -> bool { button(ui, Some(icon), label, Kind::Normal, true).clicked() }
pub fn primary(ui: &mut Ui, icon: char, label: &str) -> bool { button(ui, Some(icon), label, Kind::Primary, true).clicked() }
pub fn ghost(ui: &mut Ui, icon: char, label: &str) -> bool { button(ui, Some(icon), label, Kind::Ghost, true).clicked() }
pub fn danger(ui: &mut Ui, icon: char, label: &str) -> bool { button(ui, Some(icon), label, Kind::Danger, true).clicked() }
pub fn btn_if(ui: &mut Ui, enabled: bool, icon: char, label: &str) -> bool { button(ui, Some(icon), label, Kind::Normal, enabled).clicked() }
pub fn icon_btn(ui: &mut Ui, icon: char, tip: &str, kind: Kind) -> bool { button(ui, Some(icon), "", kind, true).on_hover_text(tip).clicked() }

// Élément du menu latéral : fond qui s'allume, barre d'accent, icône qui bouge au survol
pub fn nav_item(ui: &mut Ui, icon: char, label: &str, selected: bool, collapsed: bool) -> Response {
    let (accent, fg) = (accent(ui), fg(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let s = anim(ui, resp.id.with("s"), selected, 0.22);
    let h = anim(ui, resp.id.with("h"), resp.hovered(), 0.14);
    let rd = round(ui);
    let painter = ui.painter();
    painter.rect_filled(rect, rd, accent.gamma_multiply((0.18 * s).max(0.08 * h)));
    painter.rect_filled(egui::Rect::from_center_size(pos2(rect.min.x + 2.0, rect.center().y), vec2(4.0, 22.0 * s)), 2.0, accent);
    let col = mix(fg.gamma_multiply(0.7), accent, s.max(h * 0.6));
    let ix = if collapsed { rect.center().x } else { rect.min.x + 24.0 + 3.0 * h };
    painter.text(pos2(ix, rect.center().y), Align2::CENTER_CENTER, icon.to_string(), icon_font(21.0), col);
    if !collapsed {
        painter.text(pos2(rect.min.x + 46.0 + 2.0 * h, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(15.0), mix(fg.gamma_multiply(0.8), fg, s.max(h)));
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if collapsed { resp.on_hover_text(label) } else { resp }
}

// Puce à bascule (filtres, tris)
pub fn chip(ui: &mut Ui, label: &str, on: bool) -> Response {
    let (accent, fg) = (accent(ui), fg(ui));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.5), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 28.0), Sense::click());
    let s = anim(ui, resp.id.with("s"), on, 0.16);
    let h = anim(ui, resp.id.with("h"), resp.hovered(), 0.12);
    let fill = mix(fg.gamma_multiply(0.07 + 0.07 * h), accent, s);
    let txt = mix(fg, Color32::WHITE, s);
    let th = galley.size().y;
    let painter = ui.painter();
    painter.rect_filled(rect, 14.0, fill);
    painter.galley(pos2(rect.min.x + 12.0, rect.center().y - th / 2.0), galley, txt);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// Onglet souligné
pub fn tab(ui: &mut Ui, icon: char, label: &str, on: bool) -> Response {
    let (accent, fg) = (accent(ui), fg(ui));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(15.0), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 52.0, 36.0), Sense::click());
    let s = anim(ui, resp.id.with("s"), on, 0.2);
    let h = anim(ui, resp.id.with("h"), resp.hovered(), 0.12);
    let col = mix(fg.gamma_multiply(0.65), accent, s.max(h * 0.5));
    let th = galley.size().y;
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fg.gamma_multiply(0.06 * h));
    painter.text(pos2(rect.min.x + 20.0, rect.center().y), Align2::CENTER_CENTER, icon.to_string(), icon_font(17.0), col);
    painter.galley(pos2(rect.min.x + 36.0, rect.center().y - th / 2.0), galley, mix(fg.gamma_multiply(0.75), fg, s));
    let w = rect.width() * s;
    painter.rect_filled(egui::Rect::from_center_size(pos2(rect.center().x, rect.max.y - 1.5), vec2(w, 3.0)), 1.5, accent);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// Interrupteur animé
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (accent, fg) = (accent(ui), fg(ui));
    let (rect, mut resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let t = anim(ui, resp.id.with("t"), *on, 0.16);
    let h = anim(ui, resp.id.with("h"), resp.hovered(), 0.12);
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, mix(fg.gamma_multiply(0.22 + 0.08 * h), accent, t));
    let x = rect.min.x + 12.0 + 18.0 * t;
    painter.circle_filled(pos2(x, rect.center().y), 8.5 + 1.0 * h, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// Ligne « libellé + interrupteur »
pub fn switch_row(ui: &mut Ui, label: &str, on: &mut bool) {
    ui.horizontal(|ui| {
        toggle(ui, on);
        ui.label(label);
    });
}

// Titre de section avec icône
pub fn section(ui: &mut Ui, icon: char, title: &str) {
    let a = accent(ui);
    ui.horizontal(|ui| {
        ui.label(icon_text(icon, 19.0, a));
        ui.label(RichText::new(title).size(16.0).strong());
    });
}

pub fn title(ui: &mut Ui, icon: char, text: &str) {
    let a = accent(ui);
    ui.horizontal(|ui| {
        ui.label(icon_text(icon, 28.0, a));
        ui.label(RichText::new(text).size(26.0).strong());
    });
}

// Pastille (loader, version…)
pub fn pill(ui: &mut Ui, text: &str) {
    let (accent, fg) = (accent(ui), fg(ui));
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(12.5), Color32::PLACEHOLDER);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    let th = galley.size().y;
    let painter = ui.painter();
    painter.rect_filled(rect, 11.0, accent.gamma_multiply(0.18));
    painter.galley(pos2(rect.min.x + 8.0, rect.center().y - th / 2.0), galley, mix(fg, accent, 0.5));
}

// Image de remplacement quand aucune image n'est disponible
pub fn placeholder(ui: &mut Ui, size: f32, icon: char) {
    let a = accent(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, a.gamma_multiply(0.16));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon.to_string(), icon_font(size * 0.5), a);
}

// Champ de recherche avec loupe
pub fn search_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let r = ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(width).margin(vec2(34.0, 9.0)));
    let c = fg(ui).gamma_multiply(0.6);
    ui.painter().text(pos2(r.rect.min.x + 17.0, r.rect.center().y), Align2::CENTER_CENTER, ic::SEARCH.to_string(), icon_font(17.0), c);
    r
}

// Carte : fond qui s'éclaire au survol, apparition en fondu
pub fn card(ui: &mut Ui, appear: f32, add: impl FnOnce(&mut Ui)) -> Response {
    let ctx = ui.ctx().clone();
    let pos = ui.next_widget_position();
    let id = ui.id().with(("card", pos.x as i32, pos.y as i32));
    let prev = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let h = anim(ui, id.with("a"), prev, 0.16);
    let (accent, fg) = (accent(ui), fg(ui));
    let base = ui.visuals().faint_bg_color;
    let frame = egui::Frame::none()
        .fill(mix(base, mix(base, accent, 0.10), h))
        .stroke(Stroke::new(1.0_f32, mix(fg.gamma_multiply(0.09), accent.gamma_multiply(0.75), h)))
        .inner_margin(14.0)
        .outer_margin(egui::Margin::symmetric(0.0, 3.0))
        .rounding(round(ui));
    let mut prepared = frame.begin(ui);
    if appear < 1.0 { prepared.content_ui.set_opacity(appear); }
    add(&mut prepared.content_ui);
    let resp = prepared.end(ui);
    let hov = ui.rect_contains_pointer(resp.rect);
    ctx.data_mut(|d| d.insert_temp(id, hov));
    resp
}
