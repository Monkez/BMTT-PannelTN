//! Colours, fonts and the hand-painted widgets that reproduce the old Qt/Fluent look.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

// Colours sampled from the old style sheets / screenshots.
pub const DARK: Color32 = Color32::from_rgb(62, 62, 62);
pub const MAGENTA: Color32 = Color32::from_rgb(170, 0, 127);
pub const NAME_PINK: Color32 = Color32::from_rgb(234, 0, 176);
pub const NAME_GREEN: Color32 = Color32::from_rgb(25, 230, 25);
pub const FOOTER: Color32 = Color32::from_rgb(0, 76, 0);
pub const NAV_BG: Color32 = Color32::from_rgb(185, 185, 185);
pub const WINDOW_BG: Color32 = Color32::from_rgb(240, 240, 240);
pub const HINT_BG: Color32 = Color32::from_rgb(255, 137, 3);
pub const ACCENT: Color32 = Color32::from_rgb(0, 159, 170);
pub const BIT_OFF: Color32 = Color32::from_rgb(170, 170, 0);
pub const BIT_ON: Color32 = Color32::from_rgb(220, 170, 0);
pub const BTN_ACTIVE: Color32 = Color32::from_rgb(77, 153, 0);
pub const TOOL_BG: Color32 = Color32::from_rgb(204, 204, 204);
pub const TOOL_BAR: Color32 = Color32::from_rgb(208, 208, 208);
pub const CARD_BORDER: Color32 = Color32::from_rgb(128, 128, 128);
pub const TEXT: Color32 = Color32::from_rgb(20, 20, 20);
pub const WRONG: Color32 = Color32::from_rgb(220, 0, 0);
pub const DIALOG_A: Color32 = Color32::from_rgb(112, 0, 84);
pub const DIALOG_B: Color32 = Color32::from_rgb(139, 0, 104);

// Editor (MacOS-like, light)
pub const ED_BG: Color32 = Color32::from_rgb(246, 246, 248);
pub const ED_PANEL: Color32 = Color32::from_rgb(252, 252, 253);
pub const ED_LINE: Color32 = Color32::from_rgb(226, 226, 232);
pub const ED_BLUE: Color32 = Color32::from_rgb(10, 132, 255);
pub const ED_MUTED: Color32 = Color32::from_rgb(120, 120, 128);

/// Qt point size -> egui points (logical px at 96 dpi).
pub fn pt(p: f32) -> f32 {
    p * 4.0 / 3.0
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn arial() -> FontFamily {
    FontFamily::Name("arial".into())
}
pub fn math_family() -> FontFamily {
    FontFamily::Name("math".into())
}

fn load_font(path: &str) -> Option<Vec<u8>> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    std::fs::read(format!("{windir}\\Fonts\\{path}")).ok()
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, files: &[&str], index: u32| -> bool {
        for f in files {
            if let Some(bytes) = load_font(f) {
                let mut fd = FontData::from_owned(bytes);
                fd.index = index;
                fonts.font_data.insert(name.into(), Arc::new(fd));
                return true;
            }
        }
        false
    };
    let has_segoe = add("segoe", &["segoeui.ttf", "tahoma.ttf"], 0);
    let has_segoe_b = add("segoe_b", &["segoeuib.ttf", "seguisb.ttf", "tahomabd.ttf"], 0);
    let has_arial = add("arial", &["arial.ttf"], 0);
    let has_math = add("cambria_math", &["cambria.ttc"], 1);
    let has_symbol = add("segoe_sym", &["seguisym.ttf"], 0);
    let has_mono = add("consolas", &["consola.ttf"], 0);

    let mut prop: Vec<String> = Vec::new();
    if has_segoe {
        prop.push("segoe".into());
    }
    if has_math {
        prop.push("cambria_math".into());
    }
    if has_symbol {
        prop.push("segoe_sym".into());
    }
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut proportional = prop.clone();
    proportional.extend(defaults.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, proportional.clone());

    let mut b = Vec::new();
    if has_segoe_b {
        b.push("segoe_b".to_string());
    }
    b.extend(proportional.iter().cloned());
    fonts.families.insert(bold(), b);

    let mut a = Vec::new();
    if has_arial {
        a.push("arial".to_string());
    }
    a.extend(proportional.iter().cloned());
    fonts.families.insert(arial(), a);

    let mut m = Vec::new();
    if has_math {
        m.push("cambria_math".to_string());
    }
    m.extend(proportional.iter().cloned());
    fonts.families.insert(math_family(), m);

    if has_mono {
        let mut mono = vec!["consolas".to_string()];
        mono.extend(proportional.iter().cloned());
        fonts.families.insert(FontFamily::Monospace, mono);
    } else {
        let mut mono = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
        mono.extend(prop);
        fonts.families.insert(FontFamily::Monospace, mono);
    }
    ctx.set_fonts(fonts);
}

pub fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.style_mut(|s| {
        s.visuals = egui::Visuals::light();
        s.visuals.panel_fill = WINDOW_BG;
        s.visuals.window_fill = Color32::WHITE;
        s.visuals.extreme_bg_color = Color32::WHITE;
        s.visuals.selection.bg_fill = Color32::from_rgb(180, 215, 255);
        s.visuals.selection.stroke = Stroke::new(1.0_f32, ED_BLUE);
        s.visuals.hyperlink_color = ED_BLUE;
        s.visuals.window_corner_radius = CornerRadius::same(12);
        s.visuals.menu_corner_radius = CornerRadius::same(8);
        s.visuals.widgets.noninteractive.fg_stroke.color = TEXT;
        s.visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        s.visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        s.visuals.widgets.active.corner_radius = CornerRadius::same(6);
        s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(236, 236, 240);
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(236, 236, 240);
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(205, 205, 214));
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(160, 175, 200));
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::new(pt(10.0), FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(pt(10.0), FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Small, FontId::new(pt(8.5), FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::new(pt(13.0), bold()));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::new(pt(10.0), FontFamily::Monospace));
        s.interaction.tooltip_delay = 0.4;
    });
}

// ---------------------------------------------------------------- painted widgets

/// Dark title bar with white bold centered text (the "Bài thí nghiệm" bars).
pub fn dark_header(ui: &mut Ui, text: &str, height: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(5), DARK);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(pt(12.0), bold()), Color32::WHITE);
    rect
}

#[derive(Clone, Copy)]
pub struct FluentLook {
    pub font: f32,
    pub bold: bool,
}

/// qfluentwidgets "PushButton": translucent white over the parent background, 2 px border.
pub fn fluent_button_at(ui: &mut Ui, rect: Rect, text: &str, look: FluentLook, parent_bg: Color32, enabled: bool) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let alpha = if !enabled || resp.is_pointer_button_down_on() {
        0.3
    } else if resp.hovered() {
        0.5
    } else {
        0.7
    };
    let base = if resp.hovered() && enabled { Color32::from_rgb(249, 249, 249) } else { Color32::WHITE };
    let fill = blend(parent_bg, base, alpha);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), fill);
    let border = blend(parent_bg, Color32::BLACK, 0.2);
    p.rect_stroke(rect.shrink(1.0), CornerRadius::same(5), Stroke::new(2.0_f32, border), StrokeKind::Middle);
    let bottom = blend(parent_bg, Color32::BLACK, 0.4);
    p.line_segment(
        [egui::pos2(rect.left() + 4.0, rect.bottom() - 1.0), egui::pos2(rect.right() - 4.0, rect.bottom() - 1.0)],
        Stroke::new(2.0_f32, bottom),
    );
    let color = if enabled {
        if resp.is_pointer_button_down_on() {
            Color32::from_rgba_unmultiplied(0, 0, 0, 160)
        } else {
            Color32::BLACK
        }
    } else {
        Color32::from_gray(150)
    };
    let fam = if look.bold { bold() } else { FontFamily::Proportional };
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(look.font, fam), color);
    if enabled {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp
}


/// Light "fluent" button used in the magenta dialogs.
pub fn dialog_button(ui: &mut Ui, rect: Rect, text: &str, primary: bool) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let resp = ui.interact(rect, id, Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(210, 160, 195)
    } else if resp.hovered() {
        Color32::from_rgb(232, 196, 222)
    } else if primary {
        Color32::from_rgb(190, 120, 170)
    } else {
        Color32::from_rgb(218, 178, 206)
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), fill);
    p.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 40)), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(pt(11.0), FontFamily::Proportional), Color32::from_rgb(30, 10, 25));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Fluent switch with "On/Off" text on its right. Returns true when toggled.
pub fn switch(ui: &mut Ui, rect: Rect, on: bool, enabled: bool) -> (bool, Response) {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let track = Rect::from_min_size(egui::pos2(rect.left() + 4.0, rect.center().y - 10.0), Vec2::new(40.0, 20.0));
    let anim = ui.ctx().animate_bool(id.with("anim"), on);
    if on {
        let fill = if resp.hovered() { Color32::from_rgb(0, 167, 179) } else { ACCENT };
        p.rect_filled(track, CornerRadius::same(10), fill);
    } else {
        let fill = if resp.hovered() { Color32::from_rgb(232, 232, 232) } else { Color32::from_rgb(250, 250, 250) };
        p.rect_filled(track, CornerRadius::same(10), fill);
        p.rect_stroke(track, CornerRadius::same(10), Stroke::new(1.0_f32, Color32::from_rgb(100, 100, 100)), StrokeKind::Inside);
    }
    let x = egui::lerp(track.left() + 10.0..=track.right() - 10.0, anim);
    let knob = if on { Color32::WHITE } else { Color32::from_rgb(90, 90, 90) };
    p.circle_filled(egui::pos2(x, track.center().y), if resp.hovered() { 6.0 } else { 5.0 }, knob);
    p.text(
        egui::pos2(track.right() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        if on { "On" } else { "Off" },
        FontId::new(pt(11.0), FontFamily::Proportional),
        TEXT,
    );
    let clicked = resp.clicked();
    (clicked, resp.on_hover_cursor(egui::CursorIcon::PointingHand))
}

pub fn blend(bg: Color32, fg: Color32, a: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 * (1.0 - a) + y as f32 * a).round() as u8;
    Color32::from_rgb(m(bg.r(), fg.r()), m(bg.g(), fg.g()), m(bg.b(), fg.b()))
}

/// Magenta gradient frame of the old dialogs.
pub fn paint_dialog_frame(ui: &Ui, rect: Rect, border: Color32) {
    let p = ui.painter();
    // diagonal gradient approximated with a vertex-coloured mesh
    let mut mesh = egui::Mesh::default();
    let r = rect.shrink(1.5);
    mesh.colored_vertex(r.left_top(), DIALOG_A);
    mesh.colored_vertex(r.right_top(), blend(DIALOG_A, DIALOG_B, 0.5));
    mesh.colored_vertex(r.right_bottom(), DIALOG_B);
    mesh.colored_vertex(r.left_bottom(), blend(DIALOG_A, DIALOG_B, 0.5));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    // rounded corners: draw the mesh, then mask the corners with the scrim colour is overkill;
    // a rounded rect fill underneath plus the mesh shrunk a bit keeps corners round enough.
    p.rect_filled(rect, CornerRadius::same(10), blend(DIALOG_A, DIALOG_B, 0.5));
    let inner = rect.shrink(6.0);
    let mut m2 = egui::Mesh::default();
    m2.colored_vertex(inner.left_top(), DIALOG_A);
    m2.colored_vertex(inner.right_top(), blend(DIALOG_A, DIALOG_B, 0.5));
    m2.colored_vertex(inner.right_bottom(), DIALOG_B);
    m2.colored_vertex(inner.left_bottom(), blend(DIALOG_A, DIALOG_B, 0.5));
    m2.add_triangle(0, 1, 2);
    m2.add_triangle(0, 2, 3);
    let _ = mesh;
    p.add(egui::Shape::mesh(m2));
    p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(3.0_f32, border), StrokeKind::Inside);
}

/// A small pill-shaped tag.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::new(pt(8.5), bold()), color);
    let size = galley.size() + Vec2::new(14.0, 4.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(8), color.gamma_multiply(0.14));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}
