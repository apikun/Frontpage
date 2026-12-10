//! HTML generation and tolerant parsing (KompoZer-era markup: font tags, bgcolor attrs).

use crate::model::*;
use egui::Color32;

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()?;
        let g = u8::from_str_radix(&s[1..2], 16).ok()?;
        let b = u8::from_str_radix(&s[2..3], 16).ok()?;
        Some(Color32::from_rgb(r * 17, g * 17, b * 17))
    } else {
        named_color(s)
    }
}

fn named_color(s: &str) -> Option<Color32> {
    let c = match s.to_ascii_lowercase().as_str() {
        "black" => Color32::BLACK,
        "white" => Color32::WHITE,
        "red" => Color32::from_rgb(255, 0, 0),
        "green" => Color32::from_rgb(0, 128, 0),
        "lime" => Color32::from_rgb(0, 255, 0),
        "blue" => Color32::from_rgb(0, 0, 255),
        "yellow" => Color32::from_rgb(255, 255, 0),
        "cyan" | "aqua" => Color32::from_rgb(0, 255, 255),
        "magenta" | "fuchsia" => Color32::from_rgb(255, 0, 255),
        "gray" | "grey" => Color32::from_rgb(128, 128, 128),
        "silver" => Color32::from_rgb(192, 192, 192),
        "maroon" => Color32::from_rgb(128, 0, 0),
        "navy" => Color32::from_rgb(0, 0, 128),
        "olive" => Color32::from_rgb(128, 128, 0),
        "purple" => Color32::from_rgb(128, 0, 128),
        "teal" => Color32::from_rgb(0, 128, 128),
        "orange" => Color32::from_rgb(255, 165, 0),
        _ => return None,
    };
    Some(c)
}

pub fn encode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{00a0}' => out.push_str("&nbsp;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'&' {
            if let Some(semi) = s[i..].find(';') {
                let ent = &s[i + 1..i + semi];
                let rep = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "nbsp" => Some('\u{00a0}'),
                    "copy" => Some('\u{00a9}'),
                    "reg" => Some('\u{00ae}'),
                    "trade" => Some('\u{2122}'),
                    "mdash" => Some('\u{2014}'),
                    "ndash" => Some('\u{2013}'),
                    "hellip" => Some('\u{2026}'),
                    "laquo" => Some('\u{00ab}'),
                    "raquo" => Some('\u{00bb}'),
                    "times" => Some('\u{00d7}'),
                    "deg" => Some('\u{00b0}'),
                    "eacute" => Some('\u{00e9}'),
                    "egrave" => Some('\u{00e8}'),
                    "agrave" => Some('\u{00e0}'),
                    "ccedil" => Some('\u{00e7}'),
                    "uuml" => Some('\u{00fc}'),
                    "ouml" => Some('\u{00f6}'),
                    "auml" => Some('\u{00e4}'),
                    "szlig" => Some('\u{00df}'),
                    "euro" => Some('\u{20ac}'),
                    "pound" => Some('\u{00a3}'),
                    "yen" => Some('\u{00a5}'),
                    "cent" => Some('\u{00a2}'),
                    _ => {
                        if let Some(num) = ent.strip_prefix('#') {
                            let cp = if let Some(h) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                                u32::from_str_radix(h, 16).ok()
                            } else {
                                num.parse::<u32>().ok()
                            };
                            cp.and_then(char::from_u32)
                        } else {
                            None
                        }
                    }
                };
                if let Some(ch) = rep {
                    out.push(ch);
                    i += semi + 1;
                    continue;
                }
            }
        }
        // copy one char
        let ch_len = utf8_len(b[i]);
        out.push_str(&s[i..i + ch_len]);
        i += ch_len;
    }
    out
}

fn utf8_len(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte >> 5 == 0b110 {
        2
    } else if byte >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

fn face_name(f: Face) -> &'static str {
    match f {
        Face::Sans => "Arial, Helvetica, sans-serif",
        Face::Serif => "Times New Roman, Times, serif",
        Face::Mono => "Courier New, Courier, monospace",
    }
}

/// Inline span rendering: walk runs of identical style, emit nested tags.
fn render_inline(tb: &TextBlock, out: &mut String) {
    let chars: Vec<char> = tb.text.chars().collect();
    let len = chars.len();
    // collect styled boundaries: zero-width anchors first
    for sp in &tb.spans {
        if sp.s == sp.e {
            if let Some(a) = &sp.st.anchor {
                out.push_str(&format!("<a name=\"{}\"></a>", encode_entities(a)));
            }
        }
    }
    // build per-char style list
    let mut styles: Vec<Style> = vec![Style::default(); len];
    for sp in &tb.spans {
        if sp.s == sp.e {
            continue;
        }
        for i in sp.s..sp.e.min(len) {
            styles[i] = styles[i].merged(&sp.st);
        }
    }
    // runs of identical style
    let mut i = 0;
    while i < len {
        if chars[i] == '\u{FFFC}' {
            // image
            if let Some(img) = &styles[i].image {
                let mut tag = format!("<img src=\"{}\"", encode_entities(&img.src));
                if !img.alt.is_empty() {
                    tag.push_str(&format!(" alt=\"{}\"", encode_entities(&img.alt)));
                }
                if let Some(w) = img.w {
                    tag.push_str(&format!(" width=\"{}\"", w));
                }
                if let Some(h) = img.h {
                    tag.push_str(&format!(" height=\"{}\"", h));
                }
                tag.push_str(" border=\"0\"");
                out.push_str(&tag);
                out.push('>');
            }
            i += 1;
            continue;
        }
        let st = styles[i].clone();
        let mut j = i + 1;
        while j < len && styles[j] == st && chars[j] != '\u{FFFC}' {
            j += 1;
        }
        let text: String = chars[i..j].iter().collect();
        // open tags
        if st.link.is_some() {
            out.push_str(&format!("<a href=\"{}\">", encode_entities(st.link.as_ref().unwrap())));
        }
        if st.bold {
            out.push_str("<b>");
        }
        if st.italic {
            out.push_str("<i>");
        }
        if st.underline {
            out.push_str("<u>");
        }
        if st.strike {
            out.push_str("<s>");
        }
        if st.sup {
            out.push_str("<sup>");
        }
        if st.sub {
            out.push_str("<sub>");
        }
        if st.size.is_some() || st.face.is_some() || st.color.is_some() {
            let mut f = String::from("<font");
            if let Some(sz) = st.size {
                f.push_str(&format!(" size=\"{}\"", sz.font_num()));
            }
            if let Some(fc) = st.face {
                f.push_str(&format!(" face=\"{}\"", face_name(fc)));
            }
            if let Some(c) = st.color {
                f.push_str(&format!(" color=\"{}\"", hex(c)));
            }
            f.push('>');
            out.push_str(&f);
        }
        if let Some(bg) = st.bg {
            out.push_str(&format!("<span style=\"background-color: {}\">", hex(bg)));
        }
        // text with newline handling (do not carry unused loop var)
        for ch in text.chars() {
            match ch {
                '\n' => out.push_str("<br>"),
                '\u{00a0}' => out.push_str("&nbsp;"),
                _ => {
                    let mut buf = [0u8; 4];
                    out.push_str(ch.encode_utf8(&mut buf));
                }
            }
       }
        if st.bg.is_some() {
            out.push_str("</span>");
        }
        if st.size.is_some() || st.face.is_some() || st.color.is_some() {
            out.push_str("</font>");
        }
        if st.sub {
            out.push_str("</sub>");
        }
        if st.sup {
            out.push_str("</sup>");
        }
        if st.strike {
            out.push_str("</s>");
        }
        if st.underline {
            out.push_str("</u>");
        }
        if st.italic {
            out.push_str("</i>");
        }
        if st.bold {
            out.push_str("</b>");
        }
        if st.link.is_some() {
            out.push_str("</a>");
        }
        i = j;
    }
}

pub fn to_html(doc: &Doc) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html>\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str(&format!("<title>{}</title>\n", encode_entities(&doc.meta.title)));
    if !doc.meta.author.is_empty() {
        out.push_str(&format!(
            "<meta name=\"author\" content=\"{}\">\n",
            encode_entities(&doc.meta.author)
        ));
    }
    if !doc.meta.description.is_empty() {
        out.push_str(&format!(
            "<meta name=\"description\" content=\"{}\">\n",
            encode_entities(&doc.meta.description)
        ));
    }
    out.push_str("</head>\n");
    let mut body_attrs = String::new();
    if let Some(bg) = doc.meta.bg {
        body_attrs.push_str(&format!(" bgcolor=\"{}\"", hex(bg)));
    }
    if let Some(tc) = doc.meta.text_color {
        body_attrs.push_str(&format!(" text=\"{}\"", hex(tc)));
    }
    out.push_str(&format!("<body{}>\n", body_attrs));

    let mut open_quotes: u8 = 0;
    let mut in_list: Option<bool> = None;
    for block in &doc.blocks {
        match block {
            Block::Text(tb) => {
                let q = tb.quote;
                if q != open_quotes {
                    if let Some(o) = in_list.take() {
                        out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
                    }
                    while q > open_quotes {
                        out.push_str("<blockquote>\n");
                        open_quotes += 1;
                    }
                    while q < open_quotes {
                        out.push_str("</blockquote>\n");
                        open_quotes -= 1;
                    }
                }
                match tb.kind {
                    BlockKind::ListItem(o) => {
                        if in_list != Some(o) {
                            if let Some(po) = in_list.take() {
                                out.push_str(if po { "</ol>\n" } else { "</ul>\n" });
                            }
                            out.push_str(if o { "<ol>\n" } else { "<ul>\n" });
                            in_list = Some(o);
                        }
                        out.push_str("<li>");
                        render_inline(tb, &mut out);
                        out.push_str("</li>\n");
                        continue;
                    }
                    _ => {
                        if let Some(o) = in_list.take() {
                            out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
                        }
                    }
                }
                let tag = match tb.kind {
                    BlockKind::Paragraph => "p",
                    BlockKind::Heading(h) => match h {
                        1 => "h1",
                        2 => "h2",
                        3 => "h3",
                        4 => "h4",
                        5 => "h5",
                        _ => "h6",
                    },
                    BlockKind::Preformatted => "pre",
                    BlockKind::ListItem(_) => unreachable!(),
                };
                let align_attr = match tb.align {
                    HAlign::Left => String::new(),
                    HAlign::Center => " align=\"center\"".into(),
                    HAlign::Right => " align=\"right\"".into(),
                };
                if tb.text.is_empty() && tb.spans.iter().all(|s| s.st.anchor.is_none()) {
                    out.push_str(&format!("<p{}>&nbsp;</p>\n", align_attr));
                    continue;
                }
                out.push_str(&format!("<{}{}>", tag, align_attr));
                render_inline(tb, &mut out);
                out.push_str(&format!("</{}>\n", tag));
            }
            Block::Rule => {
                if let Some(o) = in_list.take() {
                    out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
                }
                out.push_str("<hr>\n");
            }
            Block::Table(t) => {
                if let Some(o) = in_list.take() {
                    out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
                }
                let mut attrs = format!(
                    " border=\"{}\" cellspacing=\"{}\" cellpadding=\"{}\"",
                    t.border, t.spacing, t.padding
                );
                if let Some(w) = t.width_pct {
                    attrs.push_str(&format!(" width=\"{}%\"", w));
                }
                out.push_str(&format!("<table{}>\n", attrs));
                if let Some(cap) = &t.caption {
                    out.push_str(&format!("<caption>{}</caption>\n", encode_entities(cap)));
                }
                for (ri, row) in t.rows.iter().enumerate() {
                    out.push_str("<tr>\n");
                    let header_row = row.iter().all(|c| c.header) && !row.is_empty();
                    let (tag_open, tag_close) = if header_row { ("th", "th") } else { ("td", "td") };
                    for cell in row {
                        out.push_str(&format!("<{}>", tag_open));
                        let mut tb = TextBlock::new(BlockKind::Paragraph);
                        tb.text = cell.text.clone();
                        tb.spans = cell.spans.clone();
                        render_inline(&tb, &mut out);
                        out.push_str(&format!("</{}>\n", tag_close));
                    }
                    let _ = ri;
                    out.push_str("</tr>\n");
                }
                out.push_str("</table>\n");
            }
        }
    }
    if let Some(o) = in_list.take() {
        out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
    }
    while open_quotes > 0 {
        out.push_str("</blockquote>\n");
        open_quotes -= 1;
    }
    out.push_str("</body>\n</html>\n");
    out
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    closing: bool,
    self_closing: bool,
}

impl Tag {
    fn attr(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.attrs
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == name)
            .map(|(_, v)| v.as_str())
    }
}

fn parse_tag(src: &str) -> Option<Tag> {
    let inner = src.trim().trim_start_matches('<').trim_end_matches('>');
    if inner.is_empty() {
        return None;
    }
    let self_closing = inner.ends_with('/');
    let inner = inner.trim_end_matches('/');
    let mut chars = inner.chars().peekable();
    let closing = if chars.peek() == Some(&'/') {
        chars.next();
        true
    } else {
        false
    };
    let mut name = String::new();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_lowercase());
            chars.next();
        } else {
            break;
        }
    }
    if name.is_empty() {
        return None;
    }
    let rest: String = chars.collect();
    let attrs = parse_attrs(&rest);
    Some(Tag {
        name,
        attrs,
        closing,
        self_closing,
    })
}

fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let start = i;
        while i < b.len() && b[i] != b'=' && (b[i] as char) != ' ' {
            i += 1;
        }
        let key = s[start..i].to_ascii_lowercase();
        let mut val = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                i += 1;
                let vs = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                val = s[vs..i].to_string();
                i += 1;
            } else {
                let vs = i;
                while i < b.len() && (b[i] as char) != ' ' {
                    i += 1;
                }
                val = s[vs..i].to_string();
            }
        }
        if !key.is_empty() {
            out.push((key, val));
        }
    }
    out
}

/// Style context stack entry
struct Stk {
    tag: String,
    style: Style,
    kind_open: Option<BlockKind>, // block container like p/h1/li
    list_ordered: Option<bool>,
    quote: u8,
}

pub fn from_html(src: &str) -> Doc {
    let mut doc = Doc::default();
    let mut blocks: Vec<Block> = Vec::new();

    let mut cur: Option<TextBlock> = None;
    let mut cur_style = Style::default();
    let mut cur_quote: u8 = 0;
    let mut cur_align = HAlign::Left;
    let mut stack: Vec<Stk> = Vec::new();
    let mut table_stack: Vec<Table> = Vec::new();
    let mut pending_text = String::new(); // text accumulated at current style

    fn flush_pending(pending: &mut String, cur: &mut Option<TextBlock>, style: &Style) {
        if pending.is_empty() {
            return;
        }
        // whitespace-only runs between blocks are insignificant (HTML semantics)
        if cur.is_none() && pending.chars().all(|c| c == ' ' || c == '\n' || c == '\r' || c == '\t') {
            pending.clear();
            return;
        }
        let text = std::mem::take(pending);
        let tb = cur.get_or_insert_with(|| TextBlock::new(BlockKind::Paragraph));
        let base = tb.char_len();
        let n = text.chars().count();
        tb.text.push_str(&text);
        if *style != Style::default() {
            tb.spans.push(Span {
                s: base,
                e: base + n,
                st: style.clone(),
            });
        }
    }

    fn new_block_for(tag: &str) -> Option<BlockKind> {
        Some(match tag {
            "p" | "div" | "address" | "dt" | "dd" => BlockKind::Paragraph,
            "h1" => BlockKind::Heading(1),
            "h2" => BlockKind::Heading(2),
            "h3" => BlockKind::Heading(3),
            "h4" => BlockKind::Heading(4),
            "h5" => BlockKind::Heading(5),
            "h6" => BlockKind::Heading(6),
            "pre" | "code" => BlockKind::Preformatted,
            "li" => BlockKind::ListItem(false), // fixed below by stack
            _ => return None,
        })
    }

    let bytes = src.as_bytes();
    let mut i = 0;
    let mut in_head = false;
    let mut title = String::new();
    let mut in_title = false;
    let mut in_pre = false;

    let is_ws = |c: char| c.is_whitespace() && c != '\u{00a0}';

    while i < bytes.len() {
        if bytes[i] == b'<' {
            // find '>'
            let close = match src[i..].find('>') {
                Some(k) => k,
                None => break,
            };
            let tag_src = &src[i..i + close + 1];
            i += close + 1;
            if tag_src.starts_with("<!--") {
                // comment: skip to -->
                if let Some(end) = src[i..].find("-->") {
                    i += end + 3;
                }
                continue;
            }
            let tag = match parse_tag(tag_src) {
                Some(t) => t,
                None => continue,
            };
            if tag.name == "title" {
                in_title = !tag.closing;
                continue;
            }
            if in_title {
                // handled below for text
            }
            match tag.name.as_str() {
                "html" | "body" => {
                    if !tag.closing {
                        if let Some(bg) = tag.attr("bgcolor").and_then(parse_hex) {
                            doc.meta.bg = Some(bg);
                        }
                        if let Some(tc) = tag.attr("text").and_then(parse_hex) {
                            doc.meta.text_color = Some(tc);
                        }
                    }
                    continue;
                }
                "head" => {
                    in_head = !tag.closing;
                    continue;
                }
                "meta" => {
                    if !tag.closing {
                        if tag.attr("name") == Some("author") {
                            doc.meta.author = tag.attr("content").unwrap_or("").to_string();
                        }
                        if tag.attr("name") == Some("description") {
                            doc.meta.description = tag.attr("content").unwrap_or("").to_string();
                        }
                    }
                    continue;
                }
                _ => {}
            }
            if in_head {
                continue;
            }

            if tag.name == "br" {
                flush_pending(&mut pending_text, &mut cur, &cur_style);
                if let Some(tb) = cur.as_mut() {
                    if !tb.text.is_empty() {
                        tb.text.push('\n');
                    }
                }
                continue;
            }
            if tag.name == "hr" {
                flush_pending(&mut pending_text, &mut cur, &cur_style);
                if let Some(mut tb) = cur.take() {
                    if !tb.text.is_empty() || !tb.spans.is_empty() {
                        tb.normalize();
                        blocks.push(Block::Text(tb));
                    }
                }
                blocks.push(Block::Rule);
                continue;
            }
            if tag.name == "img" && !tag.closing {
                let src_ = tag.attr("src").unwrap_or("").to_string();
                let alt = tag.attr("alt").unwrap_or("").to_string();
                let w = tag.attr("width").and_then(|v| v.trim().trim_end_matches("px").parse().ok());
                let h = tag.attr("height").and_then(|v| v.trim().trim_end_matches("px").parse().ok());
                let img = Img {
                    src: src_,
                    alt,
                    w,
                    h,
                };
                flush_pending(&mut pending_text, &mut cur, &cur_style);
                let tb = cur.get_or_insert_with(|| TextBlock::new(BlockKind::Paragraph));
                let base = tb.char_len();
                tb.text.push('\u{FFFC}');
                tb.spans.push(Span {
                    s: base,
                    e: base + 1,
                    st: Style {
                        image: Some(img),
                        ..Default::default()
                    },
                });
                continue;
            }
            if tag.name == "table" {
                flush_pending(&mut pending_text, &mut cur, &cur_style);
                if let Some(mut tb) = cur.take() {
                    if !tb.text.trim().is_empty() {
                        tb.normalize();
                        blocks.push(Block::Text(tb));
                    }
                }
                if tag.closing {
                    if let Some(t) = table_stack.pop() {
                        blocks.push(Block::Table(t));
                    }
                } else {
                    let mut t = Table::new(0, 0);
                    if let Some(b) = tag.attr("border").and_then(|v| v.parse().ok()) {
                        t.border = b;
                    }
                    if let Some(s) = tag
                        .attr("cellspacing")
                        .and_then(|v| v.parse().ok())
                    {
                        t.spacing = s;
                    }
                    if let Some(p) = tag
                        .attr("cellpadding")
                        .and_then(|v| v.parse().ok())
                    {
                        t.padding = p;
                    }
                    if let Some(w) = tag.attr("width") {
                        let w = w.trim().trim_end_matches('%');
                        if let Ok(n) = w.parse::<u8>() {
                            t.width_pct = Some(n);
                        }
                    }
                    table_stack.push(t);
                }
                continue;
            }
            if tag.name == "caption" && !table_stack.is_empty() {
                // caption text handling: treat as plain text into caption of current table
                if !tag.closing {
                    // we accumulate text via normal path but redirect: simplest - read until </caption>
                    let end = src[i..].find("</caption>").unwrap_or(src.len() - i);
                    let cap = decode_entities(&src[i..i + end]);
                    let cap = cap.split_whitespace().collect::<Vec<_>>().join(" ");
                    if let Some(t) = table_stack.last_mut() {
                        t.caption = Some(cap);
                    }
                    i += end + "</caption>".len();
                }
                continue;
            }
            if tag.name == "tr" {
                if let Some(t) = table_stack.last_mut() {
                    if !tag.closing {
                        t.rows.push(Vec::new());
                    }
                }
                continue;
            }
            if tag.name == "td" || tag.name == "th" {
                if let Some(t) = table_stack.last_mut() {
                    if tag.closing {
                        // cell text flush into cell
                        let text = std::mem::take(&mut pending_text);
                        // pending was accumulated with current style; approximate: store plain text + spans
                        let cell = Cell {
                            text: text.trim_matches('\n').to_string(),
                            spans: Vec::new(),
                            header: tag.name == "th",
                        };
                        if let Some(row) = t.rows.last_mut() {
                            row.push(cell);
                        }
                    } else {
                        pending_text.clear();
                    }
                }
                continue;
            }

            // block containers
            let opens_block = new_block_for(&tag.name).is_some() || tag.name == "blockquote" || tag.name == "ul" || tag.name == "ol";
            if opens_block {
                flush_pending(&mut pending_text, &mut cur, &cur_style);
            }
            if tag.closing {
                match tag.name.as_str() {
                    "blockquote" => {
                        cur_quote = cur_quote.saturating_sub(1);
                    }
                    "ul" | "ol" => {
                        if let Some(stk) = stack.last() {
                            if stk.tag == "ul" || stk.tag == "ol" {
                                stack.pop();
                            }
                        }
                    }
                    "li" => {
                        if let Some(mut tb) = cur.take() {
                            tb.normalize();
                            blocks.push(Block::Text(tb));
                        }
                    }
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "div" => {
                        if let Some(mut tb) = cur.take() {
                            tb.normalize();
                            blocks.push(Block::Text(tb));
                        }
                    }
                    "b" | "strong" | "i" | "em" | "u" | "s" | "strike" | "del" | "sub"
                    | "sup" | "font" | "span" | "a" => {
                        if let Some(stk) = stack.last() {
                            if stk.tag == tag.name {
                                let popped = stack.pop().unwrap();
                                cur_style = popped.style;
                                cur_quote = popped.quote;
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
            // opening tag
            match tag.name.as_str() {
                "blockquote" => {
                    cur_quote += 1;
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                }
                "ul" | "ol" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: Some(tag.name == "ol"),
                        quote: cur_quote,
                    });
                }
                "li" => {
                    let ordered = stack
                        .iter()
                        .rev()
                        .find(|s| s.list_ordered.is_some())
                        .and_then(|s| s.list_ordered)
                        .unwrap_or(false);
                    let tb = TextBlock {
                        kind: BlockKind::ListItem(ordered),
                        align: HAlign::Left,
                        quote: cur_quote,
                        text: String::new(),
                        spans: Vec::new(),
                    };
                    cur = Some(tb);
                    stack.push(Stk {
                        tag: "li".into(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                }
                "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "div" => {
                    let kind = new_block_for(&tag.name).unwrap_or(BlockKind::Paragraph);
                    let mut tb = TextBlock::new(kind);
                    tb.quote = cur_quote;
                    if let Some(a) = tag.attr("align") {
                        tb.align = match a {
                            "center" => HAlign::Center,
                            "right" => HAlign::Right,
                            _ => HAlign::Left,
                        };
                    }
                    in_pre = tag.name == "pre";
                    cur = Some(tb);
                }
                "b" | "strong" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style.bold = true;
                }
                "i" | "em" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style.italic = true;
                }
                "u" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style.underline = true;
                }
                "s" | "strike" | "del" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style.strike = true;
                }
                "sub" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style.sub = true;
                }
                "sup" => {
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style.sup = true;
                }
                "font" => {
                    let mut f = Style::default();
                    if let Some(sz) = tag.attr("size") {
                        if let Ok(n) = sz.trim().parse::<i32>() {
                            f.size = Some(match n {
                                1 => Size::Xxs,
                                2 => Size::Xs,
                                3 => Size::M,
                                4 => Size::L,
                                5 => Size::Xl,
                                6 => Size::Xxl,
                                _ => Size::Xxxl,
                            });
                        } else {
                            match sz.trim().to_ascii_lowercase().as_str() {
                                "xx-small" => f.size = Some(Size::Xxs),
                                "x-small" => f.size = Some(Size::Xs),
                                "small" => f.size = Some(Size::S),
                                "medium" => f.size = Some(Size::M),
                                "large" => f.size = Some(Size::L),
                                "x-large" => f.size = Some(Size::Xl),
                                "xx-large" => f.size = Some(Size::Xxl),
                                _ => {}
                            }
                        }
                    }
                    if let Some(fc) = tag.attr("face") {
                        f.face = Some(match fc {
                            _ if fc.to_ascii_lowercase().contains("courier") => Face::Mono,
                            _ if fc.to_ascii_lowercase().contains("times")
                                || fc.to_ascii_lowercase().contains("serif")
                                || fc.to_ascii_lowercase().contains("georgia")
                                || fc.to_ascii_lowercase().contains("roman") =>
                                Face::Serif,
                            _ => Face::Sans,
                        });
                    }
                    if let Some(c) = tag.attr("color").and_then(parse_hex) {
                        f.color = Some(c);
                    }
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style = cur_style.merged(&f);
                }
                "span" => {
                    let mut f = Style::default();
                    if let Some(style) = tag.attr("style") {
                        for decl in style.split(';') {
                            let mut kv = decl.splitn(2, ':');
                            let k = kv.next().unwrap_or("").trim().to_ascii_lowercase();
                            let v = kv.next().unwrap_or("").trim().to_string();
                            match k.as_str() {
                                "background-color" | "background" => {
                                    f.bg = parse_hex(&v);
                                }
                                "color" => {
                                    f.color = parse_hex(&v);
                                }
                                "font-weight" => {
                                    f.bold = v.contains("bold");
                                }
                                "font-style" => {
                                    f.italic = v.contains("italic");
                                }
                                "text-decoration" => {
                                    f.underline = v.contains("underline");
                                    f.strike = v.contains("line-through");
                                }
                                "font-size" => {
                                    f.size = Some(match v.trim().to_ascii_lowercase().as_str() {
                                        "xx-small" => Size::Xxs,
                                        "x-small" => Size::Xs,
                                        "small" => Size::S,
                                        "medium" | "" => Size::M,
                                        "large" => Size::L,
                                        "x-large" => Size::Xl,
                                        "xx-large" => Size::Xxl,
                                        _ => Size::M,
                                    });
                                }
                                _ => {}
                            }
                        }
                    }
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style = cur_style.merged(&f);
                }
                "a" => {
                    let mut f = Style::default();
                    if let Some(href) = tag.attr("href") {
                        f.link = Some(href.to_string());
                    }
                    if let Some(name) = tag.attr("name").or_else(|| tag.attr("id")) {
                        f.anchor = Some(name.to_string());
                    }
                    stack.push(Stk {
                        tag: tag.name.clone(),
                        style: cur_style.clone(),
                        kind_open: None,
                        list_ordered: None,
                        quote: cur_quote,
                    });
                    cur_style = cur_style.merged(&f);
                }
                _ => {} // unknown tags: transparent
            }
            continue;
        }
        // text run until next '<'
        let end = src[i..].find('<').map(|k| i + k).unwrap_or(src.len());
        let raw = &src[i..end];
        i = end;
        if in_title {
            title.push_str(&decode_entities(raw).trim());
            doc.meta.title = title.clone();
            continue;
        }
        if in_head {
            continue;
        }
        let mut text = decode_entities(raw);
        if !in_pre {
            // collapse whitespace but preserve single spaces
            let mut collapsed = String::new();
            let mut prev_ws = false;
            for ch in text.chars() {
                if is_ws(ch) {
                    if !prev_ws {
                        collapsed.push(' ');
                    }
                    prev_ws = true;
                } else {
                    collapsed.push(ch);
                    prev_ws = false;
                }
            }
            text = collapsed;
            if pending_text.ends_with(' ') && text.starts_with(' ') {
                text.remove(0);
            }
        }
        if !text.is_empty() {
            pending_text.push_str(&text);
        }
    }
    flush_pending(&mut pending_text, &mut cur, &cur_style);
    if let Some(mut tb) = cur.take() {
        tb.normalize();
        blocks.push(Block::Text(tb));
    }
    if let Some(t) = table_stack.pop() {
        blocks.push(Block::Table(t));
    }
    if doc.meta.title.is_empty() {
        doc.meta.title = "Untitled".into();
    }
    doc.blocks = blocks;
    if doc.blocks.is_empty() {
        doc.blocks.push(Block::Text(TextBlock::new(BlockKind::Paragraph)));
    }
    doc
}
