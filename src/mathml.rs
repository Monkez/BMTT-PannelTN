//! MathML (what MathType, Word and web pages put on the clipboard) to the TeX subset of
//! `math.rs`, plus reading formulas from the Windows clipboard.

use quick_xml::events::Event;

#[derive(Debug, Clone)]
enum Node {
    El(El),
    Text(String),
}

#[derive(Debug, Clone, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
}

impl El {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    fn elems(&self) -> Vec<&El> {
        self.children
            .iter()
            .filter_map(|c| match c {
                Node::El(e) => Some(e),
                _ => None,
            })
            .collect()
    }
    fn text(&self) -> String {
        let mut s = String::new();
        for c in &self.children {
            match c {
                Node::Text(t) => s.push_str(t),
                Node::El(e) => s.push_str(&e.text()),
            }
        }
        s.trim().to_string()
    }
    fn find(&self, name: &str) -> Option<&El> {
        if self.name == name {
            return Some(self);
        }
        self.elems().into_iter().find_map(|e| e.find(name))
    }
}

fn local(name: &[u8]) -> String {
    let s = String::from_utf8_lossy(name);
    s.rsplit(':').next().unwrap_or("").to_string()
}

fn unescape(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw).to_string();
    quick_xml::escape::unescape(&s).map(|c| c.to_string()).unwrap_or(s)
}

fn parse_dom(xml: &str) -> Option<El> {
    let mut r = quick_xml::Reader::from_str(xml);
    let mut stack: Vec<El> = vec![El { name: "#root".into(), ..Default::default() }];
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let attrs = e.attributes().flatten().map(|a| (local(a.key.as_ref()), unescape(&a.value))).collect();
                stack.push(El { name: local(e.name().as_ref()), attrs, children: vec![] });
            }
            Ok(Event::Empty(e)) => {
                let attrs = e.attributes().flatten().map(|a| (local(a.key.as_ref()), unescape(&a.value))).collect();
                let el = El { name: local(e.name().as_ref()), attrs, children: vec![] };
                stack.last_mut()?.children.push(Node::El(el));
            }
            Ok(Event::End(_)) => {
                if stack.len() > 1 {
                    let el = stack.pop()?;
                    stack.last_mut()?.children.push(Node::El(el));
                }
            }
            Ok(Event::Text(t)) => {
                let s = unescape(t.as_ref());
                stack.last_mut()?.children.push(Node::Text(s));
            }
            Ok(Event::CData(t)) => {
                let s = String::from_utf8_lossy(t.as_ref()).to_string();
                stack.last_mut()?.children.push(Node::Text(s));
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    while stack.len() > 1 {
        let el = stack.pop()?;
        stack.last_mut()?.children.push(Node::El(el));
    }
    stack.pop()?.find("math").cloned()
}

/// Removes `$…$`, `$$…$$`, `\[…\]`, `\(…\)` around a TeX formula.
pub fn strip_tex_delims(s: &str) -> String {
    let t = s.trim();
    for (a, b) in [("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")] {
        if t.len() > a.len() + b.len() && t.starts_with(a) && t.ends_with(b) {
            return t[a.len()..t.len() - b.len()].trim().to_string();
        }
    }
    t.to_string()
}

/// Converts a MathML document/fragment to TeX. Returns None when there is no `<math>`.
pub fn to_tex(xml: &str) -> Option<String> {
    let root = parse_dom(xml)?;
    // MathType and many editors embed the TeX source: prefer it.
    if let Some(sem) = root.find("semantics") {
        for e in sem.elems() {
            if e.name == "annotation" {
                let enc = e.attr("encoding").unwrap_or("").to_ascii_lowercase();
                if enc.contains("tex") {
                    let t = strip_tex_delims(&e.text());
                    if !t.is_empty() {
                        return Some(t);
                    }
                }
            }
        }
    }
    let t = conv(&root);
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

const FUNCS: [&str; 22] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "log", "ln", "lg", "exp", "max", "min", "lim", "det", "arg", "gcd",
];

fn tex_escape_text(t: &str) -> String {
    t.replace('\\', "\\backslash ").replace('{', "\\{").replace('}', "\\}").replace('%', "\\%").replace('#', "\\#").replace('&', "\\&").replace('_', "\\_")
}

fn mo_tex(t: &str) -> String {
    match t {
        "\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}" | "" => String::new(),
        "−" | "-" => "-".into(),
        "×" => "\\times ".into(),
        "·" | "⋅" => "\\cdot ".into(),
        "±" => "\\pm ".into(),
        "∓" => "\\mp ".into(),
        "≤" => "\\le ".into(),
        "≥" => "\\ge ".into(),
        "≠" => "\\ne ".into(),
        "≈" => "\\approx ".into(),
        "≡" => "\\equiv ".into(),
        "→" => "\\to ".into(),
        "←" => "\\leftarrow ".into(),
        "⇒" => "\\Rightarrow ".into(),
        "⇔" => "\\Leftrightarrow ".into(),
        "∞" => "\\infty ".into(),
        "∑" => "\\sum ".into(),
        "∏" => "\\prod ".into(),
        "∫" => "\\int ".into(),
        "∮" => "\\oint ".into(),
        "⊕" => "\\oplus ".into(),
        "⊗" => "\\otimes ".into(),
        "∈" => "\\in ".into(),
        "∂" => "\\partial ".into(),
        "∇" => "\\nabla ".into(),
        "{" => "\\{".into(),
        "}" => "\\}".into(),
        "%" => "\\%".into(),
        "&" => "\\&".into(),
        "#" => "\\#".into(),
        "…" => "\\ldots ".into(),
        "⋯" => "\\cdots ".into(),
        t => t.to_string(),
    }
}

fn delim(t: &str) -> String {
    match t.trim() {
        "" => ".".into(),
        "{" => "\\{".into(),
        "}" => "\\}".into(),
        "‖" | "∥" => "\\|".into(),
        "〈" | "⟨" => "\\langle".into(),
        "〉" | "⟩" => "\\rangle".into(),
        t => t.to_string(),
    }
}

/// Wraps a converted argument in braces unless it is a single token.
fn arg(s: &str) -> String {
    let t = s.trim();
    if t.chars().count() == 1 || (t.starts_with('\\') && t[1..].chars().all(|c| c.is_ascii_alphabetic())) {
        t.to_string()
    } else {
        format!("{{{t}}}")
    }
}

fn join(e: &El) -> String {
    let kids = e.elems();
    let mut out = String::new();
    let mut i = 0;
    while i < kids.len() {
        // ( mtable ) written by MathType for matrices
        if i + 2 < kids.len() && kids[i].name == "mo" && kids[i + 1].name == "mtable" && kids[i + 2].name == "mo" {
            let (o, c) = (kids[i].text(), kids[i + 2].text());
            let env = match (o.as_str(), c.as_str()) {
                ("(", ")") => Some("pmatrix"),
                ("[", "]") => Some("bmatrix"),
                ("|", "|") => Some("vmatrix"),
                ("{", "}") => Some("Bmatrix"),
                _ => None,
            };
            if let Some(env) = env {
                out.push_str(&table(kids[i + 1], env));
                out.push(' ');
                i += 3;
                continue;
            }
        }
        out.push_str(&conv(kids[i]));
        i += 1;
    }
    out
}

fn table(e: &El, env: &str) -> String {
    let rows: Vec<String> = e
        .elems()
        .into_iter()
        .filter(|r| r.name == "mtr" || r.name == "mlabeledtr")
        .map(|r| r.elems().into_iter().filter(|c| c.name == "mtd").map(|c| join(c).trim().to_string()).collect::<Vec<_>>().join(" & "))
        .collect();
    format!("\\begin{{{env}}} {} \\end{{{env}}}", rows.join(" \\\\ "))
}

fn conv(e: &El) -> String {
    let k = e.elems();
    let c = |i: usize| k.get(i).map(|x| conv(x)).unwrap_or_default();
    match e.name.as_str() {
        "mi" => {
            let t = e.text();
            if t.chars().count() <= 1 {
                if e.attr("mathvariant") == Some("normal") && t.chars().all(|c| c.is_ascii_alphabetic()) {
                    format!("\\mathrm{{{t}}}")
                } else {
                    mo_tex(&t)
                }
            } else if FUNCS.contains(&t.as_str()) {
                format!("\\{t} ")
            } else {
                format!("\\mathrm{{{}}}", tex_escape_text(&t))
            }
        }
        "mn" => e.text(),
        "mo" => mo_tex(&e.text()),
        "mtext" | "ms" => {
            let t = e.text();
            if t.trim().is_empty() {
                "\\ ".into()
            } else {
                format!("\\text{{{}}}", tex_escape_text(&t))
            }
        }
        "mspace" => "\\, ".into(),
        "mphantom" | "annotation" | "annotation-xml" | "none" | "mprescripts" => String::new(),
        "semantics" | "maction" => k.first().map(|x| conv(x)).unwrap_or_default(),
        "mfrac" => {
            let thin = e
                .attr("linethickness")
                .map(|v| v.trim().trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<f32>().map(|x| x == 0.0).unwrap_or(false))
                .unwrap_or(false);
            if thin {
                format!("\\binom{{{}}}{{{}}}", c(0).trim(), c(1).trim())
            } else {
                format!("\\frac{{{}}}{{{}}}", c(0).trim(), c(1).trim())
            }
        }
        "msqrt" => format!("\\sqrt{{{}}}", join(e).trim()),
        "mroot" => format!("\\sqrt[{}]{{{}}}", c(1).trim(), c(0).trim()),
        "msup" => format!("{}^{}", arg(&c(0)), arg(&c(1))),
        "msub" => format!("{}_{}", arg(&c(0)), arg(&c(1))),
        "msubsup" => format!("{}_{}^{}", arg(&c(0)), arg(&c(1)), arg(&c(2))),
        "mover" | "munder" | "munderover" => {
            let base = c(0);
            let script_text = k.get(1).map(|x| x.text()).unwrap_or_default();
            if e.name == "mover" {
                let acc = match script_text.as_str() {
                    "¯" | "‾" | "―" | "_" | "−" | "-" => Some("overline"),
                    "^" | "ˆ" | "̂" => Some("hat"),
                    "→" | "⃗" | "⟶" => Some("vec"),
                    "~" | "˜" | "̃" => Some("tilde"),
                    "˙" | "." | "̇" => Some("dot"),
                    "¨" | "̈" => Some("ddot"),
                    _ => None,
                };
                if let Some(a) = acc {
                    return format!("\\{a}{{{}}}", base.trim());
                }
                return format!("{}^{}", arg(&base), arg(&c(1)));
            }
            if e.name == "munder" {
                if matches!(script_text.as_str(), "_" | "¯" | "‾" | "̲") {
                    return format!("\\underline{{{}}}", base.trim());
                }
                return format!("{}_{}", arg(&base), arg(&c(1)));
            }
            format!("{}_{}^{}", arg(&base), arg(&c(1)), arg(&c(2)))
        }
        "mfenced" => {
            let open = e.attr("open").unwrap_or("(");
            let close = e.attr("close").unwrap_or(")");
            let sep = e.attr("separators").unwrap_or(",").chars().next().map(|c| c.to_string()).unwrap_or_default();
            let inner: Vec<String> = k.iter().map(|x| conv(x).trim().to_string()).collect();
            if k.len() == 1 && k[0].name == "mtable" {
                let env = match (open, close) {
                    ("(", ")") => "pmatrix",
                    ("[", "]") => "bmatrix",
                    ("|", "|") => "vmatrix",
                    ("{", "}") => "Bmatrix",
                    _ => "matrix",
                };
                return table(k[0], env);
            }
            format!("\\left{} {} \\right{}", delim(open), inner.join(&format!("{sep} ")), delim(close))
        }
        "mtable" => table(e, "matrix"),
        "mmultiscripts" => {
            let mut s = arg(&c(0));
            if k.len() >= 3 {
                s.push_str(&format!("_{}^{}", arg(&c(1)), arg(&c(2))));
            }
            s
        }
        _ => join(e),
    }
}

// ---------------------------------------------------------------- clipboard

pub enum ClipFormula {
    Tex(String),
    /// Only a picture of the formula is available.
    Image,
    Nothing,
}

fn decode(bytes: &[u8]) -> String {
    let zeros = bytes.iter().skip(1).step_by(2).take(64).filter(|b| **b == 0).count();
    let s = if bytes.len() > 4 && zeros > 16 {
        let u: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(bytes).to_string()
    };
    s.trim_matches('\0').to_string()
}

/// Looks like TeX: has a backslash command, ^ or _, or TeX delimiters.
pub fn looks_like_tex(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && t.len() < 4000
        && !t.contains('\n')
        && (t.starts_with('$') || t.starts_with("\\[") || t.starts_with("\\(") || t.contains('\\') || t.contains('^') || t.contains("_{"))
}

/// TeX of a formula found in the MathML clipboard formats (MathType, Word), if any.
#[cfg(windows)]
pub fn clipboard_mathml() -> Option<String> {
    use clipboard_win::raw;
    let mut found: Option<String> = None;
    if let Ok(_clip) = clipboard_win::Clipboard::new_attempts(10) {
        for name in ["MathML Presentation", "MathML", "application/mathml+xml", "application/mathml-presentation+xml"] {
            if let Some(f) = raw::register_format(name) {
                if raw::is_format_avail(f.get()) {
                    let mut v = Vec::new();
                    if raw::get_vec(f.get(), &mut v).is_ok() {
                        if let Some(t) = to_tex(&decode(&v)) {
                            found = Some(t);
                            break;
                        }
                    }
                }
            }
        }
    }
    found
}

#[cfg(not(windows))]
pub fn clipboard_mathml() -> Option<String> {
    None
}

/// Reads a formula from the clipboard: MathML formats first (MathType, Word), then text
/// that is MathML or TeX, then reports a picture.
#[cfg(windows)]
pub fn read_clipboard() -> ClipFormula {
    if let Some(t) = clipboard_mathml() {
        return ClipFormula::Tex(t);
    }
    if let Ok(text) = clipboard_win::get_clipboard_string() {
        if text.contains("<math") {
            if let Some(t) = to_tex(&text) {
                return ClipFormula::Tex(t);
            }
        }
        if looks_like_tex(&text) {
            return ClipFormula::Tex(strip_tex_delims(&text));
        }
    }
    if let Ok(mut cb) = arboard::Clipboard::new() {
        if cb.get_image().is_ok() {
            return ClipFormula::Image;
        }
    }
    ClipFormula::Nothing
}

#[cfg(not(windows))]
pub fn read_clipboard() -> ClipFormula {
    ClipFormula::Nothing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mathtype_fraction_and_scripts() {
        let x = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mrow><msub><mi>P</mi><mi>e</mi></msub><mo>=</mo><mfrac><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mn>2</mn></msup></mrow></math>"#;
        assert_eq!(to_tex(x).unwrap(), r"P_e=\frac{1}{2}x^2");
    }

    #[test]
    fn prefers_tex_annotation() {
        let x = r#"<mml:math><mml:semantics><mml:mi>x</mml:mi><mml:annotation encoding="LaTeX">$\alpha+\beta$</mml:annotation></mml:semantics></mml:math>"#;
        assert_eq!(to_tex(x).unwrap(), r"\alpha+\beta");
    }

    #[test]
    fn matrix_and_sqrt() {
        let x = r#"<math><mrow><mi>G</mi><mo>=</mo><mrow><mo>[</mo><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>0</mn></mtd></mtr><mtr><mtd><mn>0</mn></mtd><mtd><mn>1</mn></mtd></mtr></mtable><mo>]</mo></mrow><mo>,</mo><msqrt><mi>x</mi></msqrt><mo>≤</mo><mover><mi>y</mi><mo>¯</mo></mover></mrow></math>"#;
        let t = to_tex(x).unwrap();
        assert!(t.contains(r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}"), "{t}");
        assert!(t.contains(r"\sqrt{x}"));
        assert!(t.contains(r"\le"));
        assert!(t.contains(r"\overline{y}"));
    }

    #[test]
    fn sum_with_limits_and_functions() {
        let x = r#"<math><munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mi>sin</mi><mo>&#x2061;</mo><mi>x</mi></math>"#;
        let t = to_tex(x).unwrap();
        assert!(t.starts_with(r"\sum_{i=1}^n"), "{t}");
        assert!(t.contains(r"\sin x"), "{t}");
    }

    #[test]
    fn tex_delims() {
        assert_eq!(strip_tex_delims(r"\[ x^2 \]"), "x^2");
        assert_eq!(strip_tex_delims("$a$"), "a");
        assert!(looks_like_tex(r"\frac{a}{b}"));
        assert!(!looks_like_tex("hello world"));
    }
}
