//! Main window: same layout as the old Qt main.ui, plus the teacher features.

use crate::dialogs::{self, Modal};
use crate::editor::Editor;
use crate::model::*;
use crate::page::{self, Hw, ImageCache, PageState, RenderCtx};
use crate::serial::SerialLink;
use crate::storage::{self, Accounts, DataDir, History, Progress, TestRecord};
use crate::theme::{self, pt, FluentLook};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

pub const LOGIN_SIZE: Vec2 = Vec2::new(456.0, 281.0);
pub const MAIN_SIZE: Vec2 = Vec2::new(1538.0, 1015.0);

#[derive(PartialEq, Clone, Copy)]
pub enum Screen {
    Login,
    Main,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Tab {
    Lesson,
    Tools,
}

pub struct SidebarEntry {
    pub lesson: usize,
    pub page: usize,
    pub title: String,
    pub section: bool,
}

pub struct TestSession {
    pub lesson: usize,
    pub questions: Vec<Page>,
    pub states: Vec<PageState>,
    pub start: String,
}

pub struct LoginForm {
    pub name: String,
    pub password: String,
    pub panel: usize,
    pub focus_set: bool,
}

pub struct App {
    pub dd: DataDir,
    pub panels: PanelsFile,
    pub accounts: Accounts,
    pub history: History,
    pub serial: SerialLink,
    pub images: ImageCache,
    pub screen: Screen,
    pub login: LoginForm,
    // session
    pub user: String,
    pub password: String,
    pub teacher: bool,
    pub panel_idx: usize,
    pub lessons: Vec<Lesson>,
    pub sidebar: Vec<SidebarEntry>,
    pub sidebar_sel: usize,
    pub progress: Progress,
    pub cur: usize,
    pub page: usize,
    pub pstate: PageState,
    pub tab: Tab,
    pub test: Option<TestSession>,
    pub test_page: usize,
    pub hw: Hw,
    // tools
    pub crc_bits: [u8; 32],
    pub awgn_msg: String,
    pub awgn_snr: String,
    pub awgn_out: String,
    // ui
    pub modal: Option<Modal>,
    pub history_open: bool,
    pub history_filter: String,
    pub settings: Option<dialogs::Settings>,
    pub editor: Option<Editor>,
    pub scroll_to_top: bool,
    pub toast: Option<(String, f64, bool)>,
    pub startup_errors: Vec<String>,
    pub allow_close: bool,
    pub pending_maximize: u8,
    pub pending_center: u8,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, dd: DataDir) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        theme::setup_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut startup_errors = Vec::new();
        let panels = match storage::load_panels(&dd) {
            Ok(p) => p,
            Err(e) => {
                startup_errors.push(e);
                crate::legacy::default_panels()
            }
        };
        let accounts = Accounts::load(&dd);
        let history = History::load(&dd);
        let loopback = std::env::var("BMTT_NO_SERIAL").is_ok();
        let serial = SerialLink::start(panels.serial.clone(), !loopback);
        if let Some(n) = &dd.note {
            log::info(n);
        }
        Self {
            dd,
            panels,
            accounts,
            history,
            serial,
            images: ImageCache::new(),
            screen: Screen::Login,
            login: LoginForm { name: String::new(), password: String::new(), panel: 0, focus_set: false },
            user: String::new(),
            password: String::new(),
            teacher: false,
            panel_idx: 0,
            lessons: Vec::new(),
            sidebar: Vec::new(),
            sidebar_sel: 0,
            progress: Progress::default(),
            cur: 0,
            page: 0,
            pstate: PageState::default(),
            tab: Tab::Lesson,
            test: None,
            test_page: 0,
            hw: Hw::default(),
            crc_bits: [0; 32],
            awgn_msg: String::new(),
            awgn_snr: String::new(),
            awgn_out: String::new(),
            modal: None,
            history_open: false,
            history_filter: String::new(),
            settings: None,
            editor: None,
            scroll_to_top: false,
            toast: None,
            startup_errors,
            allow_close: false,
            pending_maximize: 0,
            pending_center: 0,
        }
    }

    pub fn panel(&self) -> &PanelDef {
        &self.panels.panels[self.panel_idx.min(self.panels.panels.len().saturating_sub(1))]
    }

    pub fn notify(&mut self, ctx: &egui::Context, text: impl Into<String>, error: bool) {
        self.toast = Some((text.into(), ctx.input(|i| i.time) + if error { 6.0 } else { 3.0 }, error));
    }

    // ------------------------------------------------------------ session

    pub fn do_login(&mut self, ctx: &egui::Context) {
        let name = self.login.name.trim().to_string();
        self.user = if name.is_empty() { "No Name".into() } else { name };
        self.password = self.login.password.clone();
        self.teacher = self.accounts.check(&self.user, &self.password);
        self.panel_idx = self.login.panel.min(self.panels.panels.len().saturating_sub(1));
        self.load_panel();
        self.screen = Screen::Main;
        let title = format!("Phần mềm Panel {}", self.panel().name);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(1100.0, 700.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(MAIN_SIZE));
        self.pending_maximize = 3;
    }

    pub fn logout(&mut self, ctx: &egui::Context) {
        self.save_progress();
        self.editor = None;
        self.test = None;
        self.settings = None;
        self.history_open = false;
        self.screen = Screen::Login;
        self.login.password.clear();
        self.login.focus_set = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(100.0, 100.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(LOGIN_SIZE));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("Phần mềm Panel thí nghiệm".into()));
        self.pending_center = 4;
    }

    pub fn load_panel(&mut self) {
        let id = self.panel().id.clone();
        let (lessons, errors) = load_panel_lessons(&self.dd.lessons_root(), &id);
        self.lessons = lessons;
        self.startup_errors.extend(errors);
        self.progress = Progress::load(&self.dd, &id, &self.user, &self.password);
        self.rebuild_sidebar();
        self.images.clear();
        self.cur = 0;
        self.page = 0;
        self.sidebar_sel = 0;
        self.test = None;
        self.tab = Tab::Lesson;
        self.hw = Hw::default();
        self.enter_page(true);
    }

    pub fn rebuild_sidebar(&mut self) {
        self.sidebar.clear();
        for (li, l) in self.lessons.iter().enumerate() {
            self.sidebar.push(SidebarEntry { lesson: li, page: 0, title: l.title.clone(), section: false });
            for (pi, p) in l.pages.iter().enumerate() {
                if let Some(s) = &p.section {
                    if pi == 0 && s.trim().is_empty() {
                        continue;
                    }
                    self.sidebar.push(SidebarEntry { lesson: li, page: pi, title: s.clone(), section: true });
                }
            }
        }
    }

    /// Progress key of a lesson: its folder name without the order prefix, so that reordering
    /// lessons keeps the students' progress.
    fn lesson_key(&self, li: usize) -> String {
        let name = self.lessons.get(li).and_then(|l| l.dir.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        match name.split_once('-') {
            Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => rest.to_string(),
            _ => name,
        }
    }

    /// Highest page index reached in a lesson.
    pub fn reached(&self, li: usize) -> usize {
        self.progress.lessons.get(&self.lesson_key(li)).copied().unwrap_or(0)
    }

    fn mark_reached(&mut self, li: usize, page: usize) {
        let key = self.lesson_key(li);
        let e = self.progress.lessons.entry(key).or_insert(0);
        if page > *e {
            *e = page;
            self.save_progress();
        }
    }

    pub fn save_progress(&self) {
        if self.lessons.is_empty() {
            return;
        }
        let _ = self.progress.save(&self.dd, &self.panel().id, &self.user, &self.password);
    }

    /// Called whenever the practice page changes.
    pub fn enter_page(&mut self, run_actions: bool) {
        self.scroll_to_top = true;
        let Some(lesson) = self.lessons.get(self.cur) else {
            self.pstate = PageState::default();
            return;
        };
        if self.page >= lesson.pages.len() {
            self.page = lesson.pages.len().saturating_sub(1);
        }
        let reveal = self.teacher || self.page < self.reached(self.cur);
        let pg = lesson.pages.get(self.page).cloned().unwrap_or_default();
        self.pstate = PageState::new(&pg, reveal);
        if run_actions && self.test.is_none() {
            for a in &pg.on_enter {
                if let Some(def) = self.panel().find_switch(&a.id).cloned() {
                    self.hw.set(&def, a.on);
                }
            }
        }
        self.mark_reached(self.cur, self.page);
        // keep the sidebar selection on the section that contains the page
        let mut best = None;
        for (k, e) in self.sidebar.iter().enumerate() {
            if e.lesson == self.cur && e.page <= self.page {
                best = Some(k);
            }
        }
        if let Some(b) = best {
            self.sidebar_sel = b;
        }
    }

    pub fn current_page(&self) -> Option<&Page> {
        if let Some(t) = &self.test {
            return t.questions.get(self.test_page);
        }
        self.lessons.get(self.cur).and_then(|l| l.pages.get(self.page))
    }

    fn page_count(&self) -> usize {
        if let Some(t) = &self.test {
            return t.questions.len();
        }
        self.lessons.get(self.cur).map(|l| l.pages.len()).unwrap_or(0)
    }

    fn next_label(&self) -> &'static str {
        if self.test.is_some() {
            if self.test_page + 1 >= self.page_count() {
                return "Kết thúc kiểm tra";
            }
            return "Trang sau";
        }
        let has_test = self.lessons.get(self.cur).map(|l| !l.test.questions.is_empty()).unwrap_or(false);
        if has_test && self.page + 1 >= self.page_count() {
            "Làm bài kiểm tra"
        } else {
            "Trang sau"
        }
    }

    pub fn go_next(&mut self) {
        match self.next_label() {
            "Làm bài kiểm tra" => self.modal = Some(Modal::TestStart),
            "Kết thúc kiểm tra" => self.modal = Some(Modal::TestQuit(dialogs::AfterQuit::Stay)),
            _ => {
                if self.test.is_some() {
                    if self.test_page + 1 < self.page_count() {
                        self.test_page += 1;
                        self.scroll_to_top = true;
                    }
                    return;
                }
                let Some(pg) = self.current_page().cloned() else { return };
                if pg.has_questions() && !self.pstate.all_correct(&pg) {
                    // first wrong choice in red + its hint, like the old program
                    let mut hint = "Đáp án sai, hãy kiểm tra lại!".to_string();
                    for (i, b) in pg.blocks.iter().enumerate() {
                        if let (Block::Choice { options, .. }, Some(Answer::Choice(sel))) = (b, self.pstate.answers.get(i)) {
                            if !options[*sel].correct {
                                self.pstate.wrong = Some((i, *sel));
                                if !options[*sel].feedback.trim().is_empty() {
                                    hint = options[*sel].feedback.clone();
                                }
                                break;
                            }
                        }
                    }
                    if pg.blocks.iter().enumerate().any(|(i, b)| matches!(b, Block::Choice { .. }) && matches!(self.pstate.answers.get(i), Some(Answer::None) | None)) {
                        hint = "Hãy chọn đáp án đúng để sang trang sau!".into();
                    }
                    self.pstate.hint = Some(hint);
                    return;
                }
                if self.page + 1 < self.page_count() {
                    self.page += 1;
                    self.enter_page(true);
                }
            }
        }
    }

    pub fn go_prev(&mut self) {
        if self.test.is_some() {
            if self.test_page > 0 {
                self.test_page -= 1;
                self.scroll_to_top = true;
            }
            return;
        }
        if self.page > 0 {
            self.page -= 1;
            self.enter_page(true);
        }
    }

    pub fn open_sidebar_entry(&mut self, k: usize) {
        let Some(e) = self.sidebar.get(k) else { return };
        let (li, pi) = (e.lesson, e.page);
        if self.test.is_some() {
            self.modal = Some(Modal::TestQuit(dialogs::AfterQuit::Open(k)));
            return;
        }
        if self.teacher || li != self.cur && pi == 0 || pi <= self.reached(li) {
            self.cur = li;
            self.page = pi;
            self.sidebar_sel = k;
            self.tab = Tab::Lesson;
            self.enter_page(true);
        } else {
            self.modal = Some(Modal::JumpBlocked);
        }
    }

    pub fn goto_page(&mut self, p: usize) {
        if self.test.is_some() {
            self.test_page = p.min(self.page_count().saturating_sub(1));
            self.scroll_to_top = true;
            return;
        }
        if self.teacher || p <= self.reached(self.cur) {
            self.page = p;
            self.enter_page(true);
        } else {
            self.modal = Some(Modal::JumpBlocked);
        }
    }

    pub fn start_test(&mut self) {
        let Some(l) = self.lessons.get(self.cur) else { return };
        use rand::seq::SliceRandom;
        let pick = if l.test.pick > 0 { l.test.pick } else { self.panel().max_test_questions };
        let n = pick.min(l.test.questions.len());
        let mut idx: Vec<usize> = (0..l.test.questions.len()).collect();
        idx.shuffle(&mut rand::rng());
        let questions: Vec<Page> = idx[..n].iter().map(|i| l.test.questions[*i].clone()).collect();
        let states = questions.iter().map(|q| PageState::new(q, false)).collect();
        self.test = Some(TestSession { lesson: self.cur, questions, states, start: storage::now_string() });
        self.test_page = 0;
        self.tab = Tab::Lesson;
        self.scroll_to_top = true;
    }

    /// Scores the running test, stores the record and returns (score, total).
    pub fn finish_test(&mut self) -> Option<(usize, usize)> {
        let t = self.test.take()?;
        let mut score = 0;
        for (q, st) in t.questions.iter().zip(t.states.iter()) {
            if q.has_questions() && st.all_correct(q) {
                score += 1;
            }
        }
        let lesson_title = self.lessons.get(t.lesson).map(|l| l.title.clone()).unwrap_or_default();
        let rec = TestRecord {
            name: self.user.clone(),
            lesson: format!("{}-{}", self.panel().name, lesson_title),
            start: t.start,
            stop: storage::now_string(),
            score,
            total: t.questions.len(),
        };
        self.history = History::load(&self.dd);
        self.history.add(rec);
        if let Err(e) = self.history.save(&self.dd) {
            self.startup_errors.push(e);
        }
        self.page = 0;
        self.test_page = 0;
        self.enter_page(false);
        Some((score, t.questions.len()))
    }

    pub fn reload_lessons(&mut self) {
        let id = self.panel().id.clone();
        let (lessons, errors) = load_panel_lessons(&self.dd.lessons_root(), &id);
        self.lessons = lessons;
        self.startup_errors.extend(errors);
        self.rebuild_sidebar();
        if self.cur >= self.lessons.len() {
            self.cur = self.lessons.len().saturating_sub(1);
        }
        self.enter_page(false);
    }

    // ------------------------------------------------------------ main layout

    fn ui_menu(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu")
            .exact_height(22.0)
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin { left: 4, right: 6, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.visuals_mut().button_frame = false;
                    let f = FontId::new(pt(9.0), theme::bold());
                    let hist = ui.add_enabled(self.teacher, egui::Button::new(egui::RichText::new("Lịch sử").font(f.clone())).frame(false));
                    if hist.clicked() {
                        self.history = History::load(&self.dd);
                        self.history_open = true;
                    }
                    if self.teacher {
                        ui.add_space(8.0);
                        let editing = self.editor.is_some();
                        let label = if editing { "Đóng soạn bài" } else { "Soạn bài" };
                        if ui.add(egui::Button::new(egui::RichText::new(label).font(f.clone())).frame(false)).clicked() {
                            if editing {
                                self.request_close_editor();
                            } else if self.test.is_some() {
                                self.notify(ctx, "Hãy kết thúc bài kiểm tra trước khi soạn bài.", true);
                            } else {
                                self.editor = Some(Editor::new(self.cur, &self.lessons, self.page));
                            }
                        }
                        ui.add_space(8.0);
                        ui.menu_button(egui::RichText::new("Cài đặt").font(f.clone()), |ui| {
                            ui.set_min_width(220.0);
                            if ui.button("Panel và điều khiển khóa…").clicked() {
                                self.settings = Some(dialogs::Settings::panels(self));
                                ui.close_menu();
                            }
                            if ui.button("Kết nối thiết bị…").clicked() {
                                self.settings = Some(dialogs::Settings::serial(self));
                                ui.close_menu();
                            }
                            if ui.button("Tài khoản giáo viên…").clicked() {
                                self.settings = Some(dialogs::Settings::accounts(self));
                                ui.close_menu();
                            }
                        });
                    }
                    ui.add_space(8.0);
                    ui.menu_button(egui::RichText::new("Hệ thống").font(f.clone()), |ui| {
                        ui.set_min_width(200.0);
                        if ui.button("Đổi người dùng / panel").clicked() {
                            ui.close_menu();
                            if self.test.is_some() {
                                self.modal = Some(Modal::TestQuit(dialogs::AfterQuit::Logout));
                            } else if self.editor.as_ref().map(|e| e.dirty).unwrap_or(false) {
                                self.modal = Some(Modal::UnsavedThen(dialogs::AfterUnsaved::Logout));
                            } else {
                                self.logout(ctx);
                            }
                        }
                        if ui.button("Mở thư mục dữ liệu").clicked() {
                            let _ = std::process::Command::new("explorer").arg(&self.dd.root).spawn();
                            ui.close_menu();
                        }
                        if ui.button("Giới thiệu").clicked() {
                            self.modal = Some(Modal::Info {
                                title: "Giới thiệu".into(),
                                text: format!(
                                    "Phần mềm Panel thí nghiệm {}\n{}\nDữ liệu: {}",
                                    env!("CARGO_PKG_VERSION"),
                                    self.panels.organization.footer,
                                    self.dd.root.display()
                                ),
                            });
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Thoát").clicked() {
                            ui.close_menu();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    if let Some(ed) = &self.editor {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (t, c) = if ed.dirty { ("● Chưa lưu", Color32::from_rgb(214, 120, 0)) } else { ("Đã lưu", Color32::from_rgb(30, 142, 62)) };
                            ui.label(egui::RichText::new(t).color(c).size(pt(9.0)));
                            ui.label(egui::RichText::new("CHẾ ĐỘ SOẠN BÀI").color(theme::ED_BLUE).font(FontId::new(pt(9.0), theme::bold())));
                        });
                    } else if self.test.is_some() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("ĐANG LÀM BÀI KIỂM TRA").color(theme::MAGENTA).font(FontId::new(pt(9.0), theme::bold())));
                        });
                    }
                });
            });
    }

    fn ui_footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("footer").exact_height(40.0).frame(egui::Frame::new().fill(theme::FOOTER)).show(ctx, |ui| {
            let r = ui.max_rect();
            let text = format!("PHẦN MỀM PANEL {} - {}", self.panel().name.to_uppercase(), self.panels.organization.footer);
            let center = egui::pos2(r.left() + 340.0 + (r.width() - 340.0) / 2.0, r.center().y);
            ui.painter().text(center, Align2::CENTER_CENTER, text, FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
        });
    }

    fn controls_height(&self) -> f32 {
        let mut h = 0.0;
        for c in &self.panel().controls {
            h += match c {
                ControlItem::Header { .. } => 34.0,
                ControlItem::SubHeader { .. } => 22.0,
                ControlItem::Switches { .. } => 64.0,
                ControlItem::Buttons { rows } => rows.len() as f32 * 30.0 + 2.0,
                ControlItem::Radio { .. } => 52.0,
                ControlItem::Grid { row_titles, .. } => (row_titles.len() as f32 + 1.0) * 34.0 + 14.0,
            };
        }
        h
    }

    fn ui_left(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("left")
            .exact_width(340.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::WINDOW_BG).inner_margin(egui::Margin::same(2)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(160, 160, 160))))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                theme::dark_header(ui, "Bài thí nghiệm", 30.0);
                ui.add_space(4.0);
                let list_h = (ui.available_height() - self.controls_height() - 30.0).max(120.0);
                self.ui_lesson_list(ui, list_h);
                self.ui_controls(ui);
                let rest = ui.available_height() - 26.0;
                if rest > 0.0 {
                    ui.add_space(rest);
                }
                self.ui_name_label(ui);
            });
    }

    fn ui_lesson_list(&mut self, ui: &mut Ui, height: f32) {
        let (outer, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(outer.shrink2(Vec2::new(2.0, 0.0))));
        let mut clicked = None;
        egui::ScrollArea::vertical().id_salt("lessons").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if self.sidebar.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("Chưa có bài thí nghiệm").color(Color32::GRAY).size(pt(11.0)));
                    if self.teacher {
                        ui.label(egui::RichText::new("Mở \"Soạn bài\" để tạo bài mới").color(Color32::GRAY).size(pt(9.0)));
                    }
                });
            }
            for (k, e) in self.sidebar.iter().enumerate() {
                let h = if e.section { 34.0 } else { 39.0 };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
                let item = rect.shrink2(Vec2::new(5.0, 2.0));
                let selected = k == self.sidebar_sel;
                if selected {
                    ui.painter().rect_filled(item, CornerRadius::same(5), Color32::from_rgb(224, 224, 224));
                    let bar = Rect::from_center_size(egui::pos2(item.left() + 1.5, item.center().y), Vec2::new(3.0, 16.0));
                    ui.painter().rect_filled(bar, CornerRadius::same(2), theme::ACCENT);
                } else if resp.hovered() {
                    ui.painter().rect_filled(item, CornerRadius::same(5), Color32::from_rgb(232, 232, 232));
                }
                let locked = !self.teacher && e.section && e.page > self.reached(e.lesson);
                let size = if e.section { pt(11.0) } else { pt(12.0) };
                let indent = if e.section { 34.0 } else { 18.0 };
                let color = if locked { Color32::from_gray(140) } else { Color32::BLACK };
                let max_w = item.width() - indent - 8.0;
                let font = FontId::new(size, theme::arial());
                let galley = ui.fonts(|f| {
                    let mut job = egui::text::LayoutJob::simple_singleline(e.title.clone(), font.clone(), color);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
                    f.layout_job(job)
                });
                let elided = galley.elided;
                ui.painter().galley(egui::pos2(item.left() + indent, item.center().y - galley.size().y / 2.0), galley, color);
                let resp = if elided { resp.on_hover_text(&e.title) } else { resp };
                if resp.clicked() {
                    clicked = Some(k);
                }
            }
        });
        if let Some(k) = clicked {
            if let Some(ed) = self.editor.as_mut() {
                let li = self.sidebar[k].lesson;
                let pi = self.sidebar[k].page;
                ed.request_open(li, pi);
            } else {
                self.open_sidebar_entry(k);
            }
        }
    }

    fn ui_controls(&mut self, ui: &mut Ui) {
        let controls = self.panel().controls.clone();
        for c in &controls {
            match c {
                ControlItem::Header { text } => {
                    ui.add_space(4.0);
                    theme::dark_header(ui, text, 30.0);
                }
                ControlItem::SubHeader { text } => {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                    ui.painter().text(egui::pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, text, FontId::new(pt(10.0), theme::bold()), Color32::BLACK);
                }
                ControlItem::Switches { items } => {
                    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 64.0), Sense::hover());
                    let inner = row.shrink(5.0);
                    let n = items.len().max(1) as f32;
                    let gap = 8.0;
                    let w = (inner.width() - gap * (n - 1.0)) / n;
                    for (i, d) in items.iter().enumerate() {
                        let rect = Rect::from_min_size(egui::pos2(inner.left() + i as f32 * (w + gap), inner.top() + 2.0), Vec2::new(w, inner.height() - 2.0));
                        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(2.0_f32, Color32::BLACK), StrokeKind::Inside);
                        let label = Rect::from_min_max(egui::pos2(rect.left() + 2.0, rect.bottom() - 19.0), rect.right_bottom() - Vec2::new(2.0, 2.0));
                        ui.painter().rect_filled(label, CornerRadius::same(5), theme::MAGENTA);
                        ui.painter().text(label.center(), Align2::CENTER_CENTER, &d.label, FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
                        let sw = Rect::from_min_max(rect.left_top() + Vec2::new(2.0, 1.0), egui::pos2(rect.right() - 2.0, label.top()));
                        let on = self.hw.is_on(&d.id);
                        let (clicked, resp) = theme::switch(ui, sw, on, true);
                        resp.on_hover_text(format!("Bật: gửi \"{}\" — Tắt: gửi \"{}\"", d.on, d.off));
                        if clicked {
                            self.hw.set(d, !on);
                        }
                    }
                }
                ControlItem::Buttons { rows } => {
                    for row in rows {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
                        let inner = r.shrink2(Vec2::new(6.0, 2.0));
                        let n = row.len().max(1) as f32;
                        let gap = 6.0;
                        let w = (inner.width() - gap * (n - 1.0)) / n;
                        for (i, d) in row.iter().enumerate() {
                            let rect = Rect::from_min_size(egui::pos2(inner.left() + i as f32 * (w + gap), inner.top()), Vec2::new(w, inner.height()));
                            let on = self.hw.is_on(&d.id);
                            if win_button(ui, rect, &d.label, on).clicked() {
                                self.hw.toggle(d);
                            }
                        }
                    }
                    ui.add_space(2.0);
                }
                ControlItem::Radio { title, items } => {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
                    let g = r.shrink2(Vec2::new(6.0, 4.0));
                    let frame = Rect::from_min_max(g.left_top() + Vec2::new(0.0, 8.0), g.right_bottom());
                    ui.painter().rect_stroke(frame, CornerRadius::same(3), Stroke::new(1.0_f32, Color32::from_gray(190)), StrokeKind::Inside);
                    let tg = ui.painter().layout_no_wrap(title.clone(), FontId::proportional(pt(9.0)), Color32::BLACK);
                    let tr = Rect::from_min_size(egui::pos2(frame.left() + 8.0, g.top()), tg.size() + Vec2::new(6.0, 0.0));
                    ui.painter().rect_filled(tr, 0.0, theme::WINDOW_BG);
                    ui.painter().galley(tr.min + Vec2::new(3.0, 0.0), tg, Color32::BLACK);
                    let n = items.len().max(1) as f32;
                    let w = (frame.width() - 8.0) / n;
                    for (i, it) in items.iter().enumerate() {
                        let cell = Rect::from_min_size(egui::pos2(frame.left() + 4.0 + i as f32 * w, frame.top() + 6.0), Vec2::new(w, frame.height() - 8.0));
                        let id = ui.id().with(("radio", &it.id));
                        let resp = ui.interact(cell, id, Sense::click());
                        let c = egui::pos2(cell.left() + 9.0, cell.center().y);
                        let sel = self.hw.radio.as_deref() == Some(it.id.as_str());
                        ui.painter().circle_filled(c, 6.5, Color32::WHITE);
                        ui.painter().circle_stroke(c, 6.5, Stroke::new(1.0_f32, if resp.hovered() { theme::ACCENT } else { Color32::from_gray(90) }));
                        if sel {
                            ui.painter().circle_filled(c, 3.5, Color32::from_gray(30));
                        }
                        ui.painter().text(egui::pos2(c.x + 10.0, c.y), Align2::LEFT_CENTER, &it.label, FontId::proportional(pt(9.0)), Color32::BLACK);
                        if resp.clicked() {
                            self.hw.select_radio(it);
                        }
                    }
                }
                ControlItem::Grid { corner, col_titles, row_titles, cells } => {
                    ui.add_space(6.0);
                    let rows = row_titles.len() + 1;
                    let h = rows as f32 * 34.0 + 8.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
                    let g = r.shrink2(Vec2::new(14.0, 2.0));
                    let cols = col_titles.len() + 1;
                    let first = 50.0;
                    let gap = 4.0;
                    let cw = (g.width() - first - gap * (cols as f32 - 1.0)) / (cols as f32 - 1.0).max(1.0);
                    let rh = (g.height() - gap * (rows as f32 - 1.0)) / rows as f32;
                    let cell_rect = |i: usize, j: usize| {
                        let x = if j == 0 { g.left() } else { g.left() + first + gap + (j - 1) as f32 * (cw + gap) };
                        let w = if j == 0 { first } else { cw };
                        Rect::from_min_size(egui::pos2(x, g.top() + i as f32 * (rh + gap)), Vec2::new(w, rh))
                    };
                    let bold = FontId::new(pt(10.0), theme::bold());
                    for i in 0..rows {
                        for j in 0..cols {
                            let rect = cell_rect(i, j);
                            if i == 0 || j == 0 {
                                ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(253, 253, 253));
                                ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, Color32::from_gray(215)), StrokeKind::Inside);
                                let t = if i == 0 && j == 0 { corner.clone() } else if i == 0 { col_titles[j - 1].clone() } else { row_titles[i - 1].clone() };
                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, t, bold.clone(), Color32::BLACK);
                            } else if let Some(d) = cells.get(i - 1).and_then(|r| r.get(j - 1)) {
                                let on = self.hw.is_on(&d.id);
                                let resp = ui.interact(rect, ui.id().with(("grid", &d.id)), Sense::click());
                                let fill = if resp.is_pointer_button_down_on() {
                                    Color32::from_gray(225)
                                } else if resp.hovered() {
                                    Color32::from_gray(243)
                                } else {
                                    Color32::WHITE
                                };
                                ui.painter().rect_filled(rect, CornerRadius::same(3), fill);
                                ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, Color32::from_gray(215)), StrokeKind::Inside);
                                let font = if on { FontId::new(pt(9.5), theme::bold()) } else { FontId::proportional(pt(9.0)) };
                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, if on { "1" } else { "0" }, font, Color32::BLACK);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    self.hw.toggle(d);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn ui_name_label(&mut self, ui: &mut Ui) {
        let st = self.serial.status();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.0), Sense::click());
        let fill = if st.connected { theme::NAME_GREEN } else { theme::NAME_PINK };
        ui.painter().rect_filled(r, CornerRadius::same(5), fill);
        let label = if self.teacher { format!("{} (giáo viên)", self.user) } else { self.user.clone() };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(pt(10.0)), Color32::WHITE);
        let tip = if st.connected {
            format!("Đã kết nối panel qua {} ({})", st.port, st.description)
        } else if st.last_error.is_empty() {
            "Chưa kết nối panel (đang tự dò cổng COM)".to_string()
        } else {
            format!("Chưa kết nối panel: {}", st.last_error)
        };
        let resp = resp.on_hover_text(tip);
        if resp.clicked() && self.teacher {
            self.settings = Some(dialogs::Settings::serial(self));
        }
    }

    fn ui_right(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::same(3)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(160, 160, 160))))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(1.0);
                let title = match (&self.editor, self.lessons.get(self.cur)) {
                    (Some(ed), _) => ed.title_bar(),
                    (None, Some(l)) => l.title.clone(),
                    _ => String::new(),
                };
                theme::dark_header(ui, &title, 30.0);
                if self.editor.is_some() {
                    ui.add_space(4.0);
                    let mut ed = self.editor.take().unwrap();
                    ed.ui(ui, self);
                    if !ed.closed {
                        self.editor = Some(ed);
                    } else {
                        self.reload_lessons();
                    }
                    return;
                }
                ui.add_space(3.0);
                self.ui_tabs(ui);
                let nav_h = 40.0;
                let body_h = ui.available_height() - nav_h;
                let (body, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), body_h), Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
                match self.tab {
                    Tab::Lesson => self.ui_lesson_body(&mut child),
                    Tab::Tools => self.ui_tools(&mut child),
                }
                self.ui_nav(ui);
            });
    }

    fn ui_tabs(&mut self, ui: &mut Ui) {
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
        let font = FontId::new(pt(12.0), theme::bold());
        let mut x = bar.left() + 2.0;
        let tabs = [(Tab::Lesson, "Bài thí nghiệm"), (Tab::Tools, "Công cụ")];
        let line_y = bar.bottom() - 0.5;
        for (t, label) in tabs {
            let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::BLACK);
            let w = g.size().x + 24.0;
            let sel = self.tab == t;
            let rect = Rect::from_min_max(egui::pos2(x, bar.top() + if sel { 0.0 } else { 2.0 }), egui::pos2(x + w, bar.bottom()));
            let resp = ui.interact(rect, ui.id().with(label), Sense::click());
            let fill = if sel {
                Color32::WHITE
            } else if resp.hovered() {
                Color32::from_rgb(229, 241, 251)
            } else {
                Color32::from_rgb(240, 240, 240)
            };
            ui.painter().rect_filled(rect, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, fill);
            let border = Color32::from_gray(218);
            ui.painter().line_segment([rect.left_bottom(), rect.left_top()], Stroke::new(1.0_f32, border));
            ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0_f32, border));
            ui.painter().line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0_f32, border));
            ui.painter().galley(rect.center() - g.size() / 2.0 + Vec2::new(0.0, 1.0), g, Color32::BLACK);
            if resp.clicked() {
                self.tab = t;
            }
            x += w;
        }
        ui.painter().line_segment([egui::pos2(x, line_y), egui::pos2(bar.right(), line_y)], Stroke::new(1.0_f32, Color32::from_gray(218)));
    }

    fn ui_lesson_body(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0_f32, Color32::from_gray(218)), StrokeKind::Inside);
        let inner = rect.shrink(1.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        let mut sa = egui::ScrollArea::vertical().id_salt("page_scroll").auto_shrink([false, false]);
        if self.scroll_to_top {
            sa = sa.vertical_scroll_offset(0.0);
            self.scroll_to_top = false;
        }
        if self.lessons.is_empty() {
            child.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("Panel này chưa có bài thí nghiệm.").size(pt(13.0)).color(Color32::GRAY));
            });
            return;
        }
        let panel = self.panel().clone();
        sa.show(&mut child, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 13, right: 13, top: 9, bottom: 14 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(t) = &mut self.test {
                    let i = self.test_page.min(t.questions.len().saturating_sub(1));
                    if let (Some(q), Some(st)) = (t.questions.get(i), t.states.get_mut(i)) {
                        let lesson_dir = self.lessons.get(t.lesson).map(|l| l.dir.clone()).unwrap_or_default();
                        let mut rc = RenderCtx { images: &mut self.images, lesson_dir: &lesson_dir, panel: &panel, hw: Some(&mut self.hw), interactive: true };
                        page::show_page(ui, &mut rc, q, st);
                    }
                } else if let Some(l) = self.lessons.get(self.cur) {
                    if let Some(pg) = l.pages.get(self.page) {
                        let mut rc = RenderCtx { images: &mut self.images, lesson_dir: &l.dir, panel: &panel, hw: Some(&mut self.hw), interactive: true };
                        page::show_page(ui, &mut rc, pg, &mut self.pstate);
                    }
                }
            });
        });
    }

    fn ui_nav(&mut self, ui: &mut Ui) {
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, theme::NAV_BG);
        if self.tab != Tab::Lesson || self.lessons.is_empty() {
            return;
        }
        let look = FluentLook { font: pt(10.0), bold: true };
        let y = bar.center().y - 17.5;
        let prev = Rect::from_min_size(egui::pos2(bar.left() + 9.0, y), Vec2::new(150.0, 35.0));
        let next = Rect::from_min_size(egui::pos2(bar.right() - 159.0, y), Vec2::new(150.0, 35.0));
        let mid = Rect::from_min_size(egui::pos2(bar.center().x - 100.0, y), Vec2::new(200.0, 35.0));
        let (pageno, count) = if self.test.is_some() { (self.test_page, self.page_count()) } else { (self.page, self.page_count()) };
        if theme::fluent_button_at(ui, prev, "Trang trước", look, theme::NAV_BG, pageno > 0).clicked() {
            self.go_prev();
        }
        let label = format!("Trang {}/{}", pageno + 1, count);
        let resp = theme::fluent_button_at(ui, mid, &label, look, theme::NAV_BG, true).on_hover_text("Đi tới trang…");
        if resp.clicked() {
            self.modal = Some(Modal::GotoPage { input: String::new() });
        }
        let next_label = self.next_label();
        let can_next = pageno + 1 < count || next_label != "Trang sau";
        if theme::fluent_button_at(ui, next, next_label, look, theme::NAV_BG, can_next).clicked() {
            self.go_next();
        }
    }

    fn ui_tools(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0_f32, Color32::from_gray(218)), StrokeKind::Inside);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(18.0, 16.0))));
        let ui = &mut child;
        ui.spacing_mut().item_spacing.y = 0.0;
        // ---- CRC 16
        let w = ui.available_width();
        let (crc, _) = ui.allocate_exact_size(Vec2::new(w, 250.0), Sense::hover());
        ui.painter().rect_stroke(crc, CornerRadius::same(5), Stroke::new(2.0_f32, theme::CARD_BORDER), StrokeKind::Inside);
        let head = Rect::from_min_size(crc.min + Vec2::new(2.0, 2.0), Vec2::new(crc.width() - 4.0, 35.0));
        ui.painter().rect_filled(head, CornerRadius::same(5), theme::MAGENTA);
        ui.painter().text(head.center(), Align2::CENTER_CENTER, "CRC 16", FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
        let bottom = Rect::from_min_max(egui::pos2(crc.left() + 2.0, crc.bottom() - 62.0), crc.right_bottom() - Vec2::new(2.0, 2.0));
        let body = Rect::from_min_max(egui::pos2(crc.left() + 2.0, head.bottom()), egui::pos2(crc.right() - 2.0, bottom.top()));
        ui.painter().rect_filled(body, 0.0, theme::TOOL_BG);
        ui.painter().rect_filled(bottom, CornerRadius::same(5), theme::TOOL_BAR);
        ui.painter().text(egui::pos2(body.left() + 10.0, body.center().y), Align2::LEFT_CENTER, "Bản tin:", FontId::new(pt(10.0), theme::bold()), Color32::BLACK);
        let list = Rect::from_min_max(egui::pos2(body.left() + 85.0, body.top() + 10.0), egui::pos2(body.right() - 12.0, body.bottom() - 6.0));
        ui.painter().rect_filled(list, 0.0, Color32::from_rgb(212, 212, 212));
        let mut lc = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(4.0)));
        egui::ScrollArea::horizontal().id_salt("crc_bits").auto_shrink([false, false]).show(&mut lc, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for i in (0..32).rev() {
                    let (cell, _) = ui.allocate_exact_size(Vec2::new(38.0, 100.0), Sense::hover());
                    ui.painter().text(egui::pos2(cell.center().x, cell.top() + 22.0), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::new(pt(9.0), theme::bold()), Color32::BLACK);
                    let b = Rect::from_center_size(egui::pos2(cell.center().x, cell.top() + 62.0), Vec2::new(30.0, 45.0));
                    let resp = ui.interact(b, ui.id().with(("bit", i)), Sense::click());
                    let on = self.crc_bits[i] != 0;
                    let mut fill = if on { theme::BIT_ON } else { theme::BIT_OFF };
                    if resp.is_pointer_button_down_on() {
                        fill = if on { Color32::from_rgb(255, 170, 0) } else { Color32::from_rgb(200, 200, 0) };
                    } else if resp.hovered() {
                        fill = if on { Color32::from_rgb(240, 170, 0) } else { Color32::from_rgb(180, 180, 0) };
                    }
                    ui.painter().rect_filled(b, CornerRadius::same(5), fill);
                    ui.painter().text(b.center(), Align2::CENTER_CENTER, if on { "1" } else { "0" }, FontId::new(pt(8.0), theme::bold()), Color32::BLACK);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.crc_bits[i] = 1 - self.crc_bits[i];
                    }
                }
            });
        });
        let send = Rect::from_min_size(egui::pos2(bottom.right() - 135.0, bottom.center().y - 17.5), Vec2::new(120.0, 35.0));
        if theme::fluent_button_at(ui, send, "Truyền xuống", FluentLook { font: pt(8.0), bold: true }, theme::TOOL_BAR, true).clicked() {
            let msg = crate::serial::crc_message(&self.crc_bits);
            self.hw.outbox.push(msg);
            if !self.serial.status().connected {
                self.notify(ui.ctx(), "Chưa kết nối panel — bản tin chưa được gửi.", true);
            } else {
                self.notify(ui.ctx(), "Đã gửi bản tin CRC xuống panel.", false);
            }
        }
        ui.add_space(12.0);
        // ---- AWGN
        let (aw, _) = ui.allocate_exact_size(Vec2::new(w, 150.0), Sense::hover());
        let head = Rect::from_min_size(aw.min, Vec2::new(aw.width(), 35.0));
        ui.painter().rect_filled(head, CornerRadius::same(5), theme::MAGENTA);
        ui.painter().text(head.center(), Align2::CENTER_CENTER, "AWGN Channel Simulation", FontId::new(pt(10.0), theme::bold()), Color32::WHITE);
        let body = Rect::from_min_max(egui::pos2(aw.left(), head.bottom()), aw.right_bottom());
        ui.painter().rect_filled(body, 0.0, theme::TOOL_BG);
        let lab = FontId::new(pt(10.0), theme::bold());
        let row1 = body.top() + 28.0;
        let row2 = body.top() + 74.0;
        ui.painter().text(egui::pos2(body.left() + 10.0, row1), Align2::LEFT_CENTER, "Bản tin cần truyền", lab.clone(), Color32::BLACK);
        ui.painter().text(egui::pos2(body.left() + 10.0, row2), Align2::LEFT_CENTER, "Bản tin thu được:", lab.clone(), Color32::BLACK);
        let right_col = 170.0;
        let ex = body.left() + 136.0;
        let ew = body.width() - 136.0 - right_col;
        let edit_font = FontId::new(pt(11.0), theme::bold());
        let e1 = Rect::from_min_size(egui::pos2(ex, row1 - 15.0), Vec2::new(ew, 30.0));
        let e2 = Rect::from_min_size(egui::pos2(ex, row2 - 15.0), Vec2::new(ew, 30.0));
        ui.put(e1, egui::TextEdit::singleline(&mut self.awgn_msg).horizontal_align(egui::Align::RIGHT).font(edit_font.clone()).vertical_align(egui::Align::Center).hint_text("Ví dụ: 10110010"));
        ui.put(e2, egui::TextEdit::singleline(&mut self.awgn_out).horizontal_align(egui::Align::RIGHT).font(edit_font.clone()).vertical_align(egui::Align::Center).interactive(true));
        let sx = body.right() - right_col + 14.0;
        ui.painter().text(egui::pos2(sx, row1), Align2::LEFT_CENTER, "SNR (dB):", FontId::proportional(pt(10.0)), Color32::BLACK);
        let snr = Rect::from_min_size(egui::pos2(body.right() - 72.0, row1 - 15.0), Vec2::new(60.0, 30.0));
        ui.put(snr, egui::TextEdit::singleline(&mut self.awgn_snr).horizontal_align(egui::Align::RIGHT).font(edit_font).vertical_align(egui::Align::Center).hint_text("10"));
        let go = Rect::from_min_size(egui::pos2(body.right() - 145.0, row2 - 17.5), Vec2::new(130.0, 35.0));
        if theme::fluent_button_at(ui, go, "Truyền", FluentLook { font: pt(8.0), bold: true }, theme::TOOL_BG, true).clicked() {
            let bad = self.awgn_msg.chars().any(|c| c != '0' && c != '1' && !c.is_whitespace());
            match self.awgn_snr.trim().replace(',', ".").parse::<f64>() {
                Ok(snr) if !bad && !self.awgn_msg.trim().is_empty() => {
                    let clean: String = self.awgn_msg.chars().filter(|c| !c.is_whitespace()).collect();
                    self.awgn_out = crate::serial::awgn_channel(&clean, snr);
                }
                Ok(_) => self.notify(ui.ctx(), "Bản tin chỉ gồm các bit 0 và 1.", true),
                Err(_) => self.notify(ui.ctx(), "SNR phải là một số (dB).", true),
            }
        }
    }

    pub fn request_close_editor(&mut self) {
        if let Some(ed) = &self.editor {
            if ed.dirty {
                self.modal = Some(Modal::UnsavedThen(dialogs::AfterUnsaved::CloseEditor));
                return;
            }
        }
        self.editor = None;
        self.reload_lessons();
    }

    fn ui_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some((text, until, error)) = self.toast.clone() else { return };
        if now > until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        egui::Area::new(egui::Id::new("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -70.0)).show(ctx, |ui| {
            let fill = if error { Color32::from_rgb(60, 20, 20) } else { Color32::from_rgb(32, 32, 36) };
            egui::Frame::new().fill(fill).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.label(egui::RichText::new(text).color(Color32::WHITE).size(pt(10.5)));
            });
        });
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() || self.editor.is_some() || self.history_open || self.settings.is_some() || ctx.wants_keyboard_input() {
            return;
        }
        if self.tab != Tab::Lesson {
            return;
        }
        let (left, right) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::PageDown)));
        if left {
            self.go_prev();
        }
        if right && self.next_label() == "Trang sau" {
            self.go_next();
        }
    }
}

/// Classic Windows push button (TTS1 control buttons), green when active.
fn win_button(ui: &mut Ui, rect: Rect, text: &str, active: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.id().with(("btn", text)), Sense::click());
    let fill = if active {
        if resp.hovered() {
            Color32::from_rgb(90, 170, 10)
        } else {
            theme::BTN_ACTIVE
        }
    } else if resp.is_pointer_button_down_on() {
        Color32::from_rgb(204, 228, 247)
    } else if resp.hovered() {
        Color32::from_rgb(229, 241, 251)
    } else {
        Color32::from_rgb(225, 225, 225)
    };
    let border = if resp.hovered() { Color32::from_rgb(0, 120, 215) } else { Color32::from_gray(173) };
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let color = if active { Color32::WHITE } else { Color32::BLACK };
    let mut size = pt(9.0);
    let g = loop {
        let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), color);
        if g.size().x <= rect.width() - 4.0 || size < 9.0 {
            break g;
        }
        size -= 0.5;
    };
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl eframe::App for App {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        if self.screen == Screen::Login {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            visuals.panel_fill.to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.pending_maximize > 0 {
            self.pending_maximize -= 1;
            if self.pending_maximize == 0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            }
            ctx.request_repaint();
        }
        if self.pending_center > 0 {
            self.pending_center -= 1;
            if self.pending_center == 0 {
                if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
                    let p = ((m - LOGIN_SIZE) / 2.0).max(Vec2::ZERO);
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(p.to_pos2()));
                }
            }
            ctx.request_repaint();
        }
        match self.screen {
            Screen::Login => dialogs::login_screen(self, ctx),
            Screen::Main => {
                self.ui_menu(ctx);
                self.ui_footer(ctx);
                self.ui_left(ctx);
                self.ui_right(ctx);
                dialogs::history_window(self, ctx);
                dialogs::settings_window(self, ctx);
                self.keyboard(ctx);
            }
        }
        dialogs::modal_ui(self, ctx);
        self.ui_toast(ctx);
        // hardware commands
        for m in std::mem::take(&mut self.hw.outbox) {
            self.serial.send(&m);
        }
        // closing while a test runs / with unsaved edits
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            let dirty = self.editor.as_ref().map(|e| e.dirty).unwrap_or(false);
            if self.test.is_some() || dirty {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.modal = Some(if self.test.is_some() { Modal::TestQuit(dialogs::AfterQuit::Exit) } else { Modal::UnsavedThen(dialogs::AfterUnsaved::Exit) });
            } else {
                self.save_progress();
            }
        }
        // serial status changes are shown in the name label: poll slowly
        ctx.request_repaint_after(std::time::Duration::from_millis(1000));
    }
}

mod log {
    pub fn info(_s: &str) {}
}
