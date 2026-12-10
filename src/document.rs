//! Structured document model: the source of truth behind Design view.
//! HTML generation (html.rs) and parsing both convert to/from this model.

/// Text alignment inside a block or cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Align {
    pub fn css(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
        }
    }
}

/// One piece of formatted text.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// #RRGGBB or None
    pub color: Option<String>,
    /// highlight (background) color
    pub bg: Option<String>,
    /// font-family name
    pub font: Option<String>,
    /// pixel size override
    pub size: Option<u16>,
    /// hyperlink target
    pub link: Option<String>,
}

impl Run {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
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

    pub fn is_plain(&self) -> bool {
        !self.bold
            && !self.italic
            && !self.underline
            && self.color.is_none()
            && self.bg.is_none()
            && self.font.is_none()
            && self.size.is_none()
            && self.link.is_none()
    }
}

/// Formatting state per character, used for run-splitting utilities.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct CharFmt {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<String>,
    pub bg: Option<String>,
    pub font: Option<String>,
    pub size: Option<u16>,
    pub link: Option<String>,
}

impl CharFmt {
    pub fn of(r: &Run) -> Self {
        Self {
            bold: r.bold,
            italic: r.italic,
            underline: r.underline,
            color: r.color.clone(),
            bg: r.bg.clone(),
            font: r.font.clone(),
            size: r.size.clone(),
            link: r.link.clone(),
        }
    }
}

/// A formatting command applied to a text range (or whole block).
#[derive(Clone, Debug)]
pub enum FmtCmd {
    Bold(bool),
    Italic(bool),
    Underline(bool),
    Color(Option<String>),
    Highlight(Option<String>),
    Font(Option<String>),
    Size(Option<u16>),
    Link(Option<String>),
    ClearFormatting,
}

fn apply_cmd(fmt: &mut CharFmt, cmd: &FmtCmd) {
    match cmd {
        FmtCmd::Bold(v) => fmt.bold = *v,
        FmtCmd::Italic(v) => fmt.italic = *v,
        FmtCmd::Underline(v) => fmt.underline = *v,
        FmtCmd::Color(c) => fmt.color = c.clone(),
        FmtCmd::Highlight(c) => fmt.bg = c.clone(),
        FmtCmd::Font(f) => fmt.font = f.clone(),
        FmtCmd::Size(s) => fmt.size = *s,
        FmtCmd::Link(l) => fmt.link = l.clone(),
        FmtCmd::ClearFormatting => {
            *fmt = CharFmt {
                link: fmt.link.clone(),
                ..Default::default()
            };
        }
    }
}

/// Apply a formatting command to `runs`, limited to the char range `sel`
/// (None = whole block). Returns new runs, merged.
pub fn fmt_runs(runs: &[Run], sel: Option<(usize, usize)>, cmd: &FmtCmd) -> Vec<Run> {
    let text: Vec<char> = runs.iter().flat_map(|r| r.text.chars()).collect();
    let fmts: Vec<CharFmt> = runs
        .iter()
        .flat_map(|r| std::iter::repeat(CharFmt::of(r)).take(r.text.chars().count()))
        .collect();
    let (start, end) = match sel {
        Some((a, b)) => (a.min(b), a.max(b).min(text.len())),
        None => (0, text.len()),
    };
    let mut out_fmts = Vec::with_capacity(fmts.len());
    for (i, f) in fmts.into_iter().enumerate() {
        let mut f = f;
        if i >= start && i < end {
            apply_cmd(&mut f, cmd);
        }
        out_fmts.push(f);
    }
    group_chars(&text, &out_fmts)
}

fn group_chars(chars: &[char], fmts: &[CharFmt]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (ch, fmt) in chars.iter().zip(fmts.iter()) {
        let append = match runs.last() {
            Some(last) => CharFmt::of(last) == *fmt,
            None => false,
        };
        if append && !runs.is_empty() {
            runs.last_mut().unwrap().text.push(*ch);
        } else {
            runs.push(Run {
                text: ch.to_string(),
                bold: fmt.bold,
                italic: fmt.italic,
                underline: fmt.underline,
                color: fmt.color.clone(),
                bg: fmt.bg.clone(),
                font: fmt.font.clone(),
                size: fmt.size,
                link: fmt.link.clone(),
            });
        }
    }
    normalize_runs(&mut runs);
    runs
}

/// Merge adjacent same-format runs and drop empty ones.
pub fn normalize_runs(runs: &mut Vec<Run>) {
    runs.retain(|r| !r.text.is_empty());
    let mut i = 1;
    while i < runs.len() {
        if CharFmt::of(&runs[i]) == CharFmt::of(&runs[i - 1]) {
            let (l, r) = runs.split_at_mut(i);
            l[i - 1].text.push_str(&r[0].text);
            runs.remove(i);
        } else {
            i += 1;
        }
    }
}

pub fn runs_to_string(runs: &[Run]) -> String {
    let mut s = String::new();
    for r in runs {
        s.push_str(&r.text);
    }
    s
}

/// Rebuild runs after the block text was edited as plain text.
/// Formatting of unchanged prefix/suffix is preserved; typed text
/// adopts the formatting of the character at the edit point.
pub fn edit_text(runs: &[Run], new_text: &str) -> Vec<Run> {
    let old: Vec<char> = runs.iter().flat_map(|r| r.text.chars()).collect();
    let new: Vec<char> = new_text.chars().collect();
    let fmts: Vec<CharFmt> = runs
        .iter()
        .flat_map(|r| std::iter::repeat(CharFmt::of(r)).take(r.text.chars().count()))
        .collect();

    let mut pre = 0usize;
    while pre < old.len() && pre < new.len() && old[pre] == new[pre] {
        pre += 1;
    }
    let mut suf = 0usize;
    while suf < old.len() - pre && suf < new.len() - pre {
        if old[old.len() - 1 - suf] == new[new.len() - 1 - suf] {
            suf += 1;
        } else {
            break;
        }
    }

    let mid_fmt = if !fmts.is_empty() {
        fmts[pre.min(fmts.len() - 1)].clone()
    } else {
        CharFmt::default()
    };

    let mut chars: Vec<char> = Vec::new();
    let mut out_fmts: Vec<CharFmt> = Vec::new();
    for i in 0..pre {
        chars.push(old[i]);
        out_fmts.push(fmts[i].clone());
    }
    for i in pre..new.len().saturating_sub(suf) {
        chars.push(new[i]);
        out_fmts.push(mid_fmt.clone());
    }
    for i in (old.len() - suf)..old.len() {
        chars.push(old[i]);
        out_fmts.push(fmts[i].clone());
    }
    group_chars(&chars, &out_fmts)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    Marquee(u32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Block {
    pub kind: BlockKind,
    pub align: Align,
    pub runs: Vec<Run>,
}

impl Block {
    pub fn paragraph(runs: Vec<Run>) -> Self {
        Self {
            kind: BlockKind::Paragraph,
            align: Align::Left,
            runs,
        }
    }
    pub fn heading(level: u8, runs: Vec<Run>) -> Self {
        Self {
            kind: BlockKind::Heading(level.clamp(1, 6)),
            align: Align::Left,
            runs,
        }
    }
    pub fn text(&self) -> String {
        runs_to_string(&self.runs)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ImageNode {
    /// relative or absolute source path
    pub src: String,
    pub alt: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// optional link wrapper
    pub href: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TableCell {
    pub runs: Vec<Run>,
    pub bg: Option<String>,
    pub align: Align,
}

impl TableCell {
    pub fn empty() -> Self {
        Self {
            runs: vec![Run::plain("")],
            bg: None,
            align: Align::Left,
        }
    }
    pub fn text(&self) -> String {
        runs_to_string(&self.runs)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TableNode {
    pub rows: Vec<TableRow>,
    pub border: u32,
    pub width_pct: u32,
    pub bg: Option<String>,
    pub caption: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Node {
    Block(Block),
    Image(ImageNode),
    List {
        ordered: bool,
        items: Vec<Vec<Run>>,
    },
    Table(TableNode),
    Rule,
    /// Retro visitor counter (renders as an LED box; static text in export).
    Counter(String),
}

impl Node {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Node::Block(b) => match b.kind {
                BlockKind::Paragraph => "Paragraph",
                BlockKind::Heading(_) => "Heading",
                BlockKind::Marquee(_) => "Marquee",
            },
            Node::Image(_) => "Image",
            Node::List { ordered, .. } => {
                if *ordered {
                    "Numbered list"
                } else {
                    "Bulleted list"
                }
            }
            Node::Table(_) => "Table",
            Node::Rule => "Horizontal rule",
            Node::Counter(_) => "Visitor counter",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Document {
    pub title: String,
    pub bg_color: Option<String>,
    pub bg_image: Option<String>,
    pub text_color: Option<String>,
    pub link_color: Option<String>,
    pub vlink_color: Option<String>,
    pub nodes: Vec<Node>,
}

impl Document {
    pub fn blank() -> Self {
        Self {
            title: "New Page 1".to_owned(),
            ..Default::default()
        }
    }

    pub fn plain_text(&self) -> String {
        let mut s = String::new();
        for n in &self.nodes {
            match n {
                Node::Block(b) => {
                    s.push_str(&b.text());
                    s.push('\n');
                }
                Node::Image(img) => {
                    s.push_str(&img.alt);
                    s.push('\n');
                }
                Node::List { items, .. } => {
                    for it in items {
                        s.push_str(&runs_to_string(it));
                        s.push('\n');
                    }
                }
                Node::Table(t) => {
                    for row in &t.rows {
                        for c in &row.cells {
                            s.push_str(&c.text());
                            s.push(' ');
                        }
                        s.push('\n');
                    }
                }
                Node::Rule => {}
                Node::Counter(d) => {
                    s.push_str(d);
                    s.push('\n');
                }
            }
        }
        s
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_text_preserves_formatting() {
        let runs = vec![
            Run {
                text: "hello ".into(),
                bold: true,
                ..Default::default()
            },
            Run::plain("world"),
        ];
        let out = edit_text(&runs, "hello beautiful world");
        assert_eq!(runs_to_string(&out), "hello beautiful world");
        assert!(out[0].bold);
        assert!(!out.last().unwrap().bold);
    }

    #[test]
    fn fmt_runs_range() {
        let runs = vec![Run::plain("abcdef")];
        let out = fmt_runs(&runs, Some((2, 4)), &FmtCmd::Bold(true));
        assert_eq!(runs_to_string(&out), "abcdef");
        assert!(!out[0].bold);
        assert!(out[1].bold);
        assert!(!out[2].bold);
    }

    #[test]
    fn normalize_merges() {
        let mut runs = vec![Run::plain("a"), Run::plain("b"), Run::plain("")];
        runs[0].bold = true;
        runs[1].bold = true;
        normalize_runs(&mut runs);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "ab");
    }
}
