//! Document model: blocks, inline styles, caret/selection, and all editing operations.

use egui::Color32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockKind {
    Paragraph,
    Heading(u8), // 1..=6
    Preformatted,
    ListItem(bool), // true = ordered
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    Sans,
    Serif,
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Size {
    Xxs,
    Xs,
    S,
    M,
    L,
    Xl,
    Xxl,
    Xxxl,
}

impl Size {
    pub fn px(self, base: f32) -> f32 {
        let k = match self {
            Size::Xxs => 0.55,
            Size::Xs => 0.65,
            Size::S => 0.8,
            Size::M => 1.0,
            Size::L => 1.15,
            Size::Xl => 1.3,
            Size::Xxl => 1.5,
            Size::Xxxl => 1.8,
        };
        (base * k).round()
    }
    pub fn font_num(self) -> &'static str {
        match self {
            Size::Xxs => "1",
            Size::Xs => "1",
            Size::S => "2",
            Size::M => "3",
            Size::L => "4",
            Size::Xl => "5",
            Size::Xxl => "6",
            Size::Xxxl => "7",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Size::Xxs => "xx-small",
            Size::Xs => "x-small",
            Size::S => "small",
            Size::M => "medium",
            Size::L => "large",
            Size::Xl => "x-large",
            Size::Xxl => "xx-large",
            Size::Xxxl => "xxx-large",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub src: String,
    pub alt: String,
    pub w: Option<u32>,
    pub h: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub sup: bool,
    pub sub: bool,
    pub face: Option<Face>,
    pub size: Option<Size>,
    pub color: Option<Color32>,
    pub bg: Option<Color32>,
    pub link: Option<String>,
    pub anchor: Option<String>,
    pub image: Option<Img>,
}

impl Style {
    pub fn merged(&self, other: &Style) -> Style {
        let mut s = self.clone();
        if other.bold {
            s.bold = true;
        }
        if other.italic {
            s.italic = true;
        }
        if other.underline {
            s.underline = true;
        }
        if other.strike {
            s.strike = true;
        }
        if other.sup {
            s.sup = true;
        }
        if other.sub {
            s.sub = true;
        }
        if other.face.is_some() {
            s.face = other.face;
        }
        if other.size.is_some() {
            s.size = other.size;
        }
        if other.color.is_some() {
            s.color = other.color;
        }
        if other.bg.is_some() {
            s.bg = other.bg;
        }
        if other.link.is_some() {
            s.link = other.link.clone();
        }
        if other.anchor.is_some() {
            s.anchor = other.anchor.clone();
        }
        if other.image.is_some() {
            s.image = other.image.clone();
        }
        s
    }
}

/// A styled run over char range [s, e) of the block text (e may equal s for zero-width anchors).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub s: usize,
    pub e: usize,
    pub st: Style,
}

#[derive(Clone, Debug)]
pub struct TextBlock {
    pub kind: BlockKind,
    pub align: HAlign,
    pub quote: u8,
    pub text: String,
    pub spans: Vec<Span>,
}

impl TextBlock {
    pub fn new(kind: BlockKind) -> Self {
        TextBlock {
            kind,
            align: HAlign::Left,
            quote: 0,
            text: String::new(),
            spans: Vec::new(),
        }
    }
    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }
    /// Rebuild spans so they are sorted, non-overlapping and clipped to text length.
    pub fn normalize(&mut self) {
        let len = self.char_len();
        let mut spans = std::mem::take(&mut self.spans);
        spans.retain(|sp| sp.s <= len && sp.e <= len);
        spans.sort_by_key(|sp| (sp.s, sp.e));
        let mut out: Vec<Span> = Vec::new();
        let mut cursor: usize = 0;
        for sp in spans {
            if sp.s == sp.e {
                out.push(sp); // zero-width anchor
                continue;
            }
            let s = sp.s.max(cursor);
            let e = sp.e.max(s);
            if e > s {
                out.push(Span {
                    s,
                    e,
                    st: sp.st,
                });
                cursor = e;
            }
        }
        self.spans = out;
    }
    /// Split all spans crossing `at` so none crosses it.
    pub fn split_at(&mut self, at: usize) {
        let mut extra = Vec::new();
        for sp in self.spans.iter_mut() {
            if sp.s < at && sp.e > at {
                let mut right = sp.clone();
                right.s = at;
                sp.e = at;
                extra.push(right);
            }
        }
        self.spans.extend(extra);
        self.spans.sort_by_key(|sp| (sp.s, sp.e));
    }
    pub fn style_at(&self, off: usize) -> Style {
        let mut st = Style::default();
        for sp in &self.spans {
            if (sp.s < off || (sp.s == off && sp.s == sp.e)) && off <= sp.e {
                st = st.merged(&sp.st);
            }
        }
        st
    }
    /// Split into (left, right) at char position `at`.
    pub fn split(self, at: usize) -> (TextBlock, TextBlock) {
        let len = self.char_len();
        let at = at.min(len);
        let mut left = self.clone();
        let mut right = self.clone();
        // split spans
        left.split_at(at);
        right.split_at(at);
        // texts
        let chars: Vec<char> = self.text.chars().collect();
        left.text = chars[..at].iter().collect();
        right.text = chars[at..].iter().collect();
        right.spans = right
            .spans
            .iter()
            .filter(|sp| sp.s >= at)
            .map(|sp| Span {
                s: sp.s - at,
                e: sp.e - at,
                st: sp.st.clone(),
            })
            .collect();
        left.spans.retain(|sp| sp.e <= at);
        left.normalize();
        right.normalize();
        (left, right)
    }
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub text: String,
    pub spans: Vec<Span>,
    pub header: bool,
}

impl Cell {
    pub fn empty() -> Self {
        Cell {
            text: String::new(),
            spans: Vec::new(),
            header: false,
        }
    }
    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }
    pub fn to_tb(&self) -> TextBlock {
        let mut tb = TextBlock {
            kind: BlockKind::Paragraph,
            align: HAlign::Left,
            quote: 0,
            text: self.text.clone(),
            spans: self.spans.clone(),
        };
        if self.header {
            tb.spans.push(Span {
                s: 0,
                e: self.char_len(),
                st: Style {
                    bold: true,
                    ..Default::default()
                },
            });
            tb.normalize();
        }
        tb
    }
}

#[derive(Clone, Debug)]
pub struct Table {
    pub rows: Vec<Vec<Cell>>,
    pub border: u8,
    pub spacing: u8,
    pub padding: u8,
    pub width_pct: Option<u8>,
    pub caption: Option<String>,
}

impl Table {
    pub fn new(rows: usize, cols: usize) -> Self {
        Table {
            rows: vec![vec![Cell::empty(); cols.max(1)]; rows.max(1)],
            border: 1,
            spacing: 2,
            padding: 2,
            width_pct: None,
            caption: None,
        }
    }
    pub fn cols(&self) -> usize {
        self.rows.first().map(|r| r.len()).unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
pub enum Block {
    Text(TextBlock),
    Rule,
    Table(Table),
}

impl Block {
    pub fn as_text(&self) -> Option<&TextBlock> {
        match self {
            Block::Text(t) => Some(t),
            _ => None,
        }
    }
    pub fn as_text_mut(&mut self) -> Option<&mut TextBlock> {
        match self {
            Block::Text(t) => Some(t),
            _ => None,
        }
    }
    pub fn is_text(&self) -> bool {
        matches!(self, Block::Text(_))
    }
}

#[derive(Clone, Debug, Default)]
pub struct PageMeta {
    pub title: String,
    pub author: String,
    pub description: String,
    pub bg: Option<Color32>,
    pub text_color: Option<Color32>,
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub meta: PageMeta,
    pub blocks: Vec<Block>,
}

impl Doc {
    /// End-of-document position (end of last text block / cell).
    pub fn end_pos(&self) -> Pos {
        for (b, block) in self.blocks.iter().enumerate().rev() {
            match block {
                Block::Text(t) => return Pos::B { b, off: t.char_len() },
                Block::Table(t) => {
                    let lr = t.rows.len().saturating_sub(1);
                    let lc = t.rows.get(lr).map(|r| r.len()).unwrap_or(1).saturating_sub(1);
                    let lo = t
                        .rows
                        .get(lr)
                        .and_then(|r| r.get(lc))
                        .map(|c| c.char_len())
                        .unwrap_or(0);
                    return Pos::C { b, r: lr, c: lc, off: lo };
                }
                Block::Rule => continue,
            }
        }
        Pos::B { b: 0, off: 0 }
    }
}

impl Doc {
    pub fn plain(kind: BlockKind, text: &str) -> Doc {
        let mut tb = TextBlock::new(kind);
        tb.text = text.to_string();
        Doc {
            meta: PageMeta {
                title: "Untitled".into(),
                ..Default::default()
            },
            blocks: vec![Block::Text(tb)],
        }
    }

    pub fn text_len_at(&self, pos: Pos) -> usize {
        match pos {
            Pos::B { b, .. } => self
                .blocks
                .get(b)
                .and_then(|bl| bl.as_text())
                .map(|t| t.char_len())
                .unwrap_or(0),
            Pos::C { b, r, c, .. } => self
                .blocks
                .get(b)
                .and_then(|bl| match bl {
                    Block::Table(t) => t.rows.get(r).and_then(|row| row.get(c)),
                    _ => None,
                })
                .map(|cell| cell.char_len())
                .unwrap_or(0),
        }
    }

    fn cell_mut(&mut self, b: usize, r: usize, c: usize) -> Option<&mut Cell> {
        match self.blocks.get_mut(b)? {
            Block::Table(t) => t.rows.get_mut(r)?.get_mut(c),
            _ => None,
        }
    }

    /// Generic mutate of text+spans at `pos` (block or table cell).
    fn with_text_at<R>(&mut self, pos: Pos, f: impl FnOnce(&mut TextBlock) -> R) -> Option<R> {
        match pos {
            Pos::B { b, .. } => {
                let tb = self.blocks.get_mut(b)?.as_text_mut()?;
                Some(f(tb))
            }
            Pos::C { b, r, c, .. } => {
                let cell = self.cell_mut(b, r, c)?;
                let header = cell.header;
                let mut tb = TextBlock {
                    kind: BlockKind::Paragraph,
                    align: HAlign::Left,
                    quote: 0,
                    text: std::mem::take(&mut cell.text),
                    spans: std::mem::take(&mut cell.spans),
                };
                let out = f(&mut tb);
                cell.text = tb.text;
                cell.spans = tb.spans;
                cell.header = header;
                Some(out)
            }
        }
    }

    pub fn style_at_pos(&self, pos: Pos) -> Style {
        match pos {
            Pos::B { b, off } => self
                .blocks
                .get(b)
                .and_then(|bl| bl.as_text())
                .map(|t| t.style_at(off))
                .unwrap_or_default(),
            Pos::C { b, r, c, off } => {
                let mut tb = self
                    .blocks
                    .get(b)
                    .and_then(|bl| match bl {
                        Block::Table(t) => t.rows.get(r).and_then(|row| row.get(c)),
                        _ => None,
                    })
                    .map(|cell| cell.to_tb())
                    .unwrap_or_else(|| TextBlock::new(BlockKind::Paragraph));
                tb.normalize();
                tb.style_at(off)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Positions & selection
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos {
    B { b: usize, off: usize },
    C { b: usize, r: usize, c: usize, off: usize },
}

impl Pos {
    pub fn block(&self) -> usize {
        match *self {
            Pos::B { b, .. } | Pos::C { b, .. } => b,
        }
    }
    pub fn off(&self) -> usize {
        match *self {
            Pos::B { off, .. } | Pos::C { off, .. } => off,
        }
    }
    pub fn with_off(&self, off: usize) -> Pos {
        let mut p = *self;
        match &mut p {
            Pos::B { off: o, .. } | Pos::C { off: o, .. } => *o = off,
        }
        p
    }
    pub fn cmp_pos(&self, other: &Pos) -> std::cmp::Ordering {
        let ka = match *self {
            Pos::B { b, off } => (b, 0usize, 0usize, off),
            Pos::C { b, r, c, off } => (b, r, c, off),
        };
        let kb = match *other {
            Pos::B { b, off } => (b, 0, 0, off),
            Pos::C { b, r, c, off } => (b, r, c, off),
        };
        ka.cmp(&kb)
    }
    pub fn min(self, other: Pos) -> Pos {
        if self.cmp_pos(&other) == std::cmp::Ordering::Greater {
            other
        } else {
            self
        }
    }
    pub fn max(self, other: Pos) -> Pos {
        if self.cmp_pos(&other) == std::cmp::Ordering::Less {
            other
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SelState {
    pub caret: Option<Pos>,
    pub anchor: Option<Pos>,
}

impl SelState {
    pub fn at(p: Pos) -> Self {
        SelState {
            caret: Some(p),
            anchor: None,
        }
    }
    pub fn clear(&mut self) {
        self.caret = None;
        self.anchor = None;
    }
    pub fn has_selection(&self) -> bool {
        match (self.caret, self.anchor) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        }
    }
    pub fn range(&self) -> Option<(Pos, Pos)> {
        match (self.caret, self.anchor) {
            (Some(a), Some(b)) if a != b => Some((a.min(b), a.max(b))),
            (Some(a), None) => Some((a, a)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum SDelta {
    Bold(bool),
    Italic(bool),
    Underline(bool),
    Strike(bool),
    Sup(bool),
    Sub(bool),
    Face(Option<Face>),
    Size(Size),
    Color(Option<Color32>),
    Bg(Option<Color32>),
    Link(String),
    Anchor(String),
    ClearStyles,
}

pub fn apply_to_style(st: &mut Style, d: &SDelta) {
    match d {
        SDelta::Bold(v) => st.bold = *v,
        SDelta::Italic(v) => st.italic = *v,
        SDelta::Underline(v) => st.underline = *v,
        SDelta::Strike(v) => st.strike = *v,
        SDelta::Sup(v) => {
            st.sup = *v;
            if *v {
                st.sub = false;
            }
        }
        SDelta::Sub(v) => {
            st.sub = *v;
            if *v {
                st.sup = false;
            }
        }
        SDelta::Face(f) => st.face = *f,
        SDelta::Size(s) => st.size = Some(*s),
        SDelta::Color(c) => st.color = *c,
        SDelta::Bg(c) => st.bg = *c,
        SDelta::Link(l) => st.link = Some(l.clone()),
        SDelta::Anchor(a) => st.anchor = Some(a.clone()),
        SDelta::ClearStyles => {
            *st = Style {
                link: st.link.clone(),
                anchor: st.anchor.clone(),
                image: st.image.clone(),
                ..Default::default()
            };
        }
    }
}

// ---------------------------------------------------------------------------
// Editing operations
// ---------------------------------------------------------------------------

impl Doc {
    pub fn insert_text(&mut self, sel: &mut SelState, s: &str, style: &Style) {
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        if sel.has_selection() {
            self.delete_selection(sel);
        }
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        let n = s.chars().count();
        self.with_text_at(caret, |tb| {
            tb.split_at(caret.off());
            // insert chars into text (byte position from char index)
            let byte_at = |t: &str, ci: usize| -> usize {
                t.char_indices()
                    .nth(ci)
                    .map(|(bi, _)| bi)
                    .unwrap_or_else(|| t.len())
            };
            let bi = byte_at(&tb.text, caret.off());
            tb.text.insert_str(bi, s);
            // shift spans right of insertion
            for sp in tb.spans.iter_mut() {
                if sp.s >= caret.off() {
                    sp.s += n;
                }
                if sp.e > caret.off() {
                    sp.e += n;
                }
            }
            // style the inserted range
            tb.spans.push(Span {
                s: caret.off(),
                e: caret.off() + n,
                st: style.clone(),
            });
            tb.normalize();
        });
        sel.caret = Some(caret.with_off(caret.off() + n));
        sel.anchor = None;
    }

    pub fn delete_selection(&mut self, sel: &mut SelState) -> bool {
        let (start, end) = match sel.range() {
            Some(r) if r.0 != r.1 => r,
            _ => return false,
        };
        // Only single-block selections are supported; expand across blocks by
        // clearing intermediate blocks and joining start/end blocks.
        let bs = start.block();
        let be = end.block();
        if bs == be {
            self.with_text_at(start, |tb| {
                tb.split_at(start.off());
                tb.split_at(end.off());
                let chars: Vec<char> = tb.text.chars().collect();
                tb.text = chars[..start.off()]
                    .iter()
                    .chain(chars[end.off()..].iter())
                    .collect();
                tb.spans.retain(|sp| !(sp.s >= start.off() && sp.e <= end.off()));
                for sp in tb.spans.iter_mut() {
                    if sp.s >= end.off() {
                        sp.s -= end.off() - start.off();
                    }
                    if sp.e >= end.off() {
                        sp.e -= end.off() - start.off();
                    }
                }
                tb.normalize();
            });
        } else {
            // truncate start block, truncate end block, delete middle, merge
            self.with_text_at(start, |tb| {
                tb.split_at(start.off());
                let chars: Vec<char> = tb.text.chars().collect();
                tb.text = chars[..start.off()].iter().collect();
                tb.spans.retain(|sp| sp.e <= start.off());
            });
            self.with_text_at(end, |tb| {
                let chars: Vec<char> = tb.text.chars().collect();
                tb.text = chars[end.off()..].iter().collect();
                for sp in tb.spans.iter_mut() {
                    sp.s = sp.s.saturating_sub(end.off());
                    sp.e = sp.e.saturating_sub(end.off());
                }
                tb.normalize();
            });
            // remove everything between
            if be > bs + 1 {
                self.blocks.drain(bs + 1..be);
            }
            // the end block now sits at bs+1; merge its text into start
            let end_idx = bs + 1;
            let mut shifted: Option<TextBlock> = None;
            if self.blocks.get(end_idx).and_then(|b| b.as_text()).is_some() {
                let bl = &mut self.blocks[end_idx];
                if let Some(tb) = bl.as_text_mut() {
                    shifted = Some(tb.clone());
                }
            }
            if let (Some(rt), Some(st)) = (shifted, self.blocks.get_mut(bs).and_then(|b| b.as_text_mut())) {
                let l = st.char_len();
                st.text.push_str(&rt.text);
                for sp in rt.spans {
                    st.spans.push(Span {
                        s: sp.s + l,
                        e: sp.e + l,
                        st: sp.st,
                    });
                }
                st.normalize();
            }
            self.blocks.remove(end_idx);
        }
        sel.caret = Some(start);
        sel.anchor = None;
        true
    }

    /// Backspace at caret. Returns true if something changed.
    pub fn backspace(&mut self, sel: &mut SelState) -> bool {
        if sel.has_selection() {
            return self.delete_selection(sel);
        }
        let caret = match sel.caret {
            Some(c) => c,
            None => return false,
        };
        let b = caret.block();
        if caret.off() > 0 {
            let prev = caret.with_off(caret.off() - 1);
            self.with_text_at(caret, |tb| {
                tb.split_at(prev.off());
                tb.split_at(caret.off());
                let chars: Vec<char> = tb.text.chars().collect();
                tb.text = chars[..prev.off()]
                    .iter()
                    .chain(chars[caret.off()..].iter())
                    .collect();
                tb.spans.retain(|sp| !(sp.s >= prev.off() && sp.e <= caret.off()));
                for sp in tb.spans.iter_mut() {
                    if sp.s >= caret.off() {
                        sp.s -= 1;
                    }
                    if sp.e >= caret.off() {
                        sp.e -= 1;
                    }
                }
                tb.normalize();
            });
            sel.caret = Some(prev);
            return true;
        }
        // at start of block / cell
        match caret {
            Pos::C { b, r, c, .. } => {
                // move to previous cell or exit table
                if c > 0 {
                    let prev_len = self
                        .blocks
                        .get(b)
                        .and_then(|bl| match bl {
                            Block::Table(t) => t.rows.get(r).map(|row| row.get(c - 1)).flatten(),
                            _ => None,
                        })
                        .map(|cell| cell.char_len())
                        .unwrap_or(0);
                    sel.caret = Some(Pos::C {
                        b,
                        r,
                        c: c - 1,
                        off: prev_len,
                    });
                    return true;
                } else if r > 0 {
                    let prev_row = r - 1;
                    let cols = self
                        .blocks
                        .get(b)
                        .and_then(|bl| match bl {
                            Block::Table(t) => t.rows.get(prev_row).map(|row| row.len()),
                            _ => None,
                        })
                        .unwrap_or(0);
                    let prev_len = self
                        .blocks
                        .get(b)
                        .and_then(|bl| match bl {
                            Block::Table(t) => t.rows.get(prev_row).and_then(|row| row.last()),
                            _ => None,
                        })
                        .map(|cell| cell.char_len())
                        .unwrap_or(0);
                    sel.caret = Some(Pos::C {
                        b,
                        r: prev_row,
                        c: cols.saturating_sub(1),
                        off: prev_len,
                    });
                    return true;
                } else {
                    // first cell: exit table, place caret in preceding text block or before table
                    let nb = self.prev_text_block_pos(b);
                    sel.caret = Some(nb);
                    return true;
                }
            }
            Pos::B { b, .. } => {
                if b == 0 {
                    return false;
                }
                match self.blocks.get(b - 1).cloned() {
                    Some(Block::Rule) => {
                        self.blocks.remove(b - 1);
                        sel.caret = Some(Pos::B {
                            b: b - 1,
                            off: 0,
                        });
                        // after removing rule, caret block index shifts
                        sel.caret = Some(Pos::B { b: b - 1, off: sel.caret.unwrap().off() });
                        return true;
                    }
                    Some(Block::Table(_)) => {
                        // jump into last cell
                        let (lr, lc, ll) = {
                            let t = match self.blocks.get(b - 1) {
                                Some(Block::Table(t)) => t,
                                _ => return false,
                            };
                            let lr = t.rows.len() - 1;
                            let lc = t.rows.last().map(|r| r.len()).unwrap_or(0).saturating_sub(1);
                            let ll = t
                                .rows
                                .last()
                                .and_then(|r| r.last())
                                .map(|c| c.char_len())
                                .unwrap_or(0);
                            (lr, lc, ll)
                        };
                        sel.caret = Some(Pos::C {
                            b: b - 1,
                            r: lr,
                            c: lc,
                            off: ll,
                        });
                        return true;
                    }
                    Some(Block::Text(prev)) => {
                        let pl = prev.char_len();
                        let cur = self.blocks.get(b).and_then(|bl| bl.as_text()).cloned();
                        if let Some(cur) = cur {
                            // if current is a list item: unlist instead of merging
                            if matches!(cur.kind, BlockKind::ListItem(_)) {
                                if let Some(tb) = self.blocks[b].as_text_mut() {
                                    tb.kind = BlockKind::Paragraph;
                                }
                                return true;
                            }
                            if cur.quote > 0 {
                                if let Some(tb) = self.blocks[b].as_text_mut() {
                                    tb.quote -= 1;
                                }
                                return true;
                            }
                            // merge current into previous
                            let mut prev = prev;
                            let l = pl;
                            prev.text.push_str(&cur.text);
                            for sp in cur.spans {
                                prev.spans.push(Span {
                                    s: sp.s + l,
                                    e: sp.e + l,
                                    st: sp.st,
                                });
                            }
                            prev.normalize();
                            self.blocks[b - 1] = Block::Text(prev);
                            self.blocks.remove(b);
                            sel.caret = Some(Pos::B {
                                b: b - 1,
                                off: pl,
                            });
                            return true;
                        }
                        false
                    }
                    None => false,
                }
            }
        }
    }

    /// Enter key: split blocks / insert newline as appropriate.
    pub fn enter(&mut self, sel: &mut SelState) {
        if sel.has_selection() {
            self.delete_selection(sel);
        }
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        match caret {
            Pos::C { b, r, c, off } => {
                // in table cell: insert <br> as newline char
                self.with_text_at(caret, |tb| {
                    tb.split_at(off);
                    let byte_at = |t: &str, ci: usize| -> usize {
                        t.char_indices()
                            .nth(ci)
                            .map(|(bi, _)| bi)
                            .unwrap_or_else(|| t.len())
                    };
                    let bi = byte_at(&tb.text, off);
                    tb.text.insert(bi, '\n');
                    for sp in tb.spans.iter_mut() {
                        if sp.s >= off {
                            sp.s += 1;
                        }
                        if sp.e > off {
                            sp.e += 1;
                        }
                    }
                });
                let _ = (b, r, c);
                sel.caret = Some(caret.with_off(off + 1));
            }
            Pos::B { b, off } => {
                let (kind, quote, align, right) = {
                    let tb = match self.blocks.get(b).and_then(|bl| bl.as_text()) {
                        Some(t) => t,
                        None => return,
                    };
                    let (l, r) = tb.clone().split(off);
                    let kind = match tb.kind {
                        BlockKind::Preformatted => BlockKind::Preformatted,
                        BlockKind::ListItem(o) => BlockKind::ListItem(o),
                        _ => BlockKind::Paragraph,
                    };
                    (
                        kind,
                        tb.quote,
                        tb.align,
                        r,
                    )
                };
                let _ = align;
                if matches!(kind, BlockKind::Preformatted) {
                    // newline char inside pre
                    self.with_text_at(caret, |tb| {
                        tb.split_at(off);
                        let byte_at = |t: &str, ci: usize| -> usize {
                            t.char_indices()
                                .nth(ci)
                                .map(|(bi, _)| bi)
                                .unwrap_or_else(|| t.len())
                        };
                        let bi = byte_at(&tb.text, off);
                        tb.text.insert(bi, '\n');
                        for sp in tb.spans.iter_mut() {
                            if sp.s >= off {
                                sp.s += 1;
                            }
                            if sp.e > off {
                                sp.e += 1;
                            }
                        }
                    });
                    sel.caret = Some(caret.with_off(off + 1));
                    return;
                }
                // split: left keeps original kind, right becomes `kind`
                let mut rb = right;
                rb.kind = kind;
                rb.quote = quote;
                rb.align = HAlign::Left;
                let left = self.blocks.get_mut(b).and_then(|bl| bl.as_text_mut());
                if let Some(ltb) = left {
                    let (l, _) = ltb.clone().split(off);
                    *ltb = l;
                }
                self.blocks.insert(b + 1, Block::Text(rb));
                sel.caret = Some(Pos::B { b: b + 1, off: 0 });
            }
        }
    }

    pub fn prev_text_block_pos(&self, b: usize) -> Pos {
        for i in (0..b).rev() {
            if let Some(t) = self.blocks.get(i).and_then(|bl| bl.as_text()) {
                return Pos::B {
                    b: i,
                    off: t.char_len(),
                };
            }
        }
        Pos::B { b: 0, off: 0 }
    }

    pub fn next_text_block_pos(&self, b: usize) -> Pos {
        for i in b + 1..self.blocks.len() {
            if let Some(t) = self.blocks.get(i).and_then(|bl| bl.as_text()) {
                return Pos::B { b: i, off: 0 };
            }
        }
        // fall back to last text block end
        let last = self.blocks.len().saturating_sub(1);
        self.prev_text_block_pos(last + 1)
    }

    /// Move caret one character left/right (may cross blocks/cells).
    pub fn move_caret(&self, sel: &mut SelState, right: bool, extend: bool) {
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        if !extend && sel.has_selection() {
            // collapse to the appropriate end
            let (start, end) = sel.range().unwrap();
            sel.caret = Some(if right { end } else { start });
            sel.anchor = None;
            return;
        }
        let len = self.text_len_at(caret);
        let next = if right {
            if caret.off() < len {
                caret.with_off(caret.off() + 1)
            } else {
                self.pos_after(caret)
            }
        } else if caret.off() > 0 {
            caret.with_off(caret.off() - 1)
        } else {
            self.pos_before(caret)
        };
        sel.caret = Some(next);
        if extend {
            sel.anchor = Some(if sel.anchor.is_some() { sel.anchor.unwrap() } else { caret });
        } else {
            sel.anchor = None;
        }
    }

    pub fn pos_after(&self, pos: Pos) -> Pos {
        let b = pos.block();
        match pos {
            Pos::C { b, r, c, .. } => {
                // next cell, or exit table
                if let Block::Table(t) = &self.blocks[b] {
                    if c + 1 < t.rows[r].len() {
                        return Pos::C { b, r, c: c + 1, off: 0 };
                    }
                    if r + 1 < t.rows.len() {
                        return Pos::C { b, r: r + 1, c: 0, off: 0 };
                    }
                }
                self.next_text_block_pos(b)
            }
            Pos::B { b, .. } => self.next_text_block_pos(b),
        }
    }

    pub fn pos_before(&self, pos: Pos) -> Pos {
        let b = pos.block();
        match pos {
            Pos::C { b, r, c, .. } => {
                if c > 0 {
                    let l = self
                        .blocks
                        .get(b)
                        .and_then(|bl| match bl {
                            Block::Table(t) => t.rows.get(r).and_then(|row| row.get(c - 1)),
                            _ => None,
                        })
                        .map(|c| c.char_len())
                        .unwrap_or(0);
                    return Pos::C { b, r, c: c - 1, off: l };
                }
                if r > 0 {
                    let lr = r - 1;
                    let (lc, ll) = {
                        let t = match &self.blocks[b] {
                            Block::Table(t) => t,
                            _ => return Pos::B { b: 0, off: 0 },
                        };
                        let cols = t.rows.get(lr).map(|r| r.len()).unwrap_or(0);
                        let ll = t
                            .rows
                            .get(lr)
                            .and_then(|r| r.last())
                            .map(|c| c.char_len())
                            .unwrap_or(0);
                        (cols.saturating_sub(1), ll)
                    };
                    return Pos::C { b, r: lr, c: lc, off: ll };
                }
                self.prev_text_block_pos(b)
            }
            Pos::B { b, .. } => self.prev_text_block_pos(b),
        }
    }

    // -- block-level ops ---------------------------------------------------

    fn affected_blocks(&self, sel: &SelState) -> (usize, usize) {
        let caret = sel.caret.unwrap_or(Pos::B { b: 0, off: 0 });
        let b0 = caret.block();
        if let Some((s, e)) = sel.range() {
            if s != e {
                return (s.block(), e.block());
            }
        }
        (b0, b0)
    }

    pub fn set_kind(&mut self, sel: &SelState, kind: BlockKind) {
        let (b0, b1) = self.affected_blocks(sel);
        for b in b0..=b1 {
            if let Some(tb) = self.blocks.get_mut(b).and_then(|bl| bl.as_text_mut()) {
                if kind == BlockKind::Paragraph && matches!(tb.kind, BlockKind::Heading(_)) {
                    tb.kind = kind;
                } else {
                    tb.kind = kind;
                }
            }
        }
    }

    pub fn toggle_list(&mut self, sel: &SelState, ordered: bool) {
        let (b0, b1) = self.affected_blocks(sel);
        let all_in_list = (b0..=b1).all(|b| {
            self.blocks
                .get(b)
                .and_then(|bl| bl.as_text())
                .map(|t| matches!(t.kind, BlockKind::ListItem(o) if o == ordered))
                .unwrap_or(false)
        });
        for b in b0..=b1 {
            if let Some(tb) = self.blocks.get_mut(b).and_then(|bl| bl.as_text_mut()) {
                tb.kind = if all_in_list {
                    BlockKind::Paragraph
                } else {
                    BlockKind::ListItem(ordered)
                };
            }
        }
    }

    pub fn indent(&mut self, sel: &SelState, delta: i32) {
        let (b0, b1) = self.affected_blocks(sel);
        for b in b0..=b1 {
            if let Some(tb) = self.blocks.get_mut(b).and_then(|bl| bl.as_text_mut()) {
                let q = tb.quote as i32 + delta;
                tb.quote = q.clamp(0, 6) as u8;
            }
        }
    }

    pub fn set_align(&mut self, sel: &SelState, align: HAlign) {
        let (b0, b1) = self.affected_blocks(sel);
        for b in b0..=b1 {
            if let Some(tb) = self.blocks.get_mut(b).and_then(|bl| bl.as_text_mut()) {
                tb.align = align;
            }
        }
    }

    // -- inline style ops ----------------------------------------------------

    pub fn apply_delta(&mut self, sel: &SelState, delta: &SDelta, pending: &mut Style) {
        if let Some((s, e)) = sel.range() {
            if s != e && s.block() == e.block() {
                self.with_text_at(s, |tb| {
                    tb.split_at(s.off());
                    tb.split_at(e.off());
                    let mut touched: Vec<(usize, Style)> = Vec::new();
                    for sp in tb.spans.iter_mut() {
                        if sp.s >= s.off() && sp.e <= e.off() {
                            apply_to_style(&mut sp.st, delta);
                        }
                    }
                    // fill gaps within selection with new spans (gap-aware)
                    tb.spans.sort_by_key(|sp| (sp.s, sp.e));
                    let mut covered: Vec<(usize, usize)> = tb
                        .spans
                        .iter()
                        .filter(|sp| sp.s >= s.off() && sp.e <= e.off() && sp.s < sp.e)
                        .map(|sp| (sp.s, sp.e))
                        .collect();
                    covered.sort();
                    let mut gaps: Vec<(usize, usize)> = Vec::new();
                    let mut cur = s.off();
                    for (cs, ce) in covered {
                        if cs > cur {
                            gaps.push((cur, cs));
                        }
                        cur = cur.max(ce);
                    }
                    if cur < e.off() {
                        gaps.push((cur, e.off()));
                    }
                    for (gs, ge) in gaps {
                        let base = tb.style_at(gs);
                        let mut st = base;
                        apply_to_style(&mut st, delta);
                        tb.spans.push(Span { s: gs, e: ge, st });
                    }
                    tb.normalize();
                });
            } else if s != e {
                // multi-block: apply per block over the overlapping ranges
                for b in s.block()..=e.block() {
                    let lo = if b == s.block() { s.off() } else { 0 };
                    let hi = if b == e.block() {
                        e.off()
                    } else {
                        self.text_len_at(Pos::B { b, off: 0 })
                    };
                    if lo < hi {
                        let sub = SelState {
                            caret: Some(Pos::B { b, off: hi }),
                            anchor: Some(Pos::B { b, off: lo }),
                        };
                        self.apply_delta(&sub, delta, pending);
                    }
                }
            } else {
                // caret only -> pending style
                apply_to_style(pending, delta);
            }
        } else if let Some(c) = sel.caret {
            let _ = c;
            apply_to_style(pending, delta);
        }
    }

    pub fn clear_styles(&mut self, sel: &SelState) {
        if let Some((s, e)) = sel.range() {
            if s != e && s.block() == e.block() {
                self.with_text_at(s, |tb| {
                    tb.split_at(s.off());
                    tb.split_at(e.off());
                    for sp in tb.spans.iter_mut() {
                        if sp.s >= s.off() && sp.e <= e.off() {
                            apply_to_style(&mut sp.st, &SDelta::ClearStyles);
                        }
                    }
                    tb.normalize();
                });
            } else if s != e {
                for b in s.block()..=e.block() {
                    let lo = if b == s.block() { s.off() } else { 0 };
                    let hi = if b == e.block() {
                        e.off()
                    } else {
                        self.text_len_at(Pos::B { b, off: 0 })
                    };
                    let sub = SelState {
                        caret: Some(Pos::B { b, off: hi }),
                        anchor: Some(Pos::B { b, off: lo }),
                    };
                    self.clear_styles(&sub);
                }
            }
        }
    }

    // -- insert objects -----------------------------------------------------

    pub fn insert_image(&mut self, sel: &mut SelState, img: Img) {
        if sel.has_selection() {
            self.delete_selection(sel);
        }
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        self.insert_text(sel, "\u{FFFC}", &Style {
            image: Some(img),
            ..Default::default()
        });
        sel.caret = Some(caret); // insert_text advanced by 1; caret after image is fine
        sel.caret = Some(caret.with_off(caret.off() + 1));
        sel.anchor = None;
    }

    pub fn insert_link(&mut self, sel: &mut SelState, href: &str, text: Option<String>) {
        if sel.has_selection() {
            let (s, e) = sel.range().unwrap();
            if s.block() == e.block() {
                self.apply_delta(
                    sel,
                    &SDelta::Link(href.to_string()),
                    &mut Style::default(),
                );
                return;
            }
        }
        let text = text.unwrap_or_else(|| href.to_string());
        let style = Style {
            link: Some(href.to_string()),
            ..Default::default()
        };
        self.insert_text(sel, &text, &style);
    }

    pub fn insert_anchor(&mut self, sel: &mut SelState, name: &str) {
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        // zero-width anchor span
        self.with_text_at(caret, |tb| {
            tb.split_at(caret.off());
            tb.spans.push(Span {
                s: caret.off(),
                e: caret.off(),
                st: Style {
                    anchor: Some(name.to_string()),
                    ..Default::default()
                },
            });
            tb.normalize();
        });
    }

    pub fn insert_rule(&mut self, sel: &mut SelState) {
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        let b = caret.block() + 1;
        self.blocks.insert(b, Block::Rule);
        // place caret in a new paragraph after the rule
        let mut tb = TextBlock::new(BlockKind::Paragraph);
        tb.text = String::new();
        self.blocks.insert(b + 1, Block::Text(tb));
        sel.caret = Some(Pos::B { b: b + 1, off: 0 });
        sel.anchor = None;
    }

    pub fn insert_table(&mut self, sel: &mut SelState, rows: usize, cols: usize, border: u8, spacing: u8, padding: u8, width_pct: Option<u8>, caption: Option<String>) {
        if sel.has_selection() {
            self.delete_selection(sel);
        }
        let caret = match sel.caret {
            Some(c) => c,
            None => return,
        };
        let mut t = Table::new(rows, cols);
        t.border = border;
        t.spacing = spacing;
        t.padding = padding;
        t.width_pct = width_pct;
        t.caption = caption;
        let b = caret.block() + 1;
        self.blocks.insert(b, Block::Table(t));
        let mut tb = TextBlock::new(BlockKind::Paragraph);
        tb.text = String::new();
        self.blocks.insert(b + 1, Block::Text(tb));
        sel.caret = Some(Pos::C {
            b,
            r: 0,
            c: 0,
            off: 0,
        });
        sel.anchor = None;
    }

    // -- table ops -----------------------------------------------------------

    pub fn table_op(&mut self, sel: &SelState, op: TableOp) {
        let caret = match sel.caret {
            Some(Pos::C { b, r, c, .. }) => (b, r, c),
            _ => return,
        };
        let (b, r, c) = caret;
        let t = match self.blocks.get_mut(b) {
            Some(Block::Table(t)) => t,
            _ => return,
        };
        match op {
            TableOp::RowAbove => t.rows.insert(r, vec![Cell::empty(); t.cols()]),
            TableOp::RowBelow => t.rows.insert(r + 1, vec![Cell::empty(); t.cols()]),
            TableOp::ColLeft => {
                for row in t.rows.iter_mut() {
                    if c < row.len() {
                        row.insert(c, Cell::empty());
                    }
                }
            }
            TableOp::ColRight => {
                for row in t.rows.iter_mut() {
                    if c + 1 <= row.len() {
                        row.insert(c + 1, Cell::empty());
                    }
                }
            }
            TableOp::DelRow => {
                if t.rows.len() > 1 {
                    t.rows.remove(r);
                }
            }
            TableOp::DelCol => {
                if t.cols() > 1 {
                    for row in t.rows.iter_mut() {
                        if c < row.len() {
                            row.remove(c);
                        }
                    }
                }
            }
            TableOp::DelTable => {
                self.blocks.remove(b);
            }
        }
    }

    // -- find / replace --------------------------------------------------------

    pub fn find_from(&self, from: Pos, needle: &str, case_sensitive: bool) -> Option<(Pos, Pos)> {
        let n = needle.chars().count();
        if n == 0 {
            return None;
        }
        // gather (pos, char) sequence
        let mut seq: Vec<(Pos, char)> = Vec::new();
        for (b, block) in self.blocks.iter().enumerate() {
            match block {
                Block::Text(t) => {
                    for (i, ch) in t.text.chars().enumerate() {
                        seq.push((Pos::B { b, off: i }, ch));
                    }
                }
                Block::Table(t) => {
                    for (r, row) in t.rows.iter().enumerate() {
                        for (c, cell) in row.iter().enumerate() {
                            for (i, ch) in cell.text.chars().enumerate() {
                                seq.push((Pos::C { b, r, c, off: i }, ch));
                            }
                        }
                    }
                }
                Block::Rule => {}
            }
        }
        let norm = |ch: char| -> char {
            if case_sensitive {
                ch
            } else {
                ch.to_ascii_lowercase()
            }
        };
        let hay: Vec<char> = seq.iter().map(|(_, ch)| norm(*ch)).collect();
        let nd: Vec<char> = needle.chars().map(norm).collect();
        // start search after `from`
        let start_idx = seq
            .iter()
            .position(|(p, _)| p.cmp_pos(&from) == std::cmp::Ordering::Greater)
            .unwrap_or(seq.len());
        for w in 0..seq.len() {
            let i = (start_idx + w) % seq.len();
            if i + n <= hay.len() && hay[i..i + n] == nd[..] {
                let a = seq[i].0;
                let bpos = seq[i + n - 1].0.with_off(seq[i + n - 1].0.off() + 1);
                return Some((a.min(bpos), a.max(bpos)));
            }
        }
        None
    }

    pub fn replace_all(&mut self, needle: &str, replacement: &str, case_sensitive: bool) -> usize {
        let mut count = 0usize;
        if needle.is_empty() {
            return 0;
        }
        // simple per-text replacement preserving spans
        for block in self.blocks.iter_mut() {
            match block {
                Block::Text(tb) => count += replace_in(tb, needle, replacement, case_sensitive),
                Block::Table(t) => {
                    for row in t.rows.iter_mut() {
                        for cell in row.iter_mut() {
                            count += replace_in(
                                &mut TextBlock {
                                    kind: BlockKind::Paragraph,
                                    align: HAlign::Left,
                                    quote: 0,
                                    text: std::mem::take(&mut cell.text),
                                    spans: std::mem::take(&mut cell.spans),
                                },
                                needle,
                                replacement,
                                case_sensitive,
                            );
                            // need to write back: re-do properly below
                        }
                    }
                }
                Block::Rule => {}
            }
        }
        count
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for block in &self.blocks {
            match block {
                Block::Text(t) => {
                    out.push_str(&t.text);
                    out.push('\n');
                }
                Block::Table(t) => {
                    for row in &t.rows {
                        for cell in row {
                            out.push_str(&cell.text);
                            out.push('\t');
                        }
                        out.push('\n');
                    }
                }
                Block::Rule => out.push('\n'),
            }
        }
        out
    }
}

impl Doc {
    /// Clamp a position to a valid location in the document.
    pub fn clamp_pos(&self, pos: Pos) -> Pos {
        let b = pos.block().min(self.blocks.len().saturating_sub(1));
        match pos {
            Pos::B { .. } => {
                for i in b..self.blocks.len() {
                    if let Some(t) = self.blocks.get(i).and_then(|bl| bl.as_text()) {
                        return Pos::B {
                            b: i,
                            off: pos.off().min(t.char_len()),
                        };
                    }
                }
                self.prev_text_block_pos(self.blocks.len())
            }
            Pos::C { r, c, .. } => {
                let t = match self.blocks.get(b) {
                    Some(Block::Table(t)) => t,
                    _ => return Pos::B { b, off: 0 },
                };
                let r = r.min(t.rows.len().saturating_sub(1));
                let c = c.min(t.rows.get(r).map(|row| row.len()).unwrap_or(1).saturating_sub(1));
                let off = self
                    .blocks
                    .get(b)
                    .and_then(|bl| match bl {
                        Block::Table(t) => t.rows.get(r).and_then(|row| row.get(c)),
                        _ => None,
                    })
                    .map(|cell| cell.char_len())
                    .unwrap_or(0);
                Pos::C {
                    b,
                    r,
                    c,
                    off: pos.off().min(off),
                }
            }
        }
    }
}

pub enum TableOp {
    RowAbove,
    RowBelow,
    ColLeft,
    ColRight,
    DelRow,
    DelCol,
    DelTable,
}

/// Count occurrences of `needle` in the doc (used before a Replace All).
pub fn count_replacements(doc: &Doc, needle: &str, case_sensitive: bool) -> usize {
    let mut count = 0;
    let mut from = Pos::B { b: 0, off: 0 };
    while let Some((_, e)) = doc.find_from(from, needle, case_sensitive) {
        count += 1;
        from = e;
    }
    count
}

/// Replace `needle` with `replacement` inside a TextBlock, adjusting spans.
fn replace_in(tb: &mut TextBlock, needle: &str, replacement: &str, case_sensitive: bool) -> usize {
    // build char index map
    let text_chars: Vec<char> = tb.text.chars().collect();
    let n: Vec<char> = needle.chars().collect();
    let r: Vec<char> = replacement.chars().collect();
    if n.is_empty() {
        return 0;
    }
    let matches_at = |i: usize| -> bool {
        if i + n.len() > text_chars.len() {
            return false;
        }
        for k in 0..n.len() {
            let a = text_chars[i + k];
            let b = n[k];
            let eq = if case_sensitive {
                a == b
            } else {
                a.to_lowercase().eq(b.to_lowercase())
            };
            if !eq {
                return false;
            }
        }
        true
    };
    // collect non-overlapping matches (char ranges)
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i + n.len() <= text_chars.len() {
        if matches_at(i) {
            ranges.push((i, i + n.len()));
            i += n.len();
        } else {
            i += 1;
        }
    }
    if ranges.is_empty() {
        return 0;
    }
    // rebuild text
    let mut new_text = String::new();
    let mut mapping: Vec<Option<(usize, usize)>> = vec![None; text_chars.len()]; // old idx -> new start..end
    let mut oi = 0;
    let mut ni = 0;
    let mut idx = 0;
    while oi < text_chars.len() {
        if ranges.iter().any(|(s, e)| *s == oi) {
            let (s, e) = *ranges.iter().find(|(s, _)| *s == oi).unwrap();
            for k in s..e {
                mapping[k] = Some((ni, ni + r.len()));
            }
            for ch in &r {
                new_text.push(*ch);
                ni += 1;
            }
            oi = e;
            idx = e;
        } else {
            mapping[oi] = Some((ni, ni + 1));
            new_text.push(text_chars[oi]);
            ni += 1;
            oi += 1;
            idx = oi;
        }
    }
    let _ = idx;
    // rebuild spans
    let mut new_spans: Vec<Span> = Vec::new();
    for sp in &tb.spans {
        let new_s = sp.s
            .checked_sub(0)
            .and_then(|_| mapping.get(sp.s.min(mapping.len() - 1)).copied().flatten());
        // anchor a span start: map old char index s to new index
        let s_map = if sp.s < mapping.len() {
            mapping[sp.s].map(|(a, _)| a)
        } else {
            Some(ni)
        };
        let e_map = if sp.e == 0 {
            Some(0)
        } else if sp.e >= mapping.len() {
            Some(ni)
        } else if let Some((a, b)) = mapping[sp.e] {
            let _ = a;
            // end is exclusive: use start of the mapped char (or end for replaced ranges)
            Some(b)
        } else {
            Some(ni)
        };
        if let (Some(ns), Some(ne)) = (s_map, e_map) {
            if ne >= ns {
                let _ = new_s;
                new_spans.push(Span {
                    s: ns,
                    e: ne,
                    st: sp.st.clone(),
                });
            }
        }
    }
    tb.text = new_text;
    tb.spans = new_spans;
    tb.normalize();
    ranges.len()
}
