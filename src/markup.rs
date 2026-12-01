//! Inline rich-text markup used in every text field of a lesson.
//!
//! Tags (closing tag optional at the end of a line, `</>` closes the last open tag):
//! `<b>` đậm, `<i>` nghiêng, `<u>` gạch chân, `<s>` gạch ngang, `<sup>` (or legacy `<h>`) chỉ số trên,
//! `<sub>` (or legacy `<l>`) chỉ số dưới, `<mark>` tô nền, `<big>`, `<small>`, `<code>`,
//! `<color=red|#RRGGBB>`, `<m>…</m>` công thức TeX trong dòng, `<br>` xuống dòng.
//! Anything else that looks like `<…>` is kept as plain text, so "a < b" is safe.

use eframe::egui::{self, text::LayoutJob, Color32, FontFamily, FontId, Stroke, TextFormat};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub sup: bool,
    pub sub: bool,
    pub mark: bool,
    pub code: bool,
    pub math: bool,
    /// 0 = normal, 1 = big, -1 = small
    pub scale: i8,
    pub color: Option<Color32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: Style,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tag {
    B,
    I,
    U,
    S,
    Sup,
    Sub,
    Mark,
    Big,
    Small,
    Code,
    Color(Color32),
}

impl Tag {
    fn same_kind(&self, other: &Tag) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

enum Token {
    Open(Tag),
    Close(Option<Tag>),
    Br,
    Math,
}

pub fn named_color(name: &str) -> Option<Color32> {
    let n = name.trim().to_ascii_lowercase();
    let c = match n.as_str() {
        "red" | "do" => Color32::from_rgb(0xD0, 0x1F, 0x1F),
        "blue" | "xanh" => Color32::from_rgb(0x1F, 0x5F, 0xD0),
        "green" | "luc" => Color32::from_rgb(0x1E, 0x8E, 0x3E),
        "orange" | "cam" => Color32::from_rgb(0xE6, 0x7E, 0x00),
        "purple" | "tim" => Color32::from_rgb(0x8E, 0x24, 0xAA),
        "magenta" => Color32::from_rgb(170, 0, 127),
        "gray" | "grey" | "xam" => Color32::from_rgb(0x70, 0x70, 0x70),
        "black" | "den" => Color32::BLACK,
        _ => {
            let h = n.strip_prefix('#')?;
            if h.len() != 6 {
                return None;
            }
            let v = u32::from_str_radix(h, 16).ok()?;
            Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
        }
    };
    Some(c)
}

fn parse_tag(inner: &str) -> Option<Token> {
    let t = inner.trim();
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("color=") {
        return named_color(rest).map(|c| Token::Open(Tag::Color(c)));
    }
    let tok = match lower.as_str() {
        "b" => Token::Open(Tag::B),
        "i" => Token::Open(Tag::I),
        "u" => Token::Open(Tag::U),
        "s" => Token::Open(Tag::S),
        "sup" | "h" => Token::Open(Tag::Sup),
        "sub" | "l" => Token::Open(Tag::Sub),
        "mark" => Token::Open(Tag::Mark),
        "big" => Token::Open(Tag::Big),
        "small" => Token::Open(Tag::Small),
        "code" => Token::Open(Tag::Code),
        "m" => Token::Math,
        "br" | "br/" => Token::Br,
        "/" => Token::Close(None),
        "/b" => Token::Close(Some(Tag::B)),
        "/i" => Token::Close(Some(Tag::I)),
        "/u" => Token::Close(Some(Tag::U)),
        "/s" => Token::Close(Some(Tag::S)),
        "/sup" | "/h" => Token::Close(Some(Tag::Sup)),
        "/sub" | "/l" => Token::Close(Some(Tag::Sub)),
        "/mark" => Token::Close(Some(Tag::Mark)),
        "/big" => Token::Close(Some(Tag::Big)),
        "/small" => Token::Close(Some(Tag::Small)),
        "/code" => Token::Close(Some(Tag::Code)),
        "/color" => Token::Close(Some(Tag::Color(Color32::BLACK))),
        _ => return None,
    };
    Some(tok)
}

fn style_of(stack: &[Tag]) -> Style {
    let mut s = Style::default();
    for t in stack {
        match t {
            Tag::B => s.bold = true,
            Tag::I => s.italic = true,
            Tag::U => s.underline = true,
            Tag::S => s.strike = true,
            Tag::Sup => {
                s.sup = true;
                s.sub = false
            }
            Tag::Sub => {
                s.sub = true;
                s.sup = false
            }
            Tag::Mark => s.mark = true,
            Tag::Big => s.scale = 1,
            Tag::Small => s.scale = -1,
            Tag::Code => s.code = true,
            Tag::Color(c) => s.color = Some(*c),
        }
    }
    s
}

/// Parses markup into styled spans. Line breaks are kept as '\n' inside span text.
pub fn parse(src: &str) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut stack: Vec<Tag> = Vec::new();
    let mut buf = String::new();
    let flush = |buf: &mut String, spans: &mut Vec<Span>, stack: &[Tag]| {
        if !buf.is_empty() {
            let style = style_of(stack);
            match spans.last_mut() {
                Some(last) if last.style == style => last.text.push_str(buf),
                _ => spans.push(Span { text: std::mem::take(buf), style }),
            }
            buf.clear();
        }
    };
    let mut i = 0;
    let bytes = src.as_bytes();
    while i < src.len() {
        let c = src[i..].chars().next().unwrap();
        if c == '\n' {
            // A new line closes everything that was left open (same as the old software).
            buf.push('\n');
            flush(&mut buf, &mut spans, &stack);
            stack.clear();
            i += 1;
            continue;
        }
        if c == '<' {
            if let Some(end) = src[i + 1..].find('>').map(|e| e + i + 1) {
                let inner = &src[i + 1..end];
                if inner.len() <= 24 && !inner.contains('<') {
                    if let Some(tok) = parse_tag(inner) {
                        flush(&mut buf, &mut spans, &stack);
                        match tok {
                            Token::Open(t) => stack.push(t),
                            Token::Close(None) => {
                                stack.pop();
                            }
                            Token::Close(Some(t)) => {
                                if let Some(pos) = stack.iter().rposition(|x| x.same_kind(&t)) {
                                    stack.truncate(pos);
                                }
                            }
                            Token::Br => {
                                buf.push('\n');
                                flush(&mut buf, &mut spans, &stack);
                            }
                            Token::Math => {
                                let rest = &src[end + 1..];
                                let (tex, consumed) = match rest.find("</m>") {
                                    Some(p) => (&rest[..p], p + 4),
                                    None => (rest, rest.len()),
                                };
                                let mut st = style_of(&stack);
                                st.math = true;
                                spans.push(Span { text: tex.to_string(), style: st });
                                i = end + 1 + consumed;
                                continue;
                            }
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        buf.push(c);
        i += c.len_utf8();
        let _ = bytes;
    }
    flush(&mut buf, &mut spans, &stack);
    spans
}

/// Text without tags (for summaries and search).
pub fn plain_text(src: &str) -> String {
    let mut out = String::new();
    for s in parse(src) {
        if s.style.math {
            out.push_str(&crate::math::to_plain(&s.text));
        } else {
            out.push_str(&s.text);
        }
    }
    out
}

/// Replaces `{{n}}` blank markers with a bold "(n)" like the old software.
pub fn with_blank_markers(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(p) = rest.find("{{") {
        out.push_str(&rest[..p]);
        let after = &rest[p + 2..];
        if let Some(q) = after.find("}}") {
            let n = &after[..q];
            if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
                out.push_str(&format!("<b>({n})</b>"));
                rest = &after[q + 2..];
                continue;
            }
        }
        out.push_str("{{");
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Numbers of the `{{n}}` markers in order of appearance.
pub fn blank_numbers(src: &str) -> Vec<usize> {
    let mut v = Vec::new();
    let mut rest = src;
    while let Some(p) = rest.find("{{") {
        let after = &rest[p + 2..];
        if let Some(q) = after.find("}}") {
            if let Ok(n) = after[..q].parse::<usize>() {
                v.push(n);
            }
            rest = &after[q + 2..];
        } else {
            break;
        }
    }
    v
}

// ---------------------------------------------------------------- layout

pub struct TextLook {
    pub size: f32,
    pub color: Color32,
    pub bold: bool,
    pub line_height: Option<f32>,
}

fn font_for(style: &Style, base: f32, force_bold: bool) -> FontId {
    let mut size = base;
    match style.scale {
        1 => size *= 1.25,
        -1 => size *= 0.82,
        _ => {}
    }
    if style.sup || style.sub {
        size *= 0.68;
    }
    let family = if style.code {
        FontFamily::Monospace
    } else if style.bold || force_bold {
        FontFamily::Name("bold".into())
    } else {
        FontFamily::Proportional
    };
    FontId::new(size, family)
}

pub fn text_format(style: &Style, look: &TextLook) -> TextFormat {
    let font_id = font_for(style, look.size, look.bold);
    let mut f = TextFormat {
        font_id,
        color: style.color.unwrap_or(look.color),
        italics: style.italic,
        line_height: look.line_height,
        ..Default::default()
    };
    if style.underline {
        f.underline = Stroke::new(1.0_f32, f.color);
    }
    if style.strike {
        f.strikethrough = Stroke::new(1.0_f32, f.color);
    }
    if style.mark {
        f.background = Color32::from_rgb(255, 240, 140);
    }
    if style.code {
        f.background = Color32::from_rgb(236, 236, 240);
    }
    if style.sup {
        f.valign = egui::Align::TOP;
    } else if style.sub {
        // epaint places a glyph at row_top + ascent + factor * (row_height - line_height):
        // a smaller line height pushes the subscript below the baseline of normal text.
        let base = match style.scale {
            1 => look.size * 1.25,
            -1 => look.size * 0.82,
            _ => look.size,
        };
        f.valign = egui::Align::BOTTOM;
        f.line_height = Some(look.line_height.unwrap_or(base * 1.33) - 0.55 * base).map(|h| h.max(1.0));
    }
    f
}

/// Builds a wrapped layout job for markup text.
pub fn layout_job(src: &str, look: &TextLook, wrap_width: f32, align: egui::Align) -> LayoutJob {
    let mut job = LayoutJob::default();
    append(&mut job, src, look);
    job.wrap.max_width = wrap_width;
    job.halign = align;
    job
}

pub fn append(job: &mut LayoutJob, src: &str, look: &TextLook) {
    for span in parse(src) {
        if span.style.math {
            for (txt, ms) in crate::math::to_inline(&span.text) {
                let mut st = span.style;
                st.math = false;
                st.sup = ms.sup;
                st.sub = ms.sub;
                st.italic = st.italic || ms.italic;
                let mut f = text_format(&st, look);
                if ms.symbol {
                    f.font_id.family = FontFamily::Name("math".into());
                }
                job.append(&txt, 0.0, f);
            }
        } else {
            job.append(&span.text, 0.0, text_format(&span.style, look));
        }
    }
}

// ---------------------------------------------------------------- legacy (Excel) markup

/// Converts one cell of the old Excel format to the new markup.
/// Returns paragraphs as (centered, text). Rules of the old renderer: one paragraph per line,
/// a line starting with "><" is centered, `<h>`/`<l>` = sup/sub, `</>` closes the last tag,
/// open tags end with the line.
pub fn from_legacy(cell: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for raw_line in cell.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        let (centered, body) = match line.strip_prefix("><") {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        out.push((centered, legacy_line(body)));
    }
    out
}

fn legacy_line(line: &str) -> String {
    let mut out = String::new();
    let mut stack: Vec<&'static str> = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap();
        if c == '<' {
            let tags: [(&str, Option<&'static str>, bool); 10] = [
                ("<b>", Some("b"), false),
                ("<i>", Some("i"), false),
                ("<h>", Some("sup"), false),
                ("<l>", Some("sub"), false),
                ("</b>", Some("b"), true),
                ("</i>", Some("i"), true),
                ("</h>", Some("sup"), true),
                ("</l>", Some("sub"), true),
                ("</>", None, true),
                ("<>", None, true),
            ];
            let mut matched = false;
            for (pat, name, close) in tags {
                if rest.starts_with(pat) {
                    matched = true;
                    if close {
                        let idx = match name {
                            Some(n) => stack.iter().rposition(|x| *x == n),
                            None => stack.len().checked_sub(1),
                        };
                        if let Some(idx) = idx {
                            while stack.len() > idx {
                                let t = stack.pop().unwrap();
                                out.push_str(&format!("</{t}>"));
                            }
                        }
                    } else if let Some(n) = name {
                        out.push_str(&format!("<{n}>"));
                        stack.push(n);
                    }
                    i += pat.len();
                    break;
                }
            }
            if matched {
                continue;
            }
            // Typos like "<c<l>j</>" or "1/<2<h>n</>": a stray '<' right before a short token and a tag.
            let tail = &rest[1..];
            if let Some(p) = tail.find('<') {
                let token = &tail[..p];
                let next = &tail[p..];
                if !token.is_empty()
                    && token.chars().count() <= 3
                    && !token.contains(char::is_whitespace)
                    && !token.contains('>')
                    && ["<b>", "<i>", "<h>", "<l>", "</"].iter().any(|t| next.starts_with(t))
                {
                    i += 1;
                    continue;
                }
            }
        }
        out.push(c);
        i += c.len_utf8();
    }
    while let Some(t) = stack.pop() {
        out.push_str(&format!("</{t}>"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic() {
        let s = parse("a<b>b</b>c<sup>2</sup>");
        assert_eq!(s.len(), 4);
        assert!(s[1].style.bold);
        assert!(s[3].style.sup);
    }

    #[test]
    fn legacy_close_last() {
        assert_eq!(legacy_line("2<h>k</> từ"), "2<sup>k</sup> từ");
        assert_eq!(legacy_line("<b>Ma trận sinh:</> x"), "<b>Ma trận sinh:</b> x");
        assert_eq!(legacy_line("<b>Ví dụ:</b>"), "<b>Ví dụ:</b>");
        assert_eq!(legacy_line("<b>chưa đóng"), "<b>chưa đóng</b>");
    }

    #[test]
    fn legacy_typos() {
        assert_eq!(legacy_line("<c<l>j</> = a"), "c<sub>j</sub> = a");
        assert_eq!(legacy_line("1/<2<h>n</> (n)"), "1/2<sup>n</sup> (n)");
        assert_eq!(legacy_line("a < b"), "a < b");
        assert_eq!(legacy_line("x<>y"), "xy");
    }

    #[test]
    fn legacy_center() {
        let p = from_legacy("><<b>I. LÝ THUYẾT</>\nTrong");
        assert_eq!(p[0], (true, "<b>I. LÝ THUYẾT</b>".to_string()));
        assert_eq!(p[1], (false, "Trong".to_string()));
    }

    #[test]
    fn literal_less_than() {
        let s = parse("a < b và <x> c");
        assert_eq!(plain_text("a < b và <x> c"), "a < b và <x> c");
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn blank_markers() {
        assert_eq!(with_blank_markers("x {{1}} y {{2}}"), "x <b>(1)</b> y <b>(2)</b>");
        assert_eq!(blank_numbers("x {{1}} y {{2}}"), vec![1, 2]);
    }

    #[test]
    fn colors() {
        let s = parse("<color=#FF0000>đỏ</color> thường");
        assert_eq!(s[0].style.color, Some(Color32::from_rgb(255, 0, 0)));
        assert_eq!(s[1].style.color, None);
    }
}
