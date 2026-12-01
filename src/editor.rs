//! Teacher editor: block-based authoring of lessons directly in the app.

use crate::app::App;
use crate::markup;
use crate::model::*;
use crate::page::{self, PageState, RenderCtx};
use crate::storage::DataDir;
use crate::theme::{self, pt};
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
        self.status = format!("Đã lưu lúc {}", chrono::Local::now().format("%H:%M:%S"));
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
        self.toolbar(ui, app);
        ui.add_space(4.0);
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
        let left_w = 250.0;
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
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::hover());
        ui.painter().rect_filled(bar, CornerRadius::same(6), Color32::from_rgb(236, 236, 241));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(Vec2::new(8.0, 5.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut c;
        ui.spacing_mut().item_spacing.x = 6.0;
        let has = self.draft.is_some();
        let save_label = if self.dirty { "Lưu  (Ctrl+S)" } else { "Đã lưu" };
        if ui.add_enabled(has && self.dirty, primary_button(save_label)).clicked() {
            self.do_save(&ctx, app);
        }
        if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("↶ Hoàn tác")).on_hover_text("Ctrl+Z").clicked() {
            self.undo();
        }
        if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("↷ Làm lại")).on_hover_text("Ctrl+Y").clicked() {
            self.redo();
        }
        ui.separator();
        if has {
            let prev_bank = self.bank;
            segmented(ui, &mut self.bank, &[(Bank::Practice, "Bài thực hành"), (Bank::Test, "Ngân hàng câu kiểm tra")]);
            if self.bank != prev_bank {
                self.set_page(0);
                if self.bank == Bank::Test && self.pages().is_empty() {
                    self.pages_mut().push(question_page());
                }
            }
            ui.separator();
            let label = if self.preview { "◉ Đang xem như học viên" } else { "Xem như học viên" };
            if ui.selectable_label(self.preview, label).clicked() {
                self.preview = !self.preview;
                self.preview_state = PageState::default();
            }
        }
        ui.separator();
        ui.menu_button("Bài học ▾", |ui| {
            ui.set_min_width(240.0);
            if ui.button("+ Bài mới…").clicked() {
                ui.close_menu();
                if self.dirty {
                    self.dialog = Dialog::Unsaved(Pending::NewLesson);
                } else {
                    self.dialog = Dialog::NewLesson { title: String::new() };
                }
            }
            if ui.button("Nhập từ file Excel cũ (.xlsm)…").clicked() {
                ui.close_menu();
                self.import_excel(app);
            }
            ui.separator();
            if ui.add_enabled(has, egui::Button::new("Nhân bản bài này")).clicked() {
                ui.close_menu();
                self.duplicate_lesson(app);
            }
            if ui.add_enabled(has && self.lesson_idx > 0, egui::Button::new("Chuyển bài lên trên")).clicked() {
                ui.close_menu();
                self.move_lesson(app, -1);
            }
            if ui.add_enabled(has && self.lesson_idx + 1 < app.lessons.len(), egui::Button::new("Chuyển bài xuống dưới")).clicked() {
                ui.close_menu();
                self.move_lesson(app, 1);
            }
            ui.separator();
            if ui.add_enabled(has, egui::Button::new(egui::RichText::new("Xoá bài này…").color(theme::WRONG))).clicked() {
                ui.close_menu();
                self.dialog = Dialog::DeleteLesson;
            }
        });
        if ui.button("Hướng dẫn").clicked() {
            self.dialog = Dialog::Help;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Đóng soạn bài").clicked() {
                if self.dirty {
                    app.modal = Some(crate::dialogs::Modal::UnsavedThen(crate::dialogs::AfterUnsaved::CloseEditor));
                } else {
                    self.closed = true;
                }
            }
            if !self.status.is_empty() {
                ui.label(egui::RichText::new(&self.status).color(theme::ED_MUTED).size(pt(9.0)));
            }
        });
    }

    // ------------------------------------------------------------ pages list

    fn page_list(&mut self, ui: &mut Ui) {
        let title = if self.bank == Bank::Practice { "Trang" } else { "Câu kiểm tra" };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{title} ({})", self.pages().len())).font(FontId::new(pt(10.5), theme::bold())));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("+ Thêm", |ui| {
                    ui.set_min_width(200.0);
                    let at = (self.page + 1).min(self.pages().len());
                    let mut add = None;
                    if ui.button("Trang trống").clicked() {
                        add = Some(Page { blocks: vec![Block::new_text()], ..Default::default() });
                    }
                    if ui.button("Lý thuyết: chữ + ảnh").clicked() {
                        add = Some(Page { blocks: vec![Block::new_text(), Block::Image { src: String::new(), width: 0.0, align: Align::Center, caption: String::new() }], ..Default::default() });
                    }
                    if ui.button("Câu hỏi trắc nghiệm").clicked() {
                        add = Some(question_page());
                    }
                    if ui.button("Câu hỏi điền đáp án").clicked() {
                        add = Some(Page { blocks: vec![Block::new_fill()], ..Default::default() });
                    }
                    if let Some(p) = add {
                        self.pages_mut().insert(at, p);
                        self.set_page(at);
                        ui.close_menu();
                    }
                });
            });
        });
        ui.add_space(4.0);
        let mut action: Option<(&str, usize)> = None;
        let avail = ui.available_height() - 34.0;
        egui::ScrollArea::vertical().id_salt("ed_pages").max_height(avail).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let n = self.pages().len();
            for i in 0..n {
                let p = &self.pages()[i];
                let sel = i == self.page;
                let summary = p.summary();
                let has_q = p.has_questions();
                let section = p.section.clone();
                let imgs = p.blocks.iter().filter(|b| matches!(b, Block::Image { .. })).count();
                let w = ui.available_width();
                let h = if section.is_some() { 62.0 } else { 46.0 };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                let fill = if sel {
                    Color32::from_rgb(222, 236, 255)
                } else if resp.hovered() {
                    Color32::from_rgb(240, 240, 245)
                } else {
                    Color32::WHITE
                };
                ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, if sel { theme::ED_BLUE } else { theme::ED_LINE }), StrokeKind::Inside);
                let mut y = rect.top() + 6.0;
                if let Some(s) = &section {
                    let g = ui.painter().layout(format!("§ {s}"), FontId::new(pt(8.5), theme::bold()), theme::ED_BLUE, w - 20.0);
                    let g = if g.rows.len() > 1 { ui.painter().layout_no_wrap(format!("§ {}", truncate(s, 30)), FontId::new(pt(8.5), theme::bold()), theme::ED_BLUE) } else { g };
                    ui.painter().galley(egui::pos2(rect.left() + 10.0, y), g, theme::ED_BLUE);
                    y += 16.0;
                }
                ui.painter().text(egui::pos2(rect.left() + 10.0, y), Align2::LEFT_TOP, format!("{}", i + 1), FontId::new(pt(9.0), theme::bold()), theme::ED_MUTED);
                let galley = ui.fonts(|f| {
                    let mut job = egui::text::LayoutJob::simple(summary.clone(), FontId::proportional(pt(9.0)), theme::TEXT, w - 44.0);
                    job.wrap.max_rows = 2;
                    f.layout_job(job)
                });
                ui.painter().galley(egui::pos2(rect.left() + 34.0, y), galley, theme::TEXT);
                let mut bx = rect.right() - 8.0;
                if has_q {
                    let r = Rect::from_min_size(egui::pos2(bx - 18.0, rect.top() + 4.0), Vec2::new(18.0, 14.0));
                    ui.painter().rect_filled(r, CornerRadius::same(4), theme::MAGENTA.gamma_multiply(0.15));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "?", FontId::new(pt(8.0), theme::bold()), theme::MAGENTA);
                    bx -= 22.0;
                }
                if imgs > 0 {
                    let r = Rect::from_min_size(egui::pos2(bx - 18.0, rect.top() + 4.0), Vec2::new(18.0, 14.0));
                    ui.painter().rect_filled(r, CornerRadius::same(4), Color32::from_rgb(30, 142, 62).gamma_multiply(0.15));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "▣", FontId::proportional(pt(7.5)), Color32::from_rgb(30, 142, 62));
                }
                if resp.clicked() {
                    action = Some(("open", i));
                }
                resp.context_menu(|ui| {
                    if ui.button("Nhân bản trang").clicked() {
                        action = Some(("dup", i));
                        ui.close_menu();
                    }
                    if ui.button("Chuyển lên").clicked() {
                        action = Some(("up", i));
                        ui.close_menu();
                    }
                    if ui.button("Chuyển xuống").clicked() {
                        action = Some(("down", i));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Xoá trang…").clicked() {
                        action = Some(("del", i));
                        ui.close_menu();
                    }
                });
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let n = self.pages().len();
            if ui.small_button("Nhân bản").on_hover_text("Nhân bản trang đang chọn").clicked() {
                action = Some(("dup", self.page));
            }
            if ui.add_enabled(self.page > 0, egui::Button::new("▲").small()).on_hover_text("Chuyển trang lên").clicked() {
                action = Some(("up", self.page));
            }
            if ui.add_enabled(self.page + 1 < n, egui::Button::new("▼").small()).on_hover_text("Chuyển trang xuống").clicked() {
                action = Some(("down", self.page));
            }
            if ui.add_enabled(n > 0, egui::Button::new(egui::RichText::new("Xoá").color(theme::WRONG)).small()).clicked() {
                action = Some(("del", self.page));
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
                ui.add_space(60.0);
                ui.label(egui::RichText::new("Chưa có trang nào").size(pt(13.0)).color(theme::ED_MUTED));
                if ui.add(primary_button("+ Thêm trang")).clicked() {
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
            egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 18, bottom: 40 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                // paper
                let page_no = self.page;
                let bank = if self.bank == Bank::Test { "Câu kiểm tra" } else { "Trang" };
                ui.label(egui::RichText::new(format!("{bank} {} / {}", page_no + 1, self.pages().len())).color(theme::ED_MUTED).size(pt(9.0)));
                ui.add_space(6.0);
                if self.preview {
                    egui::Frame::new().fill(Color32::WHITE).corner_radius(CornerRadius::same(10)).stroke(Stroke::new(1.0_f32, theme::ED_LINE)).inner_margin(egui::Margin::same(20)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let pg = self.pages()[page_no].clone();
                        if self.preview_state.answers.len() != pg.blocks.len() {
                            self.preview_state = PageState::new(&pg, false);
                        }
                        let mut rc = RenderCtx { images: &mut app.images, lesson_dir: &lesson_dir, panel: &panel, hw: Some(&mut app.hw), interactive: true };
                        page::show_page(ui, &mut rc, &pg, &mut self.preview_state);
                        if pg.has_questions() {
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.add(primary_button("Kiểm tra đáp án")).clicked() {
                                    let ok = self.preview_state.all_correct(&pg);
                                    self.preview_state.hint = Some(if ok { "Chính xác! Học viên sẽ được sang trang sau.".into() } else { "Đáp án sai, hãy kiểm tra lại!".into() });
                                }
                                if ui.button("Làm lại").clicked() {
                                    self.preview_state = PageState::new(&pg, false);
                                }
                            });
                        }
                    });
                    return;
                }
                egui::Frame::new().fill(Color32::WHITE).corner_radius(CornerRadius::same(10)).stroke(Stroke::new(1.0_f32, theme::ED_LINE)).inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 14 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let n = self.pages()[page_no].blocks.len();
                    let mut op: Option<BlockOp> = None;
                    if n == 0 {
                        ui.label(egui::RichText::new("Trang trống — thêm khối nội dung ở bên dưới.").color(theme::ED_MUTED));
                    }
                    for i in 0..n {
                        if let Some(o) = insert_bar(ui, i) {
                            op = Some(o);
                        }
                        let selected = self.selected == Some(i);
                        let mut block = self.pages()[page_no].blocks[i].clone();
                        let before = block.clone();
                        let resp = self.block_frame(ui, i, selected, &mut block, &panel, &lesson_dir, app, &mut op);
                        if block != before {
                            self.pages_mut()[page_no].blocks[i] = block;
                        }
                        if resp {
                            self.selected = Some(i);
                        }
                    }
                    if let Some(o) = insert_bar(ui, n) {
                        op = Some(o);
                    }
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(egui::RichText::new("Thêm khối nội dung").color(theme::ED_MUTED).size(pt(9.0)));
                    ui.horizontal_wrapped(|ui| {
                        for (label, make) in block_palette() {
                            if ui.button(label).clicked() {
                                op = Some(BlockOp::Insert(n, make()));
                            }
                        }
                        if let Some(b) = &self.clipboard {
                            if ui.button("Dán khối").clicked() {
                                op = Some(BlockOp::Insert(n, b.clone()));
                            }
                        }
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
                self.status = "Đã sao chép khối — có thể dán ở trang khác".into();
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
        selected: bool,
        block: &mut Block,
        panel: &PanelDef,
        lesson_dir: &Path,
        app: &mut App,
        op: &mut Option<BlockOp>,
    ) -> bool {
        let id = Id::new(("blk", self.page, i, self.bank == Bank::Test));
        if !selected {
            let inner = egui::Frame::new().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut rc = RenderCtx { images: &mut app.images, lesson_dir, panel, hw: None, interactive: false };
                preview_block(ui, &mut rc, block);
            });
            let rect = inner.response.rect;
            let resp = ui.interact(rect, id, Sense::click());
            if resp.hovered() {
                ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, Color32::from_rgb(170, 200, 250)), StrokeKind::Inside);
                ui.painter().text(rect.right_top() + Vec2::new(-6.0, 4.0), Align2::RIGHT_TOP, block.kind_label(), FontId::proportional(pt(8.0)), theme::ED_BLUE);
            }
            return resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        }
        let frame = egui::Frame::new()
            .fill(Color32::from_rgb(250, 252, 255))
            .stroke(Stroke::new(1.5_f32, theme::ED_BLUE))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::pill(ui, block.kind_label(), theme::ED_BLUE);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(egui::RichText::new("Xoá").color(theme::WRONG)).clicked() {
                        *op = Some(BlockOp::Delete(i));
                    }
                    if ui.small_button("Sao chép").on_hover_text("Sao chép để dán sang trang khác").clicked() {
                        *op = Some(BlockOp::Copy(i));
                    }
                    if ui.small_button("Nhân bản").clicked() {
                        *op = Some(BlockOp::Duplicate(i));
                    }
                    if ui.small_button("▼").on_hover_text("Chuyển xuống").clicked() {
                        *op = Some(BlockOp::Move(i, 1));
                    }
                    if ui.small_button("▲").on_hover_text("Chuyển lên").clicked() {
                        *op = Some(BlockOp::Move(i, -1));
                    }
                    if ui.small_button("Xong").on_hover_text("Bỏ chọn khối").clicked() {
                        self.selected = None;
                    }
                });
            });
            ui.add_space(6.0);
            block_editor(ui, id, block, panel, i, op);
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Xem trước").size(pt(8.5)).color(theme::ED_MUTED));
            egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, theme::ED_LINE)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut rc = RenderCtx { images: &mut app.images, lesson_dir, panel, hw: None, interactive: false };
                preview_block(ui, &mut rc, block);
            });
        });
        false
    }

    // ------------------------------------------------------------ inspector

    fn inspector(&mut self, ui: &mut Ui, app: &mut App) {
        egui::ScrollArea::vertical().id_salt("ed_inspector").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let panel = app.panel().clone();
            let page_no = self.page;
            let bank = self.bank;
            heading(ui, "Bài học");
            if let Some(l) = self.draft.as_mut() {
                ui.label("Tên bài");
                ui.add(egui::TextEdit::singleline(&mut l.title).desired_width(f32::INFINITY));
                ui.add_space(4.0);
                let n_img = l.pages.iter().flat_map(|p| &p.blocks).filter(|b| matches!(b, Block::Image { .. })).count();
                let n_q = l.pages.iter().filter(|p| p.has_questions()).count();
                ui.label(egui::RichText::new(format!("{} trang · {} trang có câu hỏi · {} ảnh · {} câu kiểm tra", l.pages.len(), n_q, n_img, l.test.questions.len())).color(theme::ED_MUTED).size(pt(8.5)));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Số câu khi kiểm tra");
                    ui.add(egui::DragValue::new(&mut l.test.pick).range(0..=200));
                });
                ui.label(egui::RichText::new(format!("0 = theo panel ({} câu). Câu hỏi được rút ngẫu nhiên.", panel.max_test_questions)).color(theme::ED_MUTED).size(pt(8.5)));
            }
            if self.draft.is_none() || self.pages().is_empty() {
                return;
            }
            ui.add_space(10.0);
            heading(ui, if bank == Bank::Practice { "Trang đang chọn" } else { "Câu kiểm tra đang chọn" });
            let page = &mut self.pages_mut()[page_no];
            if bank == Bank::Practice {
                let mut is_section = page.section.is_some();
                if ui.checkbox(&mut is_section, "Bắt đầu một mục mới").on_hover_text("Mục được liệt kê dưới tên bài ở cột trái").changed() {
                    page.section = if is_section { Some(String::new()) } else { None };
                }
                if let Some(s) = page.section.as_mut() {
                    ui.add(egui::TextEdit::singleline(s).hint_text("VD: 1.2. Tạo tín hiệu PAM").desired_width(f32::INFINITY));
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Khi mở trang, tự đặt khóa").strong());
                ui.label(egui::RichText::new("Phần mềm gửi lệnh xuống panel khi học viên mở trang này.").color(theme::ED_MUTED).size(pt(8.5)));
                let switches: Vec<SwitchDef> = panel.all_switches().into_iter().cloned().collect();
                let mut remove = None;
                for (k, a) in page.on_enter.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("act", k))
                            .width(120.0)
                            .selected_text(switches.iter().find(|s| s.id == a.id).map(|s| s.label.clone()).unwrap_or_else(|| a.id.clone()))
                            .show_ui(ui, |ui| {
                                for s in &switches {
                                    ui.selectable_value(&mut a.id, s.id.clone(), &s.label);
                                }
                            });
                        ui.selectable_value(&mut a.on, true, "Bật");
                        ui.selectable_value(&mut a.on, false, "Tắt");
                        if ui.small_button("✕").clicked() {
                            remove = Some(k);
                        }
                    });
                }
                if let Some(k) = remove {
                    page.on_enter.remove(k);
                }
                if !switches.is_empty() && ui.small_button("+ Thêm khóa").clicked() {
                    page.on_enter.push(ControlAction { id: switches[0].id.clone(), on: true });
                }
                if switches.is_empty() {
                    ui.label(egui::RichText::new("Panel chưa khai báo khóa (Cài đặt → Panel và điều khiển khóa).").color(theme::ED_MUTED).size(pt(8.5)));
                }
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Ghi chú cho giáo viên").strong());
            ui.add(egui::TextEdit::multiline(&mut page.notes).desired_rows(3).desired_width(f32::INFINITY).hint_text("Không hiển thị cho học viên"));
            ui.add_space(10.0);
            heading(ui, "Định dạng chữ nhanh");
            for (code, what) in [
                ("<b>đậm</b>", "chữ đậm"),
                ("<i>nghiêng</i>", "chữ nghiêng"),
                ("x<sup>2</sup>  hoặc x<h>2</>", "chỉ số trên"),
                ("u<sub>k</sub>  hoặc u<l>k</>", "chỉ số dưới"),
                ("<color=red>…</color>", "màu chữ"),
                ("<mark>…</mark>", "tô nền vàng"),
                ("<m>\\frac{a}{b}</m>", "công thức trong dòng"),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(code).monospace().size(pt(8.5)));
                    ui.label(egui::RichText::new(what).color(theme::ED_MUTED).size(pt(8.5)));
                });
            }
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
                    for t in HELP {
                        ui.label(*t);
                        ui.add_space(3.0);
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

const HELP: &[&str] = &[
    "• Mỗi bài gồm nhiều trang; mỗi trang gồm các khối: đoạn văn, tiêu đề, hình ảnh, công thức, bảng, hộp ghi chú, câu hỏi trắc nghiệm, câu hỏi điền đáp án, điều khiển khóa.",
    "• Bấm vào một khối để sửa; dùng ▲ ▼ để đổi thứ tự; di chuột giữa hai khối để chèn khối mới.",
    "• Định dạng chữ: chọn chữ rồi bấm B / I / U / x² / x₂ / màu. Công thức trong dòng: <m>x^2</m>.",
    "• Ảnh: bấm Chọn ảnh, dán từ clipboard (Ctrl+C ảnh ở chỗ khác rồi bấm Dán ảnh), hoặc kéo thả file ảnh vào cửa sổ.",
    "• Câu hỏi trên trang Thực hành: học viên phải trả lời đúng mới sang được trang sau. Gợi ý khi chọn sai hiển thị ở thanh màu cam.",
    "• Ngân hàng câu kiểm tra: khi làm bài kiểm tra, phần mềm rút ngẫu nhiên số câu đã đặt.",
    "• \"Bắt đầu một mục mới\" để trang xuất hiện như một mục con dưới tên bài ở cột trái.",
    "• \"Khi mở trang, tự đặt khóa\": phần mềm tự gửi lệnh bật/tắt khóa xuống panel khi học viên mở trang.",
    "• Ctrl+S lưu, Ctrl+Z hoàn tác, Ctrl+Y làm lại, PageUp/PageDown chuyển trang. Mỗi lần lưu, bản cũ được giữ trong thư mục backups.",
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

type Maker = fn() -> Block;

fn block_palette() -> Vec<(&'static str, Maker)> {
    vec![
        ("¶ Đoạn văn", Block::new_text as Maker),
        ("H Tiêu đề", Block::new_heading),
        ("▣ Hình ảnh", || Block::Image { src: String::new(), width: 0.0, align: Align::Center, caption: String::new() }),
        ("∑ Công thức", Block::new_math),
        ("▦ Bảng", Block::new_table),
        ("ℹ Hộp ghi chú", Block::new_callout),
        ("◉ Trắc nghiệm", Block::new_choice),
        ("▭ Điền đáp án", Block::new_fill),
        ("⏻ Điều khiển khóa", || Block::Controls { ids: vec![], caption: String::new() }),
        ("— Đường kẻ", || Block::Divider),
    ]
}

fn insert_bar(ui: &mut Ui, at: usize) -> Option<BlockOp> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::click());
    let mut out = None;
    let open_id = Id::new(("ins_menu", at));
    let hovered = resp.hovered() || ui.memory(|m| m.is_popup_open(open_id));
    if hovered {
        ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.5_f32, theme::ED_BLUE));
        let c = rect.center();
        ui.painter().circle_filled(c, 8.0, theme::ED_BLUE);
        ui.painter().text(c, Align2::CENTER_CENTER, "+", FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
    }
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(open_id));
    }
    egui::popup::popup_below_widget(ui, open_id, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(180.0);
        for (label, make) in block_palette() {
            if ui.button(label).clicked() {
                out = Some(BlockOp::Insert(at, make()));
            }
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
            ui.label(egui::RichText::new("(chưa chọn ảnh)").color(theme::ED_MUTED));
        }
        Block::Text { text, .. } if text.trim().is_empty() => {
            ui.label(egui::RichText::new("(đoạn văn trống — bấm để nhập nội dung)").color(theme::ED_MUTED));
        }
        _ => page::show_content_block(ui, rc, b),
    }
}

// ---------------------------------------------------------------- block editors

fn heading(ui: &mut Ui, t: &str) {
    ui.label(egui::RichText::new(t).font(FontId::new(pt(10.5), theme::bold())).color(Color32::from_gray(40)));
    ui.add_space(3.0);
}

pub fn primary_button(t: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(t.to_string()).color(Color32::WHITE).strong()).fill(theme::ED_BLUE).corner_radius(CornerRadius::same(8))
}

fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    egui::Frame::new().fill(Color32::from_rgb(226, 226, 232)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for (v, label) in options {
                let sel = *value == *v;
                let b = egui::Button::new(egui::RichText::new(*label).color(if sel { Color32::BLACK } else { Color32::from_gray(70) }))
                    .fill(if sel { Color32::WHITE } else { Color32::TRANSPARENT })
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(6));
                if ui.add(b).clicked() {
                    *value = *v;
                }
            }
        });
    });
}

fn align_picker(ui: &mut Ui, a: &mut Align, justify: bool) {
    let mut opts = vec![(Align::Left, "Trái"), (Align::Center, "Giữa"), (Align::Right, "Phải")];
    if justify {
        opts.push((Align::Justify, "Đều"));
    }
    segmented(ui, a, &opts);
}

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

fn set_cursor(ui: &Ui, id: Id, s: usize, e: usize) {
    if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(s), egui::text::CCursor::new(e))));
        st.store(ui.ctx(), id);
    }
    ui.memory_mut(|m| m.request_focus(id));
}

/// Markup text area with a formatting toolbar.
fn markup_editor(ui: &mut Ui, id: Id, text: &mut String, rows: usize, extra: impl FnOnce(&mut Ui, &mut String, Option<(usize, usize)>) -> Option<(usize, usize)>) {
    let sel = get_sel(ui, id);
    let mut new_sel: Option<(usize, usize)> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let tb = |ui: &mut Ui, label: egui::RichText, tip: &str| ui.add(egui::Button::new(label).min_size(Vec2::new(28.0, 24.0))).on_hover_text(tip).clicked();
        if tb(ui, egui::RichText::new("B").strong(), "In đậm") {
            new_sel = Some(wrap_sel(text, sel, "<b>", "</b>", "chữ đậm"));
        }
        if tb(ui, egui::RichText::new("I").italics(), "In nghiêng") {
            new_sel = Some(wrap_sel(text, sel, "<i>", "</i>", "chữ nghiêng"));
        }
        if tb(ui, egui::RichText::new("U").underline(), "Gạch chân") {
            new_sel = Some(wrap_sel(text, sel, "<u>", "</u>", "gạch chân"));
        }
        if tb(ui, egui::RichText::new("x²"), "Chỉ số trên") {
            new_sel = Some(wrap_sel(text, sel, "<sup>", "</sup>", "2"));
        }
        if tb(ui, egui::RichText::new("x₂"), "Chỉ số dưới") {
            new_sel = Some(wrap_sel(text, sel, "<sub>", "</sub>", "i"));
        }
        ui.menu_button(egui::RichText::new("A ▾").color(Color32::from_rgb(208, 31, 31)).strong(), |ui| {
            for (name, label) in [("red", "Đỏ"), ("blue", "Xanh dương"), ("green", "Xanh lá"), ("orange", "Cam"), ("purple", "Tím"), ("magenta", "Hồng tím"), ("gray", "Xám")] {
                let c = markup::named_color(name).unwrap_or(Color32::BLACK);
                if ui.button(egui::RichText::new(format!("■ {label}")).color(c)).clicked() {
                    new_sel = Some(wrap_sel(text, sel, &format!("<color={name}>"), "</color>", "chữ màu"));
                    ui.close_menu();
                }
            }
        })
        .response
        .on_hover_text("Màu chữ");
        if tb(ui, egui::RichText::new("Tô").background_color(Color32::from_rgb(255, 240, 140)), "Tô nền") {
            new_sel = Some(wrap_sel(text, sel, "<mark>", "</mark>", "nổi bật"));
        }
        if tb(ui, egui::RichText::new("∑"), "Công thức trong dòng (TeX)") {
            new_sel = Some(wrap_sel(text, sel, "<m>", "</m>", "x^2"));
        }
        if tb(ui, egui::RichText::new("Bỏ ĐD").size(pt(8.5)), "Bỏ định dạng của cả đoạn") {
            *text = markup::plain_text(text);
        }
        if let Some(s) = extra(ui, text, sel) {
            new_sel = Some(s);
        }
    });
    let out = egui::TextEdit::multiline(text).id(id).desired_rows(rows).desired_width(f32::INFINITY).font(FontId::proportional(pt(10.5))).show(ui);
    if let Some(r) = out.cursor_range {
        let (a, b) = (r.primary.ccursor.index, r.secondary.ccursor.index);
        ui.data_mut(|d| d.insert_temp(id.with("sel"), (a.min(b), a.max(b))));
    }
    if let Some((s, e)) = new_sel {
        ui.data_mut(|d| d.insert_temp(id.with("sel"), (s, e)));
        set_cursor(ui, id, s, e);
    }
}

fn block_editor(ui: &mut Ui, id: Id, block: &mut Block, panel: &PanelDef, idx: usize, op: &mut Option<BlockOp>) {
    match block {
        Block::Text { text, align, size } => {
            markup_editor(ui, id.with("t"), text, 5, |_, _, _| None);
            ui.horizontal(|ui| {
                align_picker(ui, align, true);
                ui.separator();
                ui.label("Cỡ chữ");
                let cur = size.unwrap_or(page::TEXT_PT);
                egui::ComboBox::from_id_salt(id.with("size")).width(90.0).selected_text(size_name(cur)).show_ui(ui, |ui| {
                    for s in [11.0, 13.0, 15.0, 18.0] {
                        if ui.selectable_label((cur - s).abs() < 0.1, size_name(s)).clicked() {
                            *size = if (s - page::TEXT_PT).abs() < 0.1 { None } else { Some(s) };
                        }
                    }
                });
            });
        }
        Block::Heading { text, level, align } => {
            ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY).font(FontId::new(pt(12.0), theme::bold())));
            ui.horizontal(|ui| {
                segmented(ui, level, &[(1, "Lớn"), (2, "Vừa"), (3, "Nhỏ")]);
                ui.separator();
                align_picker(ui, align, false);
            });
        }
        Block::Image { src, width, align, caption } => {
            ui.horizontal(|ui| {
                if ui.button("Chọn ảnh…").clicked() {
                    *op = Some(BlockOp::PickImage(idx));
                }
                if ui.button("Dán ảnh từ clipboard").clicked() {
                    *op = Some(BlockOp::PasteImage(idx));
                }
                ui.label(egui::RichText::new(if src.is_empty() { "hoặc kéo thả file ảnh vào cửa sổ" } else { src.as_str() }).color(theme::ED_MUTED).size(pt(8.5)));
            });
            ui.horizontal(|ui| {
                let mut auto = *width <= 0.0;
                if ui.checkbox(&mut auto, "Kích thước tự động").changed() {
                    *width = if auto { 0.0 } else { 60.0 };
                }
                if !auto {
                    ui.add(egui::Slider::new(width, 10.0..=100.0).suffix(" %").text("độ rộng"));
                }
            });
            ui.horizontal(|ui| {
                align_picker(ui, align, false);
            });
            ui.add(egui::TextEdit::singleline(caption).hint_text("Chú thích ảnh (không bắt buộc), VD: Hình 2. Sơ đồ khối").desired_width(f32::INFINITY));
        }
        Block::Math { tex, align, size } => {
            let tid = id.with("tex");
            let sel = get_sel(ui, tid);
            let mut new_sel = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (label, snippet, tip) in MATH_SNIPPETS {
                    if ui.add(egui::Button::new(*label).min_size(Vec2::new(30.0, 24.0))).on_hover_text(*tip).clicked() {
                        let n = tex.chars().count();
                        let (s, e) = sel.map(|(a, b)| (a.min(n), b.min(n))).unwrap_or((n, n));
                        let bs = char_to_byte(tex, s);
                        let be = char_to_byte(tex, e);
                        tex.replace_range(bs..be, snippet);
                        let p = s + snippet.chars().count();
                        new_sel = Some((p, p));
                    }
                }
            });
            let out = egui::TextEdit::multiline(tex).id(tid).desired_rows(2).desired_width(f32::INFINITY).font(FontId::monospace(pt(10.5))).hint_text(r"VD: H(x) = \sum_{i=1}^{n} p_i \log_2 \frac{1}{p_i}").show(ui);
            if let Some(r) = out.cursor_range {
                let (a, b) = (r.primary.ccursor.index, r.secondary.ccursor.index);
                ui.data_mut(|d| d.insert_temp(tid.with("sel"), (a.min(b), a.max(b))));
            }
            if let Some((s, e)) = new_sel {
                ui.data_mut(|d| d.insert_temp(tid.with("sel"), (s, e)));
                set_cursor(ui, tid, s, e);
            }
            ui.horizontal(|ui| {
                align_picker(ui, align, false);
                ui.separator();
                ui.label("Cỡ");
                let mut s = size.unwrap_or(15.0);
                if ui.add(egui::Slider::new(&mut s, 10.0..=28.0).step_by(1.0)).changed() {
                    *size = Some(s);
                }
            });
        }
        Block::Table { rows, header, align } => {
            let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0).max(1);
            for r in rows.iter_mut() {
                r.resize(ncols, String::new());
            }
            egui::Grid::new(id.with("grid")).spacing(Vec2::new(4.0, 4.0)).show(ui, |ui| {
                for (ri, r) in rows.iter_mut().enumerate() {
                    for c in r.iter_mut() {
                        let mut te = egui::TextEdit::singleline(c).desired_width(110.0);
                        if *header && ri == 0 {
                            te = te.font(FontId::new(pt(10.0), theme::bold()));
                        }
                        ui.add(te);
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if ui.small_button("+ Hàng").clicked() {
                    rows.push(vec![String::new(); ncols]);
                }
                if ui.small_button("+ Cột").clicked() {
                    for r in rows.iter_mut() {
                        r.push(String::new());
                    }
                }
                if rows.len() > 1 && ui.small_button("− Hàng").clicked() {
                    rows.pop();
                }
                if ncols > 1 && ui.small_button("− Cột").clicked() {
                    for r in rows.iter_mut() {
                        r.pop();
                    }
                }
                ui.checkbox(header, "Hàng đầu là tiêu đề");
                align_picker(ui, align, false);
            });
            ui.label(egui::RichText::new("Ô bảng dùng được định dạng như đoạn văn, VD x<sup>2</sup>, <b>đậm</b>.").color(theme::ED_MUTED).size(pt(8.5)));
        }
        Block::Callout { kind, title, text } => {
            ui.horizontal(|ui| {
                for k in CalloutKind::ALL {
                    ui.selectable_value(kind, k, k.label());
                }
            });
            ui.add(egui::TextEdit::singleline(title).hint_text(format!("Tiêu đề (để trống = \"{}\")", kind.label())).desired_width(f32::INFINITY));
            markup_editor(ui, id.with("c"), text, 3, |_, _, _| None);
        }
        Block::Choice { options, shuffle } => {
            ui.label(egui::RichText::new("Chọn ● ở đáp án đúng. Gợi ý hiển thị khi học viên chọn sai đáp án đó.").color(theme::ED_MUTED).size(pt(8.5)));
            let mut remove = None;
            let mut set_correct = None;
            let n = options.len();
            for (k, o) in options.iter_mut().enumerate() {
                egui::Frame::new().stroke(Stroke::new(1.0_f32, theme::ED_LINE)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let letter = (b'A' + (k as u8).min(25)) as char;
                        if ui.radio(o.correct, egui::RichText::new(format!("{letter}.")).strong()).on_hover_text("Đáp án đúng").clicked() {
                            set_correct = Some(k);
                        }
                        ui.add(egui::TextEdit::singleline(&mut o.text).desired_width(ui.available_width() - 130.0).hint_text("Nội dung đáp án"));
                        ui.checkbox(&mut o.pin, "Giữ cuối").on_hover_text("Không xáo trộn, luôn đứng cuối (VD: \"Tất cả đều đúng\")");
                        if n > 1 && ui.small_button("✕").on_hover_text("Xoá đáp án").clicked() {
                            remove = Some(k);
                        }
                    });
                    if !o.correct {
                        ui.add(egui::TextEdit::singleline(&mut o.feedback).desired_width(f32::INFINITY).hint_text("Gợi ý khi chọn sai (không bắt buộc)"));
                    }
                });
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
                if ui.small_button("+ Thêm đáp án").clicked() {
                    options.push(ChoiceOption { text: String::new(), correct: false, feedback: String::new(), pin: false });
                }
                ui.checkbox(shuffle, "Xáo trộn thứ tự đáp án");
            });
            if !options.iter().any(|o| o.correct) {
                ui.colored_label(theme::WRONG, "Chưa chọn đáp án đúng.");
            }
        }
        Block::Fill { text, blanks } => {
            ui.label(egui::RichText::new("Đặt con trỏ vào chỗ cần điền rồi bấm \"Chèn ô trống\". Mỗi ô hiển thị là (1), (2)…").color(theme::ED_MUTED).size(pt(8.5)));
            let n_now = blanks.len();
            let mut added = false;
            markup_editor(ui, id.with("f"), text, 3, |ui, text, sel| {
                if ui.add(egui::Button::new(egui::RichText::new("+ Chèn ô trống").strong())).clicked() {
                    added = true;
                    let used = markup::blank_numbers(text);
                    let k = used.iter().copied().max().unwrap_or(0).max(n_now) + 1;
                    let marker = format!("{{{{{k}}}}}");
                    let n = text.chars().count();
                    let p = sel.map(|(_, b)| b.min(n)).unwrap_or(n);
                    let bp = char_to_byte(text, p);
                    text.insert_str(bp, &marker);
                    let q = p + marker.chars().count();
                    return Some((q, q));
                }
                None
            });
            if added {
                blanks.push(Blank { answer: String::new(), kind: BlankKind::Text, tolerance: 0.0 });
            }
            let mut remove = None;
            egui::Grid::new(id.with("blanks")).num_columns(5).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
                for (k, b) in blanks.iter_mut().enumerate() {
                    ui.label(egui::RichText::new(format!("({})", k + 1)).strong());
                    ui.add(egui::TextEdit::singleline(&mut b.answer).hint_text("Đáp án đúng").desired_width(150.0));
                    egui::ComboBox::from_id_salt(id.with(("kind", k))).width(70.0).selected_text(if b.kind == BlankKind::Number { "Số" } else { "Chữ" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut b.kind, BlankKind::Text, "Chữ (khớp chính xác)");
                        ui.selectable_value(&mut b.kind, BlankKind::Number, "Số (cho phép sai số)");
                    });
                    if b.kind == BlankKind::Number {
                        ui.horizontal(|ui| {
                            ui.label("±");
                            ui.add(egui::DragValue::new(&mut b.tolerance).speed(0.01).range(0.0..=1e9));
                        });
                    } else {
                        ui.label("");
                    }
                    if ui.small_button("✕").clicked() {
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
                ui.colored_label(theme::WRONG, format!("Chưa có vị trí cho ô {:?} trong đoạn văn (thêm {{{{n}}}}).", missing));
            }
            if !extra.is_empty() {
                ui.colored_label(theme::WRONG, format!("Đoạn văn có ô {:?} nhưng chưa có đáp án.", extra));
            }
            for (k, b) in blanks.iter().enumerate() {
                if b.kind == BlankKind::Number && parse_number(&b.answer).is_none() && !b.answer.is_empty() {
                    ui.colored_label(theme::WRONG, format!("Ô ({}) là số nhưng đáp án \"{}\" không phải số.", k + 1, b.answer));
                }
            }
        }
        Block::Controls { ids, caption } => {
            ui.add(egui::TextEdit::singleline(caption).hint_text("Dòng chữ phía trên (không bắt buộc)").desired_width(f32::INFINITY));
            let switches = panel.all_switches();
            if switches.is_empty() {
                ui.label(egui::RichText::new("Panel chưa khai báo khóa (Cài đặt → Panel và điều khiển khóa).").color(theme::ED_MUTED));
            }
            ui.horizontal_wrapped(|ui| {
                for s in switches {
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
        }
        Block::Divider => {
            ui.label(egui::RichText::new("Đường kẻ ngang phân cách nội dung.").color(theme::ED_MUTED));
        }
    }
}

fn size_name(s: f32) -> &'static str {
    match s as i32 {
        11 => "Nhỏ",
        13 => "Thường",
        15 => "Lớn",
        _ => "Rất lớn",
    }
}

const MATH_SNIPPETS: &[(&str, &str, &str)] = &[
    ("a/b", r"\frac{a}{b}", "Phân số"),
    ("√", r"\sqrt{x}", "Căn bậc hai"),
    ("x²", "^{2}", "Mũ"),
    ("xᵢ", "_{i}", "Chỉ số dưới"),
    ("∑", r"\sum_{i=1}^{n} ", "Tổng"),
    ("∫", r"\int_{a}^{b} ", "Tích phân"),
    ("( )", r"\left( x \right)", "Ngoặc co giãn"),
    ("[▦]", r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}", "Ma trận"),
    ("x̄", r"\overline{x}", "Gạch trên"),
    ("α", r"\alpha", "alpha"),
    ("β", r"\beta", "beta"),
    ("π", r"\pi", "pi"),
    ("ω", r"\omega", "omega"),
    ("φ", r"\varphi", "phi"),
    ("Δ", r"\Delta", "Delta"),
    ("·", r"\cdot ", "Nhân"),
    ("×", r"\times ", "Nhân"),
    ("±", r"\pm ", "Cộng trừ"),
    ("⊕", r"\oplus ", "Cộng modulo 2"),
    ("≤", r"\le ", "Nhỏ hơn hoặc bằng"),
    ("≥", r"\ge ", "Lớn hơn hoặc bằng"),
    ("≠", r"\ne ", "Khác"),
    ("≈", r"\approx ", "Xấp xỉ"),
    ("→", r"\to ", "Mũi tên"),
    ("∞", r"\infty", "Vô cùng"),
    ("sin", r"\sin ", "sin"),
    ("log", r"\log_{2} ", "log"),
    ("Chữ", r"\text{ chữ }", "Chữ thường trong công thức"),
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
