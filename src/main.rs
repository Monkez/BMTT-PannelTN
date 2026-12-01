#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod dialogs;
mod editor;
mod legacy;
mod markup;
mod math;
mod mathml;
mod model;
mod page;
mod serial;
mod storage;
mod theme;
mod ui_kit;

fn attach_console() {
    #[cfg(windows)]
    {
        extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        unsafe {
            AttachConsole(u32::MAX);
        }
    }
}

fn icon() -> Option<eframe::egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/logo.png")).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(eframe::egui::IconData { rgba: img.into_raw(), width: w, height: h })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Command line tools (used by build scripts and for one-off conversions).
    if args.len() >= 4 && args[1] == "--import-legacy" {
        attach_console();
        let old = std::path::PathBuf::from(&args[2]);
        let out = std::path::PathBuf::from(&args[3]);
        let mut log = |s: String| println!("{s}");
        match legacy::import_legacy_tree(&old, &out, &mut log) {
            Ok(()) => println!("Xong: {}", out.display()),
            Err(e) => {
                eprintln!("Lỗi: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.len() >= 2 && args[1] == "--check-data" {
        attach_console();
        std::process::exit(check_data());
    }

    let dd = match storage::resolve_data_dir() {
        Ok(d) => d,
        Err(e) => {
            rfd::MessageDialog::new().set_title("Phần mềm Panel thí nghiệm").set_description(&e).set_level(rfd::MessageLevel::Error).show();
            std::process::exit(1);
        }
    };
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Phần mềm Panel thí nghiệm")
        .with_inner_size(app::LOGIN_SIZE)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false);
    if let Some(i) = icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(i));
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    if let Err(e) = eframe::run_native("BMTT-PanelTN", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, dd))))) {
        rfd::MessageDialog::new().set_title("Phần mềm Panel thí nghiệm").set_description(format!("Không khởi động được giao diện: {e}")).set_level(rfd::MessageLevel::Error).show();
    }
}

/// Loads every lesson of every panel and reports problems (used by test.bat / build.bat).
fn check_data() -> i32 {
    let dd = match storage::resolve_data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let panels = match storage::load_panels(&dd) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut bad = 0;
    for p in &panels.panels {
        let (lessons, errors) = model::load_panel_lessons(&dd.lessons_root(), &p.id);
        for e in errors {
            eprintln!("LỖI {e}");
            bad += 1;
        }
        for l in &lessons {
            let mut missing = 0;
            for pg in l.pages.iter().chain(l.test.questions.iter()) {
                for b in &pg.blocks {
                    if let model::Block::Image { src, .. } = b {
                        if !l.dir.join(src).is_file() {
                            missing += 1;
                        }
                    }
                }
            }
            if missing > 0 {
                eprintln!("LỖI {}: thiếu {missing} ảnh", l.title);
                bad += 1;
            }
            println!("{} / {}: {} trang, {} câu kiểm tra", p.name, l.title, l.pages.len(), l.test.questions.len());
        }
    }
    if bad == 0 {
        println!("Dữ liệu hợp lệ: {}", dd.root.display());
        0
    } else {
        2
    }
}
