//! Application state, undo/redo, file management, and shared actions.

use crate::model::*;
use crate::html;
use egui::Color32;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    Tags,
    Source,
    Preview,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Frag {
    pub text: String,
    pub style: Style,
    pub newline: bool, // fragment was a block boundary (paragraph break)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Table {
        rows: String,
        cols: String,
        border: String,
        spacing: String,
        padding: String,
        width: String,
        caption: String,
    },
    Image {
        src: String,
        alt: String,
        width: String,
        height: String,
    },
    Link {
        href: String,
        text: String,
    },
    Anchor {
        name: String,
    },
    PageProps {
        title: String,
        author: String,
        description: String,
        bg: Color32,
        use_bg: bool,
    },
    FindReplace {
        needle: String,
        replacement: String,
        match_case: bool,
    },
    Chars,
    ColorPick {
        bg: bool,
    },
    Prefs {
        editor_size: String,
    },
    Publish,
    SaveAs {
        name: String,
    },
    About,
    Help,
    Confirm {
        message: String,
        pending: PendingAction,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum PendingAction {
    NewPage,
    OpenFile(String),
    NoneYet,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteTab {
    Local,
    Remote,
}

#[derive(Default)]
pub struct FtpCfg {
    pub host: String,
    pub port: String,
    pub user: String,
    pub pass: String,
    pub dir: String,
    pub busy: bool,
    pub status: Option<String>,
    pub remote: Vec<String>,
    pub ok: bool,
    pub pending: Option<std::sync::mpsc::Receiver<crate::publish::FtpMsg>>,
}

pub struct DragState {
    pub selecting: bool,
}

pub struct App {
    pub doc: Doc,
    pub sel: SelState,
    pub pending: Style, // typing style at caret
    pub mode: Mode,
    pub zoom: f32,
    pub path: Option<String>,
    pub dirty: bool,
    pub undo: Vec<(Doc, SelState)>,
    pub redo: Vec<(Doc, SelState)>,
    pub clipboard: Vec<Frag>,
    pub data_dir: PathBuf,
    pub icons: crate::icons::Icons,
    pub show_comp: bool,
    pub show_fmt: bool,
    pub menu_open: bool,
    pub menu_root: Option<crate::menu::MenuId>,
    pub site_open: bool,
    pub site_tab: SiteTab,
    pub dialog: Option<Dialog>,
    pub toast: Option<(String, std::time::Instant, f64)>,
    pub source_text: String,
    pub source_dirty: bool,
    pub selection_active: bool,
    pub canvas_focused: bool,
    pub ftp: FtpCfg,
    pub base_size: f32, // editor font size at zoom 1.0
    pub img_cache: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    pub last_layouts: Vec<crate::canvas::BlockLayout>,
    reveal: bool,
    pub last_page_height: f32,
}

impl App {
    pub fn new(data_dir: PathBuf) -> Self {
        let doc = html::from_html(DEFAULT_PAGE);
        let mut app = App {
            doc,
            sel: SelState::at(Pos::B { b: 0, off: 0 }),
            pending: Style::default(),
            mode: Mode::Normal,
            zoom: 1.0,
            path: Some("default/index.html".to_string()),
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: Vec::new(),
            data_dir,
            icons: crate::icons::Icons::new(),
            show_comp: true,
            show_fmt: true,
            menu_open: false,
            menu_root: None,
            site_open: false,
            site_tab: SiteTab::Local,
            dialog: None,
            toast: None,
            source_text: String::new(),
            source_dirty: false,
            selection_active: false,
            canvas_focused: true,
            ftp: FtpCfg {
                host: String::new(),
                port: "21".into(),
                user: String::new(),
                pass: String::new(),
                dir: "/".into(),
                busy: false,
                status: None,
                remote: Vec::new(),
                ok: false,
                pending: None,
            },
            base_size: 16.0,
            img_cache: std::collections::HashMap::new(),
            last_layouts: Vec::new(),
            reveal: false,
            last_page_height: 400.0,
        };
        app.sync_source();
        app.ensure_default_file();
        app
    }

    pub fn ensure_default_file(&mut self) {
        let dir = self.data_dir.join("sites").join("default");
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("index.html");
        if !f.exists() {
            let _ = std::fs::write(&f, html::to_html(&self.doc));
        }
    }

    pub fn page_title(&self) -> String {
        if self.doc.meta.title.trim().is_empty() {
            self.path
                .as_deref()
                .and_then(|p| p.rsplit('/').next())
                .unwrap_or("Untitled")
                .to_string()
        } else {
            self.doc.meta.title.clone()
        }
    }

    // -- undo ---------------------------------------------------------------

    pub fn push_undo(&mut self) {
        self.undo.push((self.doc.clone(), self.sel));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn act<F: FnOnce(&mut Doc, &mut SelState)>(&mut self, f: F) {
        self.push_undo();
        f(&mut self.doc, &mut self.sel);
        self.sel.caret = self.sel.caret.map(|p| self.doc.clamp_pos(p));
        if !self.sel.has_selection() {
            self.pending = self
                .sel
                .caret
                .map(|c| self.doc.style_at_pos(c))
                .unwrap_or_default();
        }
        self.dirty = true;
        self.sync_source();
    }

    pub fn undo(&mut self) {
        if let Some((d, s)) = self.undo.pop() {
            self.redo.push((self.doc.clone(), self.sel));
            self.doc = d;
            self.sel = s;
            self.dirty = true;
            self.sync_source();
        }
    }

    pub fn redo(&mut self) {
        if let Some((d, s)) = self.redo.pop() {
            self.undo.push((self.doc.clone(), self.sel));
            self.doc = d;
            self.sel = s;
            self.dirty = true;
            self.sync_source();
        }
    }

    // -- source mode sync ---------------------------------------------------

    pub fn sync_source(&mut self) {
        self.source_text = html::to_html(&self.doc);
        self.source_dirty = false;
    }

    pub fn apply_source(&mut self) {
        if self.source_dirty {
            self.push_undo();
            self.doc = html::from_html(&self.source_text);
            self.sel.caret = Some(Pos::B { b: 0, off: 0 });
            self.sel.anchor = None;
            self.dirty = true;
            self.source_dirty = false;
        }
    }

    pub fn enter_mode(&mut self, m: Mode) {
        if self.mode == Mode::Source && m != Mode::Source {
            self.apply_source();
        }
        if m == Mode::Source {
            self.sync_source();
        }
        self.mode = m;
        self.selection_active = false;
    }

    // -- files ----------------------------------------------------------------

    pub fn full_path(&self) -> PathBuf {
        let rel = self.path.clone().unwrap_or_else(|| "default/index.html".into());
        self.data_dir.join("sites").join(rel)
    }

    pub fn save(&mut self) -> Result<(), String> {
        let path = self.full_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, html::to_html(&self.doc)).map_err(|e| e.to_string())?;
        self.dirty = false;
        self.toast_now("Page saved");
        Ok(())
    }

    pub fn save_as(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Name is empty".into());
        }
        let rel = if name.ends_with(".html") || name.ends_with(".htm") {
            name.to_string()
        } else {
            format!("{}.html", name)
        };
        self.path = Some(rel);
        self.save()
    }

    pub fn open_file(&mut self, rel: &str) -> Result<(), String> {
        let path = self.data_dir.join("sites").join(rel);
        let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        self.doc = html::from_html(&content);
        self.path = Some(rel.to_string());
        self.sel.caret = Some(Pos::B { b: 0, off: 0 });
        self.sel.anchor = None;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.sync_source();
        Ok(())
    }

    pub fn new_page(&mut self) {
        self.doc = html::from_html(DEFAULT_PAGE);
        self.path = None;
        self.sel.caret = Some(Pos::B { b: 0, off: 0 });
        self.sel.anchor = None;
        self.dirty = true;
        self.undo.clear();
        self.redo.clear();
        self.sync_source();
    }

    pub fn site_files(&self, site: &str) -> Vec<String> {
        let dir = self.data_dir.join("sites").join(site);
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.path().is_file() {
                    if let Some(name) = e.file_name().to_str() {
                        out.push(format!("{}/{}", site, name));
                    }
                }
            }
        }
        out.sort();
        out
    }

    pub fn sites(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(self.data_dir.join("sites")) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    if let Some(name) = e.file_name().to_str() {
                        out.push(name.to_string());
                    }
                }
            }
        }
        out.sort();
        if out.is_empty() {
            out.push("default".to_string());
        }
        out
    }

    pub fn delete_file(&mut self, rel: &str) {
        let path = self.data_dir.join("sites").join(rel);
        let _ = std::fs::remove_file(path);
        if self.path.as_deref() == Some(rel) {
            self.toast_now("File deleted");
            self.path = None;
            self.dirty = false;
        }
    }

    // -- clipboard -------------------------------------------------------------

    pub fn copy_selection(&mut self) {
        if let Some((s, e)) = self.sel.range() {
            if s == e {
                return;
            }
            self.clipboard = self.frag_range(s, e);
            self.sys_copy(self.clipboard_plain());
        }
    }

    pub fn cut_selection(&mut self) {
        if let Some((s, e)) = self.sel.range() {
            if s == e {
                return;
            }
            self.clipboard = self.frag_range(s, e);
            self.sys_copy(self.clipboard_plain());
            self.act(|doc, sel| {
                doc.delete_selection(sel);
            });
        }
    }

    fn clipboard_plain(&self) -> String {
        let mut s = String::new();
        for (i, f) in self.clipboard.iter().enumerate() {
            if i > 0 && f.newline {
                s.push('\n');
            }
            s.push_str(&f.text);
        }
        s
    }

    fn sys_copy(&self, _text: String) {
        // system clipboard is not available from NativeActivity without JNI;
        // the internal clipboard handles in-app copy/paste.
    }

    pub fn paste(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        let frags = self.clipboard.clone();
        self.act(|doc, sel| {
            for f in frags {
                if f.newline {
                    doc.enter(sel);
                }
                let style = if f.style == Style::default() {
                    Style::default()
                } else {
                    f.style.clone()
                };
                let text = f.text.clone();
                doc.insert_text(sel, &text, &style);
            }
        });
    }

    /// Extract fragments between two positions (within same block or across blocks).
    fn frag_range(&self, s: Pos, e: Pos) -> Vec<Frag> {
        let mut out = Vec::new();
        let bs = s.block();
        let be = e.block();
        for b in bs..=be {
            match &self.blocks().get(b) {
                Some(Block::Text(tb)) => {
                    let lo = if b == bs { s.off() } else { 0 };
                    let hi = if b == be { e.off() } else { tb.char_len() };
                    if hi <= lo {
                        continue;
                    }
                    let chars: Vec<char> = tb.text.chars().collect();
                    // collect styled frags
                    let mut cur = lo;
                    while cur < hi {
                        let st = tb.style_at(cur);
                        let mut j = cur + 1;
                        while j < hi && tb.style_at(j) == st {
                            j += 1;
                        }
                        out.push(Frag {
                            text: chars[cur..j].iter().collect(),
                            style: st,
                            newline: cur == lo && b > bs,
                        });
                        cur = j;
                    }
                }
                Some(Block::Table(_)) | Some(Block::Rule) | None => {
                    out.push(Frag {
                        text: String::new(),
                        style: Style::default(),
                        newline: true,
                    });
                }
            }
        }
        out
    }

    fn blocks(&self) -> &Vec<Block> {
        &self.doc.blocks
    }

    // -- misc --------------------------------------------------------------

    pub fn take_reveal(&mut self) -> bool {
        std::mem::replace(&mut self.reveal, false)
    }

    pub fn store_reveal(&mut self, v: bool) {
        if v {
            self.reveal = true;
        }
    }

    pub fn request_reveal(&mut self) {
        self.reveal = true;
    }

    pub fn select_all(&mut self) {
        let mut first: Option<Pos> = None;
        let mut last: Option<Pos> = None;
        for (b, block) in self.doc.blocks.iter().enumerate() {
            match block {
                Block::Text(t) => {
                    if first.is_none() {
                        first = Some(Pos::B { b, off: 0 });
                    }
                    last = Some(Pos::B {
                        b,
                        off: t.char_len(),
                    });
                }
                Block::Table(t) => {
                    if first.is_none() {
                        first = Some(Pos::C { b, r: 0, c: 0, off: 0 });
                    }
                    let lr = t.rows.len().saturating_sub(1);
                    let lc = t.rows.get(lr).map(|r| r.len()).unwrap_or(1).saturating_sub(1);
                    let lo = t
                        .rows
                        .get(lr)
                        .and_then(|r| r.get(lc))
                        .map(|c| c.char_len())
                        .unwrap_or(0);
                    last = Some(Pos::C { b, r: lr, c: lc, off: lo });
                }
                Block::Rule => {}
            }
        }
        if let (Some(f), Some(l)) = (first, last) {
            self.sel.caret = Some(l);
            self.sel.anchor = Some(f);
            self.selection_active = true;
        }
    }

    pub fn toast_now(&mut self, msg: &str) {
        self.toast = Some((msg.to_string(), std::time::Instant::now(), 3.0));
    }

    pub fn insert_chars(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let style = self.pending.clone();
        let text = s.to_string();
        self.act(|doc, sel| {
            doc.insert_text(sel, &text, &style);
        });
    }

    pub fn apply_delta_menu(&mut self, delta: SDelta) {
        if self.sel.has_selection() {
            let d = delta;
            self.act(|doc, sel| {
                let mut p = Style::default();
                doc.apply_delta(sel, &d, &mut p);
            });
        } else {
            crate::model::apply_to_style(&mut self.pending, &delta);
        }
    }

    pub fn caret_tag_path(&self) -> Vec<String> {
        let mut path = vec!["body".to_string()];
        let caret = match self.sel.caret {
            Some(c) => c,
            None => return path,
        };
        let b = match self.doc.blocks.get(caret.block()) {
            Some(bl) => bl,
            None => return path,
        };
        match b {
            Block::Text(tb) => {
                path.push(match tb.kind {
                    BlockKind::Paragraph => "p".into(),
                    BlockKind::Heading(h) => format!("h{}", h),
                    BlockKind::Preformatted => "pre".into(),
                    BlockKind::ListItem(false) => "ul".into(),
                    BlockKind::ListItem(true) => "ol".into(),
                });
                let st = tb.style_at(caret.off());
                if st.anchor.is_some() {
                    path.push("a#anchor".into());
                } else if st.image.is_some() {
                    path.push("img".into());
                } else if st.link.is_some() {
                    path.push("a".into());
                }
            }
            Block::Rule => path.push("hr".into()),
            Block::Table(t) => {
                path.push("table".into());
                if let Pos::C { r, c, .. } = caret {
                    path.push(format!("tr[{}]", r + 1));
                    let hdr = t
                        .rows
                        .get(r)
                        .and_then(|row| row.get(c))
                        .map(|cell| cell.header)
                        .unwrap_or(false);
                    path.push(if hdr { "th".into() } else { "td".into() });
                }
            }
        }
        path
    }
}

pub const DEFAULT_PAGE: &str = r##"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>Welcome to KompoZer</title>
<meta name="author" content="you">
</head>
<body>
<h1>Welcome to KompoZer</h1>
<p>KompoZer is a <b>complete web authoring system</b> &mdash; now running on your <i>Android device</i>.</p>
<p>Use the toolbars above to style text, and the tabs below to switch between <u>Normal</u>, HTML&nbsp;Tags, Source and Preview modes.</p>
<h2>What you can do</h2>
<ul>
<li>Author pages with headings, lists and tables</li>
<li>Insert images, links and named anchors</li>
<li>Edit the raw HTML in Source mode</li>
<li>Publish your page to an FTP server</li>
</ul>
<blockquote><p>Tip: double-tap a word to select it, then tap <b>B</b> to make it bold.</p></blockquote>
<hr>
<p><font size="2" color="#666666">KompoZer for Android &mdash; Rust + egui rewrite</font></p>
</body>
</html>
"##;

pub fn normalize_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}
