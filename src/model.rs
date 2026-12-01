//! Data model of the v2 content format.
//!
//! A data folder looks like:
//! ```text
//! panels.json                         panels, their hardware controls, organisation info
//! lessons/<panel id>/<lesson dir>/lesson.json
//! lessons/<panel id>/<lesson dir>/media/*.png|jpg
//! ```
//! Every lesson is a list of pages; a page is an ordered list of blocks (text, image, formula,
//! table, callout, questions, inline hardware controls). Tests are a bank of question pages.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const LESSON_FORMAT: &str = "bmtt-lesson";
pub const PANELS_FORMAT: &str = "bmtt-panels";
pub const FORMAT_VERSION: u32 = 2;

// ---------------------------------------------------------------- panels

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PanelsFile {
    #[serde(default = "panels_format")]
    pub format: String,
    #[serde(default = "format_version")]
    pub version: u32,
    #[serde(default)]
    pub organization: OrgInfo,
    #[serde(default)]
    pub serial: SerialConfig,
    pub panels: Vec<PanelDef>,
}

fn panels_format() -> String {
    PANELS_FORMAT.into()
}
fn format_version() -> u32 {
    FORMAT_VERSION
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OrgInfo {
    /// Text after "PHẦN MỀM PANEL <TÊN>" in the footer bar.
    pub footer: String,
    /// Small underlined line at the bottom of the login dialog.
    pub app_title: String,
}

impl Default for OrgInfo {
    fn default() -> Self {
        Self {
            footer: "BỘ MÔN THÔNG TIN - KHOA VÔ TUYẾN ĐIỆN TỬ".into(),
            app_title: "Phần mềm Pannel thí nghiệm - BMTT".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SerialConfig {
    pub baudrate: u32,
    /// A port is picked automatically when its description starts with one of these.
    pub name_prefixes: Vec<String>,
    /// Fixed port name (e.g. "COM3"); empty = automatic.
    #[serde(default)]
    pub port: String,
}

impl Default for SerialConfig {
    fn default() -> Self {
        Self { baudrate: 2400, name_prefixes: vec!["Prolific".into(), "USB".into()], port: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PanelDef {
    /// Folder name under `lessons/`.
    pub id: String,
    pub name: String,
    pub max_test_questions: usize,
    /// Left column, under the lesson list.
    #[serde(default)]
    pub controls: Vec<ControlItem>,
}

/// One element of the hardware control column. Rendered top to bottom.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlItem {
    /// Dark 30 px title bar ("Điều khiển khóa").
    Header { text: String },
    /// Small bold label ("  Mạch tương tự").
    SubHeader { text: String },
    /// On/off switches in black rounded boxes with a magenta label (K1, K2, K3).
    Switches { items: Vec<SwitchDef> },
    /// Rows of toggle push buttons that turn green when on.
    Buttons { rows: Vec<Vec<SwitchDef>> },
    /// Exclusive choice ("Sampling rates").
    Radio { title: String, items: Vec<RadioDef> },
    /// Grid of 0/1 cells (syndrome table of the cyclic decoder).
    Grid { corner: String, col_titles: Vec<String>, row_titles: Vec<String>, cells: Vec<Vec<SwitchDef>> },
}

/// A two-state control. `on`/`off` are the exact strings written to the serial port.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SwitchDef {
    pub id: String,
    pub label: String,
    pub on: String,
    pub off: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RadioDef {
    pub id: String,
    pub label: String,
    pub send: String,
}

impl PanelDef {
    /// All two-state controls of the panel (for inline control blocks and page actions).
    pub fn all_switches(&self) -> Vec<&SwitchDef> {
        let mut v = Vec::new();
        for c in &self.controls {
            match c {
                ControlItem::Switches { items } => v.extend(items.iter()),
                ControlItem::Buttons { rows } => v.extend(rows.iter().flatten()),
                ControlItem::Grid { cells, .. } => v.extend(cells.iter().flatten()),
                _ => {}
            }
        }
        v
    }

    pub fn find_switch(&self, id: &str) -> Option<&SwitchDef> {
        self.all_switches().into_iter().find(|s| s.id == id)
    }
}

// ---------------------------------------------------------------- lessons

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Lesson {
    #[serde(default = "lesson_format")]
    pub format: String,
    #[serde(default = "format_version")]
    pub version: u32,
    pub title: String,
    #[serde(default)]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub test: TestDef,
    /// Folder of the lesson (not serialized).
    #[serde(skip)]
    pub dir: PathBuf,
}

fn lesson_format() -> String {
    LESSON_FORMAT.into()
}

impl Lesson {
    pub fn new(title: &str) -> Self {
        Self {
            format: lesson_format(),
            version: FORMAT_VERSION,
            title: title.into(),
            pages: vec![Page::default()],
            test: TestDef::default(),
            dir: PathBuf::new(),
        }
    }

    pub fn media_dir(&self) -> PathBuf {
        self.dir.join("media")
    }

}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TestDef {
    /// Number of questions drawn at random; 0 = the panel's default.
    #[serde(default)]
    pub pick: usize,
    #[serde(default)]
    pub questions: Vec<Page>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Page {
    /// When set, the page starts a section that is listed under the lesson in the sidebar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Controls switched automatically when the page is opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_enter: Vec<ControlAction>,
    /// Private notes for teachers, never shown to students.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

impl Page {
    pub fn has_questions(&self) -> bool {
        self.blocks.iter().any(|b| b.is_question())
    }

    /// Short text used in page lists of the editor.
    /// Summary from the blocks only (ignores the section title).
    pub fn content_summary(&self) -> String {
        for b in &self.blocks {
            let t = match b {
                Block::Fill { text, .. } => crate::markup::plain_text(&crate::markup::with_blank_markers(text)),
                Block::Text { text, .. } | Block::Callout { text, .. } => crate::markup::plain_text(text),
                Block::Heading { text, .. } => crate::markup::plain_text(text),
                _ => continue,
            };
            let t = t.trim().replace('\n', " ");
            if !t.is_empty() {
                return t;
            }
        }
        if self.blocks.iter().any(|b| matches!(b, Block::Image { .. })) {
            return "(hình ảnh)".into();
        }
        "(trang trống)".into()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ControlAction {
    pub id: String,
    pub on: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CalloutKind {
    #[default]
    Info,
    Tip,
    Warning,
    Important,
}

impl CalloutKind {
    pub const ALL: [CalloutKind; 4] = [CalloutKind::Info, CalloutKind::Tip, CalloutKind::Warning, CalloutKind::Important];
    pub fn label(self) -> &'static str {
        match self {
            CalloutKind::Info => "Thông tin",
            CalloutKind::Tip => "Mẹo",
            CalloutKind::Warning => "Cảnh báo",
            CalloutKind::Important => "Quan trọng",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlankKind {
    /// Exact text (spaces at both ends ignored).
    #[default]
    Text,
    /// A number accepted within ± tolerance.
    Number,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Blank {
    pub answer: String,
    #[serde(default)]
    pub kind: BlankKind,
    #[serde(default)]
    pub tolerance: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ChoiceOption {
    pub text: String,
    #[serde(default)]
    pub correct: bool,
    /// Shown in the hint bar when a student picks this option and it is wrong.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feedback: String,
    /// Keeps its position at the end when options are shuffled ("Tất cả đều đúng").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pin: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Text {
        text: String,
        #[serde(default)]
        align: Align,
        /// Font size in points (Qt points: 1 pt = 4/3 px). None = default 13 pt.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<f32>,
    },
    Heading {
        text: String,
        #[serde(default = "default_level")]
        level: u8,
        #[serde(default)]
        align: Align,
    },
    Image {
        src: String,
        /// Percent of the content width; 0 = natural size (small pictures are enlarged as before).
        #[serde(default)]
        width: f32,
        #[serde(default = "center")]
        align: Align,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        caption: String,
    },
    Math {
        tex: String,
        #[serde(default = "center")]
        align: Align,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<f32>,
    },
    Table {
        rows: Vec<Vec<String>>,
        #[serde(default = "yes")]
        header: bool,
        #[serde(default = "center")]
        align: Align,
    },
    Callout {
        #[serde(default)]
        kind: CalloutKind,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
        text: String,
    },
    Choice {
        options: Vec<ChoiceOption>,
        #[serde(default = "yes")]
        shuffle: bool,
    },
    Fill {
        /// Markup with `{{1}}`, `{{2}}`… where the blanks are.
        text: String,
        blanks: Vec<Blank>,
    },
    Controls {
        ids: Vec<String>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        caption: String,
    },
    Divider,
}

fn default_level() -> u8 {
    1
}
fn center() -> Align {
    Align::Center
}
fn yes() -> bool {
    true
}

impl Block {
    /// Formula blocks of early v3 files become a paragraph holding a display formula:
    /// formulas are now written inside text with `<m>…</m>`.
    pub fn upgrade(&mut self) {
        if let Block::Math { tex, .. } = self {
            *self = Block::Text { text: format!("<m>{tex}</m>"), align: Align::Center, size: None };
        }
    }

    pub fn is_question(&self) -> bool {
        matches!(self, Block::Choice { .. } | Block::Fill { .. })
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Block::Text { .. } => "Đoạn văn",
            Block::Heading { .. } => "Tiêu đề",
            Block::Image { .. } => "Hình ảnh",
            Block::Math { .. } => "Công thức",
            Block::Table { .. } => "Bảng",
            Block::Callout { .. } => "Hộp ghi chú",
            Block::Choice { .. } => "Câu hỏi trắc nghiệm",
            Block::Fill { .. } => "Câu hỏi điền đáp án",
            Block::Controls { .. } => "Điều khiển khóa",
            Block::Divider => "Đường kẻ",
        }
    }

    pub fn new_text() -> Self {
        Block::Text { text: String::new(), align: Align::Left, size: None }
    }
    pub fn new_heading() -> Self {
        Block::Heading { text: "Tiêu đề".into(), level: 1, align: Align::Left }
    }
    pub fn new_table() -> Self {
        Block::Table {
            rows: vec![
                vec!["Cột 1".into(), "Cột 2".into(), "Cột 3".into()],
                vec![String::new(), String::new(), String::new()],
                vec![String::new(), String::new(), String::new()],
            ],
            header: true,
            align: Align::Center,
        }
    }
    pub fn new_callout() -> Self {
        Block::Callout { kind: CalloutKind::Info, title: String::new(), text: String::new() }
    }
    pub fn new_choice() -> Self {
        Block::Choice {
            options: vec![
                ChoiceOption { text: "Đáp án đúng".into(), correct: true, feedback: String::new(), pin: false },
                ChoiceOption { text: "Đáp án sai".into(), correct: false, feedback: String::new(), pin: false },
            ],
            shuffle: true,
        }
    }
    pub fn new_fill() -> Self {
        Block::Fill {
            text: "Kết quả thu được là {{1}}.".into(),
            blanks: vec![Blank { answer: String::new(), kind: BlankKind::Text, tolerance: 0.0 }],
        }
    }
}

// ---------------------------------------------------------------- checking answers

/// Student's answer for one question block.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Answer {
    #[default]
    None,
    /// Index into the original (unshuffled) option list.
    Choice(usize),
    Fill(Vec<String>),
}

pub fn parse_number(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok()
}

impl Blank {
    pub fn accepts(&self, input: &str) -> bool {
        match self.kind {
            BlankKind::Text => input.trim() == self.answer.trim(),
            BlankKind::Number => {
                // Same rule as the old software: an unreadable input counts as 0.
                let want = parse_number(&self.answer).unwrap_or(0.0);
                let got = parse_number(input).unwrap_or(0.0);
                let tol = self.tolerance.abs();
                got >= want - tol - 1e-9 && got <= want + tol + 1e-9
            }
        }
    }
}

impl Block {
    /// True when the answer is correct. Non-question blocks are always "correct".
    pub fn check(&self, answer: &Answer) -> bool {
        match (self, answer) {
            (Block::Choice { options, .. }, Answer::Choice(i)) => options.get(*i).map(|o| o.correct).unwrap_or(false),
            (Block::Choice { .. }, _) => false,
            (Block::Fill { blanks, .. }, Answer::Fill(v)) => {
                blanks.iter().enumerate().all(|(k, b)| b.accepts(v.get(k).map(String::as_str).unwrap_or("")))
            }
            (Block::Fill { blanks, .. }, _) => blanks.iter().all(|b| b.accepts("")),
            _ => true,
        }
    }

    /// The answer a teacher sees pre-filled.
    pub fn correct_answer(&self) -> Answer {
        match self {
            Block::Choice { options, .. } => {
                options.iter().position(|o| o.correct).map(Answer::Choice).unwrap_or(Answer::None)
            }
            Block::Fill { blanks, .. } => Answer::Fill(blanks.iter().map(|b| b.answer.clone()).collect()),
            _ => Answer::None,
        }
    }
}

// ---------------------------------------------------------------- loading / saving

pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Không đọc được {}: {e}", path.display()))?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|e| format!("Lỗi định dạng {}: {e}", path.display()))
}

/// Writes through a temp file and a rename, so a crash never leaves a half-written file.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    write_atomic(path, text.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Không tạo được thư mục {}: {e}", dir.display()))?;
    }
    let tmp = path.with_extension("tmp~");
    std::fs::write(&tmp, bytes).map_err(|e| format!("Không ghi được {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Không ghi được {}: {e}", path.display())
    })
}

pub fn load_lesson(dir: &Path) -> Result<Lesson, String> {
    let mut l: Lesson = read_json(&dir.join("lesson.json"))?;
    l.dir = dir.to_path_buf();
    for p in l.pages.iter_mut().chain(l.test.questions.iter_mut()) {
        for b in p.blocks.iter_mut() {
            b.upgrade();
        }
    }
    Ok(l)
}

pub fn save_lesson(lesson: &Lesson) -> Result<(), String> {
    write_json(&lesson.dir.join("lesson.json"), lesson)
}

/// Lessons of a panel, sorted by folder name (folders start with a 2-digit order number).
pub fn load_panel_lessons(lessons_root: &Path, panel_id: &str) -> (Vec<Lesson>, Vec<String>) {
    let dir = lessons_root.join(panel_id);
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("lesson.json").is_file()).collect())
        .unwrap_or_default();
    dirs.sort();
    let mut lessons = Vec::new();
    let mut errors = Vec::new();
    for d in dirs {
        match load_lesson(&d) {
            Ok(l) => lessons.push(l),
            Err(e) => errors.push(e),
        }
    }
    (lessons, errors)
}

/// ASCII folder name from a Vietnamese title.
pub fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    use unicode_normalization::UnicodeNormalization;
    for ch in title.nfc() {
        if ('\u{300}'..='\u{36f}').contains(&ch) {
            continue;
        }
        let c = fold_vietnamese(ch).to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() > 60 {
        out.truncate(60);
        while out.ends_with('-') {
            out.pop();
        }
    }
    if out.is_empty() {
        out.push_str("bai");
    }
    out
}

pub fn fold_vietnamese(c: char) -> char {
    const GROUPS: [(&str, char); 14] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("ÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬ", 'A'),
        ("èéẻẽẹêềếểễệ", 'e'),
        ("ÈÉẺẼẸÊỀẾỂỄỆ", 'E'),
        ("ìíỉĩị", 'i'),
        ("ÌÍỈĨỊ", 'I'),
        ("òóỏõọôồốổỗộơờớởỡợ", 'o'),
        ("ÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢ", 'O'),
        ("ùúủũụưừứửữự", 'u'),
        ("ÙÚỦŨỤƯỪỨỬỮỰ", 'U'),
        ("ỳýỷỹỵ", 'y'),
        ("ỲÝỶỸỴ", 'Y'),
        ("đ", 'd'),
        ("Đ", 'D'),
    ];
    for (set, base) in GROUPS {
        if set.contains(c) {
            return base;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_blank_tolerance() {
        let b = Blank { answer: "5".into(), kind: BlankKind::Number, tolerance: 0.5 };
        assert!(b.accepts("5.4"));
        assert!(b.accepts("4,5"));
        assert!(!b.accepts("5.6"));
        assert!(!b.accepts("abc"));
        let z = Blank { answer: "0".into(), kind: BlankKind::Number, tolerance: 0.0 };
        assert!(z.accepts("abc"), "old rule: unreadable input counts as 0");
    }

    #[test]
    fn text_blank_exact() {
        let b = Blank { answer: "10101010".into(), kind: BlankKind::Text, tolerance: 0.0 };
        assert!(b.accepts(" 10101010 "));
        assert!(!b.accepts("1010101"));
    }

    #[test]
    fn slug_vietnamese() {
        assert_eq!(slugify("Bài 1. Điều khiển lỗi bằng mã Hamming."), "bai-1-dieu-khien-loi-bang-ma-hamming");
    }

    #[test]
    fn math_block_upgrades_to_text() {
        let mut b = Block::Math { tex: "x^2".into(), align: Align::Center, size: None };
        b.upgrade();
        assert_eq!(b, Block::Text { text: "<m>x^2</m>".into(), align: Align::Center, size: None });
    }

    #[test]
    fn block_json_roundtrip() {
        let b = Block::new_choice();
        let s = serde_json::to_string(&b).unwrap();
        assert!(s.contains("\"type\":\"choice\""));
        let back: Block = serde_json::from_str(&s).unwrap();
        assert_eq!(b, back);
    }
}
