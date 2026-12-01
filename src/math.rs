//! A small TeX subset for formulas: enough for signal processing and coding theory.
//!
//! Supported: letters/digits/operators, `^` `_`, `{}` groups, `\frac{}{}`, `\sqrt[n]{}`,
//! `\left( … \right)` (also `[ ] \{ \} | \| \langle \rangle .`), `\begin{bmatrix|pmatrix|vmatrix|matrix|cases}`,
//! `\overline \bar \hat \vec \tilde \dot \underline`, `\text{}` `\mathrm{}` `\mathbf{}`, Greek letters,
//! common operators/relations/arrows, big operators `\sum \prod \int` with limits, functions
//! (`\sin \cos \log …`) and spaces (`\, \; \quad \qquad`).

use eframe::egui::{self, Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::sync::Arc;

// ---------------------------------------------------------------- parsing

#[derive(Clone, Copy, Debug, PartialEq)]
enum Class {
    Ord,
    Var,
    Bin,
    Rel,
    Punct,
    Open,
    Close,
}

#[derive(Clone, Debug)]
enum Node {
    Atom(String, Class),
    Func(String),
    Text(String, bool),
    Group(Vec<Node>),
    Frac(Box<Node>, Box<Node>, bool),
    Sqrt(Box<Node>, Option<Box<Node>>),
    Scripts { base: Box<Node>, sup: Option<Box<Node>>, sub: Option<Box<Node>> },
    BigOp(String, bool),
    Accent(Accent, Box<Node>),
    Delim(String, Box<Node>, String),
    Matrix(Vec<Vec<Node>>, String, String, bool),
    Space(f32),
}

#[derive(Clone, Copy, Debug)]
enum Accent {
    Overline,
    Underline,
    Hat,
    Tilde,
    Vec,
    Dot,
    DDot,
}

fn symbol(name: &str) -> Option<(&'static str, Class)> {
    use Class::*;
    let s = match name {
        "alpha" => ("α", Var),
        "beta" => ("β", Var),
        "gamma" => ("γ", Var),
        "delta" => ("δ", Var),
        "epsilon" => ("ϵ", Var),
        "varepsilon" => ("ε", Var),
        "zeta" => ("ζ", Var),
        "eta" => ("η", Var),
        "theta" => ("θ", Var),
        "vartheta" => ("ϑ", Var),
        "iota" => ("ι", Var),
        "kappa" => ("κ", Var),
        "lambda" => ("λ", Var),
        "mu" => ("μ", Var),
        "nu" => ("ν", Var),
        "xi" => ("ξ", Var),
        "pi" => ("π", Var),
        "rho" => ("ρ", Var),
        "sigma" => ("σ", Var),
        "tau" => ("τ", Var),
        "upsilon" => ("υ", Var),
        "phi" => ("ϕ", Var),
        "varphi" => ("φ", Var),
        "chi" => ("χ", Var),
        "psi" => ("ψ", Var),
        "omega" => ("ω", Var),
        "Gamma" => ("Γ", Ord),
        "Delta" => ("Δ", Ord),
        "Theta" => ("Θ", Ord),
        "Lambda" => ("Λ", Ord),
        "Xi" => ("Ξ", Ord),
        "Pi" => ("Π", Ord),
        "Sigma" => ("Σ", Ord),
        "Phi" => ("Φ", Ord),
        "Psi" => ("Ψ", Ord),
        "Omega" => ("Ω", Ord),
        "cdot" => ("⋅", Bin),
        "times" => ("×", Bin),
        "div" => ("÷", Bin),
        "pm" => ("±", Bin),
        "mp" => ("∓", Bin),
        "oplus" => ("⊕", Bin),
        "otimes" => ("⊗", Bin),
        "ast" => ("∗", Bin),
        "star" => ("⋆", Bin),
        "circ" => ("∘", Bin),
        "bullet" => ("∙", Bin),
        "cup" => ("∪", Bin),
        "cap" => ("∩", Bin),
        "wedge" | "land" => ("∧", Bin),
        "vee" | "lor" => ("∨", Bin),
        "setminus" => ("∖", Bin),
        "le" | "leq" => ("≤", Rel),
        "ge" | "geq" => ("≥", Rel),
        "ne" | "neq" => ("≠", Rel),
        "approx" => ("≈", Rel),
        "equiv" => ("≡", Rel),
        "sim" => ("∼", Rel),
        "simeq" => ("≃", Rel),
        "cong" => ("≅", Rel),
        "propto" => ("∝", Rel),
        "ll" => ("≪", Rel),
        "gg" => ("≫", Rel),
        "in" => ("∈", Rel),
        "notin" => ("∉", Rel),
        "ni" => ("∋", Rel),
        "subset" => ("⊂", Rel),
        "supset" => ("⊃", Rel),
        "subseteq" => ("⊆", Rel),
        "supseteq" => ("⊇", Rel),
        "perp" => ("⊥", Rel),
        "parallel" => ("∥", Rel),
        "mid" => ("∣", Rel),
        "to" | "rightarrow" => ("→", Rel),
        "leftarrow" | "gets" => ("←", Rel),
        "leftrightarrow" => ("↔", Rel),
        "Rightarrow" | "implies" => ("⇒", Rel),
        "Leftarrow" => ("⇐", Rel),
        "Leftrightarrow" | "iff" => ("⇔", Rel),
        "mapsto" => ("↦", Rel),
        "uparrow" => ("↑", Rel),
        "downarrow" => ("↓", Rel),
        "infty" => ("∞", Ord),
        "partial" => ("∂", Ord),
        "nabla" => ("∇", Ord),
        "forall" => ("∀", Ord),
        "exists" => ("∃", Ord),
        "emptyset" | "varnothing" => ("∅", Ord),
        "angle" => ("∠", Ord),
        "degree" => ("°", Ord),
        "prime" => ("′", Ord),
        "hbar" => ("ℏ", Var),
        "ell" => ("ℓ", Var),
        "Re" => ("ℜ", Ord),
        "Im" => ("ℑ", Ord),
        "ldots" | "dots" => ("…", Ord),
        "cdots" => ("⋯", Ord),
        "vdots" => ("⋮", Ord),
        "ddots" => ("⋱", Ord),
        "lbrace" | "{" => ("{", Open),
        "rbrace" | "}" => ("}", Close),
        "langle" => ("⟨", Open),
        "rangle" => ("⟩", Close),
        "lfloor" => ("⌊", Open),
        "rfloor" => ("⌋", Close),
        "lceil" => ("⌈", Open),
        "rceil" => ("⌉", Close),
        "|" => ("‖", Ord),
        "%" => ("%", Ord),
        "#" => ("#", Ord),
        "&" => ("&", Ord),
        "_" => ("_", Ord),
        "$" => ("$", Ord),
        "neg" | "lnot" => ("¬", Ord),
        _ => return None,
    };
    Some(s)
}

fn big_op(name: &str) -> Option<&'static str> {
    Some(match name {
        "sum" => "∑",
        "prod" => "∏",
        "coprod" => "∐",
        "int" => "∫",
        "iint" => "∬",
        "oint" => "∮",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
        "bigoplus" => "⨁",
        _ => return None,
    })
}

const FUNCS: [&str; 30] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "log", "ln", "lg",
    "exp", "max", "min", "sup", "inf", "lim", "arg", "det", "deg", "dim", "gcd", "mod", "Pr", "sgn", "rect",
];

struct Parser<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.s[self.i..].chars().next()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += c.len_utf8();
        Some(c)
    }
    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.bump();
        }
    }
    fn command_name(&mut self) -> String {
        // after the backslash
        let mut name = String::new();
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => {
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphabetic() {
                        name.push(c);
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
            Some(c) => {
                name.push(c);
                self.bump();
            }
            None => {}
        }
        name
    }
    fn raw_group(&mut self) -> String {
        self.skip_ws();
        if self.peek() != Some('{') {
            return self.bump().map(|c| c.to_string()).unwrap_or_default();
        }
        self.bump();
        let mut depth = 1;
        let start = self.i;
        while let Some(c) = self.bump() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return self.s[start..self.i - 1].to_string();
                    }
                }
                _ => {}
            }
        }
        self.s[start..].to_string()
    }
    /// One argument: a `{group}` or a single token.
    fn arg(&mut self) -> Node {
        self.skip_ws();
        match self.peek() {
            Some('{') => {
                self.bump();
                Node::Group(self.list(&['}']))
            }
            Some(_) => self.atom().unwrap_or(Node::Group(vec![])),
            None => Node::Group(vec![]),
        }
    }
    fn delim_token(&mut self) -> String {
        self.skip_ws();
        match self.bump() {
            Some('\\') => {
                let n = self.command_name();
                match n.as_str() {
                    "{" | "lbrace" => "{".into(),
                    "}" | "rbrace" => "}".into(),
                    "langle" => "⟨".into(),
                    "rangle" => "⟩".into(),
                    "|" => "‖".into(),
                    "lfloor" => "⌊".into(),
                    "rfloor" => "⌋".into(),
                    "lceil" => "⌈".into(),
                    "rceil" => "⌉".into(),
                    _ => ".".into(),
                }
            }
            Some(c) => c.to_string(),
            None => ".".into(),
        }
    }
    /// Parses until one of `stops` (consumed) or the end.
    fn list(&mut self, stops: &[char]) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        loop {
            self.skip_ws();
            let Some(c) = self.peek() else { break };
            if stops.contains(&c) {
                self.bump();
                break;
            }
            if c == '\\' && self.s[self.i..].starts_with("\\right") && stops.contains(&'\u{1}') {
                break;
            }
            if c == '\\' && (self.s[self.i..].starts_with("\\end") || self.s[self.i..].starts_with("\\\\")) && stops.contains(&'\u{2}') {
                break;
            }
            if c == '&' && stops.contains(&'\u{2}') {
                break;
            }
            if c == '^' || c == '_' {
                self.bump();
                let script = self.arg();
                let base = out.pop().unwrap_or(Node::Group(vec![]));
                let node = match base {
                    Node::Scripts { base, mut sup, mut sub } => {
                        if c == '^' {
                            sup = Some(Box::new(script));
                        } else {
                            sub = Some(Box::new(script));
                        }
                        Node::Scripts { base, sup, sub }
                    }
                    b => {
                        let (sup, sub) = if c == '^' { (Some(Box::new(script)), None) } else { (None, Some(Box::new(script))) };
                        Node::Scripts { base: Box::new(b), sup, sub }
                    }
                };
                out.push(node);
                continue;
            }
            if c == '\'' {
                self.bump();
                let base = out.pop().unwrap_or(Node::Group(vec![]));
                out.push(Node::Scripts { base: Box::new(base), sup: Some(Box::new(Node::Atom("′".into(), Class::Ord))), sub: None });
                continue;
            }
            match self.atom() {
                Some(n) => out.push(n),
                None => {
                    self.bump();
                }
            }
        }
        out
    }
    fn atom(&mut self) -> Option<Node> {
        let c = self.peek()?;
        match c {
            '{' => {
                self.bump();
                Some(Node::Group(self.list(&['}'])))
            }
            '}' => None,
            '\\' => {
                self.bump();
                let name = self.command_name();
                Some(self.command(&name))
            }
            _ => {
                self.bump();
                let class = match c {
                    'a'..='z' | 'A'..='Z' => Class::Var,
                    '+' | '-' | '*' | '/' if c != '/' => Class::Bin,
                    '=' | '<' | '>' | ':' => Class::Rel,
                    ',' | ';' => Class::Punct,
                    '(' | '[' => Class::Open,
                    ')' | ']' => Class::Close,
                    '×' | '·' | '⋅' | '±' | '∓' | '⊕' | '⊗' | '−' | '∙' | '÷' => Class::Bin,
                    '≤' | '≥' | '≠' | '≈' | '≡' | '→' | '←' | '⇒' | '⇔' | '∈' | '∝' | '∼' | '↔' | '≪' | '≫' => Class::Rel,
                    _ => Class::Ord,
                };
                let t = match c {
                    '-' => "−".to_string(),
                    '*' => "∗".to_string(),
                    _ => c.to_string(),
                };
                Some(Node::Atom(t, class))
            }
        }
    }
    fn command(&mut self, name: &str) -> Node {
        match name {
            "frac" | "dfrac" | "tfrac" => {
                let a = self.arg();
                let b = self.arg();
                Node::Frac(Box::new(a), Box::new(b), true)
            }
            "binom" | "dbinom" | "tbinom" => {
                let a = self.arg();
                let b = self.arg();
                Node::Delim("(".into(), Box::new(Node::Frac(Box::new(a), Box::new(b), false)), ")".into())
            }
            "sqrt" => {
                self.skip_ws();
                let index = if self.peek() == Some('[') {
                    self.bump();
                    Some(Box::new(Node::Group(self.list(&[']']))))
                } else {
                    None
                };
                let body = self.arg();
                Node::Sqrt(Box::new(body), index)
            }
            "left" => {
                let l = self.delim_token();
                let body = self.list(&['\u{1}']);
                let r = if self.s[self.i..].starts_with("\\right") {
                    self.i += "\\right".len();
                    self.delim_token()
                } else {
                    ".".into()
                };
                Node::Delim(l, Box::new(Node::Group(body)), r)
            }
            "right" => Node::Group(vec![]),
            "begin" => {
                let env = self.raw_group();
                let (l, r, left_align) = match env.as_str() {
                    "bmatrix" => ("[", "]", false),
                    "pmatrix" => ("(", ")", false),
                    "vmatrix" => ("|", "|", false),
                    "Vmatrix" => ("‖", "‖", false),
                    "Bmatrix" => ("{", "}", false),
                    "cases" => ("{", ".", true),
                    _ => (".", ".", false),
                };
                let mut rows: Vec<Vec<Node>> = vec![vec![]];
                loop {
                    let cell = self.list(&['\u{2}']);
                    rows.last_mut().unwrap().push(Node::Group(cell));
                    let rest = &self.s[self.i..];
                    if rest.starts_with('&') {
                        self.bump();
                    } else if rest.starts_with("\\\\") {
                        self.i += 2;
                        rows.push(vec![]);
                    } else if rest.starts_with("\\end") {
                        self.i += 4;
                        let _ = self.raw_group();
                        break;
                    } else {
                        break;
                    }
                }
                if rows.last().map(|r| r.iter().all(|c| matches!(c, Node::Group(v) if v.is_empty()))).unwrap_or(false)
                    && rows.len() > 1
                {
                    rows.pop();
                }
                Node::Matrix(rows, l.into(), r.into(), left_align)
            }
            "text" | "mathrm" | "textrm" | "operatorname" | "mbox" => Node::Text(self.raw_group(), false),
            "mathbf" | "textbf" | "boldsymbol" => Node::Text(self.raw_group(), true),
            "mathit" | "textit" => {
                let g = self.raw_group();
                Node::Group(g.chars().map(|c| Node::Atom(c.to_string(), Class::Var)).collect())
            }
            "overline" | "bar" => Node::Accent(Accent::Overline, Box::new(self.arg())),
            "underline" => Node::Accent(Accent::Underline, Box::new(self.arg())),
            "hat" | "widehat" => Node::Accent(Accent::Hat, Box::new(self.arg())),
            "tilde" | "widetilde" => Node::Accent(Accent::Tilde, Box::new(self.arg())),
            "vec" | "overrightarrow" => Node::Accent(Accent::Vec, Box::new(self.arg())),
            "dot" => Node::Accent(Accent::Dot, Box::new(self.arg())),
            "ddot" => Node::Accent(Accent::DDot, Box::new(self.arg())),
            "," | "thinspace" => Node::Space(0.17),
            ":" | ">" | "medspace" => Node::Space(0.22),
            ";" | "thickspace" => Node::Space(0.28),
            "!" => Node::Space(-0.17),
            " " => Node::Space(0.25),
            "quad" => Node::Space(1.0),
            "qquad" => Node::Space(2.0),
            "limits" | "nolimits" | "displaystyle" | "textstyle" => Node::Group(vec![]),
            _ => {
                if let Some(op) = big_op(name) {
                    return Node::BigOp(op.into(), !name.contains("int"));
                }
                if FUNCS.contains(&name) {
                    return Node::Func(name.into());
                }
                if let Some((s, class)) = symbol(name) {
                    return Node::Atom(s.into(), class);
                }
                Node::Text(format!("\\{name}"), false)
            }
        }
    }
}

fn parse(tex: &str) -> Node {
    let mut p = Parser { s: tex, i: 0 };
    let mut all = Vec::new();
    while p.i < tex.len() {
        let mut part = p.list(&['}']);
        all.append(&mut part);
    }
    Node::Group(all)
}

// ---------------------------------------------------------------- plain / inline forms

/// Readable text of a formula (summaries, tooltips).
pub fn to_plain(tex: &str) -> String {
    to_inline(tex).into_iter().map(|(t, _)| t).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InlineStyle {
    pub sup: bool,
    pub sub: bool,
    pub italic: bool,
    pub symbol: bool,
}

/// Flattens a formula to styled runs for use inside a line of text.
pub fn to_inline(tex: &str) -> Vec<(String, InlineStyle)> {
    let mut out: Vec<(String, InlineStyle)> = Vec::new();
    flatten(&parse(tex), InlineStyle::default(), &mut out);
    // merge runs with equal style
    let mut merged: Vec<(String, InlineStyle)> = Vec::new();
    for (t, s) in out {
        match merged.last_mut() {
            Some((lt, ls)) if *ls == s => lt.push_str(&t),
            _ => merged.push((t, s)),
        }
    }
    merged
}

fn needs_parens(n: &Node) -> bool {
    match n {
        Node::Group(v) => v.len() > 1,
        Node::Frac(_, _, true) => true,
        _ => false,
    }
}

fn flatten(n: &Node, st: InlineStyle, out: &mut Vec<(String, InlineStyle)>) {
    match n {
        Node::Atom(t, class) => {
            let mut s = st;
            s.italic = *class == Class::Var && t.chars().all(|c| c.is_ascii_alphabetic());
            let t = match class {
                Class::Bin | Class::Rel if !(st.sup || st.sub) => format!(" {t} "),
                Class::Punct => format!("{t} "),
                _ => t.clone(),
            };
            out.push((t, s));
        }
        Node::Func(f) => out.push((f.clone(), st)),
        Node::Text(t, _) => out.push((t.clone(), st)),
        Node::Group(v) => v.iter().for_each(|x| flatten(x, st, out)),
        Node::Frac(a, b, false) => {
            out.push(("C".into(), st));
            let mut x = st;
            x.sub = true;
            flatten(a, x, out);
            let mut y = st;
            y.sup = true;
            flatten(b, y, out);
        }
        Node::Frac(a, b, true) => {
            let pa = needs_parens(a);
            let pb = needs_parens(b);
            if pa {
                out.push(("(".into(), st));
            }
            flatten(a, st, out);
            if pa {
                out.push((")".into(), st));
            }
            out.push(("/".into(), st));
            if pb {
                out.push(("(".into(), st));
            }
            flatten(b, st, out);
            if pb {
                out.push((")".into(), st));
            }
        }
        Node::Sqrt(b, idx) => {
            if let Some(i) = idx {
                let mut s = st;
                s.sup = true;
                flatten(i, s, out);
            }
            out.push(("√(".into(), st));
            flatten(b, st, out);
            out.push((")".into(), st));
        }
        Node::Scripts { base, sup, sub } => {
            flatten(base, st, out);
            if let Some(s) = sub {
                let mut x = st;
                x.sub = true;
                x.sup = false;
                flatten(s, x, out);
            }
            if let Some(s) = sup {
                let mut x = st;
                x.sup = true;
                x.sub = false;
                flatten(s, x, out);
            }
        }
        Node::BigOp(op, _) => out.push((op.clone(), st)),
        Node::Accent(a, b) => {
            flatten(b, st, out);
            let mark = match a {
                Accent::Overline => "\u{0305}",
                Accent::Underline => "\u{0332}",
                Accent::Hat => "\u{0302}",
                Accent::Tilde => "\u{0303}",
                Accent::Vec => "\u{20D7}",
                Accent::Dot => "\u{0307}",
                Accent::DDot => "\u{0308}",
            };
            if let Some(last) = out.last_mut() {
                last.0.push_str(mark);
            }
        }
        Node::Delim(_, b, _) if matches!(b.as_ref(), Node::Frac(_, _, false)) => flatten(b, st, out),
        Node::Delim(l, b, r) => {
            if l != "." {
                out.push((l.clone(), st));
            }
            flatten(b, st, out);
            if r != "." {
                out.push((r.clone(), st));
            }
        }
        Node::Matrix(rows, l, r, _) => {
            if l != "." {
                out.push((l.clone(), st));
            }
            for (k, row) in rows.iter().enumerate() {
                if k > 0 {
                    out.push(("; ".into(), st));
                }
                for (j, c) in row.iter().enumerate() {
                    if j > 0 {
                        out.push((" ".into(), st));
                    }
                    flatten(c, st, out);
                }
            }
            if r != "." {
                out.push((r.clone(), st));
            }
        }
        Node::Space(w) => {
            if *w > 0.0 {
                out.push((" ".into(), st));
            }
        }
    }
}

// ---------------------------------------------------------------- layout

enum Item {
    Text { pos: Vec2, galley: Arc<Galley> },
    Rule(Rect),
    Path(Vec<Vec2>, f32),
}

/// A laid-out box. Coordinates are relative to the box's baseline origin (y grows downward).
pub struct MBox {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    items: Vec<Item>,
    italic: bool,
}

impl MBox {
    fn empty() -> Self {
        MBox { w: 0.0, asc: 0.0, desc: 0.0, items: vec![], italic: false }
    }
    fn place(&mut self, other: MBox, dx: f32, dy: f32) {
        for it in other.items {
            self.items.push(match it {
                Item::Text { pos, galley } => Item::Text { pos: pos + Vec2::new(dx, dy), galley },
                Item::Rule(r) => Item::Rule(r.translate(Vec2::new(dx, dy))),
                Item::Path(p, w) => Item::Path(p.into_iter().map(|v| v + Vec2::new(dx, dy)).collect(), w),
            });
        }
    }
    pub fn height(&self) -> f32 {
        self.asc + self.desc
    }
}

pub struct MathCtx<'a> {
    pub fonts: &'a egui::text::Fonts,
    pub color: Color32,
}

const AXIS: f32 = 0.27;

fn italic_letter(c: char) -> char {
    match c {
        'h' => 'ℎ',
        'a'..='z' => char::from_u32(0x1D44E + (c as u32 - 'a' as u32)).unwrap_or(c),
        'A'..='Z' => char::from_u32(0x1D434 + (c as u32 - 'A' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn text_box(cx: &MathCtx, text: &str, size: f32, family: FontFamily) -> MBox {
    let galley = cx.fonts.layout_no_wrap(text.to_string(), FontId::new(size, family), cx.color);
    let mut base = None;
    let mut top = f32::MAX;
    let mut bottom = f32::MIN;
    for row in &galley.rows {
        for g in &row.glyphs {
            let b = row.rect.min.y + g.pos.y;
            if base.is_none() {
                base = Some(b);
            }
            if g.uv_rect.size.y > 0.0 {
                let t = row.rect.min.y + g.pos.y + g.uv_rect.offset.y;
                top = top.min(t);
                bottom = bottom.max(t + g.uv_rect.size.y);
            }
        }
    }
    let base = base.unwrap_or(size * 0.8);
    let (asc, desc) = if top <= bottom { (base - top, bottom - base) } else { (size * 0.5, 0.0) };
    let asc = asc.max(size * 0.52);
    let desc = desc.max(size * 0.02);
    let w = galley.rect.width();
    MBox { w, asc, desc, items: vec![Item::Text { pos: Vec2::new(0.0, -base), galley }], italic: false }
}

fn hspace(w: f32) -> MBox {
    MBox { w, ..MBox::empty() }
}

fn class_of(n: &Node) -> Class {
    match n {
        Node::Atom(_, c) => *c,
        Node::Scripts { base, .. } => class_of(base),
        Node::BigOp(..) => Class::Ord,
        _ => Class::Ord,
    }
}

fn row(cx: &MathCtx, nodes: &[Node], size: f32, script: bool) -> MBox {
    let mut b = MBox::empty();
    let mut prev: Option<Class> = None;
    for (k, n) in nodes.iter().enumerate() {
        let mut class = class_of(n);
        // unary minus/plus at the start or after an operator/open
        if class == Class::Bin && matches!(prev, None | Some(Class::Bin) | Some(Class::Rel) | Some(Class::Open) | Some(Class::Punct)) {
            class = Class::Ord;
        }
        if class == Class::Bin && k + 1 == nodes.len() {
            class = Class::Ord;
        }
        let gap = if script {
            0.0
        } else {
            match (prev, class) {
                (Some(_), Class::Bin) | (Some(Class::Bin), _) => 0.22 * size,
                (Some(_), Class::Rel) | (Some(Class::Rel), _) => 0.28 * size,
                (Some(Class::Punct), _) => 0.17 * size,
                _ => 0.0,
            }
        };
        if let Node::Func(_) = n {
            if prev.is_some() && prev != Some(Class::Open) {
                b.w += 0.17 * size;
            }
        }
        b.w += gap;
        let child = layout(cx, n, size, script);
        let dx = b.w;
        b.asc = b.asc.max(child.asc);
        b.desc = b.desc.max(child.desc);
        b.w += child.w;
        b.italic = child.italic;
        b.place(child, dx, 0.0);
        if let Node::Func(_) = n {
            if k + 1 < nodes.len() && !matches!(nodes[k + 1], Node::Delim(..) | Node::Atom(_, Class::Open)) {
                b.w += 0.17 * size;
            }
        }
        prev = Some(class);
    }
    if b.asc == 0.0 && b.desc == 0.0 {
        b.asc = size * 0.5;
    }
    b
}

fn layout(cx: &MathCtx, n: &Node, size: f32, script: bool) -> MBox {
    let math = FontFamily::Name("math".into());
    match n {
        Node::Atom(t, class) => {
            let text: String = if *class == Class::Var { t.chars().map(italic_letter).collect() } else { t.clone() };
            let mut b = text_box(cx, &text, size, math);
            b.italic = *class == Class::Var;
            b
        }
        Node::Func(f) => text_box(cx, f, size, math),
        Node::Text(t, bold) => {
            let fam = if *bold { FontFamily::Name("bold".into()) } else { FontFamily::Proportional };
            text_box(cx, t, size * 0.95, fam)
        }
        Node::Space(w) => hspace(w * size),
        Node::Group(v) => row(cx, v, size, script),
        Node::Frac(a, c, bar) => {
            let s2 = (size * 0.86).max(9.0);
            let num = layout(cx, a, s2, script);
            let den = layout(cx, c, s2, script);
            let th = (size * 0.055).max(1.0);
            let pad = size * 0.12;
            let w = num.w.max(den.w) + 2.0 * pad;
            let axis = -AXIS * size;
            let gap = size * 0.14;
            let mut b = MBox::empty();
            b.w = w;
            let num_base = axis - th / 2.0 - gap - num.desc;
            let den_base = axis + th / 2.0 + gap + den.asc;
            b.asc = -(num_base - num.asc);
            b.desc = den_base + den.desc;
            let (nw, dw) = (num.w, den.w);
            b.place(num, (w - nw) / 2.0, num_base);
            b.place(den, (w - dw) / 2.0, den_base);
            if *bar {
                b.items.push(Item::Rule(Rect::from_min_size(egui::pos2(pad * 0.5, axis - th / 2.0), Vec2::new(w - pad, th))));
            }
            b.w += size * 0.08;
            b
        }
        Node::Sqrt(body, idx) => {
            let inner = layout(cx, body, size, script);
            let th = (size * 0.055).max(1.0);
            let gap = size * 0.12;
            let top = -(inner.asc + gap + th);
            let bottom = inner.desc + size * 0.05;
            let sign_w = size * 0.55;
            let mut b = MBox::empty();
            let mut x0 = 0.0;
            if let Some(i) = idx {
                let ib = layout(cx, i, size * 0.55, true);
                let iw = ib.w;
                let lift = top * 0.55;
                b.place(ib, 0.0, lift);
                x0 = (iw - sign_w * 0.45).max(0.0);
            }
            let h = bottom - top;
            let pts = vec![
                Vec2::new(x0, bottom - h * 0.42),
                Vec2::new(x0 + sign_w * 0.22, bottom - h * 0.5),
                Vec2::new(x0 + sign_w * 0.55, bottom),
                Vec2::new(x0 + sign_w, top + th / 2.0),
                Vec2::new(x0 + sign_w + inner.w + size * 0.08, top + th / 2.0),
            ];
            b.items.push(Item::Path(pts, th));
            let iw = inner.w;
            b.place(inner, x0 + sign_w + size * 0.04, 0.0);
            b.w = x0 + sign_w + iw + size * 0.14;
            b.asc = -top + th;
            b.desc = bottom;
            b
        }
        Node::Scripts { base, sup, sub } => {
            if let Node::BigOp(op, true) = base.as_ref() {
                return big_op_box(cx, op, sup.as_deref(), sub.as_deref(), size, true);
            }
            if let Node::BigOp(op, false) = base.as_ref() {
                return big_op_box(cx, op, sup.as_deref(), sub.as_deref(), size, false);
            }
            let bb = layout(cx, base, size, script);
            let s2 = (size * 0.7).max(8.0);
            let italic_corr = if bb.italic { size * 0.06 } else { 0.0 };
            let mut b = MBox::empty();
            let bw = bb.w;
            b.asc = bb.asc;
            b.desc = bb.desc;
            b.place(bb, 0.0, 0.0);
            let mut w = bw;
            let sup_b = sup.as_ref().map(|s| layout(cx, s, s2, true));
            let sub_b = sub.as_ref().map(|s| layout(cx, s, s2, true));
            let mut sup_shift = (b.asc - s2 * 0.3).max(size * 0.42);
            let mut sub_shift = (b.desc + s2 * 0.15).max(size * 0.2);
            if let (Some(p), Some(q)) = (&sup_b, &sub_b) {
                let gap = (sup_shift - p.desc) - (q.asc - sub_shift);
                if gap < size * 0.15 {
                    let fix = (size * 0.15 - gap) / 2.0;
                    sup_shift += fix;
                    sub_shift += fix;
                }
            }
            if let Some(q) = sub_b {
                b.desc = b.desc.max(sub_shift + q.desc);
                w = w.max(bw + q.w);
                b.place(q, bw, sub_shift);
            }
            if let Some(p) = sup_b {
                b.asc = b.asc.max(sup_shift + p.asc);
                w = w.max(bw + italic_corr + p.w);
                b.place(p, bw + italic_corr, -sup_shift);
            }
            b.w = w + size * 0.03;
            b
        }
        Node::BigOp(op, limits) => big_op_box(cx, op, None, None, size, *limits),
        Node::Accent(kind, body) => {
            let inner = layout(cx, body, size, script);
            let th = (size * 0.05).max(1.0);
            let mut b = MBox::empty();
            b.w = inner.w;
            b.asc = inner.asc;
            b.desc = inner.desc;
            let w = inner.w;
            let top = -inner.asc - size * 0.08;
            let shift = if inner.italic { size * 0.08 } else { 0.0 };
            b.place(inner, 0.0, 0.0);
            match kind {
                Accent::Overline => {
                    b.items.push(Item::Rule(Rect::from_min_size(egui::pos2(0.0, top - th), Vec2::new(w, th))));
                    b.asc += size * 0.08 + th;
                }
                Accent::Underline => {
                    let y = b.desc + size * 0.06;
                    b.items.push(Item::Rule(Rect::from_min_size(egui::pos2(0.0, y), Vec2::new(w, th))));
                    b.desc = y + th;
                }
                Accent::Vec => {
                    let y = top - size * 0.08;
                    let (x0, x1) = (shift, w + shift);
                    b.items.push(Item::Path(vec![Vec2::new(x0, y), Vec2::new(x1, y)], th));
                    b.items.push(Item::Path(
                        vec![Vec2::new(x1 - size * 0.16, y - size * 0.1), Vec2::new(x1, y), Vec2::new(x1 - size * 0.16, y + size * 0.1)],
                        th,
                    ));
                    b.asc += size * 0.28;
                }
                Accent::Hat => {
                    let y = top - size * 0.02;
                    let cx0 = w / 2.0 + shift;
                    let hw = (w * 0.45).clamp(size * 0.2, size * 0.6);
                    b.items.push(Item::Path(
                        vec![Vec2::new(cx0 - hw, y), Vec2::new(cx0, y - size * 0.16), Vec2::new(cx0 + hw, y)],
                        th,
                    ));
                    b.asc += size * 0.22;
                }
                Accent::Tilde => {
                    let y = top - size * 0.08;
                    let cx0 = w / 2.0 + shift;
                    let hw = (w * 0.45).clamp(size * 0.2, size * 0.6);
                    let pts: Vec<Vec2> = (0..=12)
                        .map(|k| {
                            let t = k as f32 / 12.0;
                            Vec2::new(cx0 - hw + 2.0 * hw * t, y - (t * std::f32::consts::TAU).sin() * size * 0.06)
                        })
                        .collect();
                    b.items.push(Item::Path(pts, th));
                    b.asc += size * 0.22;
                }
                Accent::Dot | Accent::DDot => {
                    let y = top - size * 0.06;
                    let cx0 = w / 2.0 + shift;
                    let r = size * 0.05;
                    let xs: Vec<f32> = if matches!(kind, Accent::Dot) { vec![cx0] } else { vec![cx0 - size * 0.12, cx0 + size * 0.12] };
                    for x in xs {
                        b.items.push(Item::Rule(Rect::from_center_size(egui::pos2(x, y), Vec2::splat(2.0 * r))));
                    }
                    b.asc += size * 0.16;
                }
            }
            b
        }
        Node::Delim(l, body, r) => {
            let inner = layout(cx, body, size, script);
            wrap_delims(inner, l, r, size)
        }
        Node::Matrix(rows, l, r, left_align) => {
            let cells: Vec<Vec<MBox>> = rows.iter().map(|row| row.iter().map(|c| layout(cx, c, size, script)).collect()).collect();
            let ncols = cells.iter().map(|r| r.len()).max().unwrap_or(0);
            let mut col_w = vec![0.0f32; ncols];
            for row in &cells {
                for (j, c) in row.iter().enumerate() {
                    col_w[j] = col_w[j].max(c.w);
                }
            }
            let row_gap = size * 0.32;
            let col_gap = size * 0.9;
            let heights: Vec<(f32, f32)> = cells
                .iter()
                .map(|row| {
                    let a = row.iter().map(|c| c.asc).fold(size * 0.7, f32::max);
                    let d = row.iter().map(|c| c.desc).fold(size * 0.25, f32::max);
                    (a, d)
                })
                .collect();
            let total_h: f32 = heights.iter().map(|(a, d)| a + d).sum::<f32>() + row_gap * (heights.len().saturating_sub(1)) as f32;
            let top = -AXIS * size - total_h / 2.0;
            let mut grid = MBox::empty();
            let mut y = top;
            for (row, (a, d)) in cells.into_iter().zip(heights.iter()) {
                let base = y + a;
                let mut x = 0.0;
                for (j, c) in row.into_iter().enumerate() {
                    let cw = c.w;
                    let dx = if *left_align { x } else { x + (col_w[j] - cw) / 2.0 };
                    grid.place(c, dx, base);
                    x += col_w[j] + col_gap;
                }
                y = base + d + row_gap;
            }
            grid.w = col_w.iter().sum::<f32>() + col_gap * (ncols.saturating_sub(1)) as f32;
            grid.asc = -top;
            grid.desc = top + total_h;
            let padded = {
                let mut p = MBox::empty();
                let gw = grid.w;
                p.asc = grid.asc;
                p.desc = grid.desc;
                p.place(grid, size * 0.15, 0.0);
                p.w = gw + size * 0.3;
                p
            };
            wrap_delims(padded, l, r, size)
        }
    }
}

fn big_op_box(cx: &MathCtx, op: &str, sup: Option<&Node>, sub: Option<&Node>, size: f32, limits: bool) -> MBox {
    let math = FontFamily::Name("math".into());
    let s_op = size * if op == "∫" || op == "∮" || op == "∬" { 1.6 } else { 1.45 };
    let opb = text_box(cx, op, s_op, math);
    // center the operator on the math axis
    let shift = -AXIS * size - (opb.desc - opb.asc) / 2.0;
    let mut core = MBox::empty();
    core.w = opb.w;
    core.asc = opb.asc - shift;
    core.desc = opb.desc + shift;
    core.place(opb, 0.0, shift);
    let s2 = (size * 0.7).max(8.0);
    let sup_b = sup.map(|n| layout(cx, n, s2, true));
    let sub_b = sub.map(|n| layout(cx, n, s2, true));
    let mut b = MBox::empty();
    if limits {
        let w = core.w.max(sup_b.as_ref().map(|x| x.w).unwrap_or(0.0)).max(sub_b.as_ref().map(|x| x.w).unwrap_or(0.0));
        b.w = w + size * 0.1;
        b.asc = core.asc;
        b.desc = core.desc;
        let cw = core.w;
        let (ca, cd) = (core.asc, core.desc);
        b.place(core, (w - cw) / 2.0, 0.0);
        if let Some(p) = sup_b {
            let y = -ca - size * 0.1 - p.desc;
            b.asc = -(y - p.asc);
            let pw = p.w;
            b.place(p, (w - pw) / 2.0, y);
        }
        if let Some(q) = sub_b {
            let y = cd + size * 0.1 + q.asc;
            b.desc = y + q.desc;
            let qw = q.w;
            b.place(q, (w - qw) / 2.0, y);
        }
    } else {
        let cw = core.w;
        let (ca, cd) = (core.asc, core.desc);
        b.asc = ca;
        b.desc = cd;
        b.place(core, 0.0, 0.0);
        let mut w = cw;
        if let Some(p) = sup_b {
            let y = -ca + p.asc * 0.8;
            w = w.max(cw + p.w);
            b.place(p, cw, y);
        }
        if let Some(q) = sub_b {
            let y = cd - q.desc;
            w = w.max(cw * 0.7 + q.w);
            b.place(q, cw * 0.7, y);
        }
        b.w = w + size * 0.1;
    }
    b
}

fn delim_path(kind: &str, x: f32, top: f32, bottom: f32, w: f32, th: f32) -> Vec<Item> {
    let h = bottom - top;
    let mid = (top + bottom) / 2.0;
    let mut v = Vec::new();
    match kind {
        "(" | ")" => {
            let flip = kind == ")";
            let pts: Vec<Vec2> = (0..=16)
                .map(|k| {
                    let t = k as f32 / 16.0;
                    let ang = (t - 0.5) * std::f32::consts::PI * 0.82;
                    let dx = (1.0 - ang.cos()) / (1.0 - (std::f32::consts::PI * 0.41).cos()) * w * 0.8;
                    let px = if flip { x + w * 0.1 + w * 0.8 - dx } else { x + w * 0.1 + dx };
                    Vec2::new(px, mid + ang.sin() / (std::f32::consts::PI * 0.41).sin() * h / 2.0)
                })
                .collect();
            v.push(Item::Path(pts, th));
        }
        "[" | "]" | "⌊" | "⌋" | "⌈" | "⌉" => {
            let left = matches!(kind, "[" | "⌊" | "⌈");
            let (xe, xo) = if left { (x + w * 0.25, x + w * 0.85) } else { (x + w * 0.75, x + w * 0.15) };
            let has_top = matches!(kind, "[" | "]" | "⌈" | "⌉");
            let has_bot = matches!(kind, "[" | "]" | "⌊" | "⌋");
            let mut pts = Vec::new();
            if has_top {
                pts.push(Vec2::new(xo, top));
            }
            pts.push(Vec2::new(xe, top));
            pts.push(Vec2::new(xe, bottom));
            if has_bot {
                pts.push(Vec2::new(xo, bottom));
            }
            v.push(Item::Path(pts, th));
        }
        "|" => v.push(Item::Path(vec![Vec2::new(x + w / 2.0, top), Vec2::new(x + w / 2.0, bottom)], th)),
        "‖" => {
            v.push(Item::Path(vec![Vec2::new(x + w * 0.35, top), Vec2::new(x + w * 0.35, bottom)], th));
            v.push(Item::Path(vec![Vec2::new(x + w * 0.65, top), Vec2::new(x + w * 0.65, bottom)], th));
        }
        "⟨" | "⟩" => {
            let (a, b) = if kind == "⟨" { (x + w * 0.8, x + w * 0.2) } else { (x + w * 0.2, x + w * 0.8) };
            v.push(Item::Path(vec![Vec2::new(a, top), Vec2::new(b, mid), Vec2::new(a, bottom)], th));
        }
        "{" | "}" => {
            let left = kind == "{";
            let (xe, xm, xp) = if left { (x + w * 0.85, x + w * 0.5, x + w * 0.1) } else { (x + w * 0.15, x + w * 0.5, x + w * 0.9) };
            let q = h * 0.08;
            let pts = vec![
                Vec2::new(xe, top),
                Vec2::new(xm, top + q),
                Vec2::new(xm, mid - q),
                Vec2::new(xp, mid),
                Vec2::new(xm, mid + q),
                Vec2::new(xm, bottom - q),
                Vec2::new(xe, bottom),
            ];
            v.push(Item::Path(pts, th));
        }
        _ => {}
    }
    v
}

fn wrap_delims(inner: MBox, l: &str, r: &str, size: f32) -> MBox {
    let th = (size * 0.06).max(1.1);
    let pad = size * 0.06;
    let top = -inner.asc - pad;
    let bottom = inner.desc + pad;
    let dw = |k: &str| match k {
        "." => 0.0,
        "|" => size * 0.25,
        "‖" => size * 0.35,
        "{" | "}" => size * 0.45,
        _ => size * 0.38,
    };
    let lw = dw(l);
    let rw = dw(r);
    let lead = if l == "." { 0.0 } else { size * 0.06 };
    let mut b = MBox::empty();
    b.asc = -top + th;
    b.desc = bottom + th;
    for it in delim_path(l, lead, top, bottom, lw, th) {
        b.items.push(it);
    }
    let iw = inner.w;
    b.place(inner, lead + lw + size * 0.04, 0.0);
    let xr = lead + lw + iw + size * 0.08;
    for it in delim_path(r, xr, top, bottom, rw, th) {
        b.items.push(it);
    }
    b.w = xr + rw;
    b
}

/// Lays out a display formula.
pub fn layout_formula(fonts: &egui::text::Fonts, tex: &str, size: f32, color: Color32) -> MBox {
    let cx = MathCtx { fonts, color };
    let mut b = layout(&cx, &parse(tex), size, false);
    if b.w <= 0.0 {
        b.w = 1.0;
    }
    b
}

/// Paints a laid-out formula with its baseline origin at `origin`.
pub fn paint(painter: &Painter, b: &MBox, origin: Pos2, color: Color32) {
    for it in &b.items {
        match it {
            Item::Text { pos, galley } => {
                painter.galley(origin + *pos, galley.clone(), color);
            }
            Item::Rule(r) => {
                painter.rect_filled(r.translate(origin.to_vec2()), 0.0, color);
            }
            Item::Path(pts, w) => {
                let p: Vec<Pos2> = pts.iter().map(|v| origin + *v).collect();
                painter.add(Shape::line(p, Stroke::new(*w, color)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_scripts() {
        let v = to_inline("x^2 + y_{k-1}");
        assert!(v.iter().any(|(t, s)| t == "2" && s.sup));
        assert!(v.iter().any(|(t, s)| t.contains('k') && s.sub));
    }

    #[test]
    fn plain_frac() {
        assert_eq!(to_plain(r"\frac{a}{b}"), "a/b");
        assert_eq!(to_plain(r"\frac{a+1}{b}"), "(a + 1)/b");
        assert_eq!(to_plain(r"\alpha\le\beta"), "α ≤ β");
    }

    #[test]
    fn matrix_parses() {
        let n = parse(r"G = \begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}");
        let Node::Group(v) = n else { panic!() };
        assert!(v.iter().any(|x| matches!(x, Node::Matrix(rows, ..) if rows.len() == 2 && rows[0].len() == 2)));
    }

    #[test]
    fn unknown_command_is_visible() {
        assert!(to_plain(r"\foo").contains("foo"));
    }
}
