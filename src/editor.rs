//! Teacher editor: block-based authoring of lessons directly in the app.

use crate::app::App;
use crate::markup;
use crate::model::*;
use crate::page::{self, PageState, RenderCtx};
use crate::storage::DataDir;
use crate::theme::{self, pt};
use crate::ui_kit as kit;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::path::{Path, PathBuf};

#[derive(PartialEq, Clone, Copy)]
pub enum Bank {
    Practice,
    Test,
}

enum Pending {
    Open(usize, usize),
    NewLesson,
}

enum Dialog {
    None,
    Unsaved(Pending),
    NewLesson { title: String },
    DeleteLesson,
    DeletePage,
    Report { title: String, lines: Vec<String> },
    Help,
}

pub struct Editor {
    pub lesson_idx: usize,
    pub draft: Option<Lesson>,
    pub bank: Bank,
    pub page: usize,
    pub selected: Option<usize>,
    pub dirty: bool,
    pub closed: bool,
    preview: bool,
    preview_state: PageState,
    undo: Vec<String>,
    redo: Vec<String>,
    current: String,
    last_push: f64,
    dialog: Dialog,
    status: String,
    last_saved: String,
    scroll_top: bool,
    clipboard: Option<Block>,
    pending_open: Option<(usize, usize)>,
}

fn snapshot(l: &Lesson) -> String {
    serde_json::to_string(l).unwrap_or_default()
}

impl Editor {
    pub fn new(cur: usize, lessons: &[Lesson], page: usize) -> Self {
        let draft = lessons.get(cur).cloned();
        let current = draft.as_ref().map(snapshot).unwrap_or_default();
        Self {
            lesson_idx: cur,
            draft,
            bank: Bank::Practice,
            page,
            selected: None,
            dirty: false,
            closed: false,
            preview: false,
            preview_state: PageState::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            current,
            last_push: 0.0,
            dialog: Dialog::None,
            status: String::new(),
            last_saved: String::new(),
            scroll_top: true,
            clipboard: None,
            pending_open: None,
        }
    }

    pub fn title_bar(&self) -> String {
        match &self.draft {
            Some(l) => format!("Soạn bài: {}", l.title),
            None => "Soạn bài".into(),
        }
    }

    pub fn request_open(&mut self, li: usize, pi: usize) {
        if self.dirty {
            self.dialog = Dialog::Unsaved(Pending::Open(li, pi));
        } else {
            self.pending_open = Some((li, pi));
        }
    }

    fn pages(&self) -> &Vec<Page> {
        let l = self.draft.as_ref().expect("draft");
        match self.bank {
            Bank::Practice => &l.pages,
            Bank::Test => &l.test.questions,
        }
    }

    fn pages_mut(&mut self) -> &mut Vec<Page> {
        let bank = self.bank;
        let l = self.draft.as_mut().expect("draft");
        match bank {
            Bank::Practice => &mut l.pages,
            Bank::Test => &mut l.test.questions,
        }
    }

    pub fn save(&mut self, dd: &DataDir) -> Result<(), String> {
        if let Some(l) = self.draft.as_mut() {
            if l.pages.is_empty() {
                l.pages.push(Page::default());
            }
            if l.title.trim().is_empty() {
                l.title = "Bài chưa đặt tên".into();
            }
        }
        let Some(l) = &self.draft else { return Ok(()) };
        // keep a copy of the previous version
        let file = l.dir.join("lesson.json");
        if file.is_file() {
            let name = l.dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let bdir = dd.backups_dir().join("lessons").join(&name);
            let _ = std::fs::create_dir_all(&bdir);
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let _ = std::fs::copy(&file, bdir.join(format!("{stamp}.json")));
            prune_backups(&bdir, 30);
        }
        save_lesson(l)?;
        self.dirty = false;
        self.last_saved = format!("đã lưu lúc {}", chrono::Local::now().format("%H:%M:%S"));
        Ok(())
    }

    fn commit_to_app(&self, app: &mut App) {
        if let Some(l) = &self.draft {
            if let Some(slot) = app.lessons.get_mut(self.lesson_idx) {
                *slot = l.clone();
            }
            app.rebuild_sidebar();
        }
    }

    fn track_changes(&mut self, ctx: &egui::Context) {
        let Some(l) = &self.draft else { return };
        let snap = snapshot(l);
        if snap != self.current {
            let now = ctx.input(|i| i.time);
            if now - self.last_push > 0.8 || self.undo.is_empty() {
                self.undo.push(std::mem::take(&mut self.current));
                if self.undo.len() > 200 {
                    self.undo.remove(0);
                }
            }
            self.last_push = now;
            self.redo.clear();
            self.current = snap;
            self.dirty = true;
        }
    }

    fn restore(&mut self, snap: String) {
        if let Some(l) = &mut self.draft {
            if let Ok(mut n) = serde_json::from_str::<Lesson>(&snap) {
                n.dir = l.dir.clone();
                *l = n;
                self.current = snap;
                self.dirty = true;
                let len = self.pages().len();
                if self.page >= len {
                    self.page = len.saturating_sub(1);
                }
                self.selected = None;
            }
        }
    }

    fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            let cur = std::mem::take(&mut self.current);
            self.redo.push(cur);
            self.restore(s);
            self.last_push = 0.0;
        }
    }

    fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            let cur = std::mem::take(&mut self.current);
            self.undo.push(cur);
            self.restore(s);
            self.last_push = 0.0;
        }
    }

    fn open_lesson(&mut self, app: &mut App, li: usize, pi: usize) {
        self.lesson_idx = li;
        self.draft = app.lessons.get(li).cloned();
        self.current = self.draft.as_ref().map(snapshot).unwrap_or_default();
        self.undo.clear();
        self.redo.clear();
        self.dirty = false;
        self.bank = Bank::Practice;
        self.page = pi;
        self.selected = None;
        self.preview = false;
        self.scroll_top = true;
        app.cur = li;
        app.page = pi;
        app.enter_page(false);
    }

    // ------------------------------------------------------------ main ui

    pub fn ui(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        if let Some((li, pi)) = self.pending_open.take() {
            self.open_lesson(app, li, pi);
        }
        self.shortcuts(&ctx, app);
        self.handle_dropped_files(&ctx);
        if let Some(m) = ctx.data_mut(|d| d.remove_temp::<String>(Id::new("ed_status_msg"))) {
            self.status = m;
        }
        if !self.status.is_empty() {
            let msg = std::mem::take(&mut self.status);
            let err = !msg.starts_with("Đã");
            app.notify(&ctx, msg, err);
        }
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        self.toolbar(ui, app);
        ui.add_space(6.0);
        let body = ui.available_rect_before_wrap();
        ui.allocate_rect(body, Sense::hover());
        ui.painter().rect_filled(body, 0.0, theme::ED_BG);
        if self.draft.is_none() {
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(40.0)));
            c.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(egui::RichText::new("Panel này chưa có bài thí nghiệm").size(pt(15.0)).strong());
                ui.add_space(8.0);
                if ui.add(primary_button("+ Tạo bài mới")).clicked() {
                    self.dialog = Dialog::NewLesson { title: String::new() };
                }
                ui.add_space(6.0);
                if ui.button("Nhập từ file Excel cũ (.xlsm)…").clicked() {
                    self.import_excel(app);
                }
            });
            self.dialogs(&ctx, app);
            return;
        }
        let left_w = 260.0;
        let right_w = 300.0;
        let left = Rect::from_min_size(body.min, Vec2::new(left_w, body.height()));
        let right = Rect::from_min_max(egui::pos2(body.right() - right_w, body.top()), body.max);
        let center = Rect::from_min_max(egui::pos2(left.right(), body.top()), egui::pos2(right.left(), body.bottom()));
        ui.painter().rect_filled(left, 0.0, theme::ED_PANEL);
        ui.painter().rect_filled(right, 0.0, theme::ED_PANEL);
        ui.painter().line_segment([left.right_top(), left.right_bottom()], Stroke::new(1.0_f32, theme::ED_LINE));
        ui.painter().line_segment([right.left_top(), right.left_bottom()], Stroke::new(1.0_f32, theme::ED_LINE));
        {
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(left.shrink(8.0)));
            self.page_list(&mut c);
        }
        {
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(center.shrink2(Vec2::new(0.0, 0.0))));
            self.canvas(&mut c, app);
        }
        {
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(right.shrink(10.0)));
            self.inspector(&mut c, app);
        }
        self.track_changes(&ctx);
        self.dialogs(&ctx, app);
    }

    fn shortcuts(&mut self, ctx: &egui::Context, app: &mut App) {
        if !matches!(self.dialog, Dialog::None) || app.modal.is_some() {
            return;
        }
        let (save, undo, redo) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y) || i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z),
            )
        });
        if save {
            self.do_save(ctx, app);
        }
        if self.selected.is_some() && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.selected = None;
        }
        if undo && !ctx.wants_keyboard_input() {
            self.undo();
        }
        if redo && !ctx.wants_keyboard_input() {
            self.redo();
        }
        if !ctx.wants_keyboard_input() {
            let (pu, pd) = ctx.input(|i| (i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::PageDown)));
            if pu && self.page > 0 {
                self.set_page(self.page - 1);
            }
            if pd && self.draft.is_some() && self.page + 1 < self.pages().len() {
                self.set_page(self.page + 1);
            }
        }
    }

    fn do_save(&mut self, ctx: &egui::Context, app: &mut App) {
        match self.save(&app.dd) {
            Ok(()) => {
                self.commit_to_app(app);
                app.notify(ctx, "Đã lưu bài.", false);
            }
            Err(e) => app.notify(ctx, e, true),
        }
    }

    fn set_page(&mut self, p: usize) {
        self.page = p;
        self.selected = None;
        self.scroll_top = true;
        self.preview_state = PageState::default();
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if files.is_empty() || self.draft.is_none() || self.pages().is_empty() {
            return;
        }
        let mut at = self.selected.map(|s| s + 1).unwrap_or_else(|| self.pages()[self.page].blocks.len());
        for f in files {
            let ext = f.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp") {
                self.status = format!("Bỏ qua {} (chỉ nhận ảnh png/jpg/gif/bmp)", f.display());
                continue;
            }
            match self.copy_media(&f) {
                Ok(src) => {
                    let page = self.page;
                    self.pages_mut()[page].blocks.insert(at, Block::Image { src, width: 0.0, align: Align::Center, caption: String::new() });
                    self.selected = Some(at);
                    at += 1;
                }
                Err(e) => self.status = e,
            }
        }
    }

    fn copy_media(&self, src: &Path) -> Result<String, String> {
        let l = self.draft.as_ref().ok_or("Chưa mở bài")?;
        let media = l.media_dir();
        std::fs::create_dir_all(&media).map_err(|e| e.to_string())?;
        let stem = src.file_stem().map(|s| slugify(&s.to_string_lossy())).unwrap_or_else(|| "anh".into());
        let ext = src.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_else(|| "png".into());
        let mut name = format!("{stem}.{ext}");
        let mut k = 2;
        while media.join(&name).exists() {
            name = format!("{stem}-{k}.{ext}");
            k += 1;
        }
        std::fs::copy(src, media.join(&name)).map_err(|e| format!("Không chép được ảnh: {e}"))?;
        Ok(format!("media/{name}"))
    }

    fn paste_image(&self) -> Result<String, String> {
        let l = self.draft.as_ref().ok_or("Chưa mở bài")?;
        let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        let img = cb.get_image().map_err(|_| "Clipboard không có ảnh (hãy chụp/copy một ảnh trước).".to_string())?;
        let buf = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned()).ok_or("Ảnh trong clipboard không hợp lệ")?;
        let media = l.media_dir();
        std::fs::create_dir_all(&media).map_err(|e| e.to_string())?;
        let name = format!("dan-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"));
        buf.save(media.join(&name)).map_err(|e| e.to_string())?;
        Ok(format!("media/{name}"))
    }

    // ------------------------------------------------------------ toolbar

    fn toolbar(&mut self, ui: &mut Ui, app: &mut App) {
        let ctx = ui.ctx().clone();
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
        ui.painter().rect_filled(bar, CornerRadius::same(10), theme::ED_PANEL);
        ui.painter().rect_stroke(bar, CornerRadius::same(10), Stroke::new(1.0_f32, theme::ED_LINE), StrokeKind::Inside);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(Vec2::new(10.0, 7.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut c;
        ui.spacing_mut().item_spacing.x = 10.0;
        let has = self.draft.is_some();
        kit::group(ui, |ui| {
            if kit::icon_button(ui, "↶", "Hoàn tác (Ctrl+Z)", !self.undo.is_empty()).clicked() {
                self.undo();
            }
            if kit::icon_button(ui, "↷", "Làm lại (Ctrl+Y)", !self.redo.is_empty()).clicked() {
                self.redo();
            }
        });
        if has {
            let prev = self.bank;
            kit::segmented(
                ui,
                &mut self.bank,
                &[
                    (Bank::Practice, "Bài thực hành", "Các trang học viên đọc và trả lời theo thứ tự"),
                    (Bank::Test, "Câu kiểm tra", "Ngân hàng câu hỏi; khi kiểm tra phần mềm rút ngẫu nhiên"),
                ],
            );
            if self.bank != prev {
                self.set_page(0);
                if self.bank == Bank::Test && self.pages().is_empty() {
                    self.pages_mut().push(question_page());
                }
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ui.add(kit::secondary("Xong")).on_hover_text("Đóng trình soạn, quay lại giao diện học").clicked() {
                if self.dirty {
                    app.modal = Some(crate::dialogs::Modal::UnsavedThen(crate::dialogs::AfterUnsaved::CloseEditor));
                } else {
                    self.closed = true;
                }
            }
            let tip = if self.last_saved.is_empty() { "Lưu bài (Ctrl+S)".to_string() } else { format!("Lưu bài (Ctrl+S) — {}", self.last_saved) };
            let save = if self.dirty { kit::primary("  Lưu  ") } else { kit::secondary("Đã lưu ✓") };
            if ui.add_enabled(has && self.dirty, save).on_hover_text(&tip).on_disabled_hover_text(&tip).clicked() {
                self.do_save(&ctx, app);
            }
            ui.add_space(4.0);
            if kit::icon_button(ui, "?", "Hướng dẫn soạn bài", true).clicked() {
                self.dialog = Dialog::Help;
            }
            ui.menu_button(kit::dd("Bài học"), |ui| {
                ui.set_min_width(270.0);
                if kit::menu_entry(ui, "+", "Bài mới", "Tạo bài trống trong panel này") {
                    ui.close_menu();
                    self.dialog = if self.dirty { Dialog::Unsaved(Pending::NewLesson) } else { Dialog::NewLesson { title: String::new() } };
                }
                if kit::menu_entry(ui, "⇩", "Nhập từ Excel cũ", "Chuyển file .xlsm của phần mềm cũ") {
                    ui.close_menu();
                    self.import_excel(app);
                }
                if has {
                    ui.separator();
                    if kit::menu_entry(ui, "⧉", "Nhân bản bài này", "") {
                        ui.close_menu();
                        self.duplicate_lesson(app);
                    }
                    if self.lesson_idx > 0 && kit::menu_entry(ui, "▲", "Chuyển bài lên trên", "") {
                        ui.close_menu();
                        self.move_lesson(app, -1);
                    }
                    if self.lesson_idx + 1 < app.lessons.len() && kit::menu_entry(ui, "▼", "Chuyển bài xuống dưới", "") {
                        ui.close_menu();
                        self.move_lesson(app, 1);
                    }
                    ui.separator();
                    if kit::menu_action(ui, "Xoá bài này…", true) {
                        ui.close_menu();
                        self.dialog = Dialog::DeleteLesson;
                    }
                }
            })
            .response
            .on_hover_text("Tạo, nhập, sắp xếp, xoá bài");
            if has {
                let label = if self.preview { "◉  Đang xem thử" } else { "◎  Xem thử" };
                let b = if self.preview { kit::primary(label) } else { kit::secondary(label) };
                if ui.add(b).on_hover_text("Làm thử trang này như học viên").clicked() {
                    self.preview = !self.preview;
                    self.preview_state = PageState::default();
                }
            }
        });
    }

    // ------------------------------------------------------------ pages list

    fn page_list(&mut self, ui: &mut Ui) {
        let title = if self.bank == Bank::Practice { "Trang" } else { "Câu kiểm tra" };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).font(FontId::new(pt(10.5), theme::bold())));
            ui.label(egui::RichText::new(format!("{}", self.pages().len())).color(theme::ED_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = ui.menu_button(egui::RichText::new("+").size(pt(13.0)).strong(), |ui| {
                    ui.set_min_width(270.0);
                    let at = (self.page + 1).min(self.pages().len());
                    let mut add = None;
                    if kit::menu_entry(ui, "¶", "Trang trống", "Một đoạn văn để bắt đầu") {
                        add = Some(Page { blocks: vec![Block::new_text()], ..Default::default() });
                    }
                    if kit::menu_entry(ui, "▣", "Lý thuyết", "Đoạn văn kèm hình minh hoạ") {
                        add = Some(Page {
                            blocks: vec![Block::new_text(), Block::Image { src: String::new(), width: 0.0, align: Align::Center, caption: String::new() }],
                            ..Default::default()
                        });
                    }
                    if kit::menu_entry(ui, "◉", "Câu trắc nghiệm", "Câu hỏi và các đáp án lựa chọn") {
                        add = Some(question_page());
                    }
                    if kit::menu_entry(ui, "▭", "Câu điền đáp án", "Học viên gõ kết quả đo/tính") {
                        add = Some(Page { blocks: vec![Block::new_fill()], ..Default::default() });
                    }
                    if let Some(p) = add {
                        self.pages_mut().insert(at, p);
                        self.set_page(at);
                        ui.close_menu();
                    }
                });
                r.response.on_hover_text("Thêm trang sau trang đang chọn");
            });
        });
        ui.add_space(6.0);
        let mut action: Option<(&str, usize)> = None;
        egui::ScrollArea::vertical().id_salt("ed_pages").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let n = self.pages().len();
            for i in 0..n {
                let p = &self.pages()[i];
                let sel = i == self.page;
                let summary = p.content_summary();
                let has_q = p.has_questions();
                let section = p.section.clone();
                let imgs = p.blocks.iter().any(|b| matches!(b, Block::Image { .. }));
                let w = ui.available_width();
                let h = if section.is_some() { 64.0 } else { 48.0 };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                let fill = if sel {
                    Color32::from_rgb(226, 238, 255)
                } else if resp.hovered() {
                    Color32::from_rgb(242, 242, 246)
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                let mut y = rect.top() + 7.0;
                if let Some(s) = &section {
                    let t = if s.trim().is_empty() { "Mục mới".to_string() } else { truncate(s, 28) };
                    ui.painter().text(egui::pos2(rect.left() + 34.0, y), Align2::LEFT_TOP, t, FontId::new(pt(8.5), theme::bold()), theme::ED_BLUE);
                    y += 16.0;
                }
                ui.painter().text(egui::pos2(rect.left() + 18.0, y + 1.0), Align2::CENTER_TOP, format!("{}", i + 1), FontId::new(pt(8.5), theme::bold()), theme::ED_MUTED);
                let galley = ui.fonts(|f| {
                    let mut job = egui::text::LayoutJob::simple(summary.clone(), FontId::proportional(pt(9.0)), theme::TEXT, w - 64.0);
                    job.wrap.max_rows = 2;
                    f.layout_job(job)
                });
                ui.painter().galley(egui::pos2(rect.left() + 34.0, y), galley, theme::TEXT);
                // markers
                let mut mx = rect.right() - 10.0;
                for (on, col, tip) in [(has_q, theme::MAGENTA, "?"), (imgs, Color32::from_rgb(30, 142, 62), "▣")] {
                    if on {
                        ui.painter().text(egui::pos2(mx, rect.bottom() - 10.0), Align2::RIGHT_CENTER, tip, FontId::new(pt(8.0), theme::bold()), col);
                        mx -= 14.0;
                    }
                }
                let resp = resp.on_hover_text(match (has_q, imgs) {
                    (true, true) => "Trang có câu hỏi và hình ảnh",
                    (true, false) => "Trang có câu hỏi",
                    (false, true) => "Trang có hình ảnh",
                    _ => "Trang nội dung",
                });
                if resp.clicked() {
                    action = Some(("open", i));
                }
                if sel || resp.hovered() {
                    let mr = Rect::from_min_size(egui::pos2(rect.right() - 30.0, rect.top() + 4.0), Vec2::new(26.0, 22.0));
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(mr).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    c.visuals_mut().button_frame = false;
                    kit::more_menu(&mut c, "Thao tác với trang", |ui| {
                        if kit::menu_action(ui, "Nhân bản trang", false) {
                            action = Some(("dup", i));
                            ui.close_menu();
                        }
                        if i > 0 && kit::menu_action(ui, "Chuyển lên", false) {
                            action = Some(("up", i));
                            ui.close_menu();
                        }
                        if i + 1 < n && kit::menu_action(ui, "Chuyển xuống", false) {
                            action = Some(("down", i));
                            ui.close_menu();
                        }
                        ui.separator();
                        if kit::menu_action(ui, "Xoá trang…", true) {
                            action = Some(("del", i));
                            ui.close_menu();
                        }
                    });
                }
            }
        });
        match action {
            Some(("open", i)) => self.set_page(i),
            Some(("dup", i)) if i < self.pages().len() => {
                let p = self.pages()[i].clone();
                self.pages_mut().insert(i + 1, p);
                self.set_page(i + 1);
            }
            Some(("up", i)) if i > 0 => {
                self.pages_mut().swap(i, i - 1);
                self.set_page(i - 1);
            }
            Some(("down", i)) if i + 1 < self.pages().len() => {
                self.pages_mut().swap(i, i + 1);
                self.set_page(i + 1);
            }
            Some(("del", i)) if i < self.pages().len() => {
                self.page = i;
                self.dialog = Dialog::DeletePage;
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ canvas

    fn canvas(&mut self, ui: &mut Ui, app: &mut App) {
        if self.pages().is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(egui::RichText::new("Chưa có trang nào").size(pt(13.0)).color(theme::ED_MUTED));
                ui.add_space(8.0);
                if ui.add(kit::primary("  + Thêm trang  ")).clicked() {
                    let p = if self.bank == Bank::Test { question_page() } else { Page { blocks: vec![Block::new_text()], ..Default::default() } };
                    self.pages_mut().push(p);
                    self.set_page(0);
                }
            });
            return;
        }
        if self.page >= self.pages().len() {
            self.page = self.pages().len() - 1;
        }
        let mut sa = egui::ScrollArea::vertical().id_salt(("ed_canvas", self.page, self.bank == Bank::Test)).auto_shrink([false, false]);
        if self.scroll_top {
            sa = sa.vertical_scroll_offset(0.0);
            self.scroll_top = false;
        }
        let panel = app.panel().clone();
        let lesson_dir = self.draft.as_ref().map(|l| l.dir.clone()).unwrap_or_default();
        sa.show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 16, bottom: 40 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let page_no = self.page;
                let bank = if self.bank == Bank::Test { "Câu kiểm tra" } else { "Trang" };
                ui.label(egui::RichText::new(format!("{bank} {} / {}", page_no + 1, self.pages().len())).color(theme::ED_MUTED).size(pt(9.0)));
                ui.add_space(6.0);
                let paper = egui::Frame::new()
                    .fill(Color32::WHITE)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0_f32, theme::ED_LINE))
                    .shadow(egui::Shadow { offset: [0, 2], blur: 12, spread: 0, color: Color32::from_black_alpha(14) });
                if self.preview {
                    paper.inner_margin(egui::Margin::same(20)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let pg = self.pages()[page_no].clone();
                        if self.preview_state.answers.len() != pg.blocks.len() {
                            self.preview_state = PageState::new(&pg, false);
                        }
                        let mut rc = RenderCtx { images: &mut app.images, lesson_dir: &lesson_dir, panel: &panel, hw: Some(&mut app.hw), interactive: true };
                        page::show_page(ui, &mut rc, &pg, &mut self.preview_state);
                        if pg.has_questions() {
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if ui.add(kit::primary("  Kiểm tra đáp án  ")).clicked() {
                                    let ok = self.preview_state.all_correct(&pg);
                                    self.preview_state.hint = Some(if ok { "Chính xác! Học viên sẽ được sang trang sau.".into() } else { "Đáp án sai, hãy kiểm tra lại!".into() });
                                }
                                if ui.add(kit::secondary("Làm lại")).clicked() {
                                    self.preview_state = PageState::new(&pg, false);
                                }
                            });
                        }
                    });
                    return;
                }
                paper.inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 14 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let n = self.pages()[page_no].blocks.len();
                    let mut op: Option<BlockOp> = None;
                    if n == 0 {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Trang trống — bấm \"Thêm khối\" để bắt đầu.").color(theme::ED_MUTED));
                    }
                    for i in 0..n {
                        if let Some(o) = insert_bar(ui, i, self.clipboard.as_ref()) {
                            op = Some(o);
                        }
                        let selected = self.selected == Some(i);
                        let mut block = self.pages()[page_no].blocks[i].clone();
                        let before = block.clone();
                        let resp = self.block_frame(ui, i, n, selected, &mut block, &panel, &lesson_dir, app, &mut op);
                        if block != before {
                            self.pages_mut()[page_no].blocks[i] = block;
                        }
                        if resp {
                            self.selected = Some(i);
                        }
                    }
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        let r = ui.menu_button(kit::dd_styled("+  Thêm khối", theme::ED_BLUE, true), |ui| {
                            if let Some(b) = block_menu(ui, self.clipboard.as_ref()) {
                                op = Some(BlockOp::Insert(n, b));
                                ui.close_menu();
                            }
                        });
                        r.response.on_hover_text("Thêm nội dung vào cuối trang");
                    });
                    if let Some(o) = op {
                        self.apply_op(o, app);
                    }
                });
            });
        });
    }

    fn apply_op(&mut self, op: BlockOp, app: &mut App) {
        let page = self.page;
        let len = self.pages()[page].blocks.len();
        match op {
            BlockOp::Insert(at, b) => {
                let at = at.min(len);
                let is_image = matches!(&b, Block::Image { src, .. } if src.is_empty());
                self.pages_mut()[page].blocks.insert(at, b);
                self.selected = Some(at);
                if is_image {
                    self.pick_image_for(at, app);
                }
            }
            BlockOp::Delete(i) if i < len => {
                self.pages_mut()[page].blocks.remove(i);
                self.selected = None;
            }
            BlockOp::Move(i, d) => {
                let j = i as i32 + d;
                if j >= 0 && (j as usize) < len {
                    self.pages_mut()[page].blocks.swap(i, j as usize);
                    self.selected = Some(j as usize);
                }
            }
            BlockOp::Duplicate(i) if i < len => {
                let b = self.pages()[page].blocks[i].clone();
                self.pages_mut()[page].blocks.insert(i + 1, b);
                self.selected = Some(i + 1);
            }
            BlockOp::Copy(i) if i < len => {
                self.clipboard = Some(self.pages()[page].blocks[i].clone());
                self.status = "Đã sao chép khối — mở trang khác rồi chọn \"Dán khối\" trong menu Thêm khối".into();
            }
            BlockOp::PickImage(i) => self.pick_image_for(i, app),
            BlockOp::PasteImage(i) => match self.paste_image() {
                Ok(src) => {
                    if let Some(Block::Image { src: s, .. }) = self.pages_mut()[page].blocks.get_mut(i) {
                        *s = src;
                    }
                }
                Err(e) => self.status = e,
            },
            _ => {}
        }
    }

    fn pick_image_for(&mut self, i: usize, _app: &mut App) {
        if let Some(f) = rfd::FileDialog::new().set_title("Chọn ảnh").add_filter("Ảnh", &["png", "jpg", "jpeg", "gif", "bmp"]).pick_file() {
            match self.copy_media(&f) {
                Ok(src) => {
                    let page = self.page;
                    if let Some(Block::Image { src: s, .. }) = self.pages_mut()[page].blocks.get_mut(i) {
                        *s = src;
                    }
                }
                Err(e) => self.status = e,
            }
        }
    }

    /// Draws one block (preview or editor). Returns true when the block was clicked.
    #[allow(clippy::too_many_arguments)]
    fn block_frame(
        &mut self,
        ui: &mut Ui,
        i: usize,
        n: usize,
        selected: bool,
        block: &mut Block,
        panel: &PanelDef,
        lesson_dir: &Path,
        app: &mut App,
        op: &mut Option<BlockOp>,
    ) -> bool {
        let id = Id::new(("blk", self.page, i, self.bank == Bank::Test));
        if !selected {
            let inner = egui::Frame::new().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut rc = RenderCtx { images: &mut app.images, lesson_dir, panel, hw: None, interactive: false };
                preview_block(ui, &mut rc, block);
            });
            let rect = inner.response.rect;
            let resp = ui.interact(rect, id, Sense::click());
            if resp.hovered() {
                ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, Color32::from_rgb(170, 200, 250)), StrokeKind::Inside);
                let t = format!("{} · bấm để sửa", block.kind_label());
                let g = ui.painter().layout_no_wrap(t, FontId::proportional(pt(8.0)), Color32::WHITE);
                let tag = Rect::from_min_size(egui::pos2(rect.right() - g.size().x - 14.0, rect.top() - 9.0), g.size() + Vec2::new(10.0, 4.0));
                ui.painter().rect_filled(tag, CornerRadius::same(5), theme::ED_BLUE);
                ui.painter().galley(tag.min + Vec2::new(5.0, 2.0), g, Color32::WHITE);
            }
            return resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        }
        let frame = egui::Frame::new()
            .fill(Color32::from_rgb(250, 251, 253))
            .stroke(Stroke::new(1.5_f32, theme::ED_BLUE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin { left: 12, right: 8, top: 6, bottom: 12 });
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(block.kind_label()).font(FontId::new(pt(9.5), theme::bold())).color(theme::ED_BLUE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if kit::icon_button(ui, "✕", "Bỏ chọn (Esc)", true).clicked() {
                        self.selected = None;
                    }
                    ui.visuals_mut().button_frame = false;
                    kit::more_menu(ui, "Thêm thao tác", |ui| {
                        if kit::menu_action(ui, "Nhân bản khối", false) {
                            *op = Some(BlockOp::Duplicate(i));
                            ui.close_menu();
                        }
                        if kit::menu_action(ui, "Sao chép để dán sang trang khác", false) {
                            *op = Some(BlockOp::Copy(i));
                            ui.close_menu();
                        }
                        ui.separator();
                        if kit::menu_action(ui, "Xoá khối", true) {
                            *op = Some(BlockOp::Delete(i));
                            ui.close_menu();
                        }
                    });
                    kit::group(ui, |ui| {
                        if kit::icon_button(ui, "▼", "Chuyển xuống", i + 1 < n).clicked() {
                            *op = Some(BlockOp::Move(i, 1));
                        }
                        if kit::icon_button(ui, "▲", "Chuyển lên", i > 0).clicked() {
                            *op = Some(BlockOp::Move(i, -1));
                        }
                    });
                });
            });
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            block_editor(ui, id, block, panel, i, op);
            let pv_id = Id::new("ed_preview_open");
            let mut open = ui.data(|d| d.get_temp::<bool>(pv_id).unwrap_or(true));
            if !matches!(block, Block::Divider) {
                ui.add_space(2.0);
                let arrow = if open { "▼  Xem trước" } else { "▶  Xem trước" };
                let r = ui.add(egui::Label::new(egui::RichText::new(arrow).size(pt(8.5)).color(theme::ED_MUTED)).sense(Sense::click()));
                if r.on_hover_text("Ẩn/hiện bản xem trước").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(pv_id, open));
                }
            }
            if open && !matches!(block, Block::Divider) {
                egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, theme::ED_LINE)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut rc = RenderCtx { images: &mut app.images, lesson_dir, panel, hw: None, interactive: false };
                    preview_block(ui, &mut rc, block);
                });
            }
        });
        false
    }

    // ------------------------------------------------------------ inspector

    fn inspector(&mut self, ui: &mut Ui, app: &mut App) {
        egui::ScrollArea::vertical().id_salt("ed_inspector").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let panel = app.panel().clone();
            let page_no = self.page;
            let bank = self.bank;
            kit::section(ui, "Bài học");
            if let Some(l) = self.draft.as_mut() {
                kit::label(ui, "Tên bài");
                ui.add(egui::TextEdit::singleline(&mut l.title).desired_width(f32::INFINITY).margin(Vec2::new(8.0, 6.0)));
                let n_img = l.pages.iter().flat_map(|p| &p.blocks).filter(|b| matches!(b, Block::Image { .. })).count();
                let n_q = l.pages.iter().filter(|p| p.has_questions()).count();
                ui.label(egui::RichText::new(format!("{} trang · {} câu hỏi · {} ảnh · {} câu kiểm tra", l.pages.len(), n_q, n_img, l.test.questions.len())).color(theme::ED_MUTED).size(pt(8.5)));
                if bank == Bank::Test {
                    ui.add_space(8.0);
                    ui.separator();
                    kit::section(ui, "Bài kiểm tra");
                    let bank_n = l.test.questions.len();
                    ui.horizontal(|ui| {
                        kit::label(ui, "Số câu mỗi lần kiểm tra");
                        kit::help(ui, "Mỗi lần học viên làm bài, phần mềm rút ngẫu nhiên số câu này từ ngân hàng câu hỏi bên trái.");
                    });
                    let mut custom = l.test.pick > 0;
                    let def = format!("Theo panel ({})", panel.max_test_questions);
                    if kit::segmented(ui, &mut custom, &[(false, def.as_str(), "Dùng số câu đặt trong Cài đặt → Panel"), (true, "Tự đặt", "Đặt riêng cho bài này")]) {
                        l.test.pick = if custom { panel.max_test_questions.min(bank_n.max(1)) } else { 0 };
                    }
                    if custom {
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut l.test.pick).range(1..=200).suffix(" câu"));
                        });
                    }
                    let pick = if l.test.pick > 0 { l.test.pick } else { panel.max_test_questions };
                    let real = pick.min(bank_n);
                    let note = if bank_n == 0 {
                        "Ngân hàng chưa có câu hỏi — học viên sẽ không thấy nút Làm bài kiểm tra.".to_string()
                    } else if pick > bank_n {
                        format!("Ngân hàng chỉ có {bank_n} câu nên mỗi lần kiểm tra dùng cả {real} câu.")
                    } else {
                        format!("Mỗi lần rút {real} trong {bank_n} câu.")
                    };
                    ui.label(egui::RichText::new(note).color(theme::ED_MUTED).size(pt(8.5)));
                }
            }
            if self.draft.is_none() || self.pages().is_empty() {
                return;
            }
            ui.add_space(8.0);
            ui.separator();
            kit::section(ui, if bank == Bank::Practice { "Trang đang chọn" } else { "Câu kiểm tra đang chọn" });
            let page = &mut self.pages_mut()[page_no];
            if bank == Bank::Practice {
                ui.horizontal(|ui| {
                    let mut is_section = page.section.is_some();
                    if ui.checkbox(&mut is_section, "Bắt đầu mục mới").changed() {
                        page.section = if is_section { Some(String::new()) } else { None };
                    }
                    kit::help(ui, "Trang được liệt kê như một mục con dưới tên bài ở cột trái, học viên bấm vào để mở nhanh.");
                });
                if let Some(s) = page.section.as_mut() {
                    ui.add(egui::TextEdit::singleline(s).hint_text("Tên mục, VD: 1.2. Tạo tín hiệu PAM").desired_width(f32::INFINITY).margin(Vec2::new(8.0, 6.0)));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    kit::label(ui, "Tự đặt khóa khi mở trang");
                    kit::help(ui, "Khi học viên mở trang này, phần mềm tự gửi lệnh bật/tắt các khóa đã chọn xuống panel.");
                });
                let switches: Vec<SwitchDef> = panel.all_switches().into_iter().cloned().collect();
                let mut remove = None;
                for (k, a) in page.on_enter.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("act", k))
                            .width(110.0)
                            .selected_text(switches.iter().find(|s| s.id == a.id).map(|s| s.label.clone()).unwrap_or_else(|| a.id.clone()))
                            .show_ui(ui, |ui| {
                                for s in &switches {
                                    ui.selectable_value(&mut a.id, s.id.clone(), &s.label);
                                }
                            });
                        kit::segmented(ui, &mut a.on, &[(true, "Bật", ""), (false, "Tắt", "")]);
                        if kit::icon_button(ui, "✕", "Bỏ", true).clicked() {
                            remove = Some(k);
                        }
                    });
                }
                if let Some(k) = remove {
                    page.on_enter.remove(k);
                }
                if switches.is_empty() {
                    ui.label(egui::RichText::new("Panel chưa khai báo khóa (Cài đặt → Panel và điều khiển khóa).").color(theme::ED_MUTED).size(pt(8.5)));
                } else if ui.add(kit::secondary("+ Thêm khóa")).clicked() {
                    page.on_enter.push(ControlAction { id: switches[0].id.clone(), on: true });
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                kit::label(ui, "Ghi chú giáo viên");
                kit::help(ui, "Chỉ giáo viên thấy trong trình soạn, không hiển thị cho học viên.");
            });
            ui.add(egui::TextEdit::multiline(&mut page.notes).desired_rows(3).desired_width(f32::INFINITY).margin(Vec2::new(8.0, 6.0)));
        });
    }

    // ------------------------------------------------------------ lessons on disk

    fn import_excel(&mut self, app: &mut App) {
        let Some(files) = rfd::FileDialog::new().set_title("Chọn file bài thí nghiệm Excel").add_filter("Excel", &["xlsm", "xlsx"]).pick_files() else {
            return;
        };
        let root = app.dd.lessons_root().join(&app.panel().id);
        let mut lines = Vec::new();
        let mut last = None;
        for f in files {
            let stem = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let dir = unique_lesson_dir(&root, app.lessons.len() + 1, &slugify(&stem));
            match crate::legacy::import_xlsm(&f, &dir).and_then(|rep| save_lesson(&rep.lesson).map(|_| rep)) {
                Ok(rep) => {
                    lines.push(format!("✔ {}: {} trang, {} câu kiểm tra, {} ảnh", rep.lesson.title, rep.lesson.pages.len(), rep.lesson.test.questions.len(), rep.images));
                    lines.extend(rep.warnings.into_iter().map(|w| format!("    ! {w}")));
                    last = Some(dir);
                }
                Err(e) => lines.push(format!("✘ {}: {e}", f.display())),
            }
            app.reload_lessons();
        }
        if let Some(d) = last {
            if let Some(li) = app.lessons.iter().position(|l| l.dir == d) {
                self.open_lesson(app, li, 0);
            }
        }
        self.dialog = Dialog::Report { title: "Nhập bài từ Excel".into(), lines };
    }

    fn duplicate_lesson(&mut self, app: &mut App) {
        let Some(l) = self.draft.clone() else { return };
        let root = app.dd.lessons_root().join(&app.panel().id);
        let dir = unique_lesson_dir(&root, app.lessons.len() + 1, &format!("{}-ban-sao", slugify(&l.title)));
        if let Err(e) = crate::storage::copy_dir(&l.dir, &dir) {
            self.status = format!("Không nhân bản được: {e}");
            return;
        }
        let mut copy = l;
        copy.dir = dir.clone();
        copy.title = format!("{} (bản sao)", copy.title);
        let _ = save_lesson(&copy);
        app.reload_lessons();
        if let Some(li) = app.lessons.iter().position(|x| x.dir == dir) {
            self.open_lesson(app, li, 0);
        }
    }

    fn move_lesson(&mut self, app: &mut App, d: i32) {
        let j = self.lesson_idx as i32 + d;
        if j < 0 || j as usize >= app.lessons.len() {
            return;
        }
        if self.dirty {
            if let Err(e) = self.save(&app.dd) {
                self.status = e;
                return;
            }
        }
        let mut order: Vec<PathBuf> = app.lessons.iter().map(|l| l.dir.clone()).collect();
        order.swap(self.lesson_idx, j as usize);
        match renumber(&order) {
            Ok(_) => {
                app.images.clear();
                app.reload_lessons();
                self.open_lesson(app, j as usize, self.page);
            }
            Err(e) => self.status = e,
        }
    }

    fn delete_lesson(&mut self, app: &mut App) {
        let Some(l) = &self.draft else { return };
        let name = l.dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let bin = app.dd.root.join("recycle_bin").join(format!("{}-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"), name));
        let _ = std::fs::create_dir_all(bin.parent().unwrap());
        match std::fs::rename(&l.dir, &bin) {
            Ok(()) => {
                app.reload_lessons();
                let order: Vec<PathBuf> = app.lessons.iter().map(|l| l.dir.clone()).collect();
                let _ = renumber(&order);
                app.reload_lessons();
                self.status = format!("Đã chuyển bài vào {}", bin.display());
                let li = self.lesson_idx.min(app.lessons.len().saturating_sub(1));
                if app.lessons.is_empty() {
                    self.draft = None;
                } else {
                    self.open_lesson(app, li, 0);
                }
            }
            Err(e) => self.status = format!("Không xoá được: {e}"),
        }
    }

    fn new_lesson(&mut self, app: &mut App, title: &str) {
        let root = app.dd.lessons_root().join(&app.panel().id);
        let dir = unique_lesson_dir(&root, app.lessons.len() + 1, &slugify(title));
        let mut l = Lesson::new(title);
        l.dir = dir.clone();
        l.pages = vec![Page {
            section: None,
            blocks: vec![Block::Heading { text: title.to_string(), level: 1, align: Align::Center }, Block::new_text()],
            ..Default::default()
        }];
        match save_lesson(&l) {
            Ok(()) => {
                app.reload_lessons();
                if let Some(li) = app.lessons.iter().position(|x| x.dir == dir) {
                    self.open_lesson(app, li, 0);
                }
            }
            Err(e) => self.status = e,
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context, app: &mut App) {
        let dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut keep = None;
        match dialog {
            Dialog::None => {}
            Dialog::Unsaved(p) => {
                let r = egui::Modal::new(Id::new("ed_unsaved")).show(ctx, |ui| {
                    ui.set_width(360.0);
                    ui.heading("Lưu thay đổi?");
                    ui.label("Bài đang soạn có thay đổi chưa lưu.");
                    ui.add_space(10.0);
                    let mut r = 0;
                    ui.horizontal(|ui| {
                        if ui.add(primary_button("Lưu")).clicked() {
                            r = 1;
                        }
                        if ui.button("Không lưu").clicked() {
                            r = 2;
                        }
                        if ui.button("Huỷ").clicked() {
                            r = 3;
                        }
                    });
                    r
                });
                match r.inner {
                    1 | 2 => {
                        if r.inner == 1 {
                            if let Err(e) = self.save(&app.dd) {
                                self.status = e;
                                return;
                            }
                            self.commit_to_app(app);
                        }
                        match p {
                            Pending::Open(li, pi) => self.open_lesson(app, li, pi),
                            Pending::NewLesson => keep = Some(Dialog::NewLesson { title: String::new() }),
                        }
                    }
                    3 => {}
                    _ => keep = Some(Dialog::Unsaved(p)),
                }
            }
            Dialog::NewLesson { mut title } => {
                let r = egui::Modal::new(Id::new("ed_new")).show(ctx, |ui| {
                    ui.set_width(420.0);
                    ui.heading("Bài thí nghiệm mới");
                    ui.add_space(6.0);
                    ui.label("Tên bài");
                    let resp = ui.add(egui::TextEdit::singleline(&mut title).hint_text("VD: Bài 5. Điều chế QAM").desired_width(f32::INFINITY));
                    resp.request_focus();
                    ui.add_space(10.0);
                    let mut r = 0;
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!title.trim().is_empty(), primary_button("Tạo bài")).clicked() || (ui.input(|i| i.key_pressed(egui::Key::Enter)) && !title.trim().is_empty()) {
                            r = 1;
                        }
                        if ui.button("Huỷ").clicked() {
                            r = 2;
                        }
                    });
                    r
                });
                match r.inner {
                    1 => self.new_lesson(app, title.trim()),
                    2 => {}
                    _ => keep = Some(Dialog::NewLesson { title }),
                }
            }
            Dialog::DeleteLesson => {
                let name = self.draft.as_ref().map(|l| l.title.clone()).unwrap_or_default();
                let r = egui::Modal::new(Id::new("ed_del")).show(ctx, |ui| {
                    ui.set_width(400.0);
                    ui.heading("Xoá bài?");
                    ui.label(format!("Bài \"{name}\" sẽ được chuyển vào thư mục recycle_bin trong dữ liệu (có thể khôi phục)."));
                    ui.add_space(10.0);
                    let mut r = 0;
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Xoá bài").color(Color32::WHITE)).fill(theme::WRONG)).clicked() {
                            r = 1;
                        }
                        if ui.button("Huỷ").clicked() {
                            r = 2;
                        }
                    });
                    r
                });
                match r.inner {
                    1 => self.delete_lesson(app),
                    2 => {}
                    _ => keep = Some(Dialog::DeleteLesson),
                }
            }
            Dialog::DeletePage => {
                let r = egui::Modal::new(Id::new("ed_delp")).show(ctx, |ui| {
                    ui.set_width(340.0);
                    ui.heading("Xoá trang?");
                    ui.label(format!("Trang {} sẽ bị xoá (có thể Hoàn tác).", self.page + 1));
                    ui.add_space(10.0);
                    let mut r = 0;
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Xoá").color(Color32::WHITE)).fill(theme::WRONG)).clicked() {
                            r = 1;
                        }
                        if ui.button("Huỷ").clicked() {
                            r = 2;
                        }
                    });
                    r
                });
                match r.inner {
                    1 => {
                        let p = self.page;
                        self.pages_mut().remove(p);
                        let n = self.pages().len();
                        self.set_page(p.min(n.saturating_sub(1)));
                    }
                    2 => {}
                    _ => keep = Some(Dialog::DeletePage),
                }
            }
            Dialog::Report { title, lines } => {
                let r = egui::Modal::new(Id::new("ed_report")).show(ctx, |ui| {
                    ui.set_width(620.0);
                    ui.heading(&title);
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for l in &lines {
                            ui.label(l);
                        }
                    });
                    ui.add_space(8.0);
                    ui.button("Đóng").clicked()
                });
                if !r.inner {
                    keep = Some(Dialog::Report { title, lines });
                }
            }
            Dialog::Help => {
                let r = egui::Modal::new(Id::new("ed_help")).show(ctx, |ui| {
                    ui.set_width(640.0);
                    ui.heading("Hướng dẫn soạn bài");
                    ui.add_space(6.0);
                    for (title, text) in HELP {
                        ui.label(egui::RichText::new(*title).strong());
                        ui.label(egui::RichText::new(*text).color(Color32::from_gray(70)));
                        ui.add_space(6.0);
                    }
                    ui.add_space(8.0);
                    ui.button("Đã hiểu").clicked()
                });
                if !r.inner {
                    keep = Some(Dialog::Help);
                }
            }
        }
        if matches!(self.dialog, Dialog::None) {
            if let Some(k) = keep {
                self.dialog = k;
            }
        }
    }
}

const HELP: &[(&str, &str)] = &[
    ("Trang và khối", "Mỗi bài gồm nhiều trang, mỗi trang gồm các khối nội dung. Bấm vào khối để sửa; di chuột vào khe giữa hai khối rồi bấm + để chèn."),
    ("Định dạng chữ", "Bôi đen chữ rồi bấm B, I, U, x², x₂, màu. Có thể gõ trực tiếp thẻ: <b>đậm</b>, x<sup>2</sup>, u<sub>k</sub>, <color=red>…</color>, công thức trong dòng <m>\\frac{a}{b}</m>."),
    ("Hình ảnh", "Chọn file, dán ảnh vừa chụp từ clipboard, hoặc kéo thả file ảnh vào cửa sổ."),
    ("Câu hỏi", "Ở bài thực hành, học viên phải trả lời đúng mới sang được trang sau. Gợi ý của đáp án sai hiện ở thanh màu cam."),
    ("Kiểm tra", "Chuyển sang \"Câu kiểm tra\" để soạn ngân hàng câu hỏi; khi kiểm tra phần mềm rút ngẫu nhiên."),
    ("Khóa", "Khối \"Điều khiển khóa\" đặt công tắc ngay trong trang; \"Tự đặt khóa khi mở trang\" ở cột phải gửi lệnh tự động."),
    ("Phím tắt", "Ctrl+S lưu · Ctrl+Z hoàn tác · Ctrl+Y làm lại · Esc bỏ chọn khối · PageUp/PageDown chuyển trang. Mỗi lần lưu, bản cũ được giữ trong thư mục backups."),
];

enum BlockOp {
    Insert(usize, Block),
    Delete(usize),
    Move(usize, i32),
    Duplicate(usize),
    Copy(usize),
    PickImage(usize),
    PasteImage(usize),
}

fn question_page() -> Page {
    Page { blocks: vec![Block::Text { text: "Nội dung câu hỏi…".into(), align: Align::Left, size: None }, Block::new_choice()], ..Default::default() }
}

/// Dropdown listing every block type with a short description. Returns the new block.
fn block_menu(ui: &mut Ui, clipboard: Option<&Block>) -> Option<Block> {
    ui.set_min_width(290.0);
    let mut out = None;
    ui.label(egui::RichText::new("NỘI DUNG").font(FontId::new(pt(7.5), theme::bold())).color(theme::ED_MUTED));
    if kit::menu_entry(ui, "¶", "Đoạn văn", "Chữ có định dạng, công thức trong dòng") {
        out = Some(Block::new_text());
    }
    if kit::menu_entry(ui, "H", "Tiêu đề", "Tên phần, tên mục") {
        out = Some(Block::new_heading());
    }
    if kit::menu_entry(ui, "▣", "Hình ảnh", "Chọn file, dán hoặc kéo thả") {
        out = Some(Block::Image { src: String::new(), width: 0.0, align: Align::Center, caption: String::new() });
    }
    if kit::menu_entry(ui, "▦", "Bảng", "Bảng giá trị, bảng tra") {
        out = Some(Block::new_table());
    }
    if kit::menu_entry(ui, "ℹ", "Hộp ghi chú", "Thông tin, mẹo, cảnh báo") {
        out = Some(Block::new_callout());
    }
    ui.separator();
    ui.label(egui::RichText::new("CÂU HỎI").font(FontId::new(pt(7.5), theme::bold())).color(theme::ED_MUTED));
    if kit::menu_entry(ui, "◉", "Trắc nghiệm", "Chọn một đáp án đúng") {
        out = Some(Block::new_choice());
    }
    if kit::menu_entry(ui, "▭", "Điền đáp án", "Học viên gõ chữ hoặc số") {
        out = Some(Block::new_fill());
    }
    ui.separator();
    ui.label(egui::RichText::new("KHÁC").font(FontId::new(pt(7.5), theme::bold())).color(theme::ED_MUTED));
    if kit::menu_entry(ui, "⏻", "Điều khiển khóa", "Công tắc gửi lệnh xuống panel") {
        out = Some(Block::Controls { ids: vec![], caption: String::new() });
    }
    if kit::menu_entry(ui, "—", "Đường kẻ", "Phân cách nội dung") {
        out = Some(Block::Divider);
    }
    if let Some(b) = clipboard {
        ui.separator();
        if kit::menu_entry(ui, "⎘", "Dán khối đã sao chép", b.kind_label()) {
            out = Some(b.clone());
        }
    }
    out
}

fn insert_bar(ui: &mut Ui, at: usize, clipboard: Option<&Block>) -> Option<BlockOp> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::click());
    let mut out = None;
    let open_id = Id::new(("ins_menu", at));
    let open = ui.memory(|m| m.is_popup_open(open_id));
    if resp.hovered() || open {
        let c = rect.center();
        ui.painter().line_segment([egui::pos2(rect.left() + 8.0, c.y), egui::pos2(rect.right() - 8.0, c.y)], Stroke::new(1.0_f32, theme::ED_BLUE.gamma_multiply(0.6)));
        ui.painter().circle_filled(c, 9.0, theme::ED_BLUE);
        ui.painter().text(c, Align2::CENTER_CENTER, "+", FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
    }
    let resp = resp.on_hover_text("Chèn khối vào đây");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(open_id));
    }
    egui::popup::popup_below_widget(ui, open_id, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        if let Some(b) = block_menu(ui, clipboard) {
            out = Some(BlockOp::Insert(at, b));
        }
    });
    out
}

fn preview_block(ui: &mut Ui, rc: &mut RenderCtx, b: &Block) {
    match b {
        Block::Choice { .. } | Block::Fill { .. } => {
            if let Block::Fill { .. } = b {
                page::show_content_block(ui, rc, b);
                ui.add_space(6.0);
            }
            let mut st = PageState {
                answers: vec![b.correct_answer()],
                orders: vec![match b {
                    Block::Choice { options, .. } => (0..options.len()).collect(),
                    _ => vec![],
                }],
                ..Default::default()
            };
            page::show_answer_card(ui, rc, 0, b, &mut st);
        }
        Block::Image { src, .. } if src.is_empty() => {
            ui.label(egui::RichText::new("Chưa có ảnh").color(theme::ED_MUTED));
        }
        Block::Text { text, .. } if text.trim().is_empty() => {
            ui.label(egui::RichText::new("Đoạn văn trống — bấm để nhập nội dung").color(theme::ED_MUTED));
        }
        Block::Controls { ids, .. } if ids.is_empty() => {
            ui.label(egui::RichText::new("Chưa chọn khóa nào").color(theme::ED_MUTED));
        }
        _ => page::show_content_block(ui, rc, b),
    }
}

// ---------------------------------------------------------------- block editors

pub fn primary_button(t: &str) -> egui::Button<'static> {
    kit::primary(&format!("  {t}  "))
}

const ALIGN3: [(Align, &str); 3] = [(Align::Left, "Trái"), (Align::Center, "Giữa"), (Align::Right, "Phải")];
const ALIGN4: [(Align, &str); 4] = [(Align::Left, "Trái"), (Align::Center, "Giữa"), (Align::Right, "Phải"), (Align::Justify, "Đều hai bên")];

/// Selection (char indices) of a text edit, remembered across frames.
fn get_sel(ui: &Ui, id: Id) -> Option<(usize, usize)> {
    ui.data(|d| d.get_temp::<(usize, usize)>(id.with("sel")))
}

fn char_to_byte(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

fn wrap_sel(text: &mut String, sel: Option<(usize, usize)>, open: &str, close: &str, placeholder: &str) -> (usize, usize) {
    let n = text.chars().count();
    let (s, e) = sel.map(|(a, b)| (a.min(b).min(n), a.max(b).min(n))).unwrap_or((n, n));
    let bs = char_to_byte(text, s);
    let be = char_to_byte(text, e);
    let inner = if s == e { placeholder.to_string() } else { text[bs..be].to_string() };
    let rep = format!("{open}{inner}{close}");
    text.replace_range(bs..be, &rep);
    let start = s + open.chars().count();
    (start, start + inner.chars().count())
}

fn insert_at(text: &mut String, sel: Option<(usize, usize)>, snippet: &str) -> (usize, usize) {
    let n = text.chars().count();
    let (s, e) = sel.map(|(a, b)| (a.min(b).min(n), a.max(b).min(n))).unwrap_or((n, n));
    let bs = char_to_byte(text, s);
    let be = char_to_byte(text, e);
    text.replace_range(bs..be, snippet);
    let p = s + snippet.chars().count();
    (p, p)
}

fn set_cursor(ui: &Ui, id: Id, s: usize, e: usize) {
    if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(s), egui::text::CCursor::new(e))));
        st.store(ui.ctx(), id);
    }
    ui.memory_mut(|m| m.request_focus(id));
}

fn remember_sel(ui: &Ui, id: Id, out: &egui::text_edit::TextEditOutput) {
    if let Some(r) = out.cursor_range {
        let (a, b) = (r.primary.ccursor.index, r.secondary.ccursor.index);
        ui.data_mut(|d| d.insert_temp(id.with("sel"), (a.min(b), a.max(b))));
    }
}

fn in_formula(text: &str, char_pos: usize) -> bool {
    let b = char_to_byte(text, char_pos);
    let before = &text[..b];
    before.matches("<m>").count() > before.matches("</m>").count()
}

fn set_editor_message(ui: &Ui, msg: &str) {
    ui.ctx().data_mut(|d| d.insert_temp(Id::new("ed_status_msg"), msg.to_string()));
}

/// Turns a Ctrl+V of a MathType/Word formula into `<m>…</m>` (MathML on the clipboard, or
/// pasted text that is MathML).
fn intercept_formula_paste(ui: &Ui) {
    let has_paste = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
    if !has_paste {
        return;
    }
    let from_formats = crate::mathml::clipboard_mathml();
    ui.ctx().input_mut(|i| {
        for e in i.events.iter_mut() {
            if let egui::Event::Paste(s) = e {
                let tex = from_formats.clone().or_else(|| if s.contains("<math") { crate::mathml::to_tex(s) } else { None });
                if let Some(t) = tex {
                    *s = format!("<m>{t}</m>");
                }
            }
        }
    });
}

/// The "∑" dropdown of the formatting toolbar.
fn formula_menu(ui: &mut Ui, text: &mut String, sel: Option<(usize, usize)>) -> Option<(usize, usize)> {
    let mut out = None;
    let r = ui.menu_button(kit::dd_styled("∑", theme::TEXT, false), |ui| {
        ui.set_min_width(300.0);
        if kit::menu_entry(ui, "⎘", "Dán công thức từ MathType", "Copy công thức trong MathType/Word, bấm vào đây (hoặc Ctrl+V)") {
            match crate::mathml::read_clipboard() {
                crate::mathml::ClipFormula::Tex(t) => out = Some(insert_at(text, sel, &format!("<m>{t}</m>"))),
                crate::mathml::ClipFormula::Image => set_editor_message(
                    ui,
                    "Clipboard chỉ có ảnh của công thức. Trong MathType chọn Preferences → Cut and Copy Preferences → MathML hoặc LaTeX rồi copy lại.",
                ),
                crate::mathml::ClipFormula::Nothing => set_editor_message(ui, "Clipboard chưa có công thức. Hãy copy công thức trong MathType hoặc Word trước."),
            }
            ui.close_menu();
        }
        if kit::menu_entry(ui, "x²", "Công thức trong dòng", "Nằm trong câu, cùng cỡ chữ") {
            out = Some(wrap_sel(text, sel, "<m>", "</m>", "x^2"));
            ui.close_menu();
        }
        if kit::menu_entry(ui, "▭", "Công thức riêng một dòng", "Hiển thị lớn hơn, căn giữa") {
            out = Some(wrap_sel(text, sel, "\n<m>", "</m>\n", r"y = \frac{a}{b}"));
            ui.close_menu();
        }
        ui.separator();
        ui.label(egui::RichText::new("CHÈN KÝ HIỆU (TeX)").font(FontId::new(pt(7.5), theme::bold())).color(theme::ED_MUTED));
        ui.horizontal(|ui| {
            for (title, tip, items) in MATH_GROUPS {
                ui.menu_button(kit::dd(title), |ui| {
                    ui.set_min_width(240.0);
                    egui::Grid::new(("fmg", title)).spacing(Vec2::new(4.0, 4.0)).show(ui, |ui| {
                        for (k, (label, snippet, name)) in items.iter().enumerate() {
                            if ui.add(egui::Button::new(egui::RichText::new(*label).size(pt(11.0))).min_size(Vec2::new(44.0, 32.0))).on_hover_text(*name).clicked() {
                                let pos = sel.map(|(_, b)| b).unwrap_or_else(|| text.chars().count());
                                let snip = if in_formula(text, pos) { snippet.to_string() } else { format!("<m>{snippet}</m>") };
                                out = Some(insert_at(text, sel, &snip));
                                ui.close_menu();
                            }
                            if k % 5 == 4 {
                                ui.end_row();
                            }
                        }
                    });
                })
                .response
                .on_hover_text(*tip);
            }
        });
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Cú pháp: x^2, a_i, \\frac{a}{b}, \\sqrt{x}, \\alpha …").size(pt(8.0)).color(theme::ED_MUTED));
    });
    r.response.on_hover_text("Công thức: dán từ MathType, chèn công thức, ký hiệu");
    out
}

const COLORS: [(&str, &str); 7] = [("red", "Đỏ"), ("blue", "Xanh dương"), ("green", "Xanh lá"), ("orange", "Cam"), ("purple", "Tím"), ("magenta", "Hồng tím"), ("gray", "Xám")];

/// Formatting toolbar (grouped icon buttons) + text area. `extra` may add buttons on the
/// right of the toolbar and `settings` adds dropdowns after it.
fn markup_editor(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    rows: usize,
    extra: impl FnOnce(&mut Ui, &mut String, Option<(usize, usize)>) -> Option<(usize, usize)>,
    settings: impl FnOnce(&mut Ui),
) {
    let sel = get_sel(ui, id);
    let mut new_sel: Option<(usize, usize)> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        kit::group(ui, |ui| {
            if kit::glyph_button(ui, egui::RichText::new("B").strong().size(pt(11.0)), "In đậm — bôi đen chữ rồi bấm").clicked() {
                new_sel = Some(wrap_sel(text, sel, "<b>", "</b>", "chữ đậm"));
            }
            if kit::glyph_button(ui, egui::RichText::new("I").italics().size(pt(11.0)), "In nghiêng").clicked() {
                new_sel = Some(wrap_sel(text, sel, "<i>", "</i>", "chữ nghiêng"));
            }
            if kit::glyph_button(ui, egui::RichText::new("U").underline().size(pt(11.0)), "Gạch chân").clicked() {
                new_sel = Some(wrap_sel(text, sel, "<u>", "</u>", "gạch chân"));
            }
        });
        kit::group(ui, |ui| {
            if kit::glyph_button(ui, egui::RichText::new("x²").size(pt(11.0)), "Chỉ số trên, VD: 2ᵏ, 180°").clicked() {
                new_sel = Some(wrap_sel(text, sel, "<sup>", "</sup>", "2"));
            }
            if kit::glyph_button(ui, egui::RichText::new("x₂").size(pt(11.0)), "Chỉ số dưới, VD: d_min, V_o").clicked() {
                new_sel = Some(wrap_sel(text, sel, "<sub>", "</sub>", "i"));
            }
        });
        if let Some(s) = formula_menu(ui, text, sel) {
            new_sel = Some(s);
        }
        kit::group(ui, |ui| {
            ui.visuals_mut().button_frame = false;
            ui.menu_button(kit::dd_styled("A", Color32::from_rgb(208, 31, 31), true), |ui| {
                ui.set_min_width(180.0);
                for (name, label) in COLORS {
                    let c = markup::named_color(name).unwrap_or(Color32::BLACK);
                    if ui.button(egui::RichText::new(format!("●  {label}")).color(c)).clicked() {
                        new_sel = Some(wrap_sel(text, sel, &format!("<color={name}>"), "</color>", "chữ màu"));
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Tô nền vàng").clicked() {
                    new_sel = Some(wrap_sel(text, sel, "<mark>", "</mark>", "nổi bật"));
                    ui.close_menu();
                }
                if ui.button(egui::RichText::new("Xoá mọi định dạng").color(theme::WRONG)).clicked() {
                    *text = markup::plain_text(text);
                    ui.close_menu();
                }
            })
            .response
            .on_hover_text("Màu chữ, tô nền, xoá định dạng");
        });
        if let Some(s) = extra(ui, text, sel) {
            new_sel = Some(s);
        }
        settings(ui);
    });
    if ui.memory(|m| m.has_focus(id)) {
        intercept_formula_paste(ui);
    }
    let out = egui::TextEdit::multiline(text)
        .id(id)
        .desired_rows(rows)
        .desired_width(f32::INFINITY)
        .margin(Vec2::new(10.0, 8.0))
        .font(FontId::proportional(pt(10.5)))
        .show(ui);
    remember_sel(ui, id, &out);
    if let Some((s, e)) = new_sel {
        ui.data_mut(|d| d.insert_temp(id.with("sel"), (s, e)));
        set_cursor(ui, id, s, e);
    }
}

fn block_editor(ui: &mut Ui, id: Id, block: &mut Block, panel: &PanelDef, idx: usize, op: &mut Option<BlockOp>) {
    match block {
        Block::Text { text, align, size } => {
            markup_editor(ui, id.with("t"), text, 5, |_, _, _| None, |ui| {
                kit::choice(ui, id.with("al"), "Căn", align, &ALIGN4, 150.0);
                let mut s = size.map(|v| v.round() as i32).unwrap_or(13);
                if kit::choice(ui, id.with("sz"), "Cỡ", &mut s, &[(11, "Nhỏ"), (13, "Thường"), (15, "Lớn"), (18, "Rất lớn")], 120.0) {
                    *size = if s == 13 { None } else { Some(s as f32) };
                }
            });
        }
        Block::Heading { text, level, align } => {
            ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY).margin(Vec2::new(10.0, 6.0)).font(FontId::new(pt(12.0), theme::bold())));
            ui.horizontal(|ui| {
                kit::choice(ui, id.with("lv"), "Cỡ", level, &[(1, "Lớn"), (2, "Vừa"), (3, "Nhỏ")], 110.0);
                kit::choice(ui, id.with("al"), "Căn", align, &ALIGN3, 120.0);
            });
        }
        Block::Image { src, width, align, caption } => {
            ui.horizontal(|ui| {
                let label = kit::dd(if src.is_empty() { "Chọn ảnh" } else { "Thay ảnh" });
                ui.menu_button(label, |ui| {
                    ui.set_min_width(260.0);
                    if kit::menu_entry(ui, "▤", "Chọn file ảnh…", "PNG, JPG, GIF, BMP") {
                        *op = Some(BlockOp::PickImage(idx));
                        ui.close_menu();
                    }
                    if kit::menu_entry(ui, "⎘", "Dán từ clipboard", "Ảnh vừa chụp hoặc vừa copy") {
                        *op = Some(BlockOp::PasteImage(idx));
                        ui.close_menu();
                    }
                })
                .response
                .on_hover_text("Có thể kéo thả file ảnh vào cửa sổ");
                let mut preset: i32 = if *width <= 0.0 { 0 } else if [25.0, 50.0, 75.0, 100.0].contains(width) { *width as i32 } else { -1 };
                if kit::choice(ui, id.with("w"), "Kích thước", &mut preset, &[(0, "Tự động"), (25, "25%"), (50, "50%"), (75, "75%"), (100, "Toàn bộ"), (-1, "Tuỳ chỉnh")], 170.0) {
                    *width = match preset {
                        0 => 0.0,
                        -1 => 60.0,
                        p => p as f32,
                    };
                }
                kit::choice(ui, id.with("al"), "Căn", align, &ALIGN3, 110.0);
                kit::help(ui, "Tự động: giữ kích thước gốc của ảnh (ảnh nhỏ được phóng to như phần mềm cũ), không vượt quá khung.");
            });
            if *width > 0.0 && ![25.0, 50.0, 75.0, 100.0].contains(width) {
                ui.add(egui::Slider::new(width, 10.0..=100.0).suffix(" %").text("độ rộng"));
            }
            ui.add(egui::TextEdit::singleline(caption).hint_text("Chú thích (không bắt buộc), VD: Hình 2. Sơ đồ khối").desired_width(f32::INFINITY).margin(Vec2::new(10.0, 6.0)));
            if !src.is_empty() {
                ui.label(egui::RichText::new(src.as_str()).size(pt(8.0)).color(theme::ED_MUTED));
            }
        }
        Block::Math { tex, align, size } => {
            let tid = id.with("tex");
            let sel = get_sel(ui, tid);
            let mut new_sel = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                for (title, tip, items) in MATH_GROUPS {
                    ui.menu_button(kit::dd(title), |ui| {
                        ui.set_min_width(220.0);
                        egui::Grid::new(("mg", title)).spacing(Vec2::new(4.0, 4.0)).show(ui, |ui| {
                            for (k, (label, snippet, name)) in items.iter().enumerate() {
                                if ui.add(egui::Button::new(egui::RichText::new(*label).size(pt(11.0))).min_size(Vec2::new(44.0, 32.0))).on_hover_text(*name).clicked() {
                                    new_sel = Some(insert_at(tex, sel, snippet));
                                    ui.close_menu();
                                }
                                if k % 5 == 4 {
                                    ui.end_row();
                                }
                            }
                        });
                    })
                    .response
                    .on_hover_text(*tip);
                }
                kit::choice(ui, id.with("al"), "Căn", align, &ALIGN3, 110.0);
                let mut s = size.map(|v| v.round() as i32).unwrap_or(15);
                if kit::choice(ui, id.with("sz"), "Cỡ", &mut s, &[(13, "Nhỏ"), (15, "Thường"), (18, "Lớn"), (22, "Rất lớn")], 120.0) {
                    *size = Some(s as f32);
                }
                kit::help(ui, "Cú pháp TeX: x^2, a_i, \\frac{a}{b}, \\sqrt{x}, \\sum_{i=1}^{n}, \\alpha …\nDùng các menu bên trái để chèn nhanh.");
            });
            let out = egui::TextEdit::multiline(tex)
                .id(tid)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .margin(Vec2::new(10.0, 8.0))
                .font(FontId::monospace(pt(10.5)))
                .hint_text(r"VD: H(x) = \sum_{i=1}^{n} p_i \log_2 \frac{1}{p_i}")
                .show(ui);
            remember_sel(ui, tid, &out);
            if let Some((s, e)) = new_sel {
                ui.data_mut(|d| d.insert_temp(tid.with("sel"), (s, e)));
                set_cursor(ui, tid, s, e);
            }
        }
        Block::Table { rows, header, align } => {
            let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0).max(1);
            for r in rows.iter_mut() {
                r.resize(ncols, String::new());
            }
            ui.horizontal(|ui| {
                ui.menu_button(kit::dd("Hàng"), |ui| {
                    if kit::menu_action(ui, "Thêm hàng", false) {
                        rows.push(vec![String::new(); ncols]);
                        ui.close_menu();
                    }
                    if rows.len() > 1 && kit::menu_action(ui, "Xoá hàng cuối", true) {
                        rows.pop();
                        ui.close_menu();
                    }
                });
                ui.menu_button(kit::dd("Cột"), |ui| {
                    if kit::menu_action(ui, "Thêm cột", false) {
                        for r in rows.iter_mut() {
                            r.push(String::new());
                        }
                        ui.close_menu();
                    }
                    if ncols > 1 && kit::menu_action(ui, "Xoá cột cuối", true) {
                        for r in rows.iter_mut() {
                            r.pop();
                        }
                        ui.close_menu();
                    }
                });
                ui.checkbox(header, "Hàng tiêu đề");
                kit::choice(ui, id.with("al"), "Căn", align, &ALIGN3, 110.0);
                kit::help(ui, "Ô bảng dùng được định dạng như đoạn văn, VD x<sup>2</sup>, <b>đậm</b>.");
            });
            let w = ((ui.available_width() - 6.0 * ncols as f32) / ncols as f32).clamp(70.0, 220.0);
            egui::Grid::new(id.with("grid")).spacing(Vec2::new(6.0, 6.0)).show(ui, |ui| {
                for (ri, r) in rows.iter_mut().enumerate() {
                    for c in r.iter_mut() {
                        let mut te = egui::TextEdit::singleline(c).desired_width(w).margin(Vec2::new(6.0, 4.0));
                        if *header && ri == 0 {
                            te = te.font(FontId::new(pt(10.0), theme::bold()));
                        }
                        ui.add(te);
                    }
                    ui.end_row();
                }
            });
        }
        Block::Callout { kind, title, text } => {
            ui.horizontal(|ui| {
                let opts: Vec<(CalloutKind, &str)> = CalloutKind::ALL.iter().map(|k| (*k, k.label())).collect();
                kit::choice(ui, id.with("k"), "Loại", kind, &opts, 150.0);
                ui.add(egui::TextEdit::singleline(title).hint_text(format!("Tiêu đề (mặc định \"{}\")", kind.label())).desired_width(f32::INFINITY).margin(Vec2::new(10.0, 6.0)));
            });
            markup_editor(ui, id.with("c"), text, 3, |_, _, _| None, |_| {});
        }
        Block::Choice { options, shuffle } => {
            let mut remove = None;
            let mut set_correct = None;
            let n = options.len();
            for (k, o) in options.iter_mut().enumerate() {
                let fb_id = id.with(("fb", k));
                let show_fb = !o.correct && (!o.feedback.is_empty() || ui.data(|d| d.get_temp::<bool>(fb_id).unwrap_or(false)));
                ui.horizontal(|ui| {
                    let letter = (b'A' + (k as u8).min(25)) as char;
                    let tip = if o.correct { "Đáp án đúng" } else { "Bấm để đặt làm đáp án đúng" };
                    if ui.radio(o.correct, egui::RichText::new(format!("{letter}")).strong()).on_hover_text(tip).clicked() {
                        set_correct = Some(k);
                    }
                    let w = ui.available_width() - 40.0;
                    ui.add(egui::TextEdit::singleline(&mut o.text).desired_width(w).margin(Vec2::new(8.0, 6.0)).hint_text("Nội dung đáp án"));
                    ui.visuals_mut().button_frame = false;
                    kit::more_menu(ui, "Tuỳ chọn đáp án", |ui| {
                        if !o.correct && o.feedback.is_empty() && kit::menu_action(ui, "Thêm gợi ý khi chọn sai", false) {
                            ui.data_mut(|d| d.insert_temp(fb_id, true));
                            ui.close_menu();
                        }
                        let pin_label = if o.pin { "✓ Luôn đứng cuối" } else { "Luôn đứng cuối (không xáo)" };
                        if kit::menu_action(ui, pin_label, false) {
                            o.pin = !o.pin;
                            ui.close_menu();
                        }
                        if n > 1 {
                            ui.separator();
                            if kit::menu_action(ui, "Xoá đáp án", true) {
                                remove = Some(k);
                                ui.close_menu();
                            }
                        }
                    });
                });
                if show_fb {
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        ui.label(egui::RichText::new("↳").color(theme::ED_MUTED));
                        ui.add(egui::TextEdit::singleline(&mut o.feedback).desired_width(f32::INFINITY).margin(Vec2::new(8.0, 4.0)).hint_text("Gợi ý hiện khi học viên chọn đáp án này"));
                    });
                }
            }
            if let Some(k) = set_correct {
                for (j, o) in options.iter_mut().enumerate() {
                    o.correct = j == k;
                }
            }
            if let Some(k) = remove {
                options.remove(k);
                if !options.iter().any(|o| o.correct) {
                    if let Some(o) = options.first_mut() {
                        o.correct = true;
                    }
                }
            }
            ui.horizontal(|ui| {
                if ui.add(kit::secondary("+ Thêm đáp án")).clicked() {
                    options.push(ChoiceOption { text: String::new(), correct: false, feedback: String::new(), pin: false });
                }
                ui.checkbox(shuffle, "Xáo thứ tự").on_hover_text("Mỗi lần hiển thị, đáp án được xếp ngẫu nhiên (trừ đáp án \"luôn đứng cuối\")");
                kit::help(ui, "Chọn nút tròn ở đáp án đúng. Menu ⋯ của từng đáp án: thêm gợi ý khi chọn sai, giữ đáp án ở cuối, xoá.");
            });
            if !options.iter().any(|o| o.correct) {
                ui.colored_label(theme::WRONG, "Chưa chọn đáp án đúng.");
            }
        }
        Block::Fill { text, blanks } => {
            let n_now = blanks.len();
            let mut added = false;
            markup_editor(
                ui,
                id.with("f"),
                text,
                3,
                |ui, text, sel| {
                    if ui.add(kit::primary("+ Ô trống")).on_hover_text("Chèn ô trống tại con trỏ; hiển thị là (1), (2)…").clicked() {
                        added = true;
                        let used = markup::blank_numbers(text);
                        let k = used.iter().copied().max().unwrap_or(0).max(n_now) + 1;
                        return Some(insert_at(text, sel.map(|(_, b)| (b, b)), &format!("{{{{{k}}}}}")));
                    }
                    None
                },
                |_| {},
            );
            if added {
                blanks.push(Blank { answer: String::new(), kind: BlankKind::Text, tolerance: 0.0 });
            }
            let mut remove = None;
            egui::Grid::new(id.with("blanks")).num_columns(5).spacing(Vec2::new(8.0, 6.0)).show(ui, |ui| {
                for (k, b) in blanks.iter_mut().enumerate() {
                    ui.label(egui::RichText::new(format!("({})", k + 1)).strong());
                    ui.add(egui::TextEdit::singleline(&mut b.answer).hint_text("Đáp án đúng").desired_width(170.0).margin(Vec2::new(8.0, 5.0)));
                    kit::choice(ui, id.with(("kind", k)), "Kiểu", &mut b.kind, &[(BlankKind::Text, "Chữ"), (BlankKind::Number, "Số")], 100.0);
                    if b.kind == BlankKind::Number {
                        ui.horizontal(|ui| {
                            ui.label("±");
                            ui.add(egui::DragValue::new(&mut b.tolerance).speed(0.01).range(0.0..=1e9)).on_hover_text("Sai số cho phép");
                        });
                    } else {
                        ui.label(egui::RichText::new("khớp chính xác").color(theme::ED_MUTED).size(pt(8.5)));
                    }
                    if kit::icon_button(ui, "✕", "Xoá ô", true).clicked() {
                        remove = Some(k);
                    }
                    ui.end_row();
                }
            });
            if let Some(k) = remove {
                blanks.remove(k);
            }
            let nums = markup::blank_numbers(text);
            let missing: Vec<usize> = (1..=blanks.len()).filter(|k| !nums.contains(k)).collect();
            let extra: Vec<usize> = nums.iter().copied().filter(|k| *k > blanks.len() || *k == 0).collect();
            if !missing.is_empty() {
                ui.colored_label(theme::WRONG, format!("Ô {:?} chưa có vị trí trong đoạn văn.", missing));
            }
            if !extra.is_empty() {
                ui.colored_label(theme::WRONG, format!("Đoạn văn có ô {:?} nhưng chưa có đáp án.", extra));
            }
            for (k, b) in blanks.iter().enumerate() {
                if b.kind == BlankKind::Number && parse_number(&b.answer).is_none() && !b.answer.is_empty() {
                    ui.colored_label(theme::WRONG, format!("Ô ({}) kiểu số nhưng \"{}\" không phải số.", k + 1, b.answer));
                }
            }
        }
        Block::Controls { ids, caption } => {
            ui.add(egui::TextEdit::singleline(caption).hint_text("Dòng chữ phía trên (không bắt buộc)").desired_width(f32::INFINITY).margin(Vec2::new(10.0, 6.0)));
            let switches = panel.all_switches();
            if switches.is_empty() {
                ui.label(egui::RichText::new("Panel chưa khai báo khóa (Cài đặt → Panel và điều khiển khóa).").color(theme::ED_MUTED));
            } else {
                let current = if ids.is_empty() { "chưa chọn".to_string() } else { format!("{} khóa", ids.len()) };
                ui.horizontal(|ui| {
                    ui.menu_button(kit::dd(&format!("Chọn khóa ({current})")), |ui| {
                        ui.set_min_width(220.0);
                        for s in &switches {
                            let mut on = ids.contains(&s.id);
                            if ui.checkbox(&mut on, &s.label).changed() {
                                if on {
                                    ids.push(s.id.clone());
                                } else {
                                    ids.retain(|x| x != &s.id);
                                }
                            }
                        }
                    });
                    kit::help(ui, "Công tắc hiện ngay trong trang; học viên bật/tắt để gửi lệnh xuống panel.");
                });
            }
        }
        Block::Divider => {
            ui.label(egui::RichText::new("Đường kẻ ngang phân cách nội dung.").color(theme::ED_MUTED));
        }
    }
}

type Snip = (&'static str, &'static str, &'static str);

const MATH_GROUPS: &[(&str, &str, &[Snip])] = &[
    (
        "Cấu trúc",
        "Phân số, căn, mũ, tổng, ma trận…",
        &[
            ("a/b", r"\frac{a}{b}", "Phân số"),
            ("√", r"\sqrt{x}", "Căn bậc hai"),
            ("ⁿ√", r"\sqrt[n]{x}", "Căn bậc n"),
            ("x²", "^{2}", "Mũ / chỉ số trên"),
            ("xᵢ", "_{i}", "Chỉ số dưới"),
            ("∑", r"\sum_{i=1}^{n} ", "Tổng"),
            ("∏", r"\prod_{i=1}^{n} ", "Tích"),
            ("∫", r"\int_{a}^{b} ", "Tích phân"),
            ("( )", r"\left( x \right)", "Ngoặc co giãn"),
            ("[▦]", r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}", "Ma trận"),
            ("x̄", r"\overline{x}", "Gạch trên"),
            ("x̂", r"\hat{x}", "Mũ"),
            ("x⃗", r"\vec{x}", "Vector"),
            ("Cₙᵏ", r"\binom{n}{k}", "Tổ hợp"),
            ("Chữ", r"\text{ chữ }", "Chữ thường trong công thức"),
        ],
    ),
    (
        "Ký hiệu",
        "Chữ Hy Lạp, phép toán, so sánh",
        &[
            ("α", r"\alpha", "alpha"),
            ("β", r"\beta", "beta"),
            ("γ", r"\gamma", "gamma"),
            ("δ", r"\delta", "delta"),
            ("ε", r"\varepsilon", "epsilon"),
            ("θ", r"\theta", "theta"),
            ("λ", r"\lambda", "lambda"),
            ("μ", r"\mu", "mu"),
            ("π", r"\pi", "pi"),
            ("σ", r"\sigma", "sigma"),
            ("τ", r"\tau", "tau"),
            ("φ", r"\varphi", "phi"),
            ("ω", r"\omega", "omega"),
            ("Δ", r"\Delta", "Delta"),
            ("Ω", r"\Omega", "Omega"),
            ("·", r"\cdot ", "Nhân"),
            ("×", r"\times ", "Nhân"),
            ("±", r"\pm ", "Cộng trừ"),
            ("⊕", r"\oplus ", "Cộng modulo 2"),
            ("≤", r"\le ", "Nhỏ hơn hoặc bằng"),
            ("≥", r"\ge ", "Lớn hơn hoặc bằng"),
            ("≠", r"\ne ", "Khác"),
            ("≈", r"\approx ", "Xấp xỉ"),
            ("≡", r"\equiv ", "Đồng dư"),
            ("→", r"\to ", "Mũi tên"),
            ("⇒", r"\Rightarrow ", "Suy ra"),
            ("∞", r"\infty", "Vô cùng"),
            ("∂", r"\partial", "Đạo hàm riêng"),
            ("∈", r"\in ", "Thuộc"),
            ("°", r"^{\circ}", "Độ"),
        ],
    ),
    (
        "Hàm",
        "sin, cos, log, lim…",
        &[
            ("sin", r"\sin ", "sin"),
            ("cos", r"\cos ", "cos"),
            ("tan", r"\tan ", "tan"),
            ("log₂", r"\log_{2} ", "log cơ số 2"),
            ("ln", r"\ln ", "ln"),
            ("exp", r"\exp ", "exp"),
            ("lim", r"\lim_{x \to 0} ", "Giới hạn"),
            ("max", r"\max ", "max"),
            ("min", r"\min ", "min"),
            ("mod", r"\mod ", "mod"),
        ],
    ),
];

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

fn prune_backups(dir: &Path, keep: usize) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    while files.len() > keep {
        let f = files.remove(0);
        let _ = std::fs::remove_file(f);
    }
}

fn strip_order(name: &str) -> String {
    match name.split_once('-') {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() => rest.to_string(),
        _ => name.to_string(),
    }
}

fn unique_lesson_dir(root: &Path, order: usize, slug: &str) -> PathBuf {
    let mut d = root.join(format!("{order:02}-{slug}"));
    let mut k = 2;
    while d.exists() {
        d = root.join(format!("{order:02}-{slug}-{k}"));
        k += 1;
    }
    d
}

/// Renames lesson folders so that their numeric prefixes follow `order`.
fn renumber(order: &[PathBuf]) -> Result<(), String> {
    let mut temps = Vec::new();
    for (i, d) in order.iter().enumerate() {
        let parent = d.parent().ok_or("thư mục không hợp lệ")?;
        let tmp = parent.join(format!(".tmp-{i}-{}", std::process::id()));
        std::fs::rename(d, &tmp).map_err(|e| format!("Không đổi tên được {}: {e}", d.display()))?;
        temps.push((tmp, d.clone()));
    }
    for (i, (tmp, orig)) in temps.iter().enumerate() {
        let parent = orig.parent().unwrap();
        let name = strip_order(&orig.file_name().unwrap().to_string_lossy());
        let target = parent.join(format!("{:02}-{name}", i + 1));
        std::fs::rename(tmp, &target).map_err(|e| format!("Không đổi tên được {}: {e}", tmp.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_selection() {
        let mut t = "ab cd".to_string();
        let r = wrap_sel(&mut t, Some((3, 5)), "<b>", "</b>", "x");
        assert_eq!(t, "ab <b>cd</b>");
        assert_eq!(r, (6, 8));
        let mut t = "đậm".to_string();
        wrap_sel(&mut t, Some((0, 3)), "<i>", "</i>", "x");
        assert_eq!(t, "<i>đậm</i>");
    }

    #[test]
    fn order_prefix() {
        assert_eq!(strip_order("03-bai-3"), "bai-3");
        assert_eq!(strip_order("bai"), "bai");
    }
}
