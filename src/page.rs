//! Rendering of lesson pages (student view and editor previews).

use crate::markup::{self, TextLook};
use crate::math;
use crate::model::*;
use crate::theme::{self, pt};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const TEXT_PT: f32 = 13.0;

// ---------------------------------------------------------------- images

pub struct ImageCache {
    map: HashMap<PathBuf, Option<(TextureHandle, Vec2)>>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self { map: HashMap::new() }
    }

    pub fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<(TextureHandle, Vec2)> {
        if let Some(v) = self.map.get(path) {
            return v.clone();
        }
        let loaded = std::fs::read(path).ok().and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let ci = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let tex = ctx.load_texture(path.to_string_lossy(), ci, egui::TextureOptions::LINEAR);
            (tex, Vec2::new(size[0] as f32, size[1] as f32))
        });
        self.map.insert(path.to_path_buf(), loaded.clone());
        loaded
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }
}

/// Size used by the old software: natural pixel size, small pictures enlarged to fit 540x300.
pub fn auto_image_size(natural: Vec2) -> Vec2 {
    let rh = 300.0 / natural.y.max(1.0);
    let rw = 540.0 / natural.x.max(1.0);
    if rh > 1.0 && rw > 1.0 {
        natural * rh.min(rw)
    } else {
        natural
    }
}

// ---------------------------------------------------------------- hardware state

/// State of the panel controls shared by the control column and inline control blocks.
#[derive(Default)]
pub struct Hw {
    pub on: HashMap<String, bool>,
    pub radio: Option<String>,
    /// Strings waiting to be written to the serial port.
    pub outbox: Vec<String>,
}

impl Hw {
    pub fn is_on(&self, id: &str) -> bool {
        self.on.get(id).copied().unwrap_or(false)
    }
    pub fn set(&mut self, def: &SwitchDef, on: bool) {
        self.on.insert(def.id.clone(), on);
        self.outbox.push(if on { def.on.clone() } else { def.off.clone() });
    }
    pub fn toggle(&mut self, def: &SwitchDef) {
        let v = !self.is_on(&def.id);
        self.set(def, v);
    }
    pub fn select_radio(&mut self, r: &RadioDef) {
        self.radio = Some(r.id.clone());
        self.outbox.push(r.send.clone());
    }
}

// ---------------------------------------------------------------- page state

#[derive(Clone, Debug, Default)]
pub struct PageState {
    pub answers: Vec<Answer>,
    /// Display order of the options of each choice block.
    pub orders: Vec<Vec<usize>>,
    /// (block, option) shown in red after a wrong answer.
    pub wrong: Option<(usize, usize)>,
    pub hint: Option<String>,
    /// Feedback text of the last picked option per block.
    pub picked_feedback: HashMap<usize, String>,
}

pub fn shuffled_order(options: &[ChoiceOption], shuffle: bool) -> Vec<usize> {
    use rand::seq::SliceRandom;
    let mut free: Vec<usize> = (0..options.len()).filter(|i| !options[*i].pin).collect();
    if shuffle {
        free.shuffle(&mut rand::rng());
    }
    free.extend((0..options.len()).filter(|i| options[*i].pin));
    free
}

impl PageState {
    pub fn new(page: &Page, reveal: bool) -> Self {
        let mut s = PageState::default();
        for b in &page.blocks {
            let order = match b {
                Block::Choice { options, shuffle } => shuffled_order(options, *shuffle),
                _ => vec![],
            };
            s.orders.push(order);
            s.answers.push(if reveal { b.correct_answer() } else { empty_answer(b) });
        }
        s
    }

    pub fn all_correct(&self, page: &Page) -> bool {
        page.blocks.iter().enumerate().all(|(i, b)| b.check(self.answers.get(i).unwrap_or(&Answer::None)))
    }
}

pub fn empty_answer(b: &Block) -> Answer {
    match b {
        Block::Fill { blanks, .. } => Answer::Fill(vec![String::new(); blanks.len()]),
        _ => Answer::None,
    }
}

// ---------------------------------------------------------------- rendering

pub struct RenderCtx<'a> {
    pub images: &'a mut ImageCache,
    pub lesson_dir: &'a Path,
    pub panel: &'a PanelDef,
    pub hw: Option<&'a mut Hw>,
    /// Students may change answers.
    pub interactive: bool,
}

fn align_of(a: Align) -> egui::Align {
    match a {
        Align::Left | Align::Justify => egui::Align::LEFT,
        Align::Center => egui::Align::Center,
        Align::Right => egui::Align::RIGHT,
    }
}

pub fn text_look(size_pt: f32) -> TextLook {
    TextLook { size: pt(size_pt), color: theme::TEXT, bold: false, line_height: Some(pt(size_pt) * 1.2) }
}

/// Wrapped rich text taking the full available width.
/// Text containing `<m>` formulas goes through [`flow_layout`] so that fractions, roots and
/// matrices are drawn in 2D inside the line.
pub fn rich_text(ui: &mut Ui, src: &str, size_pt: f32, align: Align, color: Option<Color32>, bold: bool) -> egui::Response {
    let mut look = text_look(size_pt);
    if let Some(c) = color {
        look.color = c;
    }
    look.bold = bold;
    let width = ui.available_width().max(40.0);
    if src.contains("<m>") {
        let flow = ui.fonts(|f| flow_layout(f, src, &look, width, align));
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, flow.size.y), Sense::hover());
        paint_flow(ui.painter(), &flow, rect.min, look.color);
        return resp;
    }
    let mut job = markup::layout_job(src, &look, width, align_of(align));
    job.justify = align == Align::Justify;
    let galley = ui.fonts(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, galley.size().y), Sense::hover());
    // halign in the job is relative to the galley origin: x = 0 for left, width/2 for center, width for right
    let x = match align {
        Align::Center => rect.center().x,
        Align::Right => rect.right(),
        _ => rect.left(),
    };
    ui.painter().galley(egui::pos2(x, rect.top()), galley, look.color);
    resp
}

/// Text that is only as wide as it needs (for option labels).
pub fn rich_inline(ui: &mut Ui, src: &str, size_pt: f32, color: Color32, max_width: f32) -> egui::Response {
    let mut look = text_look(size_pt);
    look.color = color;
    if src.contains("<m>") {
        let flow = ui.fonts(|f| flow_layout(f, src, &look, max_width, Align::Left));
        let (rect, resp) = ui.allocate_exact_size(flow.size, Sense::click());
        paint_flow(ui.painter(), &flow, rect.min, color);
        return resp;
    }
    let job = markup::layout_job(src, &look, max_width, egui::Align::LEFT);
    let galley = ui.fonts(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::click());
    ui.painter().galley(rect.min, galley, color);
    resp
}

pub fn show_formula(ui: &mut Ui, tex: &str, size_pt: f32, align: Align) -> egui::Response {
    let size = pt(size_pt);
    let b = ui.fonts(|f| math::layout_formula(f, tex, size, theme::TEXT));
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, b.height() + 6.0), Sense::hover());
    let x = match align {
        Align::Center => rect.center().x - b.w / 2.0,
        Align::Right => rect.right() - b.w,
        _ => rect.left(),
    };
    math::paint(ui.painter(), &b, egui::pos2(x, rect.top() + 3.0 + b.asc), theme::TEXT);
    resp
}

fn callout_colors(kind: CalloutKind) -> (Color32, Color32) {
    match kind {
        CalloutKind::Info => (Color32::from_rgb(10, 110, 220), Color32::from_rgb(234, 243, 255)),
        CalloutKind::Tip => (Color32::from_rgb(30, 142, 62), Color32::from_rgb(232, 246, 236)),
        CalloutKind::Warning => (Color32::from_rgb(214, 120, 0), Color32::from_rgb(255, 245, 225)),
        CalloutKind::Important => (Color32::from_rgb(200, 20, 60), Color32::from_rgb(253, 234, 238)),
    }
}

pub fn show_table(ui: &mut Ui, rows: &[Vec<String>], header: bool, align: Align) {
    let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if ncols == 0 {
        return;
    }
    let width = ui.available_width();
    // column widths proportional to the longest cell, at least 60 px
    let mut natural = vec![60.0f32; ncols];
    ui.fonts(|f| {
        for (i, r) in rows.iter().enumerate() {
            let mut l = text_look(12.0);
            l.bold = header && i == 0;
            for (j, c) in r.iter().enumerate() {
                let job = markup::layout_job(c, &l, f32::INFINITY, egui::Align::LEFT);
                let w = f.layout_job(job).size().x + 16.0;
                natural[j] = natural[j].max(w.min(width * 0.6));
            }
        }
    });
    let total: f32 = natural.iter().sum();
    let scale = if total > width { width / total } else { 1.0 };
    let widths: Vec<f32> = natural.iter().map(|w| w * scale).collect();
    let table_w: f32 = widths.iter().sum();
    let x0 = match align {
        Align::Center => ui.cursor().left() + (width - table_w) / 2.0,
        Align::Right => ui.cursor().left() + width - table_w,
        _ => ui.cursor().left(),
    };
    let mut y = ui.cursor().top();
    let border = Color32::from_rgb(150, 150, 150);
    let mut cells = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let is_header = header && i == 0;
        let mut h: f32 = 0.0;
        let mut galleys = Vec::new();
        for (j, w) in widths.iter().enumerate() {
            let src = r.get(j).map(String::as_str).unwrap_or("");
            let mut l = text_look(12.0);
            l.bold = is_header;
            let job = markup::layout_job(src, &l, w - 12.0, egui::Align::Center);
            let g = ui.fonts(|f| f.layout_job(job));
            h = h.max(g.size().y + 10.0);
            galleys.push(g);
        }
        let mut x = x0;
        for (j, g) in galleys.into_iter().enumerate() {
            let rect = Rect::from_min_size(egui::pos2(x, y), Vec2::new(widths[j], h));
            cells.push((rect, g, is_header));
            x += widths[j];
        }
        y += h;
    }
    let total_rect = Rect::from_min_max(egui::pos2(x0, ui.cursor().top()), egui::pos2(x0 + table_w, y));
    ui.allocate_rect(Rect::from_min_max(egui::pos2(ui.cursor().left(), total_rect.top()), egui::pos2(ui.cursor().left() + width, y)), Sense::hover());
    let p = ui.painter();
    for (rect, g, is_header) in cells {
        if is_header {
            p.rect_filled(rect, 0.0, Color32::from_rgb(236, 236, 236));
        }
        p.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, border), StrokeKind::Middle);
        p.galley(egui::pos2(rect.center().x, rect.center().y - g.size().y / 2.0), g, theme::TEXT);
    }
}

pub fn show_image(ui: &mut Ui, rc: &mut RenderCtx, src: &str, width_pct: f32, align: Align, caption: &str) {
    let path = rc.lesson_dir.join(src);
    match rc.images.get(ui.ctx(), &path) {
        Some((tex, natural)) => {
            let avail = ui.available_width();
            let mut size = if width_pct > 0.0 {
                let w = avail * (width_pct / 100.0).clamp(0.05, 1.0);
                Vec2::new(w, w * natural.y / natural.x.max(1.0))
            } else {
                auto_image_size(natural)
            };
            if size.x > avail {
                size *= avail / size.x;
            }
            let (row, _) = ui.allocate_exact_size(Vec2::new(avail, size.y), Sense::hover());
            let x = match align {
                Align::Left | Align::Justify => row.left(),
                Align::Center => row.center().x - size.x / 2.0,
                Align::Right => row.right() - size.x,
            };
            let r = Rect::from_min_size(egui::pos2(x, row.top()), size);
            ui.painter().image(tex.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::hover());
            ui.painter().rect_stroke(r.shrink(2.0), CornerRadius::same(6), Stroke::new(1.0_f32, Color32::from_gray(180)), StrokeKind::Inside);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("Không tìm thấy ảnh: {src}"), FontId::proportional(pt(10.0)), Color32::from_gray(120));
        }
    }
    if !caption.is_empty() {
        ui.add_space(2.0);
        rich_text(ui, &format!("<i>{caption}</i>"), 11.0, Align::Center, Some(Color32::from_gray(80)), false);
    }
}

pub fn show_controls_block(ui: &mut Ui, rc: &mut RenderCtx, ids: &[String], caption: &str) {
    if !caption.is_empty() {
        rich_text(ui, caption, 11.0, Align::Left, None, true);
    }
    let defs: Vec<SwitchDef> = ids.iter().filter_map(|id| rc.panel.find_switch(id).cloned()).collect();
    if defs.is_empty() {
        ui.label(egui::RichText::new("(chưa chọn khóa nào)").color(Color32::GRAY));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for d in &defs {
            let on = rc.hw.as_ref().map(|h| h.is_on(&d.id)).unwrap_or(false);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(150.0, 46.0), Sense::hover());
            ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(2.0_f32, Color32::BLACK), StrokeKind::Inside);
            let label = Rect::from_min_max(egui::pos2(rect.left() + 2.0, rect.bottom() - 18.0), rect.right_bottom() - Vec2::new(2.0, 2.0));
            ui.painter().rect_filled(label, CornerRadius::same(5), theme::MAGENTA);
            ui.painter().text(label.center(), Align2::CENTER_CENTER, &d.label, FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
            let sw = Rect::from_min_max(rect.left_top() + Vec2::new(4.0, 2.0), egui::pos2(rect.right() - 4.0, label.top()));
            let enabled = rc.hw.is_some();
            let (clicked, _) = theme::switch(ui, sw, on, enabled);
            if clicked {
                if let Some(hw) = rc.hw.as_mut() {
                    hw.set(d, !on);
                }
            }
        }
    });
}

/// A content block (anything that is not the answer part of a question).
pub fn show_content_block(ui: &mut Ui, rc: &mut RenderCtx, b: &Block) {
    match b {
        Block::Text { text, align, size } => {
            rich_text(ui, text, size.unwrap_or(TEXT_PT), *align, None, false);
        }
        Block::Heading { text, level, align } => {
            let s = match level {
                1 => 16.0,
                2 => 14.5,
                _ => 13.5,
            };
            rich_text(ui, text, s, *align, Some(Color32::from_rgb(30, 30, 30)), true);
        }
        Block::Image { src, width, align, caption } => show_image(ui, rc, src, *width, *align, caption),
        Block::Math { tex, align, size } => {
            show_formula(ui, tex, size.unwrap_or(15.0), *align);
        }
        Block::Table { rows, header, align } => show_table(ui, rows, *header, *align),
        Block::Callout { kind, title, text } => {
            let (accent, bg) = callout_colors(*kind);
            let frame = egui::Frame::new().fill(bg).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin { left: 14, right: 10, top: 8, bottom: 8 });
            let r = frame
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let t = if title.is_empty() { kind.label().to_string() } else { title.clone() };
                    rich_text(ui, &t, 12.0, Align::Left, Some(accent), true);
                    rich_text(ui, text, 12.5, Align::Left, None, false);
                })
                .response
                .rect;
            ui.painter().rect_filled(Rect::from_min_size(r.left_top(), Vec2::new(4.0, r.height())), CornerRadius::same(2), accent);
        }
        Block::Fill { text, .. } => {
            rich_text(ui, &markup::with_blank_markers(text), TEXT_PT, Align::Left, None, false);
        }
        Block::Controls { ids, caption } => show_controls_block(ui, rc, ids, caption),
        Block::Divider => {
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(r, 0.0, Color32::from_gray(190));
            ui.add_space(4.0);
        }
        Block::Choice { .. } => {}
    }
}

/// Bordered card like the old "frame_6"/"answer_frame".
pub fn card<R>(ui: &mut Ui, title: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = egui::Frame::new()
        .stroke(Stroke::new(2.0_f32, theme::CARD_BORDER))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 10 });
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(t) = title {
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
                ui.painter().text(r.center(), Align2::CENTER_CENTER, t, FontId::new(pt(12.0), theme::bold()), Color32::BLACK);
            }
            add(ui)
        })
        .inner
}

/// The "Đáp án:" part of a question block.
pub fn show_answer_card(ui: &mut Ui, rc: &mut RenderCtx, idx: usize, b: &Block, st: &mut PageState) {
    card(ui, Some("Đáp án:"), |ui| match b {
        Block::Choice { options, .. } => {
            let order = st.orders.get(idx).cloned().filter(|o| o.len() == options.len()).unwrap_or_else(|| (0..options.len()).collect());
            let selected = match st.answers.get(idx) {
                Some(Answer::Choice(i)) => Some(*i),
                _ => None,
            };
            for (pos, &oi) in order.iter().enumerate() {
                let opt = &options[oi];
                let letter = (b'A' + (pos as u8).min(25)) as char;
                let red = st.wrong == Some((idx, oi));
                let color = if red { theme::WRONG } else { theme::TEXT };
                let row = ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.add_space(6.0);
                    let (rr, rresp) = ui.allocate_exact_size(Vec2::new(30.0, 25.0), Sense::click());
                    let c = rr.center();
                    let checked = selected == Some(oi);
                    let hovered = rresp.hovered();
                    if checked {
                        ui.painter().circle_filled(c, 10.0, theme::ACCENT);
                        ui.painter().circle_filled(c, 4.5, Color32::WHITE);
                    } else {
                        ui.painter().circle_filled(c, 10.0, if hovered { Color32::from_gray(235) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 5) });
                        ui.painter().circle_stroke(c, 10.0, Stroke::new(2.0_f32, Color32::from_rgb(0x99, 0x99, 0x99)));
                    }
                    ui.add_space(4.0);
                    let label = rich_inline(ui, &format!("{letter}. {}", opt.text), TEXT_PT, color, ui.available_width());
                    rresp.clicked() || label.clicked()
                });
                if row.inner && rc.interactive {
                    st.answers[idx] = Answer::Choice(oi);
                    if st.wrong.map(|(b, _)| b == idx).unwrap_or(false) && st.wrong != Some((idx, oi)) {
                        st.wrong = None;
                    }
                    st.picked_feedback.insert(idx, opt.feedback.clone());
                }
                if rc.interactive {
                    row.response.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            }
        }
        Block::Fill { blanks, .. } => {
            if !matches!(st.answers.get(idx), Some(Answer::Fill(_))) {
                if let Some(a) = st.answers.get_mut(idx) {
                    *a = Answer::Fill(vec![String::new(); blanks.len()]);
                }
            }
            for k in 0..blanks.len() {
                ui.horizontal(|ui| {
                    ui.set_min_height(40.0);
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("({})", k + 1)).font(FontId::new(pt(12.0), theme::bold())).color(Color32::BLACK));
                    ui.add_space(6.0);
                    if let Some(Answer::Fill(v)) = st.answers.get_mut(idx) {
                        if v.len() < blanks.len() {
                            v.resize(blanks.len(), String::new());
                        }
                        let hint = match blanks[k].kind {
                            BlankKind::Number => "Nhập số",
                            BlankKind::Text => "Nhập đáp án",
                        };
                        ui.add_enabled(
                            rc.interactive,
                            egui::TextEdit::singleline(&mut v[k])
                                .desired_width(250.0)
                                .min_size(Vec2::new(250.0, 31.0))
                                .vertical_align(egui::Align::Center)
                                .font(FontId::new(pt(11.0), egui::FontFamily::Proportional))
                                .hint_text(hint),
                        );
                    }
                });
            }
        }
        _ => {}
    });
}

/// Full page like the old "practice_frame": content cards, answer cards, hint bar.
pub fn show_page(ui: &mut Ui, rc: &mut RenderCtx, page: &Page, st: &mut PageState) {
    if st.answers.len() != page.blocks.len() {
        *st = PageState::new(page, false);
    }
    let has_q = page.has_questions();
    let mut i = 0;
    let mut first_card = true;
    let n = page.blocks.len();
    if n == 0 {
        return;
    }
    while i < n {
        // content run: blocks until (and including the text of) the next question
        let start = i;
        while i < n && !page.blocks[i].is_question() {
            i += 1;
        }
        let q = if i < n { Some(i) } else { None };
        let content: Vec<&Block> = page.blocks[start..i].iter().chain(q.and_then(|qi| match &page.blocks[qi] {
            b @ Block::Fill { .. } => Some(b),
            _ => None,
        })).collect();
        if !content.is_empty() {
            let title = if has_q && first_card { Some("Câu hỏi:") } else { None };
            card(ui, title, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for b in content {
                    show_content_block(ui, rc, b);
                }
            });
            first_card = false;
            ui.add_space(15.0);
        }
        if let Some(qi) = q {
            show_answer_card(ui, rc, qi, &page.blocks[qi], st);
            ui.add_space(15.0);
            i = qi + 1;
        }
    }
    if let Some(h) = &st.hint {
        let frame = egui::Frame::new()
            .fill(theme::HINT_BG)
            .stroke(Stroke::new(2.0_f32, theme::CARD_BORDER))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(egui::Margin::same(10));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            rich_text(ui, h, 12.0, Align::Left, Some(Color32::BLACK), false);
        });
    }
}

// ---------------------------------------------------------------- text + formula flow layout

enum Piece {
    /// Galley and the y of its baseline inside the galley.
    Text(std::sync::Arc<egui::Galley>, f32),
    Math(math::MBox),
}

impl Piece {
    fn width(&self) -> f32 {
        match self {
            Piece::Text(g, _) => g.size().x,
            Piece::Math(b) => b.w,
        }
    }
    fn asc_desc(&self) -> (f32, f32) {
        match self {
            Piece::Text(g, b) => (*b, g.size().y - *b),
            Piece::Math(m) => (m.asc, m.desc),
        }
    }
}

struct FlowLine {
    pieces: Vec<(f32, Piece)>,
    asc: f32,
    desc: f32,
}

pub struct Flow {
    lines: Vec<FlowLine>,
    pub size: Vec2,
}

/// Baseline of a galley: the glyph with the largest font is normal text (not a script).
fn galley_baseline(g: &egui::Galley) -> f32 {
    let mut best = (0.0f32, g.size().y * 0.8);
    for row in &g.rows {
        for gl in &row.glyphs {
            if gl.font_height > best.0 {
                best = (gl.font_height, row.rect.min.y + gl.pos.y);
            }
        }
    }
    best.1
}

fn text_piece(fonts: &egui::text::Fonts, runs: &[(String, markup::Style)], look: &TextLook) -> Option<Piece> {
    if runs.iter().all(|(t, _)| t.is_empty()) {
        return None;
    }
    let mut job = egui::text::LayoutJob::default();
    for (t, st) in runs {
        job.append(t, 0.0, markup::text_format(st, look));
    }
    let g = fonts.layout_job(job);
    let b = galley_baseline(&g);
    Some(Piece::Text(g, b))
}

/// Lays out markup that may contain `<m>` formulas: words and formulas are placed on lines,
/// a line holding only a formula is shown as a centred display formula.
pub fn flow_layout(fonts: &egui::text::Fonts, src: &str, look: &TextLook, width: f32, align: Align) -> Flow {
    let line_h = look.line_height.unwrap_or(look.size * 1.25);
    let mut lines: Vec<FlowLine> = Vec::new();
    let mut max_w: f32 = 0.0;
    for raw in src.split('\n') {
        let spans = markup::parse(raw);
        let visible: Vec<&markup::Span> = spans.iter().filter(|s| s.style.math || !s.text.trim().is_empty()).collect();
        if visible.is_empty() {
            lines.push(FlowLine { pieces: vec![], asc: line_h * 0.8, desc: line_h * 0.2 });
            continue;
        }
        if visible.len() == 1 && visible[0].style.math {
            let b = math::layout_formula(fonts, &visible[0].text, look.size * 1.15, visible[0].style.color.unwrap_or(look.color));
            let x = ((width - b.w) / 2.0).max(0.0);
            max_w = max_w.max(b.w);
            let (a, d) = (b.asc + 5.0, b.desc + 5.0);
            lines.push(FlowLine { pieces: vec![(x, Piece::Math(b))], asc: a, desc: d });
            continue;
        }
        // words: (pieces, width); a word is broken only at spaces
        let mut words: Vec<Vec<Piece>> = Vec::new();
        let mut cur: Vec<Piece> = Vec::new();
        let mut runs: Vec<(String, markup::Style)> = Vec::new();
        for s in &spans {
            if s.style.math {
                if let Some(p) = text_piece(fonts, &runs, look) {
                    cur.push(p);
                }
                runs.clear();
                let b = math::layout_formula(fonts, &s.text, look.size, s.style.color.unwrap_or(look.color));
                cur.push(Piece::Math(b));
                continue;
            }
            for ch in s.text.chars() {
                match runs.last_mut() {
                    Some((t, st)) if *st == s.style => t.push(ch),
                    _ => runs.push((ch.to_string(), s.style)),
                }
                if ch == ' ' || ch == '\t' {
                    if let Some(p) = text_piece(fonts, &runs, look) {
                        cur.push(p);
                    }
                    runs.clear();
                    words.push(std::mem::take(&mut cur));
                }
            }
        }
        if let Some(p) = text_piece(fonts, &runs, look) {
            cur.push(p);
        }
        if !cur.is_empty() {
            words.push(cur);
        }
        // greedy line breaking
        let mut line: Vec<(f32, Piece)> = Vec::new();
        let mut x = 0.0;
        let finish = |line: &mut Vec<(f32, Piece)>, x: f32, lines: &mut Vec<FlowLine>, max_w: &mut f32| {
            let mut asc = line_h * 0.8;
            let mut desc = line_h * 0.2;
            for (_, p) in line.iter() {
                let (a, d) = p.asc_desc();
                asc = asc.max(a);
                desc = desc.max(d);
            }
            let shift = match align {
                Align::Center => ((width - x) / 2.0).max(0.0),
                Align::Right => (width - x).max(0.0),
                _ => 0.0,
            };
            let pieces = std::mem::take(line).into_iter().map(|(px, p)| (px + shift, p)).collect();
            *max_w = max_w.max(x);
            lines.push(FlowLine { pieces, asc, desc });
        };
        for w in words {
            let ww: f32 = w.iter().map(|p| p.width()).sum();
            if x > 0.0 && x + ww > width {
                finish(&mut line, x, &mut lines, &mut max_w);
                x = 0.0;
            }
            for p in w {
                let pw = p.width();
                line.push((x, p));
                x += pw;
            }
        }
        finish(&mut line, x, &mut lines, &mut max_w);
    }
    let h: f32 = lines.iter().map(|l| l.asc + l.desc).sum();
    Flow { lines, size: Vec2::new(max_w.min(width).max(1.0), h) }
}

pub fn paint_flow(painter: &egui::Painter, flow: &Flow, origin: egui::Pos2, color: Color32) {
    let mut y = origin.y;
    for l in &flow.lines {
        let base = y + l.asc;
        for (x, p) in &l.pieces {
            match p {
                Piece::Text(g, b) => painter.galley(egui::pos2(origin.x + x, base - b), g.clone(), color),
                Piece::Math(m) => math::paint(painter, m, egui::pos2(origin.x + x, base), color),
            }
        }
        y += l.asc + l.desc;
    }
}