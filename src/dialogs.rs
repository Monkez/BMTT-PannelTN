//! Login screen, the magenta dialogs of the old software, history window and teacher settings.

use crate::app::{App, LOGIN_SIZE};
use crate::model::*;
use crate::storage::{Accounts, History, Teacher};
use crate::theme::{self, pt};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

// ---------------------------------------------------------------- login

fn fluent_input(ui: &mut Ui, rect: Rect, id: Id, text: &mut String, password: bool) -> egui::Response {
    let focused = ui.memory(|m| m.has_focus(id));
    let p = ui.painter();
    let bg = if focused { Color32::WHITE } else { theme::blend(theme::blend(theme::DIALOG_A, theme::DIALOG_B, 0.5), Color32::WHITE, 0.7) };
    p.rect_filled(rect, CornerRadius::same(5), bg);
    if focused {
        p.line_segment([egui::pos2(rect.left() + 3.0, rect.bottom() - 1.0), egui::pos2(rect.right() - 3.0, rect.bottom() - 1.0)], Stroke::new(2.0_f32, theme::ACCENT));
    }
    ui.put(
        rect.shrink2(Vec2::new(10.0, 2.0)),
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .password(password)
            .vertical_align(egui::Align::Center)
            .font(FontId::proportional(pt(10.5)))
            .text_color(Color32::BLACK),
    )
}

pub fn login_screen(app: &mut App, ctx: &egui::Context) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::TRANSPARENT)).show(ctx, |ui| {
        let full = ui.max_rect();
        let rect = Rect::from_center_size(full.center(), LOGIN_SIZE.min(full.size()));
        // drag the frameless window by its background
        let bg = ui.interact(rect, Id::new("login_drag"), Sense::click_and_drag());
        if bg.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        theme::paint_dialog_frame(ui, rect, Color32::from_rgba_unmultiplied(255, 255, 255, 204));
        let o = rect.min;
        let p = ui.painter();
        p.text(o + Vec2::new(rect.width() / 2.0, 27.0), Align2::CENTER_CENTER, "Đăng nhập", FontId::new(pt(13.0), theme::bold()), Color32::WHITE);
        let lab = FontId::new(pt(10.0), theme::bold());
        for (y, t) in [(75.0, "Tên học viên/nhóm:"), (114.0, "Mật khẩu:"), (153.0, "Panel thực hành:")] {
            p.text(o + Vec2::new(23.0, y), Align2::LEFT_CENTER, t, lab.clone(), Color32::WHITE);
        }
        let name_id = Id::new("login_name");
        let pass_id = Id::new("login_pass");
        let r_name = Rect::from_min_size(o + Vec2::new(239.0, 60.0), Vec2::new(193.0, 30.0));
        let r_pass = Rect::from_min_size(o + Vec2::new(239.0, 99.0), Vec2::new(193.0, 30.0));
        let r_combo = Rect::from_min_size(o + Vec2::new(239.0, 138.0), Vec2::new(193.0, 30.0));
        fluent_input(ui, r_name, name_id, &mut app.login.name, false);
        fluent_input(ui, r_pass, pass_id, &mut app.login.password, true);
        if !app.login.focus_set {
            ui.memory_mut(|m| m.request_focus(name_id));
            app.login.focus_set = true;
        }
        // panel combo
        let combo_id = Id::new("login_combo");
        let cresp = ui.interact(r_combo, combo_id.with("btn"), Sense::click());
        let cbg = if cresp.hovered() { Color32::from_rgb(232, 204, 224) } else { theme::blend(theme::blend(theme::DIALOG_A, theme::DIALOG_B, 0.5), Color32::WHITE, 0.7) };
        ui.painter().rect_filled(r_combo, CornerRadius::same(5), cbg);
        let pname = app.panels.panels.get(app.login.panel).map(|p| p.name.clone()).unwrap_or_default();
        ui.painter().text(egui::pos2(r_combo.left() + 12.0, r_combo.center().y), Align2::LEFT_CENTER, pname, FontId::proportional(pt(10.5)), Color32::BLACK);
        let cx = r_combo.right() - 18.0;
        let cy = r_combo.center().y;
        ui.painter().add(egui::Shape::line(
            vec![egui::pos2(cx - 4.0, cy - 2.0), egui::pos2(cx, cy + 2.0), egui::pos2(cx + 4.0, cy - 2.0)],
            Stroke::new(1.2_f32, Color32::from_gray(60)),
        ));
        if cresp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(combo_id));
        }
        let mut picked = None;
        egui::popup::popup_below_widget(ui, combo_id, &cresp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(r_combo.width() - 12.0);
            let max_h = (ctx.screen_rect().bottom() - r_combo.bottom() - 16.0).max(60.0);
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                for (i, pd) in app.panels.panels.iter().enumerate() {
                    if ui.selectable_label(i == app.login.panel, egui::RichText::new(&pd.name).size(pt(10.5))).clicked() {
                        picked = Some(i);
                    }
                }
            });
        });
        if let Some(i) = picked {
            app.login.panel = i;
        }
        let b_login = Rect::from_min_size(o + Vec2::new(33.0, 183.0), Vec2::new(191.0, 39.0));
        let b_exit = Rect::from_min_size(o + Vec2::new(231.0, 183.0), Vec2::new(191.0, 39.0));
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && !ui.memory(|m| m.is_popup_open(combo_id));
        if theme::dialog_button(ui, b_login, "Đăng nhập", true).clicked() || enter {
            app.do_login(ctx);
        }
        if theme::dialog_button(ui, b_exit, "Thoát", false).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let ft = FontId::proportional(pt(8.0));
        let g = ui.painter().layout_no_wrap(app.panels.organization.app_title.clone(), ft, Color32::WHITE);
        let tp = o + Vec2::new(rect.width() / 2.0 - g.size().x / 2.0, 248.0 - g.size().y / 2.0);
        let w = g.size().x;
        let h = g.size().y;
        ui.painter().galley(tp, g, Color32::WHITE);
        ui.painter().line_segment([tp + Vec2::new(0.0, h - 1.0), tp + Vec2::new(w, h - 1.0)], Stroke::new(1.0_f32, Color32::WHITE));
        if !app.startup_errors.is_empty() {
            let e = app.startup_errors[0].clone();
            ui.painter().text(o + Vec2::new(rect.width() / 2.0, 268.0), Align2::CENTER_CENTER, e, FontId::proportional(pt(7.5)), Color32::from_rgb(255, 220, 120));
        }
    });
}

// ---------------------------------------------------------------- modals

pub enum AfterQuit {
    Stay,
    Open(usize),
    Logout,
    Exit,
}

pub enum AfterUnsaved {
    CloseEditor,
    Logout,
    Exit,
}

pub enum Modal {
    Info { title: String, text: String },
    TestStart,
    TestQuit(AfterQuit),
    TestResult { score: usize, total: usize },
    JumpBlocked,
    GotoPage { input: String },
    UnsavedThen(AfterUnsaved),
}

fn scrim(ctx: &egui::Context) {
    egui::Area::new(Id::new("modal_scrim")).order(egui::Order::Middle).fixed_pos(egui::pos2(0.0, 0.0)).show(ctx, |ui| {
        let r = ctx.screen_rect();
        ui.allocate_rect(r, Sense::click_and_drag());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(90));
    });
}

/// The magenta dialog. Returns the index of the clicked button.
pub fn magenta_dialog(ctx: &egui::Context, size: Vec2, text: &str, buttons: &[&str], primary: usize) -> Option<usize> {
    scrim(ctx);
    let mut clicked = None;
    egui::Area::new(Id::new("magenta_dialog")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(size, Sense::click());
        theme::paint_dialog_frame(ui, rect, Color32::from_rgba_unmultiplied(0, 0, 0, 204));
        let body = Rect::from_min_max(rect.min + Vec2::new(18.0, 14.0), rect.max - Vec2::new(18.0, 60.0));
        let job = crate::markup::layout_job(
            text,
            &crate::markup::TextLook { size: pt(12.0), color: Color32::WHITE, bold: false, line_height: Some(pt(12.0) * 1.4) },
            body.width(),
            egui::Align::Center,
        );
        let g = ui.fonts(|f| f.layout_job(job));
        ui.painter().galley(egui::pos2(body.center().x, body.center().y - g.size().y / 2.0), g, Color32::WHITE);
        let n = buttons.len() as f32;
        let gap = 12.0;
        let bw = ((rect.width() - 40.0 - gap * (n - 1.0)) / n).min(160.0);
        let total = bw * n + gap * (n - 1.0);
        let mut x = rect.center().x - total / 2.0;
        for (i, b) in buttons.iter().enumerate() {
            let r = Rect::from_min_size(egui::pos2(x, rect.bottom() - 52.0), Vec2::new(bw, 36.0));
            if theme::dialog_button(ui, r, b, i == primary).clicked() {
                clicked = Some(i);
            }
            x += bw + gap;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            clicked = Some(usize::MAX);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) && clicked.is_none() {
            clicked = Some(primary);
        }
    });
    clicked
}

pub fn modal_ui(app: &mut App, ctx: &egui::Context) {
    let Some(modal) = app.modal.take() else { return };
    let keep: Option<Modal> = match modal {
        Modal::Info { title, text } => {
            let t = format!("<b>{title}</b>\n{text}");
            match magenta_dialog(ctx, Vec2::new(440.0, 220.0), &t, &["Đóng"], 0) {
                Some(_) => None,
                None => Some(Modal::Info { title, text }),
            }
        }
        Modal::TestStart => {
            let t = "Bắt đầu làm bài kiểm tra.\nKết quả sẽ được lưu vào hệ thống và bạn không thể dừng trước khi kết thúc.\nBạn có chắc chắn không?";
            match magenta_dialog(ctx, Vec2::new(371.0, 251.0), t, &["Đóng", "Bắt đầu"], 1) {
                Some(1) => {
                    app.start_test();
                    None
                }
                Some(_) => None,
                None => Some(Modal::TestStart),
            }
        }
        Modal::TestQuit(after) => {
            let t = "Kết thúc bài kiểm tra.\nKết quả sẽ được lưu vào hệ thống.\nBạn có chắc chắn không?";
            match magenta_dialog(ctx, Vec2::new(371.0, 251.0), t, &["Đóng", "Kết thúc"], 1) {
                Some(1) => {
                    let res = app.finish_test();
                    match after {
                        AfterQuit::Stay => res.map(|(score, total)| Modal::TestResult { score, total }),
                        AfterQuit::Open(k) => {
                            app.open_sidebar_entry(k);
                            res.map(|(score, total)| Modal::TestResult { score, total })
                        }
                        AfterQuit::Logout => {
                            app.logout(ctx);
                            None
                        }
                        AfterQuit::Exit => {
                            app.allow_close = true;
                            app.save_progress();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            None
                        }
                    }
                }
                Some(_) => None,
                None => Some(Modal::TestQuit(after)),
            }
        }
        Modal::TestResult { score, total } => {
            let t = format!("Đã lưu kết quả bài kiểm tra.\n\n<big><b>{score}/{total}</b></big> câu trả lời đúng.");
            match magenta_dialog(ctx, Vec2::new(371.0, 230.0), &t, &["Ok"], 0) {
                Some(_) => None,
                None => Some(Modal::TestResult { score, total }),
            }
        }
        Modal::JumpBlocked => match magenta_dialog(ctx, Vec2::new(301.0, 161.0), "<b>Bạn phải hoàn thành các phần trước của bài thực hành!</b>", &["Ok"], 0) {
            Some(_) => None,
            None => Some(Modal::JumpBlocked),
        },
        Modal::GotoPage { mut input } => {
            scrim(ctx);
            let mut close = false;
            let mut go = None;
            egui::Area::new(Id::new("goto")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(301.0, 170.0), Sense::click());
                theme::paint_dialog_frame(ui, rect, Color32::from_rgba_unmultiplied(0, 0, 0, 204));
                ui.painter().text(rect.center_top() + Vec2::new(0.0, 32.0), Align2::CENTER_CENTER, "Đi tới trang", FontId::new(pt(12.0), theme::bold()), Color32::WHITE);
                let r = Rect::from_center_size(rect.center() - Vec2::new(0.0, 6.0), Vec2::new(120.0, 30.0));
                let id = Id::new("goto_input");
                let resp = fluent_input(ui, r, id, &mut input, false);
                if !resp.has_focus() && !resp.lost_focus() {
                    resp.request_focus();
                }
                let b1 = Rect::from_min_size(egui::pos2(rect.left() + 30.0, rect.bottom() - 52.0), Vec2::new(110.0, 36.0));
                let b2 = Rect::from_min_size(egui::pos2(rect.right() - 140.0, rect.bottom() - 52.0), Vec2::new(110.0, 36.0));
                if theme::dialog_button(ui, b1, "Đóng", false).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                if theme::dialog_button(ui, b2, "Đi tới", true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Ok(n) = input.trim().parse::<usize>() {
                        go = Some(n);
                    }
                    close = true;
                }
            });
            if let Some(n) = go {
                if n >= 1 {
                    app.goto_page(n - 1);
                }
            }
            if close {
                None
            } else {
                Some(Modal::GotoPage { input })
            }
        }
        Modal::UnsavedThen(after) => {
            match magenta_dialog(ctx, Vec2::new(400.0, 210.0), "<b>Bài đang soạn có thay đổi chưa lưu.</b>\nBạn muốn lưu lại không?", &["Huỷ", "Không lưu", "Lưu"], 2) {
                Some(i) if i == 1 || i == 2 => {
                    if i == 2 {
                        if let Some(ed) = app.editor.as_mut() {
                            if let Err(e) = ed.save(&app.dd) {
                                app.notify(ctx, e, true);
                                return;
                            }
                        }
                    }
                    app.editor = None;
                    match after {
                        AfterUnsaved::CloseEditor => app.reload_lessons(),
                        AfterUnsaved::Logout => app.logout(ctx),
                        AfterUnsaved::Exit => {
                            app.allow_close = true;
                            app.save_progress();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    None
                }
                Some(_) => None,
                None => Some(Modal::UnsavedThen(after)),
            }
        }
    };
    if app.modal.is_none() {
        app.modal = keep;
    }
}

// ---------------------------------------------------------------- history

pub fn history_window(app: &mut App, ctx: &egui::Context) {
    if !app.history_open {
        return;
    }
    let mut open = true;
    let mut action: Option<&str> = None;
    egui::Window::new("Kết quả bài kiểm tra")
        .open(&mut open)
        .default_size(Vec2::new(1164.0, 600.0))
        .collapsible(false)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Tìm:");
                ui.add(egui::TextEdit::singleline(&mut app.history_filter).desired_width(260.0).hint_text("tên học viên hoặc bài học"));
                ui.label(egui::RichText::new(format!("{} bản ghi", app.history.records.len())).color(theme::ED_MUTED));
            });
            ui.add_space(6.0);
            let filter = app.history_filter.to_lowercase();
            let rows: Vec<usize> = app
                .history
                .records
                .iter()
                .enumerate()
                .filter(|(_, r)| filter.is_empty() || r.name.to_lowercase().contains(&filter) || r.lesson.to_lowercase().contains(&filter))
                .map(|(i, _)| i)
                .collect();
            let avail = ui.available_height() - 60.0;
            let bold = FontId::new(pt(11.0), theme::bold());
            egui::ScrollArea::both().max_height(avail).auto_shrink([false, false]).show(ui, |ui| {
                egui_extras::TableBuilder::new(ui)
                    .striped(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(egui_extras::Column::initial(160.0).resizable(true))
                    .column(egui_extras::Column::initial(430.0).resizable(true).clip(true))
                    .column(egui_extras::Column::initial(170.0).resizable(true))
                    .column(egui_extras::Column::initial(170.0).resizable(true))
                    .column(egui_extras::Column::initial(110.0).resizable(true))
                    .column(egui_extras::Column::remainder())
                    .header(30.0, |mut h| {
                        for t in ["Tên học viên", "Bài học:", "Bắt đầu", "Kết thúc", "Trả lời đúng", "Số câu hỏi:"] {
                            h.col(|ui| {
                                ui.label(egui::RichText::new(t).font(bold.clone()));
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(28.0, rows.len(), |mut row| {
                            let r = &app.history.records[rows[row.index()]];
                            let f = FontId::new(pt(11.0), theme::bold());
                            for (k, t) in [&r.name, &r.lesson, &r.start, &r.stop, &r.score.to_string(), &r.total.to_string()].iter().enumerate() {
                                row.col(|ui| {
                                    if k == 1 {
                                        ui.label(egui::RichText::new(t.as_str()).font(f.clone())).on_hover_text(t.as_str());
                                    } else {
                                        ui.centered_and_justified(|ui| {
                                            ui.label(egui::RichText::new(t.as_str()).font(f.clone()));
                                        });
                                    }
                                });
                            }
                        });
                    });
            });
            ui.add_space(8.0);
            ui.columns(3, |c| {
                if c[0].add_sized(Vec2::new(c[0].available_width(), 40.0), egui::Button::new("Xuất ra Excel…")).clicked() {
                    action = Some("export");
                }
                if c[1].add_sized(Vec2::new(c[1].available_width(), 40.0), egui::Button::new("Sao chép vào clipboard")).clicked() {
                    action = Some("copy");
                }
                if c[2].add_sized(Vec2::new(c[2].available_width(), 40.0), egui::Button::new("Xoá toàn bộ lịch sử…")).clicked() {
                    action = Some("clear");
                }
            });
        });
    if !open {
        app.history_open = false;
    }
    match action {
        Some("copy") => {
            let mut s = String::from("Tên học viên\tBài học:\tBắt đầu\tKết thúc\tTrả lời đúng\tSố câu hỏi:\n");
            for r in &app.history.records {
                s.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", r.name, r.lesson, r.start, r.stop, r.score, r.total));
            }
            ctx.copy_text(s);
            app.notify(ctx, "Đã sao chép lịch sử vào clipboard.", false);
        }
        Some("export") => {
            if let Some(path) = rfd::FileDialog::new().set_title("Xuất lịch sử").add_filter("Excel", &["xlsx"]).set_file_name("ket-qua-kiem-tra.xlsx").save_file() {
                match export_history(&app.history, &path) {
                    Ok(()) => {
                        app.notify(ctx, format!("Đã xuất {}", path.display()), false);
                        let _ = std::process::Command::new("explorer").arg(&path).spawn();
                    }
                    Err(e) => app.notify(ctx, format!("Không xuất được: {e}"), true),
                }
            }
        }
        Some("clear") => {
            let ok = rfd::MessageDialog::new()
                .set_title("Xoá lịch sử")
                .set_description("Xoá toàn bộ lịch sử kiểm tra? Một bản sao sẽ được giữ trong thư mục backups.")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if ok == rfd::MessageDialogResult::Yes {
                let backup = app.dd.backups_dir().join(format!("history-{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S")));
                let _ = write_json(&backup, &app.history);
                app.history = History::default();
                let _ = app.history.save(&app.dd);
            }
        }
        _ => {}
    }
}

fn export_history(h: &History, path: &std::path::Path) -> Result<(), String> {
    use rust_xlsxwriter::{Format, FormatAlign, Workbook};
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let head = Format::new().set_bold().set_align(FormatAlign::Center);
    let center = Format::new().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter);
    let left = Format::new().set_align(FormatAlign::Left).set_align(FormatAlign::VerticalCenter);
    let headers = ["Tên học viên", "Bài học:", "Bắt đầu", "Kết thúc", "Trả lời đúng", "Số câu hỏi:"];
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for (c, t) in headers.iter().enumerate() {
        ws.write_with_format(0, c as u16, *t, &head).map_err(|e| e.to_string())?;
    }
    for (i, r) in h.records.iter().enumerate() {
        let row = (i + 1) as u32;
        let cells = [r.name.clone(), r.lesson.clone(), r.start.clone(), r.stop.clone()];
        for (c, t) in cells.iter().enumerate() {
            widths[c] = widths[c].max(t.chars().count());
            ws.write_with_format(row, c as u16, t.as_str(), if c == 1 { &left } else { &center }).map_err(|e| e.to_string())?;
        }
        ws.write_with_format(row, 4, r.score as f64, &center).map_err(|e| e.to_string())?;
        ws.write_with_format(row, 5, r.total as f64, &center).map_err(|e| e.to_string())?;
    }
    for (c, w) in widths.iter().enumerate() {
        ws.set_column_width(c as u16, (*w as f64 + 2.0).min(80.0)).map_err(|e| e.to_string())?;
    }
    wb.save(path).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- teacher settings

pub enum Settings {
    Panels { draft: PanelsFile, sel: usize, error: String },
    Serial { draft: SerialConfig, ports: Vec<crate::serial::PortInfo>, test: String },
    Accounts { draft: Accounts, old: String, new1: String, new2: String, add_name: String, add_pw: String, msg: String },
}

impl Settings {
    pub fn panels(app: &App) -> Self {
        Settings::Panels { draft: app.panels.clone(), sel: app.panel_idx, error: String::new() }
    }
    pub fn serial(app: &App) -> Self {
        Settings::Serial { draft: app.panels.serial.clone(), ports: crate::serial::list_ports(), test: String::new() }
    }
    pub fn accounts(app: &App) -> Self {
        Settings::Accounts {
            draft: app.accounts.clone(),
            old: String::new(),
            new1: String::new(),
            new2: String::new(),
            add_name: String::new(),
            add_pw: String::new(),
            msg: String::new(),
        }
    }
}

fn section_title(ui: &mut Ui, t: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(t).font(FontId::new(pt(10.5), theme::bold())).color(Color32::from_gray(40)));
    ui.add_space(2.0);
}

fn switch_rows(ui: &mut Ui, id: Id, items: &mut Vec<SwitchDef>) {
    let mut remove = None;
    egui::Grid::new(id).num_columns(5).spacing(Vec2::new(6.0, 4.0)).striped(true).show(ui, |ui| {
        ui.label(egui::RichText::new("Mã").strong());
        ui.label(egui::RichText::new("Nhãn hiển thị").strong());
        ui.label(egui::RichText::new("Lệnh khi bật").strong());
        ui.label(egui::RichText::new("Lệnh khi tắt").strong());
        ui.label("");
        ui.end_row();
        for (i, s) in items.iter_mut().enumerate() {
            ui.add(egui::TextEdit::singleline(&mut s.id).desired_width(80.0));
            ui.add(egui::TextEdit::singleline(&mut s.label).desired_width(140.0));
            ui.add(egui::TextEdit::singleline(&mut s.on).desired_width(80.0));
            ui.add(egui::TextEdit::singleline(&mut s.off).desired_width(80.0));
            if ui.small_button("Xoá").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        items.remove(i);
    }
    if ui.small_button("+ Thêm khóa").clicked() {
        let n = items.len() + 1;
        items.push(SwitchDef { id: format!("K{n}"), label: format!("K{n}"), on: String::new(), off: String::new() });
    }
}

fn csv(v: &[String]) -> String {
    v.join(", ")
}
fn from_csv(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

fn control_editor(ui: &mut Ui, idx: usize, c: &mut ControlItem) {
    let id = Id::new(("ctl", idx));
    match c {
        ControlItem::Header { text } | ControlItem::SubHeader { text } => {
            ui.horizontal(|ui| {
                ui.label("Chữ:");
                ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
            });
        }
        ControlItem::Switches { items } => switch_rows(ui, id, items),
        ControlItem::Buttons { rows } => {
            let mut remove_row = None;
            for (r, row) in rows.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Hàng {}", r + 1)).strong());
                    if ui.small_button("Xoá hàng").clicked() {
                        remove_row = Some(r);
                    }
                });
                switch_rows(ui, id.with(r), row);
            }
            if let Some(r) = remove_row {
                rows.remove(r);
            }
            if ui.small_button("+ Thêm hàng nút").clicked() {
                rows.push(vec![]);
            }
        }
        ControlItem::Radio { title, items } => {
            ui.horizontal(|ui| {
                ui.label("Tiêu đề nhóm:");
                ui.add(egui::TextEdit::singleline(title).desired_width(220.0));
            });
            let mut remove = None;
            egui::Grid::new(id).num_columns(4).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
                ui.label(egui::RichText::new("Mã").strong());
                ui.label(egui::RichText::new("Nhãn").strong());
                ui.label(egui::RichText::new("Lệnh gửi").strong());
                ui.label("");
                ui.end_row();
                for (i, r) in items.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut r.id).desired_width(80.0));
                    ui.add(egui::TextEdit::singleline(&mut r.label).desired_width(120.0));
                    ui.add(egui::TextEdit::singleline(&mut r.send).desired_width(80.0));
                    if ui.small_button("Xoá").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                items.remove(i);
            }
            if ui.small_button("+ Thêm lựa chọn").clicked() {
                items.push(RadioDef { id: format!("r{}", items.len() + 1), label: String::new(), send: String::new() });
            }
        }
        ControlItem::Grid { corner, col_titles, row_titles, cells } => {
            let mut cols = csv(col_titles);
            let mut rws = csv(row_titles);
            ui.horizontal(|ui| {
                ui.label("Ô góc:");
                ui.add(egui::TextEdit::singleline(corner).desired_width(60.0));
                ui.label("Tiêu đề cột:");
                ui.add(egui::TextEdit::singleline(&mut cols).desired_width(200.0));
            });
            ui.horizontal(|ui| {
                ui.label("Tiêu đề hàng:");
                ui.add(egui::TextEdit::singleline(&mut rws).desired_width(300.0));
            });
            *col_titles = from_csv(&cols);
            *row_titles = from_csv(&rws);
            cells.resize_with(row_titles.len(), Vec::new);
            for (i, row) in cells.iter_mut().enumerate() {
                row.resize_with(col_titles.len(), || SwitchDef { id: format!("S{}{}", i + 1, 0), label: String::new(), on: String::new(), off: String::new() });
            }
            ui.label(egui::RichText::new("Lệnh bật/tắt của từng ô (bật / tắt):").color(theme::ED_MUTED));
            egui::Grid::new(id.with("cells")).spacing(Vec2::new(6.0, 3.0)).show(ui, |ui| {
                ui.label("");
                for t in col_titles.iter() {
                    ui.label(egui::RichText::new(t).strong());
                }
                ui.end_row();
                for (i, row) in cells.iter_mut().enumerate() {
                    ui.label(egui::RichText::new(row_titles.get(i).cloned().unwrap_or_default()).strong());
                    for cell in row.iter_mut() {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut cell.on).desired_width(30.0));
                            ui.label("/");
                            ui.add(egui::TextEdit::singleline(&mut cell.off).desired_width(30.0));
                        });
                    }
                    ui.end_row();
                }
            });
        }
    }
}

fn control_kind(c: &ControlItem) -> &'static str {
    match c {
        ControlItem::Header { .. } => "Thanh tiêu đề",
        ControlItem::SubHeader { .. } => "Nhãn nhóm",
        ControlItem::Switches { .. } => "Công tắc (K1, K2…)",
        ControlItem::Buttons { .. } => "Các hàng nút bật/tắt",
        ControlItem::Radio { .. } => "Nhóm lựa chọn",
        ControlItem::Grid { .. } => "Bảng ô 0/1 (syndrome)",
    }
}

pub fn settings_window(app: &mut App, ctx: &egui::Context) {
    let Some(mut s) = app.settings.take() else { return };
    let mut open = true;
    let mut close = false;
    match &mut s {
        Settings::Panels { draft, sel, error } => {
            egui::Window::new("Panel và điều khiển khóa").open(&mut open).default_size(Vec2::new(980.0, 680.0)).collapsible(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Chân trang:");
                    ui.add(egui::TextEdit::singleline(&mut draft.organization.footer).desired_width(360.0));
                    ui.label("Dòng dưới màn hình đăng nhập:");
                    ui.add(egui::TextEdit::singleline(&mut draft.organization.app_title).desired_width(240.0));
                });
                ui.separator();
                ui.columns(2, |cols| {
                    let ui = &mut cols[0];
                    ui.set_max_width(260.0);
                    section_title(ui, "Các panel");
                    for (i, p) in draft.panels.iter().enumerate() {
                        if ui.selectable_label(*sel == i, format!("{}  ({})", p.name, p.id)).clicked() {
                            *sel = i;
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.button("+ Panel mới").clicked() {
                            let n = draft.panels.len() + 1;
                            draft.panels.push(PanelDef { id: format!("PANEL{n}"), name: format!("Panel {n}"), max_test_questions: 10, controls: vec![] });
                            *sel = draft.panels.len() - 1;
                        }
                        if draft.panels.len() > 1 && ui.button("Xoá panel").on_hover_text("Chỉ xoá khỏi danh sách; thư mục bài học vẫn được giữ").clicked() {
                            draft.panels.remove(*sel);
                            *sel = 0;
                        }
                    });
                    let ui = &mut cols[1];
                    let Some(p) = draft.panels.get_mut(*sel) else { return };
                    egui::ScrollArea::vertical().id_salt("panel_cfg").show(ui, |ui| {
                        section_title(ui, "Thông tin panel");
                        egui::Grid::new("pinfo").num_columns(2).spacing(Vec2::new(8.0, 6.0)).show(ui, |ui| {
                            ui.label("Tên hiển thị");
                            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(260.0));
                            ui.end_row();
                            ui.label("Thư mục bài (mã)");
                            ui.add(egui::TextEdit::singleline(&mut p.id).desired_width(120.0));
                            ui.end_row();
                            ui.label("Số câu kiểm tra mặc định");
                            ui.add(egui::DragValue::new(&mut p.max_test_questions).range(1..=200));
                            ui.end_row();
                        });
                        section_title(ui, "Cột điều khiển (hiển thị dưới danh sách bài)");
                        let mut action: Option<(usize, i32)> = None;
                        let n = p.controls.len();
                        for (i, c) in p.controls.iter_mut().enumerate() {
                            egui::Frame::new().stroke(Stroke::new(1.0_f32, theme::ED_LINE)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(control_kind(c)).strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("Xoá").clicked() {
                                            action = Some((i, 0));
                                        }
                                        if i + 1 < n && ui.small_button("▼").clicked() {
                                            action = Some((i, 1));
                                        }
                                        if i > 0 && ui.small_button("▲").clicked() {
                                            action = Some((i, -1));
                                        }
                                    });
                                });
                                control_editor(ui, i, c);
                            });
                            ui.add_space(4.0);
                        }
                        match action {
                            Some((i, 0)) => {
                                p.controls.remove(i);
                            }
                            Some((i, d)) => {
                                let j = (i as i32 + d) as usize;
                                p.controls.swap(i, j);
                            }
                            None => {}
                        }
                        ui.menu_button("+ Thêm thành phần", |ui| {
                            if ui.button("Thanh tiêu đề").clicked() {
                                p.controls.push(ControlItem::Header { text: "Điều khiển khóa".into() });
                                ui.close_menu();
                            }
                            if ui.button("Nhãn nhóm").clicked() {
                                p.controls.push(ControlItem::SubHeader { text: "Nhóm".into() });
                                ui.close_menu();
                            }
                            if ui.button("Công tắc").clicked() {
                                p.controls.push(ControlItem::Switches { items: vec![SwitchDef { id: "K1".into(), label: "K1".into(), on: "c".into(), off: "C".into() }] });
                                ui.close_menu();
                            }
                            if ui.button("Hàng nút bật/tắt").clicked() {
                                p.controls.push(ControlItem::Buttons { rows: vec![vec![]] });
                                ui.close_menu();
                            }
                            if ui.button("Nhóm lựa chọn").clicked() {
                                p.controls.push(ControlItem::Radio { title: "Lựa chọn".into(), items: vec![] });
                                ui.close_menu();
                            }
                            if ui.button("Bảng ô 0/1").clicked() {
                                p.controls.push(ControlItem::Grid { corner: String::new(), col_titles: vec!["Cột 1".into()], row_titles: vec!["Hàng 1".into()], cells: vec![] });
                                ui.close_menu();
                            }
                        });
                    });
                });
                ui.separator();
                if !error.is_empty() {
                    ui.colored_label(theme::WRONG, error.as_str());
                }
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("Lưu cấu hình").color(Color32::WHITE)).fill(theme::ED_BLUE)).clicked() {
                        let mut ids = std::collections::HashSet::new();
                        let dup = draft.panels.iter().find(|p| !ids.insert(p.id.clone())).map(|p| p.id.clone());
                        if let Some(d) = dup {
                            *error = format!("Mã panel \"{d}\" bị trùng.");
                        } else {
                            match write_json(&app.dd.panels_file(), draft) {
                                Ok(()) => {
                                    app.panels = draft.clone();
                                    app.panel_idx = app.panel_idx.min(app.panels.panels.len() - 1);
                                    app.notify(ctx, "Đã lưu cấu hình panel.", false);
                                    close = true;
                                }
                                Err(e) => *error = e,
                            }
                        }
                    }
                    if ui.button("Huỷ").clicked() {
                        close = true;
                    }
                });
            });
        }
        Settings::Serial { draft, ports, test } => {
            let st = app.serial.status();
            egui::Window::new("Kết nối thiết bị").open(&mut open).default_width(520.0).collapsible(false).resizable(false).show(ctx, |ui| {
                let (txt, col) = if st.connected {
                    (format!("Đã kết nối: {} {}", st.port, st.description), Color32::from_rgb(30, 142, 62))
                } else if st.last_error.is_empty() {
                    ("Chưa kết nối — đang tự dò cổng".to_string(), Color32::from_rgb(200, 40, 120))
                } else {
                    (format!("Chưa kết nối — {}", st.last_error), Color32::from_rgb(200, 40, 120))
                };
                ui.colored_label(col, txt);
                ui.add_space(6.0);
                egui::Grid::new("ser").num_columns(2).spacing(Vec2::new(10.0, 8.0)).show(ui, |ui| {
                    ui.label("Cổng COM");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("port")
                            .width(260.0)
                            .selected_text(if draft.port.is_empty() { "Tự động".to_string() } else { draft.port.clone() })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut draft.port, String::new(), "Tự động (theo mô tả cổng)");
                                for p in ports.iter() {
                                    ui.selectable_value(&mut draft.port, p.name.clone(), format!("{} — {}", p.name, p.description));
                                }
                            });
                        if ui.button("Quét lại").clicked() {
                            *ports = crate::serial::list_ports();
                        }
                    });
                    ui.end_row();
                    ui.label("Tốc độ (baud)");
                    ui.add(egui::DragValue::new(&mut draft.baudrate).range(300..=921600));
                    ui.end_row();
                    ui.label("Tự chọn cổng có mô tả bắt đầu bằng");
                    let mut pre = csv(&draft.name_prefixes);
                    if ui.add(egui::TextEdit::singleline(&mut pre).desired_width(260.0)).changed() {
                        draft.name_prefixes = from_csv(&pre);
                    }
                    ui.end_row();
                    ui.label("Gửi thử");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(test).desired_width(120.0));
                        if ui.add_enabled(st.connected && !test.is_empty(), egui::Button::new("Gửi")).clicked() {
                            app.serial.send(test);
                        }
                        if st.sent > 0 {
                            ui.label(egui::RichText::new(format!("đã gửi {} lệnh, gần nhất \"{}\"", st.sent, st.last_sent)).color(theme::ED_MUTED));
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("Lưu và kết nối lại").color(Color32::WHITE)).fill(theme::ED_BLUE)).clicked() {
                        app.panels.serial = draft.clone();
                        match write_json(&app.dd.panels_file(), &app.panels) {
                            Ok(()) => {
                                app.serial.configure(draft.clone());
                                app.notify(ctx, "Đã lưu cấu hình kết nối.", false);
                                close = true;
                            }
                            Err(e) => app.notify(ctx, e, true),
                        }
                    }
                    if ui.button("Kết nối lại").clicked() {
                        app.serial.reconnect();
                    }
                    if ui.button("Đóng").clicked() {
                        close = true;
                    }
                });
            });
        }
        Settings::Accounts { draft, old, new1, new2, add_name, add_pw, msg } => {
            egui::Window::new("Tài khoản giáo viên").open(&mut open).default_width(460.0).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label(egui::RichText::new("Tài khoản giáo viên được xem đáp án, lịch sử kiểm tra và soạn bài.").color(theme::ED_MUTED));
                section_title(ui, "Danh sách");
                let mut remove = None;
                for (i, t) in draft.teachers.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(&t.name);
                        if t.name == app.user {
                            ui.label(egui::RichText::new("(đang đăng nhập)").color(theme::ED_MUTED));
                        } else if draft.teachers.len() > 1 && ui.small_button("Xoá").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    draft.teachers.remove(i);
                    if let Err(e) = draft.save(&app.dd) {
                        *msg = e;
                    } else {
                        app.accounts = draft.clone();
                    }
                }
                section_title(ui, "Đổi mật khẩu của bạn");
                egui::Grid::new("pw").num_columns(2).spacing(Vec2::new(10.0, 6.0)).show(ui, |ui| {
                    ui.label("Mật khẩu hiện tại");
                    ui.add(egui::TextEdit::singleline(old).password(true));
                    ui.end_row();
                    ui.label("Mật khẩu mới");
                    ui.add(egui::TextEdit::singleline(new1).password(true));
                    ui.end_row();
                    ui.label("Nhập lại");
                    ui.add(egui::TextEdit::singleline(new2).password(true));
                    ui.end_row();
                });
                if ui.button("Đổi mật khẩu").clicked() {
                    if !draft.check(&app.user, old) {
                        *msg = "Mật khẩu hiện tại không đúng.".into();
                    } else if new1.len() < 4 {
                        *msg = "Mật khẩu mới cần ít nhất 4 ký tự.".into();
                    } else if new1 != new2 {
                        *msg = "Hai lần nhập mật khẩu mới không khớp.".into();
                    } else if let Some(t) = draft.teachers.iter_mut().find(|t| t.name == app.user) {
                        *t = Teacher::new(&app.user, new1);
                        match draft.save(&app.dd) {
                            Ok(()) => {
                                app.accounts = draft.clone();
                                app.password = new1.clone();
                                *msg = "Đã đổi mật khẩu.".into();
                                old.clear();
                                new1.clear();
                                new2.clear();
                            }
                            Err(e) => *msg = e,
                        }
                    }
                }
                section_title(ui, "Thêm giáo viên");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(add_name).hint_text("Tên đăng nhập").desired_width(150.0));
                    ui.add(egui::TextEdit::singleline(add_pw).hint_text("Mật khẩu").password(true).desired_width(130.0));
                    if ui.button("Thêm").clicked() {
                        let n = add_name.trim().to_string();
                        if n.is_empty() || add_pw.len() < 4 {
                            *msg = "Nhập tên và mật khẩu (ít nhất 4 ký tự).".into();
                        } else if draft.teachers.iter().any(|t| t.name == n) {
                            *msg = "Tên này đã có.".into();
                        } else {
                            draft.teachers.push(Teacher::new(&n, add_pw));
                            match draft.save(&app.dd) {
                                Ok(()) => {
                                    app.accounts = draft.clone();
                                    *msg = format!("Đã thêm giáo viên {n}.");
                                    add_name.clear();
                                    add_pw.clear();
                                }
                                Err(e) => *msg = e,
                            }
                        }
                    }
                });
                if !msg.is_empty() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(msg.as_str()).color(theme::ED_BLUE));
                }
                ui.add_space(6.0);
                if ui.button("Đóng").clicked() {
                    close = true;
                }
            });
            let _ = Accounts::path(&app.dd);
        }
    }
    if open && !close {
        app.settings = Some(s);
    }
    let _ = StrokeKind::Inside;
}
