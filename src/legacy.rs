//! Import of the old Excel (.xlsm) lessons and of the old configuration.
//!
//! Old format, sheet "Thực hành" / "Kiểm tra", one page per row after the header:
//! A = question (markup `<b> <i> <h> <l> </>`, line starting with `><` centered, fill blanks
//! `#answer&type#` with type `bit|str|num*tolerance`), B..E = answers (the first is correct,
//! a leading `#` keeps the answer last, "answer\nhint"), F = picture anchored on the row.
//! A `<lesson>.txt` next to the file lists sections as "title-page".

use crate::markup::from_legacy;
use crate::model::*;
use crate::storage::TestRecord;
use calamine::{open_workbook, Data, Reader, Xlsx};
use std::collections::BTreeMap;
use std::io::Read;
use unicode_normalization::UnicodeNormalization;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- default panels (old panel_config.py + theme.py)

fn sw(id: &str, label: &str, on: &str) -> SwitchDef {
    SwitchDef { id: id.into(), label: label.into(), on: on.into(), off: on.to_uppercase() }
}

fn key_switches() -> ControlItem {
    // COMMAND_TABLE K1..K3
    ControlItem::Switches { items: vec![sw("K1", "K1", "c"), sw("K2", "K2", "b"), sw("K3", "K3", "a")] }
}

fn command_letter(k: u32) -> &'static str {
    const T: [&str; 25] = [
        "", "c", "b", "a", "d", "e", "f", "g", "h", "i", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "x", "y", "z",
    ];
    T.get(k as usize).copied().unwrap_or("")
}

fn syndrome_grid() -> ControlItem {
    // SYMDROME_TABLE: cell "ij" -> switch K<n>
    let table: [[u32; 3]; 7] = [[24, 23, 22], [21, 20, 19], [18, 17, 16], [15, 14, 13], [4, 5, 6], [7, 8, 9], [10, 11, 12]];
    let cells = table
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, k)| sw(&format!("S{}{}", i + 1, j + 1), &format!("e{} - State {}", i + 1, j + 1), command_letter(*k)))
                .collect()
        })
        .collect();
    ControlItem::Grid {
        corner: String::new(),
        col_titles: vec!["State 1".into(), "State 2".into(), "State 3".into()],
        row_titles: (1..=7).map(|i| format!("e{i}")).collect(),
        cells,
    }
}

fn tts1_controls() -> Vec<ControlItem> {
    let b = |name: &str, key: &str| sw(name, name, key);
    vec![
        ControlItem::Header { text: "Điều khiển khóa".into() },
        ControlItem::SubHeader { text: "Mạch tương tự".into() },
        ControlItem::Buttons {
            rows: vec![
                vec![b("CM6", "c"), b("CM7", "b"), b("VCC_AMP", "a"), b("CM10", "d")],
                vec![b("VCC_PLL", "e"), b("TRANS_MAT", "i"), b("REC_AM1", "k")],
                vec![b("REC_AM2", "l"), b("LCC_CAP", "m"), b("REC_SSB", "n")],
            ],
        },
        ControlItem::SubHeader { text: "Mạch số".into() },
        ControlItem::Radio {
            title: "Sampling rates".into(),
            items: [("fs0", "0kHz", "u"), ("fs2", "2kHz", "c"), ("fs4", "4kHz", "a"), ("fs8", "8kHz", "A"), ("fs16", "16kHz", "b")]
                .iter()
                .map(|(id, l, s)| RadioDef { id: (*id).into(), label: (*l).into(), send: (*s).into() })
                .collect(),
        },
        ControlItem::Buttons {
            rows: vec![
                vec![b("S5", "d"), b("PCM13", "f"), b("PCM17", "h"), b("PCM18", "e"), b("PCM19", "g")],
                vec![b("PTM", "i"), b("PTM14", "k"), b("PTM15", "l"), b("PTM24", "m"), b("PTM32", "n")],
                vec![b("PAM_PTM9", "p"), b("PAM_PTM10", "q"), b("PAM_PTM22", "r"), b("PAM_PTM23", "s")],
                vec![b("CHANNEL6", "t"), b("CHANNEL7", "x"), b("CHANNEL8", "y"), b("CHANNEL30", "z")],
            ],
        },
    ]
}

pub fn default_panels() -> PanelsFile {
    let header = |t: &str| ControlItem::Header { text: t.into() };
    PanelsFile {
        format: PANELS_FORMAT.into(),
        version: FORMAT_VERSION,
        organization: OrgInfo::default(),
        serial: SerialConfig::default(),
        panels: vec![
            PanelDef {
                id: "DKL".into(),
                name: "Điều khiển lỗi".into(),
                max_test_questions: 10,
                controls: vec![header("Điều khiển khóa"), key_switches(), header("Bảng Syndrome mã Cyclic"), syndrome_grid()],
            },
            PanelDef {
                id: "DLDK".into(),
                name: "Đo lường điều khiển".into(),
                max_test_questions: 10,
                controls: vec![header("Điều khiển khóa"), key_switches()],
            },
            PanelDef { id: "TTS1".into(), name: "Thông tin số 1".into(), max_test_questions: 20, controls: tts1_controls() },
            PanelDef {
                id: "TTS2".into(),
                name: "Thông tin số 2".into(),
                max_test_questions: 10,
                controls: vec![header("Điều khiển khóa"), key_switches()],
            },
        ],
    }
}

// ---------------------------------------------------------------- xlsx pictures

fn local(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|b| *b == b':') {
        Some(p) => &name[p + 1..],
        None => name,
    }
}

fn attr_value(a: &quick_xml::events::attributes::Attribute) -> String {
    String::from_utf8_lossy(&a.value).replace("&amp;", "&")
}

fn read_part(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut f = zip.by_name(name).ok()?;
    let mut v = Vec::new();
    f.read_to_end(&mut v).ok()?;
    Some(v)
}

/// Resolves a relationship target relative to the part that owns it.
fn resolve_target(owner: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = owner.split('/').collect();
    parts.pop();
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn rels_path(part: &str) -> String {
    let (dir, file) = match part.rfind('/') {
        Some(p) => (&part[..p], &part[p + 1..]),
        None => ("", part),
    };
    if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    }
}

/// Id -> (type, absolute target)
fn read_rels(zip: &mut zip::ZipArchive<std::fs::File>, part: &str) -> BTreeMap<String, (String, String)> {
    let mut map = BTreeMap::new();
    let Some(bytes) = read_part(zip, &rels_path(part)) else { return map };
    let mut r = quick_xml::Reader::from_reader(bytes.as_slice());
    let mut buf = Vec::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Empty(e)) | Ok(quick_xml::events::Event::Start(e)) if local(e.name().as_ref()) == b"Relationship" => {
                let mut id = String::new();
                let mut ty = String::new();
                let mut target = String::new();
                for a in e.attributes().flatten() {
                    let v = attr_value(&a);
                    match local(a.key.as_ref()) {
                        b"Id" => id = v,
                        b"Type" => ty = v,
                        b"Target" => target = v,
                        _ => {}
                    }
                }
                map.insert(id, (ty, resolve_target(part, &target)));
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    map
}

/// Sheet name -> part path.
fn sheet_parts(zip: &mut zip::ZipArchive<std::fs::File>) -> BTreeMap<String, String> {
    let rels = read_rels(zip, "xl/workbook.xml");
    let mut out = BTreeMap::new();
    let Some(bytes) = read_part(zip, "xl/workbook.xml") else { return out };
    let mut r = quick_xml::Reader::from_reader(bytes.as_slice());
    let mut buf = Vec::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Empty(e)) | Ok(quick_xml::events::Event::Start(e)) if local(e.name().as_ref()) == b"sheet" => {
                let mut name = String::new();
                let mut rid = String::new();
                for a in e.attributes().flatten() {
                    let v = attr_value(&a);
                    match a.key.as_ref() {
                        b"name" => name = v,
                        k if local(k) == b"id" => rid = v,
                        _ => {}
                    }
                }
                if let Some((_, t)) = rels.get(&rid) {
                    out.insert(name, t.clone());
                }
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

pub struct Picture {
    pub col: u32,
    /// 0-based row of the anchor's top-left cell
    pub row: u32,
    pub ext: String,
    pub bytes: Vec<u8>,
}

fn sheet_pictures(zip: &mut zip::ZipArchive<std::fs::File>, sheet_part: &str) -> Vec<Picture> {
    let mut out = Vec::new();
    let srels = read_rels(zip, sheet_part);
    for (ty, target) in srels.values() {
        if !ty.ends_with("/drawing") {
            continue;
        }
        let drels = read_rels(zip, target);
        let Some(xml) = read_part(zip, target) else { continue };
        let mut r = quick_xml::Reader::from_reader(xml.as_slice());
        let mut buf = Vec::new();
        let mut in_from = false;
        let mut field: Option<&'static str> = None;
        let (mut col, mut row) = (u32::MAX, u32::MAX);
        loop {
            match r.read_event_into(&mut buf) {
                Ok(quick_xml::events::Event::Empty(e)) | Ok(quick_xml::events::Event::Start(e)) if local(e.name().as_ref()) == b"blip" => {
                    let rid = e
                        .attributes()
                        .flatten()
                        .find(|a| local(a.key.as_ref()) == b"embed")
                        .map(|a| attr_value(&a));
                    if let (Some(rid), true) = (rid, col != u32::MAX && row != u32::MAX) {
                        if let Some((_, media)) = drels.get(&rid) {
                            if let Some(bytes) = read_part(zip, media) {
                                let ext = media.rsplit('.').next().unwrap_or("png").to_ascii_lowercase();
                                out.push(Picture { col, row, ext, bytes });
                            }
                        }
                    }
                }
                Ok(quick_xml::events::Event::Start(e)) => match local(e.name().as_ref()) {
                    b"twoCellAnchor" | b"oneCellAnchor" | b"absoluteAnchor" => {
                        col = u32::MAX;
                        row = u32::MAX;
                    }
                    b"from" => in_from = true,
                    b"col" if in_from => field = Some("col"),
                    b"row" if in_from => field = Some("row"),
                    _ => {}
                },
                Ok(quick_xml::events::Event::End(e)) => {
                    match local(e.name().as_ref()) {
                        b"from" => in_from = false,
                        b"col" | b"row" => field = None,
                        _ => {}
                    }
                }
                Ok(quick_xml::events::Event::Text(t)) => {
                    if let Some(f) = field {
                        let v: u32 = t.unescape().ok().and_then(|s| s.trim().parse().ok()).unwrap_or(u32::MAX);
                        if f == "col" {
                            col = v;
                        } else {
                            row = v;
                        }
                    }
                }
                Ok(quick_xml::events::Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    out
}

// ---------------------------------------------------------------- rows -> pages

fn cell_text(d: Option<&Data>) -> Option<String> {
    let s = match d? {
        Data::Empty => return None,
        Data::String(s) => s.clone(),
        Data::Float(f) => {
            if (f - f.round()).abs() < 1e-9 && f.abs() < 1e15 {
                format!("{}", *f as i64)
            } else {
                format!("{f}")
            }
        }
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Data::DateTime(d) => d.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(_) => return None,
    };
    let s: String = s.nfc().collect();
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Paragraphs to text blocks: consecutive lines with the same alignment are merged.
fn text_blocks(cell: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut cur_center = false;
    let push = |cur: &mut Vec<String>, center: bool, blocks: &mut Vec<Block>| {
        while cur.first().map(|s| s.trim().is_empty()).unwrap_or(false) {
            cur.remove(0);
        }
        while cur.last().map(|s| s.trim().is_empty()).unwrap_or(false) {
            cur.pop();
        }
        if !cur.is_empty() {
            blocks.push(Block::Text {
                text: cur.join("\n"),
                align: if center { Align::Center } else { Align::Left },
                size: None,
            });
        }
        cur.clear();
    };
    for (center, line) in from_legacy(cell) {
        if center != cur_center && !cur.is_empty() {
            push(&mut cur, cur_center, &mut blocks);
        }
        cur_center = center;
        cur.push(line.trim_end().to_string());
    }
    push(&mut cur, cur_center, &mut blocks);
    blocks
}

fn one_line(s: &str) -> String {
    from_legacy(s).into_iter().map(|(_, t)| t).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// Splits `#answer&type#` blanks out of a question. Returns None when there are none.
fn fill_block(question: &str, warnings: &mut Vec<String>, at: &str) -> Option<Block> {
    let parts: Vec<&str> = question.split('#').collect();
    if parts.len() < 3 {
        return None;
    }
    let mut text = parts[0].to_string();
    let mut blanks = Vec::new();
    let mut k = 1;
    while k + 1 < parts.len() {
        let spec = parts[k];
        let (answer, ty) = match spec.split_once('&') {
            Some((a, t)) => (a.trim().to_string(), t.trim().to_string()),
            None => {
                warnings.push(format!("{at}: ô trống \"{spec}\" thiếu kiểu (&bit/&str/&num) — coi là chữ"));
                (spec.trim().to_string(), "str".to_string())
            }
        };
        let blank = if let Some(rest) = ty.strip_prefix("num") {
            let tol = rest.get(1..).and_then(|t| t.trim().parse::<f64>().ok()).unwrap_or(0.0);
            if parse_number(&answer).is_none() {
                warnings.push(format!("{at}: đáp án số \"{answer}\" không đọc được"));
            }
            Blank { answer, kind: BlankKind::Number, tolerance: tol }
        } else {
            Blank { answer, kind: BlankKind::Text, tolerance: 0.0 }
        };
        blanks.push(blank);
        text.push_str(&format!("{{{{{}}}}}", blanks.len()));
        text.push_str(parts[k + 1]);
        k += 2;
    }
    if k < parts.len() {
        // odd number of '#': keep the rest as text (the old program dropped it)
        text.push('#');
        text.push_str(&parts[k..].join("#"));
    }
    let converted = from_legacy(&text).into_iter().map(|(_, t)| t).collect::<Vec<_>>().join("\n");
    Some(Block::Fill { text: converted.trim().to_string(), blanks })
}

fn choice_block(answers: &[String]) -> Option<Block> {
    if answers.is_empty() {
        return None;
    }
    let options = answers
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let (pin, body) = match a.strip_prefix('#') {
                Some(r) => (true, r),
                None => (false, a.as_str()),
            };
            let parts: Vec<&str> = body.split('\n').collect();
            let text = parts[0];
            let feedback = if parts.len() == 2 { parts[1] } else { "" };
            ChoiceOption { text: one_line(text), correct: i == 0, feedback: one_line(feedback), pin }
        })
        .collect();
    Some(Block::Choice { options, shuffle: true })
}

struct SheetResult {
    pages: Vec<Page>,
}

fn convert_sheet(
    wb: &mut Xlsx<std::io::BufReader<std::fs::File>>,
    sheet: &str,
    pictures: &[Picture],
    media_dir: &Path,
    prefix: &str,
    warnings: &mut Vec<String>,
) -> Result<SheetResult, String> {
    let range = wb.worksheet_range(sheet).map_err(|e| format!("Không đọc được sheet \"{sheet}\": {e}"))?;
    let mut pages = Vec::new();
    let Some((end_row, _)) = range.end() else { return Ok(SheetResult { pages }) };
    let last_pic_row = pictures.iter().map(|p| p.row).max().unwrap_or(0);
    let last = end_row.max(last_pic_row);
    for r in 1..=last {
        let at = format!("{sheet} dòng {}", r + 1);
        let q = cell_text(range.get_value((r, 0)));
        let answers: Vec<String> = (1..=4).filter_map(|c| cell_text(range.get_value((r, c)))).collect();
        let pics: Vec<&Picture> = pictures.iter().filter(|p| p.row == r && p.col == 5).collect();
        if q.is_none() && answers.is_empty() && pics.is_empty() {
            continue;
        }
        let mut page = Page::default();
        let question = q.unwrap_or_default();
        let fill = fill_block(&question, warnings, &at);
        match &fill {
            Some(f) => page.blocks.push(f.clone()),
            None => page.blocks.extend(text_blocks(&question)),
        }
        for (k, p) in pics.iter().enumerate() {
            let ext = match p.ext.as_str() {
                "jpeg" => "jpg",
                e => e,
            };
            if !matches!(ext, "png" | "jpg" | "gif" | "bmp") {
                warnings.push(format!("{at}: bỏ qua ảnh định dạng .{ext}"));
                continue;
            }
            let name = if pics.len() > 1 { format!("{prefix}{:03}_{}.{ext}", r + 1, k + 1) } else { format!("{prefix}{:03}.{ext}", r + 1) };
            std::fs::create_dir_all(media_dir).map_err(|e| e.to_string())?;
            std::fs::write(media_dir.join(&name), &p.bytes).map_err(|e| e.to_string())?;
            page.blocks.push(Block::Image { src: format!("media/{name}"), width: 0.0, align: Align::Center, caption: String::new() });
        }
        if fill.is_none() {
            if let Some(c) = choice_block(&answers) {
                page.blocks.push(c);
            }
        } else if !answers.is_empty() {
            warnings.push(format!("{at}: có cả ô trống và đáp án trắc nghiệm — giữ ô trống như phần mềm cũ"));
        }
        pages.push(page);
    }
    Ok(SheetResult { pages })
}

pub struct ImportReport {
    pub lesson: Lesson,
    pub warnings: Vec<String>,
    pub images: usize,
}

/// Reads one old .xlsm and writes its pictures into `lesson_dir/media`. The lesson is not saved.
pub fn import_xlsm(path: &Path, lesson_dir: &Path) -> Result<ImportReport, String> {
    let mut warnings = Vec::new();
    let file = std::fs::File::open(path).map_err(|e| format!("Không mở được {}: {e}", path.display()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{} không phải file Excel hợp lệ: {e}", path.display()))?;
    let parts = sheet_parts(&mut zip);
    let mut wb: Xlsx<_> = open_workbook(path).map_err(|e| format!("Không đọc được {}: {e}", path.display()))?;
    let names = wb.sheet_names();
    let practice_name = names.iter().find(|n| n.trim() == "Thực hành").cloned().or_else(|| names.first().cloned());
    let test_name = names.iter().find(|n| n.trim() == "Kiểm tra").cloned();
    let media = lesson_dir.join("media");
    let title: String = path.file_stem().map(|s| s.to_string_lossy().trim().trim_end_matches('.').nfc().collect()).unwrap_or_default();
    let mut lesson = Lesson::new(&title);
    lesson.pages.clear();
    lesson.dir = lesson_dir.to_path_buf();
    let mut images = 0;
    if let Some(sn) = practice_name {
        let pics = parts.get(&sn).map(|p| sheet_pictures(&mut zip, p)).unwrap_or_default();
        let res = convert_sheet(&mut wb, &sn, &pics, &media, "p", &mut warnings)?;
        images += res.pages.iter().flat_map(|p| &p.blocks).filter(|b| matches!(b, Block::Image { .. })).count();
        lesson.pages = res.pages;
        let ignored = pics.iter().filter(|p| p.col != 5).count();
        if ignored > 0 {
            warnings.push(format!("{sn}: {ignored} ảnh không nằm ở cột F (phần mềm cũ cũng không hiển thị) — đã bỏ qua"));
        }
    } else {
        warnings.push("Không có sheet \"Thực hành\"".into());
    }
    if let Some(sn) = test_name {
        let pics = parts.get(&sn).map(|p| sheet_pictures(&mut zip, p)).unwrap_or_default();
        let res = convert_sheet(&mut wb, &sn, &pics, &media, "t", &mut warnings)?;
        images += res.pages.iter().flat_map(|p| &p.blocks).filter(|b| matches!(b, Block::Image { .. })).count();
        lesson.test.questions = res.pages;
    }
    if lesson.pages.is_empty() {
        lesson.pages.push(Page::default());
    }
    // sections from "<name>.txt"
    let txt = path.with_extension("txt");
    if txt.is_file() {
        apply_sections(&mut lesson, &txt, &mut warnings);
    }
    Ok(ImportReport { lesson, warnings, images })
}

fn apply_sections(lesson: &mut Lesson, txt: &Path, warnings: &mut Vec<String>) {
    let Ok(bytes) = std::fs::read(txt) else { return };
    let text: String = String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).nfc().collect();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // "2.1. ... PAM - TDM-1": the page number is after the LAST '-' (the old code split on
        // every '-' and crashed on such titles).
        match line.rsplit_once('-') {
            Some((title, page)) => match page.trim().parse::<usize>() {
                Ok(p) if p >= 1 && p <= lesson.pages.len() => lesson.pages[p - 1].section = Some(title.trim().to_string()),
                _ => warnings.push(format!("Mục lục: không hiểu dòng \"{line}\"")),
            },
            None => warnings.push(format!("Mục lục: không hiểu dòng \"{line}\"")),
        }
    }
}

/// Converts a whole old `data` folder (lessons/<panel>/*.xlsm) into the new layout under `out`.
pub fn import_legacy_tree(old_data: &Path, out: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    let panels = default_panels();
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    write_json(&out.join("panels.json"), &panels)?;
    for panel in &panels.panels {
        let src = old_data.join("lessons").join(&panel.id);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&src)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("xlsm") || x.eq_ignore_ascii_case("xlsx")).unwrap_or(false))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        for (i, f) in files.iter().enumerate() {
            let stem = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let dir = out.join("lessons").join(&panel.id).join(format!("{:02}-{}", i + 1, slugify(&stem)));
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| format!("Không xoá được {}: {e}", dir.display()))?;
            }
            let rep = import_xlsm(f, &dir)?;
            save_lesson(&rep.lesson)?;
            log(format!(
                "{}/{}: {} trang, {} câu kiểm tra, {} ảnh",
                panel.id,
                rep.lesson.title,
                rep.lesson.pages.len(),
                rep.lesson.test.questions.len(),
                rep.images
            ));
            for w in rep.warnings {
                log(format!("    ! {w}"));
            }
        }
    }
    let his = old_data.join("saving").join("his.npy");
    if his.is_file() {
        match read_history_npy(&his) {
            Ok(records) => {
                let n = records.len();
                write_json(&out.join("users").join("history.json"), &crate::storage::History { records })?;
                log(format!("Lịch sử kiểm tra: {n} bản ghi"));
            }
            Err(e) => log(format!("    ! his.npy: {e}")),
        }
    }
    Ok(())
}

/// Reads the old `his.npy` (numpy array of shape (N, 6), dtype '<U256').
pub fn read_history_npy(path: &Path) -> Result<Vec<TestRecord>, String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    if b.len() < 10 || &b[..6] != b"\x93NUMPY" {
        return Err("không phải file .npy".into());
    }
    let major = b[6];
    let (hlen, start) = if major == 1 {
        (u16::from_le_bytes([b[8], b[9]]) as usize, 10)
    } else {
        (u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize, 12)
    };
    let header = String::from_utf8_lossy(&b[start..start + hlen]).to_string();
    let width: usize = header
        .split("'descr':")
        .nth(1)
        .and_then(|s| s.split('\'').nth(1))
        .and_then(|d| d.trim_start_matches(['<', '>', '=', '|']).strip_prefix('U').map(|n| n.parse().unwrap_or(0)))
        .ok_or("kiểu dữ liệu không hỗ trợ")?;
    let shape: Vec<usize> = header
        .split("'shape':")
        .nth(1)
        .and_then(|s| s.split('(').nth(1))
        .and_then(|s| s.split(')').next())
        .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_default();
    if shape.len() != 2 || shape[1] < 6 || width == 0 {
        return Err(format!("kích thước không hỗ trợ {shape:?}"));
    }
    let data = &b[start + hlen..];
    let cell = |i: usize, j: usize| -> String {
        let off = (i * shape[1] + j) * width * 4;
        let mut s = String::new();
        for k in 0..width {
            let p = off + k * 4;
            if p + 4 > data.len() {
                break;
            }
            let v = u32::from_le_bytes([data[p], data[p + 1], data[p + 2], data[p + 3]]);
            if v == 0 {
                break;
            }
            if let Some(c) = char::from_u32(v) {
                s.push(c);
            }
        }
        s.nfc().collect::<String>()
    };
    let mut out = Vec::new();
    for i in 0..shape[0] {
        let name = cell(i, 0);
        if name == "No" || name.is_empty() {
            continue;
        }
        out.push(TestRecord {
            name,
            lesson: cell(i, 1),
            start: cell(i, 2),
            stop: cell(i, 3),
            score: cell(i, 4).trim().parse().unwrap_or(0),
            total: cell(i, 5).trim().parse().unwrap_or(0),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_parsing() {
        let mut w = Vec::new();
        let b = fill_block("Mã hoá u = 1010. Kết quả là #10101010&bit#.", &mut w, "t").unwrap();
        let Block::Fill { text, blanks } = b else { panic!() };
        assert_eq!(text, "Mã hoá u = 1010. Kết quả là {{1}}.");
        assert_eq!(blanks[0].answer, "10101010");
        assert_eq!(blanks[0].kind, BlankKind::Text);
        let b = fill_block("Mức cao = #5&num*0.5# V<l>đỉnh</l>", &mut w, "t").unwrap();
        let Block::Fill { text, blanks } = b else { panic!() };
        assert_eq!(blanks[0].kind, BlankKind::Number);
        assert!((blanks[0].tolerance - 0.5).abs() < 1e-12);
        assert_eq!(text, "Mức cao = {{1}} V<sub>đỉnh</sub>");
        assert!(w.is_empty());
    }

    #[test]
    fn choice_parsing() {
        let c = choice_block(&["180<h>o</>\nPha là 180".into(), "#Tất cả".into(), "90".into()]).unwrap();
        let Block::Choice { options, .. } = c else { panic!() };
        assert!(options[0].correct);
        assert_eq!(options[0].text, "180<sup>o</sup>");
        assert_eq!(options[0].feedback, "Pha là 180");
        assert!(options[1].pin);
        assert_eq!(options[1].text, "Tất cả");
    }

    #[test]
    fn text_alignment_groups() {
        let b = text_blocks("><<b>I. LÝ THUYẾT</>\nDòng 1\nDòng 2\n");
        assert_eq!(b.len(), 2);
        assert!(matches!(&b[0], Block::Text { align: Align::Center, .. }));
        assert!(matches!(&b[1], Block::Text { text, align: Align::Left, .. } if text == "Dòng 1\nDòng 2"));
    }

    #[test]
    fn rel_targets() {
        assert_eq!(resolve_target("xl/worksheets/sheet1.xml", "../drawings/drawing1.xml"), "xl/drawings/drawing1.xml");
        assert_eq!(resolve_target("xl/workbook.xml", "worksheets/sheet2.xml"), "xl/worksheets/sheet2.xml");
        assert_eq!(resolve_target("xl/workbook.xml", "/xl/worksheets/sheet2.xml"), "xl/worksheets/sheet2.xml");
        assert_eq!(rels_path("xl/drawings/drawing1.xml"), "xl/drawings/_rels/drawing1.xml.rels");
    }
}
