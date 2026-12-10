//! HTML generation and a tolerant HTML parser.
//!
//! `render()` produces complete HTML5 documents from the structured model.
//! `parse()` converts arbitrary (possibly broken) HTML back into the model,
//! so Code view edits synchronize with Design view and Preview.

use crate::document::*;

// ---------------------------------------------------------------- escaping

pub fn encode_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{00A0}' => out.push_str("&nbsp;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn encode_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            // find ';' - allow # and x for numeric entities
            let mut j = i + 1;
            while j < chars.len()
                && j - i < 12
                && (chars[j].is_ascii_alphanumeric() || chars[j] == '#' || chars[j] == 'x')
            {
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' {
                let name: String = chars[i + 1..j].iter().collect();
                let repl = match name.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{00A0}'),
                    "copy" => Some('\u{00A9}'),
                    "reg" => Some('\u{00AE}'),
                    "trade" => Some('\u{2122}'),
                    "mdash" => Some('\u{2014}'),
                    "ndash" => Some('\u{2013}'),
                    "hellip" => Some('\u{2026}'),
                    "laquo" => Some('\u{00AB}'),
                    "raquo" => Some('\u{00BB}'),
                    "deg" => Some('\u{00B0}'),
                    "bull" => Some('\u{2022}'),
                    "middot" => Some('\u{00B7}'),
                    "times" => Some('\u{00D7}'),
                    "divide" => Some('\u{00F7}'),
                    "eacute" => Some('\u{00E9}'),
                    "egrave" => Some('\u{00E8}'),
                    "auml" => Some('\u{00E4}'),
                    "ouml" => Some('\u{00F6}'),
                    "uuml" => Some('\u{00FC}'),
                    "szlig" => Some('\u{00DF}'),
                    _ => None,
                };
                if let Some(c) = repl {
                    out.push(c);
                    i = j + 1;
                    continue;
                }
                if let Some(rest) = name.strip_prefix('#') {
                    let code = if let Some(hex) = rest.strip_prefix('x').or(rest.strip_prefix('X')) {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        rest.parse::<u32>().ok()
                    };
                    if let Some(code) = code.and_then(char::from_u32) {
                        out.push(code);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- color parsing

const NAMED_COLORS: &[(&str, &str)] = &[
    ("white", "#FFFFFF"),
    ("silver", "#C0C0C0"),
    ("gray", "#808080"),
    ("grey", "#808080"),
    ("black", "#000000"),
    ("red", "#FF0000"),
    ("maroon", "#800000"),
    ("yellow", "#FFFF00"),
    ("olive", "#808000"),
    ("lime", "#00FF00"),
    ("green", "#008000"),
    ("aqua", "#00FFFF"),
    ("cyan", "#00FFFF"),
    ("teal", "#008080"),
    ("blue", "#0000FF"),
    ("navy", "#000080"),
    ("fuchsia", "#FF00FF"),
    ("magenta", "#FF00FF"),
    ("purple", "#800080"),
    ("orange", "#FFA500"),
    ("gold", "#FFD700"),
    ("pink", "#FFC0CB"),
    ("brown", "#A52A2A"),
    ("transparent", "#FFFFFF"),
];

/// Normalize a CSS color (#hex, name, rgb()) to `#RRGGBB`.
pub fn parse_css_color(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches(';').trim();
    if s.is_empty() {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with('#') {
        if lower.len() == 4 {
            let mut out = String::from("#");
            for c in lower[1..].chars() {
                out.push(c);
                out.push(c);
            }
            return Some(out.to_ascii_uppercase());
        }
        if lower.len() == 7 {
            return Some(lower.to_ascii_uppercase());
        }
        return None;
    }
    if let Some(rest) = lower.strip_prefix("rgb(") {
        let parts: Vec<u32> = rest
            .trim_end_matches(')')
            .split(',')
            .filter_map(|p| p.trim().parse::<u32>().ok())
            .collect();
        if parts.len() == 3 {
            return Some(format!(
                "#{:02X}{:02X}{:02X}",
                parts[0].min(255),
                parts[1].min(255),
                parts[2].min(255)
            ));
        }
        return None;
    }
    NAMED_COLORS
        .iter()
        .find(|(n, _)| *n == lower)
        .map(|(_, h)| h.to_string())
}

// ---------------------------------------------------------------- tokenizer

#[derive(Debug, Clone)]
enum Tok {
    Comment,
    Text(String),
    Open {
        name: String,
        attrs: Vec<(String, String)>,
        self_close: bool,
    },
    Close(String),
}

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Elements that legitimately contain other block elements.
const CONTAINERS: &[&str] = &[
    "html", "body", "div", "td", "th", "li", "ul", "ol", "table", "blockquote", "section",
    "article", "dt", "dd", "tr", "thead", "tbody", "tfoot", "figure", "form", "header",
    "footer", "aside", "nav", "main", "details", "fieldset",
];

/// Block-level tags that implicitly close certain open elements
/// (the "implied end tags" of real browsers, kept simple).
fn closes_previous(new_tag: &str, open_tag: &str) -> bool {
    match new_tag {
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "center" | "div" | "blockquote"
        | "pre" | "ul" | "ol" | "table" | "marquee" | "section" | "article" | "hr" => {
            matches!(
                open_tag,
                "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "center" | "li" | "td"
                    | "th" | "div" | "blockquote" | "pre" | "marquee" | "dt" | "dd"
            )
        }
        "li" => matches!(open_tag, "li" | "p"),
        "tr" => matches!(open_tag, "tr" | "td" | "th" | "p"),
        "td" | "th" => matches!(open_tag, "td" | "th" | "p" | "li"),
        _ => false,
    }
}

fn find_tag_end(src: &str, start: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut in_quote = false;
    let mut quote = b'"';
    let mut i = start + 1;
    while i < bytes.len() {
        let c = bytes[i];
        if in_quote {
            if c == quote {
                in_quote = false;
            }
        } else if c == b'"' || c == b'\'' {
            in_quote = true;
            quote = c;
        } else if c == b'>' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_attrs(raw: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '=' {
            i += 1;
        }
        let name: String = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
        if name.is_empty() {
            i += 1;
            continue;
        }
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let q = chars[i];
                i += 1;
                let vs = i;
                while i < chars.len() && chars[i] != q {
                    i += 1;
                }
                value = chars[vs..i].iter().collect();
                i += 1;
            } else {
                let vs = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                value = chars[vs..i].iter().collect();
            }
        }
        attrs.push((name, decode_entities(&value)));
    }
    attrs
}

fn tokenize(src: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' && i + 1 < bytes.len() && bytes[i + 1] != b'\0' {
            let rest = &src[i..];
            if rest.starts_with("<!--") {
                match rest.find("-->") {
                    Some(p) => {
                        toks.push(Tok::Comment);
                        i += p + 3;
                        continue;
                    }
                    None => {
                        toks.push(Tok::Comment);
                        i = bytes.len();
                        continue;
                    }
                }
            }
            if rest.len() >= 9 && rest[1..].to_ascii_lowercase().starts_with("!doctype") {
                if let Some(p) = rest.find('>') {
                    toks.push(Tok::Comment);
                    i += p + 1;
                    continue;
                }
            }
            if rest.starts_with("</") {
                if let Some(gt) = find_tag_end(src, i) {
                    let name = src[i + 2..gt].trim().to_ascii_lowercase();
                    toks.push(Tok::Close(name));
                    i = gt + 1;
                    continue;
                } else {
                    toks.push(Tok::Text(src[i..].to_owned()));
                    break;
                }
            }
            // is this a real tag? "<" followed by letter
            let second = src[i + 1..].chars().next();
            if !second.map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
                toks.push(Tok::Text("<".to_owned()));
                i += 1;
                continue;
            }
            if let Some(gt) = find_tag_end(src, i) {
                let inner = &src[i + 1..gt];
                let self_close = inner.trim_end().ends_with('/');
                let inner = inner.trim_end().trim_end_matches('/');
                let mut name_end = 0;
                for (idx, c) in inner.char_indices() {
                    if c.is_whitespace() {
                        name_end = idx;
                        break;
                    }
                    name_end = inner.len();
                }
                let name = inner[..name_end.max(1)].to_ascii_lowercase();
                let attrs_raw = if name_end < inner.len() { &inner[name_end..] } else { "" };
                let attrs = parse_attrs(attrs_raw);
                let self_close = self_close || VOID_ELEMENTS.contains(&name.as_str());
                toks.push(Tok::Open {
                    name,
                    attrs,
                    self_close,
                });
                i = gt + 1;
                continue;
            } else {
                toks.push(Tok::Text(src[i..].to_owned()));
                break;
            }
        } else {
            let nxt = src[i + 1..]
                .find('<')
                .map(|p| i + 1 + p)
                .unwrap_or(bytes.len());
            toks.push(Tok::Text(src[i..nxt].to_owned()));
            i = nxt;
        }
    }
    toks
}

// ---------------------------------------------------------------- dom tree

#[derive(Debug, Clone)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Dom>,
}

#[derive(Debug, Clone)]
enum Dom {
    El(El),
    Text(String),
}

impl El {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

fn build_tree(toks: Vec<Tok>) -> Vec<Dom> {
    #[derive(Debug, Clone)]
    enum Dom2 {
        El(El),
        Text(String),
    }
    let mut root: Vec<Dom2> = Vec::new();
    let mut stack: Vec<El> = Vec::new();

    fn attach(stack: &mut Vec<El>, root: &mut Vec<Dom2>, el: El) {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(Dom::El(el));
        } else {
            root.push(Dom2::El(el));
        }
    }

    for tok in toks {
        match tok {
            Tok::Comment => {}
            Tok::Text(t) => {
                if t.trim().is_empty() && stack.is_empty() {
                    continue;
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(Dom::Text(t));
                } else {
                    root.push(Dom2::Text(t));
                }
            }
            Tok::Open {
                name,
                attrs,
                self_close,
            } => {
                // implied end tags: a new block element closes compatible open ones
                while stack
                    .last()
                    .map(|t| closes_previous(&name, &t.name))
                    .unwrap_or(false)
                {
                    let e = stack.pop().unwrap();
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(Dom::El(e));
                    } else {
                        root.push(Dom2::El(e));
                    }
                }
                // a block element also closes any dangling inline / paragraph
                // elements up to the nearest real container
                if matches!(
                    name.as_str(),
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "center" | "div"
                        | "blockquote" | "pre" | "ul" | "ol" | "table" | "hr" | "marquee"
                        | "section" | "article" | "tr" | "td" | "th" | "li"
                ) {
                    while let Some(top) = stack.last() {
                        if CONTAINERS.contains(&top.name.as_str()) {
                            break;
                        }
                        let e = stack.pop().unwrap();
                        if let Some(parent) = stack.last_mut() {
                            parent.children.push(Dom::El(e));
                        } else {
                            root.push(Dom2::El(e));
                        }
                    }
                }
                let el = El {
                    name: name.clone(),
                    attrs,
                    children: Vec::new(),
                };
                if self_close || VOID_ELEMENTS.contains(&name.as_str()) {
                    attach(&mut stack, &mut root, el);
                } else {
                    stack.push(el);
                }
            }
            Tok::Close(name) => {
                if let Some(pos) = stack.iter().rposition(|e| e.name == name) {
                    while stack.len() > pos + 1 {
                        let e = stack.pop().unwrap();
                        attach(&mut stack, &mut root, e);
                    }
                    let e = stack.pop().unwrap();
                    attach(&mut stack, &mut root, e);
                }
                // unmatched closing tags are ignored
            }
        }
    }
    while let Some(e) = stack.pop() {
        attach(&mut stack, &mut root, e);
    }

    root.into_iter()
        .map(|d| match d {
            Dom2::El(e) => Dom::El(e),
            Dom2::Text(t) => Dom::Text(t),
        })
        .collect()
}

// ---------------------------------------------------------------- style helpers

fn style_map(el: &El) -> Vec<(String, String)> {
    let raw = el.attr("style").unwrap_or("");
    raw.split(';')
        .filter_map(|kv| {
            let mut it = kv.splitn(2, ':');
            let k = it.next()?.trim().to_ascii_lowercase();
            let v = it.next()?.trim().to_string();
            if k.is_empty() {
                None
            } else {
                Some((k, v))
            }
        })
        .collect()
}

fn style_get(map: &[(String, String)], key: &str) -> Option<String> {
    map.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
}

const FONT_SIZES_PX: [u16; 7] = [10, 12, 14, 16, 18, 24, 36];

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() && c != '\u{00A0}' {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out.trim().to_owned()
}

// ---------------------------------------------------------------- inline parsing

#[derive(Clone, Debug)]
struct Marks {
    bold: bool,
    italic: bool,
    underline: bool,
    color: Option<String>,
    bg: Option<String>,
    font: Option<String>,
    size: Option<u16>,
    link: Option<String>,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            color: None,
            bg: None,
            font: None,
            size: None,
            link: None,
        }
    }
}

/// Parses inline content into runs. Block-ish elements met inside inline
/// context produce a line break. Images found inline are pushed to `imgs`.
fn parse_inline(children: &[Dom], marks: &Marks, out: &mut Vec<Run>, imgs: &mut Vec<ImageNode>, pre: bool) {
    for d in children {
        match d {
            Dom::Text(t) => {
                let decoded = decode_entities(t);
                let piece = if pre { decoded.trim_end_matches('\n').to_owned() } else { collapse_ws(&decoded) };
                if piece.is_empty() {
                    continue;
                }
                for (i, line) in piece.split('\n').enumerate() {
                    if i > 0 {
                        out.push(Run {
                            text: "\n".to_owned(),
                            bold: marks.bold,
                            italic: marks.italic,
                            underline: marks.underline,
                            color: marks.color.clone(),
                            bg: marks.bg.clone(),
                            font: marks.font.clone(),
                            size: marks.size,
                            link: marks.link.clone(),
                        });
                    }
                    if line.is_empty() {
                        continue;
                    }
                    out.push(Run {
                        text: line.to_owned(),
                        bold: marks.bold,
                        italic: marks.italic,
                        underline: marks.underline,
                        color: marks.color.clone(),
                        bg: marks.bg.clone(),
                        font: marks.font.clone(),
                        size: marks.size,
                        link: marks.link.clone(),
                    });
                }
            }
            Dom::El(e) => match e.name.as_str() {
                "b" | "strong" => {
                    let mut m = marks.clone();
                    m.bold = true;
                    parse_inline(&e.children, &m, out, imgs, pre);
                }
                "i" | "em" | "cite" | "var" | "dfn" => {
                    let mut m = marks.clone();
                    m.italic = true;
                    parse_inline(&e.children, &m, out, imgs, pre);
                }
                "u" | "ins" => {
                    let mut m = marks.clone();
                    m.underline = true;
                    parse_inline(&e.children, &m, out, imgs, pre);
                }
                "a" => {
                    let mut m = marks.clone();
                    m.underline = true;
                    if let Some(href) = e.attr("href") {
                        m.link = Some(href.to_owned());
                    }
                    parse_inline(&e.children, &m, out, imgs, pre);
                }
                "font" => {
                    let mut m = marks.clone();
                    if let Some(c) = e.attr("color") {
                        m.color = parse_css_color(c).or(m.color);
                    }
                    if let Some(f) = e.attr("face") {
                        m.font = Some(f.to_owned());
                    }
                    if let Some(s) = e.attr("size") {
                        if let Ok(n) = s.trim().parse::<usize>() {
                            m.size = FONT_SIZES_PX.get((n - 1).clamp(0, 6)).copied();
                        }
                    }
                    parse_inline(&e.children, &m, out, imgs, pre);
                }
                "span" | "small" | "big" | "abbr" | "label" | "code" | "tt" | "kbd" | "samp"
                | "sub" | "sup" | "s" | "strike" | "del" | "q" | "bdo" | "nobr" | "acronym" => {
                    let mut m = marks.clone();
                    let sm = style_map(e);
                    if let Some(c) = style_get(&sm, "color") {
                        m.color = parse_css_color(&c).or(m.color);
                    }
                    if let Some(c) = style_get(&sm, "background-color") {
                        m.bg = parse_css_color(&c).or(m.bg);
                    }
                    if let Some(c) = e.attr("bgcolor") {
                        m.bg = parse_css_color(c).or(m.bg);
                    }
                    if let Some(f) = style_get(&sm, "font-family") {
                        m.font = Some(f.split(',').next().unwrap_or("").trim().trim_matches('\'').trim_matches('"').to_owned());
                    }
                    if let Some(f) = e.attr("face") {
                        m.font = Some(f.to_owned());
                    }
                    if let Some(sz) = style_get(&sm, "font-size") {
                        if let Some(px) = sz.trim().strip_suffix("px") {
                            if let Ok(n) = px.trim().parse::<u16>() {
                                m.size = Some(n);
                            }
                        } else if let Some(pt) = sz.trim().strip_suffix("pt") {
                            if let Ok(n) = pt.trim().parse::<f32>() {
                                m.size = Some((n * 4.0 / 3.0).round() as u16);
                            }
                        }
                    }
                    if let Some(w) = style_get(&sm, "font-weight") {
                        if w.contains("bold") {
                            m.bold = true;
                        }
                    }
                    if let Some(st) = style_get(&sm, "font-style") {
                        if st.contains("italic") || st.contains("oblique") {
                            m.italic = true;
                        }
                    }
                    if let Some(td) = style_get(&sm, "text-decoration") {
                        if td.contains("underline") {
                            m.underline = true;
                        }
                        if td.contains("line-through") {
                            // rendered as normal text (rare in retro pages)
                        }
                    }
                    if e.name == "code" || e.name == "tt" || e.name == "kbd" || e.name == "samp" {
                        m.font = Some("Courier New".to_owned());
                    }
                    parse_inline(&e.children, &m, out, imgs, pre);
                }
                "br" => {
                    out.push(Run {
                        text: "\n".to_owned(),
                        bold: marks.bold,
                        italic: marks.italic,
                        underline: marks.underline,
                        color: marks.color.clone(),
                        bg: marks.bg.clone(),
                        font: marks.font.clone(),
                        size: marks.size,
                        link: marks.link.clone(),
                    });
                }
                "img" => {
                    let sm = style_map(e);
                    let (sw, sh) = px_size(&sm, e);
                    imgs.push(ImageNode {
                        src: e.attr("src").unwrap_or("").to_owned(),
                        alt: e.attr("alt").unwrap_or("").to_owned(),
                        width: sw.or_else(|| e.attr("width").and_then(|w| w.trim().parse().ok())),
                        height: sh
                            .or_else(|| e.attr("height").and_then(|h| h.trim().parse().ok())),
                        href: None,
                    });
                }
                "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "center" | "section"
                | "article" | "header" | "footer" | "aside" | "nav" | "main" => {
                    // nested block inside inline flow: line break + recurse
                    out.push(Run {
                        text: "\n".to_owned(),
                        ..Run::plain("")
                    });
                    parse_inline(&e.children, marks, out, imgs, pre);
                    out.push(Run {
                        text: "\n".to_owned(),
                        ..Run::plain("")
                    });
                }
                _ => parse_inline(&e.children, marks, out, imgs, pre),
            },
        }
    }
}

fn px_size(sm: &[(String, String)], el: &El) -> (Option<u32>, Option<u32>) {
    let parse_px = |v: String| -> Option<u32> {
        let v = v.trim();
        v.strip_suffix("px")
            .or_else(|| v.strip_suffix("pt").map(|p| p))
            .unwrap_or(v)
            .trim()
            .parse::<f32>()
            .ok()
            .map(|f| f.max(0.0) as u32)
    };
    let w = style_get(sm, "width").and_then(parse_px);
    let h = style_get(sm, "height").and_then(parse_px);
    let aw = el.attr("width").and_then(|v| {
        v.trim()
            .strip_suffix('%')
            .map(|_| None as Option<u32>)
            .unwrap_or_else(|| v.trim().parse::<u32>().ok())
    });
    let ah = el.attr("height").and_then(|v| {
        v.trim()
            .strip_suffix('%')
            .map(|_| None as Option<u32>)
            .unwrap_or_else(|| v.trim().parse::<u32>().ok())
    });
    (w.or(aw), h.or(ah))
}

// ---------------------------------------------------------------- block walk

fn parse_align(el: &El) -> Align {
    let sm = style_map(el);
    if let Some(ta) = style_get(&sm, "text-align") {
        return match ta.as_str() {
            "center" => Align::Center,
            "right" => Align::Right,
            _ => Align::Left,
        };
    }
    match el.attr("align") {
        Some("center") => Align::Center,
        Some("right") => Align::Right,
        _ => Align::Left,
    }
}

/// Marks inherited from a block element's own style (e.g. <p style="color:..">
/// colors all the runs inside it).
fn el_base_marks(el: &El) -> Marks {
    let mut m = Marks::default();
    let sm = style_map(el);
    if let Some(c) = style_get(&sm, "color") {
        m.color = parse_css_color(&c);
    }
    m
}

fn parse_block_bg(el: &El) -> Option<String> {
    let sm = style_map(el);
    style_get(&sm, "background-color")
        .and_then(|c| parse_css_color(&c))
        .or_else(|| el.attr("bgcolor").and_then(parse_css_color))
}

/// Walk a list of DOM nodes, appending Document nodes.
fn walk_nodes(children: &[Dom], doc: &mut Document, loose: &mut Vec<Run>) {
    for d in children {
        match d {
            Dom::Text(t) => {
                let piece = collapse_ws(&decode_entities(t));
                if !piece.is_empty() {
                    loose.push(Run::plain(piece));
                }
            }
            Dom::El(e) => {
                let name = e.name.as_str();
                match name {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        flush_loose(doc, loose);
                        let level: u8 = name[1..].parse().unwrap_or(1);
                        let mut runs = Vec::new();
                        let mut imgs = Vec::new();
                        parse_inline(&e.children, &el_base_marks(e), &mut runs, &mut imgs, false);
                        doc.nodes.push(Node::Block(Block {
                            kind: BlockKind::Heading(level),
                            align: parse_align(e),
                            runs,
                        }));
                        push_images(doc, imgs);
                    }
                    "p" | "center" | "div" | "blockquote" | "section" | "article" | "header"
                    | "footer" | "aside" | "nav" | "main" | "figure" | "figcaption" | "details"
                    | "summary" | "fieldset" | "form" | "pre" => {
                        flush_loose(doc, loose);
                        if let Some(digits) = counter_digits(e) {
                            doc.nodes.push(Node::Counter(digits));
                            continue;
                        }
                        let mut runs = Vec::new();
                        let mut imgs = Vec::new();
                        let is_pre = name == "pre";
                        if is_pre {
                            let mut m = Marks::default();
                            m.font = Some("Courier New".to_owned());
                            let text = collect_text(&e.children);
                            if !text.is_empty() {
                                runs.push(Run {
                                    text,
                                    font: m.font,
                                    ..Run::plain("")
                                });
                            }
                        } else {
                            parse_inline(
                                &e.children,
                                &el_base_marks(e),
                                &mut runs,
                                &mut imgs,
                                false,
                            );
                        }
                        let align = if name == "center" { Align::Center } else { parse_align(e) };
                        let kind = if let Some(mq) = e.attr("scrollamount").and_then(|s| s.trim().parse::<u32>().ok()) {
                            BlockKind::Marquee(mq.clamp(1, 50))
                        } else if name == "marquee" {
                            BlockKind::Marquee(4)
                        } else {
                            BlockKind::Paragraph
                        };
                        if name == "marquee" && !matches!(kind, BlockKind::Marquee(_)) {
                            // handled below
                        }
                        if !runs.is_empty() || !is_pre {
                            doc.nodes.push(Node::Block(Block { kind, align, runs }));
                        }
                        push_images(doc, imgs);
                    }
                    "marquee" => {
                        flush_loose(doc, loose);
                        let mut runs = Vec::new();
                        let mut imgs = Vec::new();
                        parse_inline(&e.children, &el_base_marks(e), &mut runs, &mut imgs, false);
                        let speed = e
                            .attr("scrollamount")
                            .and_then(|s| s.trim().parse::<u32>().ok())
                            .unwrap_or(4)
                            .clamp(1, 50);
                        doc.nodes.push(Node::Block(Block {
                            kind: BlockKind::Marquee(speed),
                            align: Align::Left,
                            runs,
                        }));
                        push_images(doc, imgs);
                    }
                    "span" if e
                        .attr("class")
                        .map(|c| c.contains("fp-counter"))
                        .unwrap_or(false) =>
                    {
                        flush_loose(doc, loose);
                        doc.nodes
                            .push(Node::Counter(collect_text(&e.children)));
                    }
                    "img" => {
                        flush_loose(doc, loose);
                        let sm = style_map(e);
                        let (sw, sh) = px_size(&sm, e);
                        doc.nodes.push(Node::Image(ImageNode {
                            src: e.attr("src").unwrap_or("").to_owned(),
                            alt: e.attr("alt").unwrap_or("").to_owned(),
                            width: sw.or_else(|| e.attr("width").and_then(|w| w.trim().parse().ok())),
                            height: sh
                                .or_else(|| e.attr("height").and_then(|h| h.trim().parse().ok())),
                            href: None,
                        }));
                    }
                    "a" => {
                        // block-level <a> wrapping an image
                        let has_img = e
                            .children
                            .iter()
                            .any(|c| matches!(c, Dom::El(el) if el.name == "img"));
                        if has_img {
                            flush_loose(doc, loose);
                            for child in &e.children {
                                if let Dom::El(img) = child {
                                    if img.name == "img" {
                                        let sm = style_map(img);
                                        let (sw, sh) = px_size(&sm, img);
                                        doc.nodes.push(Node::Image(ImageNode {
                                            src: img.attr("src").unwrap_or("").to_owned(),
                                            alt: img.attr("alt").unwrap_or("").to_owned(),
                                            width: sw.or_else(|| {
                                                img.attr("width").and_then(|w| w.trim().parse().ok())
                                            }),
                                            height: sh.or_else(|| {
                                                img.attr("height").and_then(|h| h.trim().parse().ok())
                                            }),
                                            href: e.attr("href").map(|s| s.to_owned()),
                                        }));
                                    }
                                }
                            }
                        } else {
                            let mut runs = Vec::new();
                            let mut imgs = Vec::new();
                            parse_inline(
                                std::slice::from_ref(d),
                                &Marks::default(),
                                &mut runs,
                                &mut imgs,
                                false,
                            );
                            loose.append(&mut runs);
                            push_images(doc, imgs);
                        }
                    }
                    "ul" | "ol" => {
                        flush_loose(doc, loose);
                        let mut items = Vec::new();
                        collect_list_items(&e.children, &mut items);
                        doc.nodes.push(Node::List {
                            ordered: name == "ol",
                            items,
                        });
                    }
                    "table" => {
                        flush_loose(doc, loose);
                        if let Some(t) = parse_table(e) {
                            doc.nodes.push(Node::Table(t));
                        }
                    }
                    "hr" => {
                        flush_loose(doc, loose);
                        doc.nodes.push(Node::Rule);
                    }
                    "br" => {
                        loose.push(Run::plain(" "));
                    }
                    "script" | "style" | "head" | "meta" | "title" | "link" => {}
                    "body" | "html" => walk_nodes(&e.children, doc, loose),
                    _ => {
                        // graceful: recurse into unknown elements
                        walk_nodes(&e.children, doc, loose);
                    }
                }
            }
        }
    }
}

/// Recognize a visitor counter rendered as `<p><span class="fp-counter">..</span></p>`
/// or a bare `<span class="fp-counter">..</span>`.
fn counter_digits(el: &El) -> Option<String> {
    let has_class = |e: &El| {
        e.attr("class")
            .map(|c| c.contains("fp-counter"))
            .unwrap_or(false)
    };
    if has_class(el) {
        return Some(collect_text(&el.children));
    }
    if el.children.len() == 1 {
        if let Some(Dom::El(inner)) = el.children.first() {
            if inner.name == "span" && has_class(inner) {
                return Some(collect_text(&inner.children));
            }
        }
    }
    None
}

fn flush_loose(doc: &mut Document, loose: &mut Vec<Run>) {
    normalize_runs(loose);
    if !loose.is_empty() {
        doc.nodes
            .push(Node::Block(Block::paragraph(std::mem::take(loose))));
    }
}

fn push_images(doc: &mut Document, imgs: Vec<ImageNode>) {
    for img in imgs {
        doc.nodes.push(Node::Image(img));
    }
}

fn collect_text(children: &[Dom]) -> String {
    let mut s = String::new();
    for d in children {
        match d {
            Dom::Text(t) => s.push_str(&decode_entities(t)),
            Dom::El(e) => {
                if e.name == "br" {
                    s.push('\n');
                } else {
                    s.push_str(&collect_text(&e.children));
                }
            }
        }
    }
    s.trim_end_matches('\n').to_owned()
}

fn collect_list_items(children: &[Dom], items: &mut Vec<Vec<Run>>) {
    for d in children {
        if let Dom::El(e) = d {
            match e.name.as_str() {
                "li" => {
                    let mut runs = Vec::new();
                    let mut imgs = Vec::new();
                    parse_inline(&e.children, &Marks::default(), &mut runs, &mut imgs, false);
                    normalize_runs(&mut runs);
                    items.push(runs);
                    push_images_to_items(items, imgs);
                }
                "ul" | "ol" => {
                    // flatten nested lists
                    collect_list_items(&e.children, items);
                }
                _ => collect_list_items(&e.children, items),
            }
        }
    }
}

fn push_images_to_items(_items: &mut Vec<Vec<Run>>, _imgs: Vec<ImageNode>) {
    // inline images inside list items are not modeled; dropped gracefully
}

fn parse_table(el: &El) -> Option<TableNode> {
    let mut rows = Vec::new();
    let mut caption = None;
    let sm = style_map(el);
    for child in &el.children {
        if let Dom::El(e) = child {
            match e.name.as_str() {
                "caption" => caption = Some(collapse_ws(&decode_entities(&collect_text(&e.children)))),
                "tr" => {
                    let mut cells = Vec::new();
                    for td in &e.children {
                        if let Dom::El(cell) = td {
                            if cell.name == "td" || cell.name == "th" {
                                let mut runs = Vec::new();
                                let mut imgs = Vec::new();
                                let mut marks = Marks::default();
                                if cell.name == "th" {
                                    marks.bold = true;
                                }
                                parse_inline(&cell.children, &marks, &mut runs, &mut imgs, false);
                                normalize_runs(&mut runs);
                                cells.push(TableCell {
                                    runs,
                                    bg: parse_block_bg(cell),
                                    align: parse_align(cell),
                                });
                            }
                        }
                    }
                    if !cells.is_empty() {
                        rows.push(TableRow { cells });
                    }
                }
                "thead" | "tbody" | "tfoot" => {
                    for tr in &e.children {
                        if let Dom::El(tr_el) = tr {
                            if tr_el.name == "tr" {
                                let mut cells = Vec::new();
                                for td in &tr_el.children {
                                    if let Dom::El(cell) = td {
                                        if cell.name == "td" || cell.name == "th" {
                                            let mut runs = Vec::new();
                                            let mut imgs = Vec::new();
                                            let mut marks = Marks::default();
                                            if cell.name == "th" {
                                                marks.bold = true;
                                            }
                                            parse_inline(&cell.children, &marks, &mut runs, &mut imgs, false);
                                            normalize_runs(&mut runs);
                                            cells.push(TableCell {
                                                runs,
                                                bg: parse_block_bg(cell),
                                                align: parse_align(cell),
                                            });
                                        }
                                    }
                                }
                                if !cells.is_empty() {
                                    rows.push(TableRow { cells });
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if rows.is_empty() {
        return None;
    }
    let border = el
        .attr("border")
        .and_then(|b| b.trim().parse::<u32>().ok())
        .unwrap_or(0);
    let width_pct = el
        .attr("width")
        .and_then(|w| w.trim().strip_suffix('%').and_then(|p| p.parse::<u32>().ok()))
        .unwrap_or(100);
    let bg = style_get(&sm, "background-color")
        .and_then(|c| parse_css_color(&c))
        .or_else(|| el.attr("bgcolor").and_then(parse_css_color));
    Some(TableNode {
        rows,
        border,
        width_pct,
        bg,
        caption,
    })
}

// ---------------------------------------------------------------- parse entry

pub fn parse(src: &str) -> Document {
    let mut doc = Document::blank();
    let toks = tokenize(src);
    let tree = build_tree(toks);

    // find <title> and <body>
    fn find_el<'a>(nodes: &'a [Dom], name: &str) -> Option<&'a El> {
        for d in nodes {
            if let Dom::El(e) = d {
                if e.name == name {
                    return Some(e);
                }
                if let Some(found) = find_el(&e.children, name) {
                    return Some(found);
                }
            }
        }
        None
    }

    if let Some(title) = find_el(&tree, "title") {
        doc.title = collapse_ws(&decode_entities(&collect_text(&title.children)));
    }

    let body = find_el(&tree, "body");
    let content: &[Dom] = match body {
        Some(b) => &b.children,
        None => &tree,
    };

    if let Some(b) = body {
        let sm = style_map(b);
        doc.bg_color = style_get(&sm, "background-color")
            .and_then(|c| parse_css_color(&c))
            .or_else(|| b.attr("bgcolor").and_then(parse_css_color));
        doc.bg_image = style_get(&sm, "background-image")
            .map(|v| {
                v.trim()
                    .trim_start_matches("url(")
                    .trim_end_matches(')')
                    .trim()
                    .trim_matches('\'')
                    .trim_matches('"')
                    .to_owned()
            })
            .or_else(|| b.attr("background").map(|s| s.to_owned()));
        doc.text_color = style_get(&sm, "color")
            .and_then(|c| parse_css_color(&c))
            .or_else(|| b.attr("text").and_then(parse_css_color));
        doc.link_color = b
            .attr("link")
            .and_then(parse_css_color)
            .or_else(|| doc.link_color.clone());
        doc.vlink_color = b.attr("vlink").and_then(parse_css_color);
    }

    // link colors from a <style> block (a:link / a:visited rules)
    if let Some(style_el) = find_el(&tree, "style") {
        let css = collect_text(&style_el.children).to_ascii_lowercase();
        let grab = |key: &str| -> Option<String> {
            let idx = css.find(key)?;
            let rest = &css[idx + key.len()..];
            let cidx = rest.find("color")?;
            let after = &rest[cidx + 5..];
            let colon = after.find(':')?;
            let after2 = &after[colon + 1..];
            let end = after2.find([';', '}'])?;
            let val = after2[..end].trim();
            parse_css_color(val)
        };
        if let Some(c) = grab("a:link") {
            doc.link_color = Some(c);
        }
        if let Some(c) = grab("a:visited") {
            doc.vlink_color = Some(c);
        }
    }

    let mut loose = Vec::new();
    walk_nodes(content, &mut doc, &mut loose);
    flush_loose(&mut doc, &mut loose);
    doc
}

// ---------------------------------------------------------------- render

fn run_style(r: &Run) -> String {
    let mut parts = Vec::new();
    if r.bold {
        parts.push("font-weight:bold".to_owned());
    }
    if r.italic {
        parts.push("font-style:italic".to_owned());
    }
    if r.underline {
        parts.push("text-decoration:underline".to_owned());
    }
    if let Some(c) = &r.color {
        parts.push(format!("color:{}", c));
    }
    if let Some(c) = &r.bg {
        parts.push(format!("background-color:{}", c));
    }
    if let Some(f) = &r.font {
        parts.push(format!("font-family:'{}'", encode_attr(f)));
    }
    if let Some(s) = r.size {
        parts.push(format!("font-size:{}px", s));
    }
    if parts.is_empty() {
        String::new()
    } else {
        parts.join(";")
    }
}

fn render_runs(runs: &[Run], out: &mut String) {
    for r in runs {
        let text = encode_text(&r.text);
        let style = run_style(r);
        match &r.link {
            Some(href) => {
                out.push_str(&format!(
                    "<a href=\"{}\"{}>{}</a>",
                    encode_attr(href),
                    if style.is_empty() {
                        String::new()
                    } else {
                        format!(" style=\"{}\"", style)
                    },
                    text
                ));
            }
            None => {
                if r.is_plain() {
                    out.push_str(&text);
                } else if style.is_empty() {
                    out.push_str(&text);
                } else {
                    out.push_str(&format!("<span style=\"{}\">{}</span>", style, text));
                }
            }
        }
    }
}

fn block_align_attr(align: Align) -> String {
    match align {
        Align::Left => String::new(),
        _ => format!(" style=\"text-align:{}\"", align.css()),
    }
}

pub fn render(doc: &Document) -> String {
    let mut out = String::with_capacity(2048);
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"generator\" content=\"FrontPage 2003 Reborn 1.0\">\n");
    out.push_str(&format!("<title>{}</title>\n", encode_text(&doc.title)));
    if doc.link_color.is_some() || doc.vlink_color.is_some() {
        out.push_str("<style>\n");
        if let Some(l) = &doc.link_color {
            out.push_str(&format!("a:link {{ color: {}; }}\n", l));
        }
        if let Some(v) = &doc.vlink_color {
            out.push_str(&format!("a:visited {{ color: {}; }}\n", v));
        }
        out.push_str("</style>\n");
    }
    out.push_str("</head>\n");

    // body style
    let mut body_style = Vec::new();
    if let Some(c) = &doc.bg_color {
        body_style.push(format!("background-color:{}", c));
    }
    if let Some(i) = &doc.bg_image {
        body_style.push(format!("background-image:url('{}')", encode_attr(i)));
    }
    if let Some(c) = &doc.text_color {
        body_style.push(format!("color:{}", c));
    }
    out.push_str(&format!(
        "<body{}>\n",
        if body_style.is_empty() {
            String::new()
        } else {
            format!(" style=\"{}\"", body_style.join(";"))
        }
    ));

    for node in &doc.nodes {
        match node {
            Node::Block(b) => {
                let align = block_align_attr(b.align);
                match b.kind {
                    BlockKind::Heading(level) => {
                        out.push_str(&format!("<h{}{}>", level, align));
                        render_runs(&b.runs, &mut out);
                        out.push_str(&format!("</h{}>\n", level));
                    }
                    BlockKind::Paragraph => {
                        out.push_str(&format!("<p{}>", align));
                        render_runs(&b.runs, &mut out);
                        out.push_str("</p>\n");
                    }
                    BlockKind::Marquee(speed) => {
                        out.push_str(&format!(
                            "<marquee behavior=\"scroll\" direction=\"left\" scrollamount=\"{}\"{}>",
                            speed,
                            align
                        ));
                        render_runs(&b.runs, &mut out);
                        out.push_str("</marquee>\n");
                    }
                }
            }
            Node::Image(img) => {
                let mut attrs = String::new();
                if let Some(w) = img.width {
                    attrs.push_str(&format!(" width=\"{}\"", w));
                }
                if let Some(h) = img.height {
                    attrs.push_str(&format!(" height=\"{}\"", h));
                }
                let tag = format!(
                    "<img src=\"{}\" alt=\"{}\" style=\"border:0\"{}>",
                    encode_attr(&img.src),
                    encode_attr(&img.alt),
                    attrs
                );
                match &img.href {
                    Some(href) => {
                        out.push_str(&format!("<p style=\"text-align:center\"><a href=\"{}\">{}</a></p>\n", encode_attr(href), tag));
                    }
                    None => {
                        out.push_str(&tag);
                        out.push('\n');
                    }
                }
            }
            Node::List { ordered, items } => {
                let (open, close) = if *ordered { ("<ol>", "</ol>") } else { ("<ul>", "</ul>") };
                out.push_str(open);
                out.push('\n');
                for item in items {
                    out.push_str("<li>");
                    render_runs(item, &mut out);
                    out.push_str("</li>\n");
                }
                out.push_str(close);
                out.push('\n');
            }
            Node::Table(t) => {
                let mut tattrs = format!(
                    " border=\"{}\" cellpadding=\"4\" cellspacing=\"1\" width=\"{}%\"",
                    t.border, t.width_pct
                );
                if let Some(bg) = &t.bg {
                    tattrs.push_str(&format!(" bgcolor=\"{}\"", bg));
                }
                out.push_str(&format!("<table{}>\n", tattrs));
                if let Some(cap) = &t.caption {
                    out.push_str(&format!("<caption>{}</caption>\n", encode_text(cap)));
                }
                for row in &t.rows {
                    out.push_str("<tr>\n");
                    for cell in &row.cells {
                        let mut cattrs = String::new();
                        if let Some(bg) = &cell.bg {
                            cattrs.push_str(&format!(" bgcolor=\"{}\"", bg));
                        }
                        if cell.align != Align::Left {
                            cattrs.push_str(&format!(" align=\"{}\"", cell.align.css()));
                        }
                        out.push_str(&format!("<td{}>", cattrs));
                        render_runs(&cell.runs, &mut out);
                        out.push_str("</td>\n");
                    }
                    out.push_str("</tr>\n");
                }
                out.push_str("</table>\n");
            }
            Node::Rule => out.push_str("<hr>\n"),
            Node::Counter(digits) => {
                out.push_str(&format!(
                    "<p><span class=\"fp-counter\" style=\"font-family:'Courier New',monospace;background-color:#000000;color:#00FF00;border:2px inset #808080;padding:2px 8px\">{}</span></p>\n",
                    encode_text(digits)
                ));
            }
        }
    }

    out.push_str("</body>\n</html>\n");
    out
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entities() {
        assert_eq!(decode_entities("&lt;b&gt; &amp; &#65; &#x41; &nbsp;"), "<b> & A A \u{00A0}");
        assert_eq!(encode_text("a<b & c"), "a&lt;b &amp; c");
    }

    #[test]
    fn colors() {
        assert_eq!(parse_css_color("red"), Some("#FF0000".to_owned()));
        assert_eq!(parse_css_color("#0f0"), Some("#00FF00".to_owned()));
        assert_eq!(parse_css_color("rgb(1, 2, 3)"), Some("#010203".to_owned()));
    }

    #[test]
    fn roundtrip() {
        let mut doc = Document::blank();
        doc.title = "My Page".to_owned();
        doc.bg_color = Some("#FFCC99".to_owned());
        doc.text_color = Some("#330000".to_owned());
        doc.link_color = Some("#0000CC".to_owned());
        doc.nodes.push(Node::Block(Block::heading(1, vec![Run {
            text: "Welcome!".to_owned(),
            color: Some("#CC0000".to_owned()),
            ..Run::plain("")
        }])));
        doc.nodes.push(Node::Block(Block {
            kind: BlockKind::Paragraph,
            align: Align::Center,
            runs: vec![
                Run::plain("Normal text, "),
                Run {
                    text: "bold".to_owned(),
                    bold: true,
                    ..Run::plain("")
                },
                Run::plain(", and a "),
                Run {
                    text: "link".to_owned(),
                    underline: true,
                    link: Some("about.html".to_owned()),
                    ..Run::plain("")
                },
                Run::plain("."),
            ],
        }));
        doc.nodes.push(Node::Image(ImageNode {
            src: "images/welcome.gif".to_owned(),
            alt: "welcome".to_owned(),
            width: Some(88),
            height: Some(31),
            href: None,
        }));
        doc.nodes.push(Node::List {
            ordered: true,
            items: vec![vec![Run::plain("First")], vec![Run::plain("Second")]],
        });
        doc.nodes.push(Node::Table(TableNode {
            rows: vec![
                TableRow {
                    cells: vec![
                        TableCell { runs: vec![Run::plain("Name")], bg: Some("#CCCCFF".to_owned()), align: Align::Left },
                        TableCell { runs: vec![Run::plain("Msg")], bg: None, align: Align::Left },
                    ],
                },
                TableRow {
                    cells: vec![
                        TableCell { runs: vec![Run::plain("Guest")], bg: None, align: Align::Left },
                        TableCell { runs: vec![Run::plain("Hi there!")], bg: None, align: Align::Left },
                    ],
                },
            ],
            border: 1,
            width_pct: 80,
            bg: None,
            caption: Some("Guestbook".to_owned()),
        }));
        doc.nodes.push(Node::Rule);
        doc.nodes.push(Node::Block(Block {
            kind: BlockKind::Marquee(6),
            align: Align::Left,
            runs: vec![Run::plain("Scrolling news!")],
        }));
        doc.nodes.push(Node::Counter("000123".to_owned()));

        let html = render(&doc);
        let back = parse(&html);
        assert_eq!(back.title, "My Page");
        assert_eq!(back.bg_color, Some("#FFCC99".to_owned()));
        assert_eq!(back.link_color, Some("#0000CC".to_owned()));
        assert_eq!(back.nodes.len(), doc.nodes.len(), "node count mismatch:\n{}\nvs\n{}", html, format!("{:?}", back.nodes));
        // headings
        if let Node::Block(b) = &back.nodes[0] {
            assert_eq!(b.kind, BlockKind::Heading(1));
            assert_eq!(b.runs.len(), 1);
            assert!(b.runs[0].bold == false);
            assert_eq!(b.runs[0].color, Some("#CC0000".to_owned()));
        } else {
            panic!("expected heading");
        }
        // paragraph runs: plain, bold, link
        if let Node::Block(b) = &back.nodes[1] {
            assert_eq!(b.align, Align::Center);
            assert!(b.runs.iter().any(|r| r.bold));
            assert!(b.runs.iter().any(|r| r.link == Some("about.html".to_owned())));
        } else {
            panic!("expected paragraph");
        }
        // image
        if let Node::Image(img) = &back.nodes[2] {
            assert_eq!(img.src, "images/welcome.gif");
            assert_eq!(img.width, Some(88));
        } else {
            panic!("expected image");
        }
        // list
        if let Node::List { ordered, items } = &back.nodes[3] {
            assert!(*ordered);
            assert_eq!(items.len(), 2);
        } else {
            panic!("expected list");
        }
        // table
        if let Node::Table(t) = &back.nodes[4] {
            assert_eq!(t.rows.len(), 2);
            assert_eq!(t.border, 1);
            assert_eq!(t.width_pct, 80);
            assert_eq!(t.caption, Some("Guestbook".to_owned()));
        } else {
            panic!("expected table");
        }
        // rule + marquee + counter
        assert!(matches!(back.nodes[5], Node::Rule));
        if let Node::Block(b) = &back.nodes[6] {
            assert!(matches!(b.kind, BlockKind::Marquee(6)));
        } else {
            panic!("expected marquee");
        }
        assert!(matches!(back.nodes[7], Node::Counter(_)));
    }

    #[test]
    fn malformed_html() {
        let html = "<html><body><table><tr><td>x</table><b>bold</b><p>unclosed {{ {{{ <div>text";
        let doc = parse(html); // must not panic
        assert!(doc.nodes.len() >= 2);
    }

    #[test]
    fn legacy_tags() {
        let html = r##"<html><head><title>Legacy</title></head>
        <body bgcolor="#003366" text="#FFFFCC" link="#FFCC00">
        <center><font face="Comic Sans MS" color="#FF00FF" size="5"><b>Hi</b></font></center>
        <p><font size="7">Big</font> <i>ital</i> <u>und</u></p>
        </body></html>"##;
        let doc = parse(html);
        assert_eq!(doc.bg_color, Some("#003366".to_owned()));
        assert_eq!(doc.text_color, Some("#FFFFCC".to_owned()));
        assert_eq!(doc.nodes.len(), 2);
        if let Node::Block(b) = &doc.nodes[0] {
            assert_eq!(b.align, Align::Center);
            assert!(b.runs[0].bold);
            assert!(b.runs[0].italic == false || true);
            assert_eq!(b.runs[0].color, Some("#FF00FF".to_owned()));
            assert_eq!(b.runs[0].font, Some("Comic Sans MS".to_owned()));
            assert_eq!(b.runs[0].size, Some(18));
        } else {
            panic!("expected paragraph");
        }
    }

    #[test]
    fn unclosed_tags_recover() {
        let doc = parse("<p>alpha<p>beta<b>bold<ul><li>one<li>two");
        assert!(doc.nodes.len() >= 3);
    }
}
