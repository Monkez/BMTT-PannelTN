//! Small MacOS-style widgets used by the editor: icon buttons, grouped toolbars, menus with
//! descriptions, help markers.

use crate::theme::{self, pt};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, Ui, Vec2};

pub const H: f32 = 30.0;

/// Frameless square icon button with hover feedback and a tooltip.
pub fn icon_button(ui: &mut Ui, icon: &str, tip: &str, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(H), if enabled { Sense::click() } else { Sense::hover() });
    if enabled {
        let fill = if resp.is_pointer_button_down_on() {
            Some(Color32::from_black_alpha(28))
        } else if resp.hovered() {
            Some(Color32::from_black_alpha(14))
        } else {
            None
        };
        if let Some(f) = fill {
            ui.painter().rect_filled(rect, CornerRadius::same(7), f);
        }
    }
    let color = if enabled { theme::TEXT } else { Color32::from_gray(185) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(pt(11.5)), color);
    if enabled {
        resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp.on_hover_text(tip)
    }
}

/// Same as [`icon_button`] but drawn with a custom font (bold "B", italic "I"…).
pub fn glyph_button(ui: &mut Ui, text: egui::RichText, tip: &str) -> Response {
    let b = egui::Button::new(text).frame(false).min_size(Vec2::splat(H));
    let r = ui.add(b);
    if r.hovered() {
        ui.painter().rect_filled(r.rect, CornerRadius::same(7), Color32::from_black_alpha(14));
    }
    r.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A light rounded track that visually groups related buttons.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::from_rgb(238, 238, 242))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal(add).inner
        })
        .inner
}

pub fn primary(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).color(Color32::WHITE).strong())
        .fill(theme::ED_BLUE)
        .corner_radius(CornerRadius::same(15))
        .min_size(Vec2::new(0.0, H))
}

pub fn secondary(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()))
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0_f32, theme::ED_LINE))
        .corner_radius(CornerRadius::same(15))
        .min_size(Vec2::new(0.0, H))
}

/// Small uppercase section caption.
pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(text.to_uppercase()).font(FontId::new(pt(8.0), theme::bold())).color(theme::ED_MUTED));
    ui.add_space(2.0);
}

/// Label above a field.
pub fn label(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(pt(9.5)).color(Color32::from_gray(60)));
}

/// A small "?" in a circle that explains something on hover.
pub fn help(ui: &mut Ui, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let c = rect.center();
    let col = if resp.hovered() { theme::ED_BLUE } else { Color32::from_gray(150) };
    ui.painter().circle_stroke(c, 7.0, Stroke::new(1.2_f32, col));
    ui.painter().text(c, Align2::CENTER_CENTER, "?", FontId::new(pt(7.5), theme::bold()), col);
    resp.on_hover_text(tip)
}

/// Row of a dropdown menu: icon, title and a one-line description.
pub fn menu_entry(ui: &mut Ui, icon: &str, title: &str, desc: &str) -> bool {
    let w = ui.available_width().max(250.0);
    let h = if desc.is_empty() { 30.0 } else { 42.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(232, 240, 254));
    }
    let p = ui.painter();
    p.text(egui::pos2(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, icon, FontId::proportional(pt(11.5)), theme::ED_BLUE);
    if desc.is_empty() {
        p.text(egui::pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(pt(10.0)), theme::TEXT);
    } else {
        p.text(egui::pos2(rect.left() + 36.0, rect.top() + 13.0), Align2::LEFT_CENTER, title, FontId::proportional(pt(10.0)), theme::TEXT);
        p.text(egui::pos2(rect.left() + 36.0, rect.top() + 30.0), Align2::LEFT_CENTER, desc, FontId::proportional(pt(8.5)), theme::ED_MUTED);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Plain dropdown menu entry (with optional danger colour).
pub fn menu_action(ui: &mut Ui, title: &str, danger: bool) -> bool {
    let w = ui.available_width().max(180.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), if danger { Color32::from_rgb(253, 234, 236) } else { Color32::from_rgb(232, 240, 254) });
    }
    let col = if danger { theme::WRONG } else { theme::TEXT };
    ui.painter().text(egui::pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(pt(10.0)), col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// "⋯" button that opens a menu.
pub fn more_menu(ui: &mut Ui, tip: &str, add: impl FnOnce(&mut Ui)) {
    let r = ui
        .menu_button(egui::RichText::new("⋯").size(pt(12.0)), |ui| {
            ui.set_min_width(190.0);
            add(ui)
        })
        .response;
    r.on_hover_text(tip);
}

/// Two-to-four exclusive options as a capsule segmented control.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str, &str)]) -> bool {
    let mut changed = false;
    egui::Frame::new().fill(Color32::from_rgb(232, 232, 237)).corner_radius(CornerRadius::same(15)).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for (v, label, tip) in options {
                let sel = *value == *v;
                let b = egui::Button::new(egui::RichText::new(*label).color(if sel { Color32::BLACK } else { Color32::from_gray(80) }))
                    .fill(if sel { Color32::WHITE } else { Color32::TRANSPARENT })
                    .stroke(if sel { Stroke::new(1.0_f32, Color32::from_gray(222)) } else { Stroke::NONE })
                    .corner_radius(CornerRadius::same(13))
                    .min_size(Vec2::new(0.0, H - 4.0));
                let r = ui.add(b);
                let r = if tip.is_empty() { r } else { r.on_hover_text(*tip) };
                if r.clicked() && !sel {
                    *value = *v;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// A combo box with a label inside the closed button: "Căn lề: Trái ▾".
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, id: impl std::hash::Hash, caption: &str, value: &mut T, options: &[(T, &str)], width: f32) -> bool {
    let cur = options.iter().find(|(v, _)| v == value).map(|(_, l)| *l).unwrap_or("");
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).width(width).selected_text(format!("{caption}: {cur}")).show_ui(ui, |ui| {
        for (v, l) in options {
            if ui.selectable_label(v == value, *l).clicked() && v != value {
                *value = *v;
                changed = true;
            }
        }
    });
    changed
}

/// Label of a dropdown button: text followed by a small centred chevron.
pub fn dd(text: &str) -> egui::WidgetText {
    dd_styled(text, theme::TEXT, false)
}

pub fn dd_styled(text: &str, color: Color32, bold: bool) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::default();
    let fam = if bold { theme::bold() } else { egui::FontFamily::Proportional };
    job.append(text, 0.0, egui::TextFormat { font_id: FontId::new(pt(10.0), fam), color, valign: egui::Align::Center, ..Default::default() });
    job.append(
        "▼",
        8.0,
        egui::TextFormat { font_id: FontId::proportional(pt(6.5)), color: color.gamma_multiply(0.75), valign: egui::Align::Center, ..Default::default() },
    );
    job.into()
}