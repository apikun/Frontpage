//! Application core: pages, undo/redo, commands, panels wiring, shortcuts.

use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, RichText, Vec2};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::asset_manager::TextureCache;
use crate::assets;
use crate::document::*;
use crate::editor::{EditorOut, EditorSel};
use crate::file_manager;
use crate::gif_gallery::GalleryState;
use crate::html;
use crate::settings::Settings;
use crate::theme::{self, XpTheme};

// ================================================================ types

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewMode {
    Design,
    Code,
    Split,
    Preview,
}

#[derive(Clone, Debug)]
pub enum AssetPayload {
    Gallery(usize),
    ProjectFile(String),
}

#[derive(Clone, Debug)]
pub enum PathPurpose {
    OpenFile,
    SaveAs,
    OpenFolder,
    ImportImages,
    RenameAsset(PathBuf),
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    Exit,
    ClosePage(usize),
    DeleteAsset(String),
    DeleteProjectFile(PathBuf),
}

pub struct Page {
    pub id: u32,
    pub path: Option<PathBuf>,
    pub doc: Document,
    pub pending: Vec<(String, Vec<u8>)>,
    pub code: String,
    pub code_dirty: bool,
    pub code_rev: u64,
    pub synced_doc_rev: u64,
    pub doc_rev: u64,
    pub mode: ViewMode,
    pub sel: EditorSel,
    pub code_cursor: usize,
    pub code_edit_mode: bool,
    pub undo_stack: Vec<Document>,
    pub redo_stack: Vec<Document>,
    pub dirty: bool,
    pub preview_cache: Option<(u64, Document)>,
}

impl Page {
    pub fn from_doc(doc: Document) -> Self {
        Self {
            id: 0,
            path: None,
            doc,
            pending: Vec::new(),
            code: String::new(),
            code_dirty: false,
            code_rev: 0,
            synced_doc_rev: 0,
            doc_rev: 0,
            mode: ViewMode::Design,
            sel: EditorSel::default(),
            code_cursor: 0,
            code_edit_mode: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dirty: false,
            preview_cache: None,
        }
    }

    pub fn tab_title(&self) -> String {
        match &self.path {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "page".to_owned()),
            None => format!("new_page_{}.htm", self.id),
        }
    }

    pub fn window_title(&self) -> String {
        let name = self.tab_title();
        if self.dirty {
            format!("{}* - FrontPage 2003 Reborn", name)
        } else {
            format!("{} - FrontPage 2003 Reborn", name)
        }
    }

    pub fn snapshot_doc(&mut self) {
        self.undo_stack.push(self.doc.clone());
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn mark_dirty(&mut self) {
        self.doc_rev += 1;
        self.dirty = true;
    }

    pub fn push_undo(&mut self) {
        self.snapshot_doc();
        self.mark_dirty();
    }

    pub fn apply_editor_snapshot(&mut self, snap: Document) {
        self.undo_stack.push(snap);
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.mark_dirty();
    }

    pub fn sync_code(&mut self) {
        if self.synced_doc_rev != self.doc_rev {
            self.code = html::render(&self.doc);
            self.synced_doc_rev = self.doc_rev;
            self.code_dirty = false;
            self.code_rev += 1;
        }
    }

    pub fn sync_doc_from_code(&mut self) {
        if self.code_dirty {
            self.snapshot_doc();
            self.doc = html::parse(&self.code);
            self.code_dirty = false;
            self.doc_rev += 1;
            self.synced_doc_rev = self.doc_rev;
            self.dirty = true;
        }
    }

    /// The HTML written to disk: normalized through the document model.
    pub fn html_source(&self) -> String {
        html::render(&self.doc)
    }

    fn ensure_preview(&mut self) -> Document {
        let src_rev = if self.code_dirty { self.code_rev } else { self.doc_rev };
        let need = match &self.preview_cache {
            Some((rev, _)) => *rev != src_rev,
            None => true,
        };
        if need {
            let parsed = html::parse(&self.code);
            self.preview_cache = Some((src_rev, parsed));
        }
        self.preview_cache.as_ref().unwrap().1.clone()
    }
}

// ------------------------------------------------- page-level helpers (free fns)

fn node_runs_mut(page: &mut Page) -> Option<&mut Vec<Run>> {
    let sel = page.sel.node;
    if sel == usize::MAX {
        return None;
    }
    let node = page.doc.nodes.get_mut(sel)?;
    match node {
        Node::Block(b) => Some(&mut b.runs),
        Node::List { items, .. } => {
            let li = page.sel.list_item.unwrap_or(0).min(items.len().saturating_sub(1));
            items.get_mut(li)
        }
        Node::Table(t) => {
            let (ri, ci) = page.sel.cell.unwrap_or((0, 0));
            let row = t.rows.get_mut(ri)?;
            let cell = row.cells.get_mut(ci)?;
            Some(&mut cell.runs)
        }
        _ => None,
    }
}

fn node_runs(page: &Page) -> Option<Vec<Run>> {
    let sel = &page.sel;
    if sel.node == usize::MAX {
        return None;
    }
    let node = page.doc.nodes.get(sel.node)?;
    match node {
        Node::Block(b) => Some(b.runs.clone()),
        Node::List { items, .. } => {
            let li = sel.list_item.unwrap_or(0).min(items.len().saturating_sub(1));
            items.get(li).cloned()
        }
        Node::Table(t) => {
            let (ri, ci) = sel.cell.unwrap_or((0, 0));
            t.rows.get(ri)?.cells.get(ci).map(|c| c.runs.clone())
        }
        _ => None,
    }
}

fn sel_char_range_of(ctx: &Context, page: &Page) -> Option<(usize, usize)> {
    let node = page.sel.node;
    if node == usize::MAX {
        return None;
    }
    ctx.data(|d| {
        d.get_temp::<(usize, usize)>(egui::Id::new(("sel_range", node)))
    })
}

fn first_char_fmt(ctx: &Context, page: &Page) -> Option<CharFmt> {
    let runs = node_runs(page)?;
    let range = sel_char_range_of(ctx, page);
    let full_len = runs_to_string(&runs).chars().count();
    let idx = match range {
        Some((a, b)) => a.min(b).min(full_len),
        None => 0,
    };
    let mut i = 0usize;
    for r in &runs {
        let len = r.text.chars().count();
        if i + len > idx || (i + len == idx && idx >= full_len && len > 0) {
            return Some(CharFmt::of(r));
        }
        i += len;
    }
    runs.first().map(CharFmt::of)
}

// ================================================================ App

pub struct App {
    pub pages: Vec<Page>,
    pub active: usize,
    pub next_page_id: u32,
    pub project_root: Option<PathBuf>,
    pub cache: TextureCache,
    pub icons: std::collections::HashMap<String, egui::TextureHandle>,
    pub gallery: GalleryState,
    pub assets_pane: crate::asset_manager::AssetsPane,
    pub dialog: Option<crate::dialogs::Dialog>,
    pub status: String,
    pub cursor_info: String,
    pub task_tab: usize,
    pub settings: Settings,
    pub zoom: f32,
    pub show_folders: bool,
    pub show_tasks: bool,
    pub clipboard: String,
    pub force_close: bool,
    pub pending_close: Option<usize>,
    pub autosave_last: Instant,
    pub started: Instant,
}

const ICON_NAMES: &[&str] = &[
    "new", "open", "save", "saveas", "undo", "redo", "cut", "copy", "paste", "bold", "italic",
    "underline", "fontcolor", "highlight", "alignleft", "aligncenter", "alignright", "bullets",
    "numbers", "link", "image", "table", "gallery", "find", "spell", "design", "code", "split",
    "preview", "rule", "marquee", "counter", "refresh", "folder", "page", "globe", "import",
    "trash", "star", "props", "print", "help", "exit", "website",
];

static CTX_CELL: Mutex<Option<Context>> = Mutex::new(None);

pub fn set_egui_ctx(ctx: &Context) {
    if let Ok(mut cell) = CTX_CELL.lock() {
        *cell = Some(ctx.clone());
    }
}

pub fn current_ctx() -> Context {
    CTX_CELL
        .lock()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_default()
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        let ctx = &cc.egui_ctx;
        let settings = Settings::load();
        let theme_sel = XpTheme::from_name(&settings.theme);

        // fonts: real bold / italic faces for the design view
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert("fp-bold".to_owned(), FontData::from_static(assets::FONT_BOLD));
        fonts.font_data.insert(
            "fp-italic".to_owned(),
            FontData::from_static(assets::FONT_ITALIC),
        );
        fonts.font_data.insert(
            "fp-bolditalic".to_owned(),
            FontData::from_static(assets::FONT_BOLD_ITALIC),
        );
        for (family, primary) in [
            ("fp-bold", "fp-bold"),
            ("fp-italic", "fp-italic"),
            ("fp-bolditalic", "fp-bolditalic"),
        ] {
            fonts.families.insert(
                FontFamily::Name(family.into()),
                vec![
                    primary.to_owned(),
                    "Ubuntu-Light".to_owned(),
                    "NotoEmoji-Regular".to_owned(),
                ],
            );
        }
        ctx.set_fonts(fonts);

        theme::apply(ctx, theme_sel);

        let mut icons = std::collections::HashMap::new();
        for name in ICON_NAMES {
            if let Some(bytes) = assets::icon_bytes(&format!("{}.png", name)) {
                if let Ok(img) = image::load_from_memory(bytes) {
                    let rgba = img.to_rgba8();
                    let tex = ctx.load_texture(
                        format!("icon-{}", name),
                        egui::ColorImage::from_rgba_unmultiplied(
                            [rgba.width() as usize, rgba.height() as usize],
                            rgba.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    );
                    icons.insert(name.to_string(), tex);
                }
            }
        }

        let (doc, pending) = file_manager::template_doc(1, "new_page_1.htm");
        let mut page = Page::from_doc(doc);
        page.pending = pending;
        page.id = 1;

        let mut app = Self {
            pages: vec![page],
            active: 0,
            next_page_id: 2,
            project_root: None,
            cache: TextureCache::new(),
            icons,
            gallery: GalleryState::default(),
            assets_pane: crate::asset_manager::AssetsPane::default(),
            dialog: None,
            status: "Ready".to_owned(),
            cursor_info: String::new(),
            task_tab: 0,
            settings,
            zoom: 1.0,
            show_folders: true,
            show_tasks: true,
            clipboard: String::new(),
            force_close: false,
            pending_close: None,
            autosave_last: Instant::now(),
            started: Instant::now(),
        };
        app.show_folders = app.settings.show_folders;
        app.show_tasks = app.settings.show_task_pane;
        set_egui_ctx(ctx);
        app
    }

    // ------------------------------------------------------------- accessors

    pub fn theme(&self) -> XpTheme {
        XpTheme::from_name(&self.settings.theme)
    }

    pub fn page(&self) -> Option<&Page> {
        self.pages.get(self.active)
    }

    pub fn page_mut(&mut self) -> Option<&mut Page> {
        self.pages.get_mut(self.active)
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
    }

    pub fn activate_page(&mut self, idx: usize) {
        if idx < self.pages.len() {
            self.active = idx;
        }
    }

    pub fn set_mode(&mut self, mode: ViewMode) {
        if let Some(page) = self.page_mut() {
            match mode {
                ViewMode::Design => {
                    page.sync_doc_from_code();
                    page.sel.edit = false;
                }
                ViewMode::Code | ViewMode::Split | ViewMode::Preview => {
                    page.sync_code();
                }
            }
            page.mode = mode;
        }
    }

    // ------------------------------------------------------------- pages

    pub fn new_page_dialog(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::NewPage {
            name: format!("new_page_{}.htm", self.next_page_id),
            template: 0,
        });
    }

    pub fn create_page(&mut self, name: String, template: usize) {
        self.dialog = None;
        let (doc, pending) = file_manager::template_doc(template, &name);
        let mut page = Page::from_doc(doc);
        page.pending = pending;
        page.id = self.next_page_id;
        self.next_page_id += 1;
        if let Some(root) = &self.project_root {
            let mut fname = name.trim().to_owned();
            if !fname.to_ascii_lowercase().ends_with(".htm")
                && !fname.to_ascii_lowercase().ends_with(".html")
            {
                fname.push_str(".htm");
            }
            page.path = Some(root.join(&fname));
        }
        self.pages.push(page);
        self.active = self.pages.len() - 1;
        self.set_status("New page created");
        if self.page().map(|p| p.path.is_some()).unwrap_or(false) {
            let idx = self.active;
            self.save_page_at(idx);
        }
    }

    pub fn open_new_project_dialog(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::NewProject {
            name: "my_website".to_owned(),
        });
    }

    pub fn create_project(&mut self, name: String) {
        self.dialog = None;
        let base = if self.settings.last_dialog_dir.is_empty() {
            std::env::var("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("."))
        } else {
            PathBuf::from(&self.settings.last_dialog_dir)
        };
        let root = base.join(name.trim().replace(' ', "_"));
        match file_manager::create_project_site(&root) {
            Ok(created) => {
                self.project_root = Some(root.clone());
                self.settings.push_recent_project(&root.display().to_string());
                self.settings.last_dialog_dir = root.display().to_string();
                self.settings.save();
                self.cache.clear();
                if let Some(idx_page) = created.first() {
                    self.open_html_path(idx_page);
                }
                self.set_status(format!("Project created: {}", root.display()));
            }
            Err(e) => self.set_status(format!("Could not create project: {}", e)),
        }
    }

    fn dialog_dir(&self) -> PathBuf {
        if !self.settings.last_dialog_dir.is_empty() {
            return PathBuf::from(&self.settings.last_dialog_dir);
        }
        if let Some(p) = &self.project_root {
            return p.clone();
        }
        if let Some(page) = self.page() {
            if let Some(pp) = &page.path {
                if let Some(parent) = pp.parent() {
                    return parent.to_path_buf();
                }
            }
        }
        std::env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn open_file_dialog(&mut self) {
        let dir = self.dialog_dir();
        match file_manager::pick_file_open(Some(&dir)) {
            Some(path) => self.open_html_path(&path),
            None => {
                self.set_status("Native dialog unavailable or cancelled");
                self.dialog = Some(crate::dialogs::Dialog::InputPath {
                    title: "Open File".to_owned(),
                    value: String::new(),
                    purpose: PathPurpose::OpenFile,
                });
            }
        }
    }

    pub fn open_input_path_dialog(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::InputPath {
            title: "Open File".to_owned(),
            value: String::new(),
            purpose: PathPurpose::OpenFile,
        });
    }

    pub fn open_project_dialog(&mut self) {
        let dir = self.dialog_dir();
        match file_manager::pick_folder(Some(&dir)) {
            Some(path) => self.open_project(&path),
            None => {
                self.set_status("Open project cancelled");
                self.dialog = Some(crate::dialogs::Dialog::InputPath {
                    title: "Open Project".to_owned(),
                    value: String::new(),
                    purpose: PathPurpose::OpenFolder,
                });
            }
        }
    }

    pub fn open_project(&mut self, path: &Path) {
        if !path.is_dir() {
            self.set_status(format!("Not a folder: {}", path.display()));
            return;
        }
        self.project_root = Some(path.to_path_buf());
        self.settings.push_recent_project(&path.display().to_string());
        self.settings.last_dialog_dir = path.display().to_string();
        self.settings.save();
        self.cache.clear();
        let index = path.join("index.html");
        let alt = path.join("index.htm");
        let target = if index.exists() { index } else { alt };
        if target.exists()
            && !self
                .pages
                .iter()
                .any(|p| p.path.as_deref() == Some(target.as_path()))
        {
            self.open_html_path(&target);
        }
        self.set_status(format!("Project: {}", path.display()));
    }

    pub fn open_html_path(&mut self, path: &Path) {
        if let Some(idx) = self
            .pages
            .iter()
            .position(|p| p.path.as_deref() == Some(path))
        {
            self.active = idx;
            self.set_status(format!("Switched to {}", path.display()));
            return;
        }
        match file_manager::load_page_from_disk(path) {
            Ok(mut page) => {
                page.id = self.next_page_id;
                self.next_page_id += 1;
                self.pages.push(page);
                self.active = self.pages.len() - 1;
                self.settings.push_recent_file(&path.display().to_string());
                if let Some(parent) = path.parent() {
                    self.settings.last_dialog_dir = parent.display().to_string();
                }
                self.settings.save();
                self.set_status(format!("Opened {}", path.display()));
                if self.project_root.is_none() {
                    if let Some(parent) = path.parent() {
                        self.project_root = Some(parent.to_path_buf());
                    }
                }
            }
            Err(e) => self.set_status(format!("Could not open {}: {}", path.display(), e)),
        }
    }

    pub fn save_current(&mut self) {
        let need_as = self.page().map(|p| p.path.is_none()).unwrap_or(false);
        if need_as {
            self.save_as_dialog();
            return;
        }
        let idx = self.active;
        self.save_page_at(idx);
    }

    fn save_page_at(&mut self, idx: usize) {
        if let Some(page) = self.pages.get_mut(idx) {
            page.sync_doc_from_code();
            page.sync_code();
            let path = match &page.path {
                Some(p) => p.clone(),
                None => return,
            };
            match file_manager::write_page_files(page) {
                Ok(()) => {
                    page.dirty = false;
                    self.settings.push_recent_file(&path.display().to_string());
                    self.settings.save();
                    self.set_status(format!("Saved {}", path.display()));
                }
                Err(e) => self.set_status(format!("Save failed: {}", e)),
            }
        }
    }

    pub fn save_as_dialog(&mut self) {
        let default_name = self
            .page()
            .map(|p| p.tab_title())
            .unwrap_or_else(|| "page.htm".to_owned());
        let dir = self.dialog_dir();
        match file_manager::pick_file_save(Some(&dir), &default_name) {
            Some(path) => {
                if let Some(page) = self.page_mut() {
                    page.path = Some(path.clone());
                }
                let idx = self.active;
                self.save_page_at(idx);
            }
            None => {
                self.set_status("Save cancelled - enter a path manually");
                self.dialog = Some(crate::dialogs::Dialog::InputPath {
                    title: "Save As".to_owned(),
                    value: self.dialog_dir().join("page.htm").display().to_string(),
                    purpose: PathPurpose::SaveAs,
                });
            }
        }
    }

    pub fn save_all(&mut self) {
        for i in 0..self.pages.len() {
            if self.pages[i].dirty && self.pages[i].path.is_some() {
                self.save_page_at(i);
            }
        }
        self.set_status("Saved all pages with known paths");
    }

    pub fn import_images_dialog(&mut self) {
        let dir = self.dialog_dir();
        match file_manager::pick_files(Some(&dir)) {
            Some(files) => self.import_images(&files),
            None => {
                self.set_status("Import cancelled");
                self.dialog = Some(crate::dialogs::Dialog::InputPath {
                    title: "Import Images".to_owned(),
                    value: String::new(),
                    purpose: PathPurpose::ImportImages,
                });
            }
        }
    }

    pub fn import_images(&mut self, files: &[PathBuf]) {
        let Some(root) = self.project_root.clone() else {
            self.set_status("Open a project first to import images");
            return;
        };
        let imported = file_manager::import_into_project(&root, files);
        if imported.is_empty() {
            self.set_status("No images imported");
        } else {
            self.set_status(format!("Imported {} image(s) into images/", imported.len()));
        }
        self.cache.clear();
    }

    pub fn import_gif_to_gallery_dialog(&mut self) {
        let dir = self.dialog_dir();
        match file_manager::pick_files(Some(&dir)) {
            Some(files) => {
                let n = files.len();
                if let Some(root) = self.project_root.clone() {
                    let target = crate::gif_gallery::local_gallery_dir(&root);
                    let _ = std::fs::create_dir_all(&target);
                    for f in &files {
                        if let Some(name) = f.file_name() {
                            let _ = std::fs::copy(f, target.join(name));
                        }
                    }
                    self.set_status(format!("Imported {} GIF(s) to the local gallery folder", n));
                } else {
                    let page_dir = self
                        .page()
                        .and_then(|p| p.path.as_ref())
                        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
                    if let Some(parent) = page_dir {
                        let target = parent.join("images").join("gallery-imports");
                        let _ = std::fs::create_dir_all(&target);
                        for f in &files {
                            if let Some(name) = f.file_name() {
                                let _ = std::fs::copy(f, target.join(name));
                            }
                        }
                        self.set_status("Imported GIF(s) next to the current page");
                    } else {
                        self.set_status("Open a project or save the page first");
                    }
                }
            }
            None => self.set_status("Import cancelled"),
        }
    }

    pub fn close_page_request(&mut self, idx: usize) {
        if idx >= self.pages.len() {
            return;
        }
        if self.pages[idx].dirty {
            let title = self.pages[idx].tab_title();
            self.pending_close = Some(idx);
            self.dialog = Some(crate::dialogs::Dialog::Confirm {
                message: format!("Save changes to {} before closing?", title),
                action: ConfirmAction::ClosePage(idx),
            });
        } else {
            self.force_close_page(idx);
        }
    }

    fn force_close_page(&mut self, idx: usize) {
        if self.pages.len() <= 1 {
            self.pages = vec![Page::from_doc(Document::blank())];
            self.active = 0;
        } else {
            self.pages.remove(idx);
            if self.active >= self.pages.len() {
                self.active = self.pages.len().saturating_sub(1);
            }
        }
        self.set_status("Page closed");
    }

    pub fn confirm_close(&mut self, save: bool, action: &ConfirmAction) {
        let idx = match action {
            ConfirmAction::ClosePage(i) => *i,
            _ => return,
        };
        self.dialog = None;
        if save {
            if self.pages.get(idx).map(|p| p.path.is_some()).unwrap_or(false) {
                self.save_page_at(idx);
                if let Some(i) = self.pending_close.take() {
                    self.force_close_page(i);
                }
            } else {
                self.pending_close = Some(idx);
                self.save_as_dialog();
            }
        } else if let Some(i) = self.pending_close.take() {
            self.force_close_page(i);
        }
    }

    pub fn request_exit(&mut self) {
        let any_dirty = self.pages.iter().any(|p| p.dirty);
        if any_dirty && !self.force_close {
            self.dialog = Some(crate::dialogs::Dialog::Confirm {
                message: "Save changes to all pages before exiting?".to_owned(),
                action: ConfirmAction::Exit,
            });
        } else {
            self.force_close = true;
        }
    }

    pub fn confirm_exit(&mut self, save: bool) {
        self.dialog = None;
        if save {
            for i in 0..self.pages.len() {
                if self.pages[i].dirty && self.pages[i].path.is_some() {
                    self.save_page_at(i);
                }
            }
        }
        self.force_close = true;
    }

    // ------------------------------------------------------------- undo/redo & clipboard

    pub fn undo(&mut self) {
        if let Some(page) = self.page_mut() {
            if let Some(prev) = page.undo_stack.pop() {
                page.redo_stack.push(page.doc.clone());
                page.doc = prev;
                page.doc_rev += 1;
                page.dirty = true;
                page.synced_doc_rev = 0;
                page.sel.edit = false;
                self.set_status("Undo");
            } else {
                self.set_status("Nothing to undo");
            }
        }
    }

    pub fn redo(&mut self) {
        if let Some(page) = self.page_mut() {
            if let Some(next) = page.redo_stack.pop() {
                page.undo_stack.push(page.doc.clone());
                page.doc = next;
                page.doc_rev += 1;
                page.dirty = true;
                page.synced_doc_rev = 0;
                page.sel.edit = false;
                self.set_status("Redo");
            } else {
                self.set_status("Nothing to redo");
            }
        }
    }

    pub fn apply_fmt(&mut self, cmd: FmtCmd) {
        let ctx = current_ctx();
        let Some(page) = self.page_mut() else { return };
        let sel = page.sel.node;
        if sel == usize::MAX {
            self.set_status("Click a text block in Design view first");
            return;
        }
        if sel >= page.doc.nodes.len() {
            self.set_status("Click a text block in Design view first");
            return;
        }
        let range = sel_char_range_of(&ctx, page);
        let Some(runs) = node_runs(page) else {
            self.set_status("Select a text block in Design view first");
            return;
        };
        page.snapshot_doc();
        let new_runs = fmt_runs(&runs, range, &cmd);
        if let Some(target) = node_runs_mut(page) {
            *target = new_runs;
        }
        page.mark_dirty();
    }

    pub fn toggle_bold(&mut self) {
        let ctx = current_ctx();
        let cur = self
            .page()
            .and_then(|p| first_char_fmt(&ctx, p))
            .map(|f| f.bold)
            .unwrap_or(false);
        self.apply_fmt(FmtCmd::Bold(!cur));
    }

    pub fn toggle_italic(&mut self) {
        let ctx = current_ctx();
        let cur = self
            .page()
            .and_then(|p| first_char_fmt(&ctx, p))
            .map(|f| f.italic)
            .unwrap_or(false);
        self.apply_fmt(FmtCmd::Italic(!cur));
    }

    pub fn toggle_underline(&mut self) {
        let ctx = current_ctx();
        let cur = self
            .page()
            .and_then(|p| first_char_fmt(&ctx, p))
            .map(|f| f.underline)
            .unwrap_or(false);
        self.apply_fmt(FmtCmd::Underline(!cur));
    }

    pub fn cut_selection(&mut self) {
        let ctx = current_ctx();
        let Some(page) = self.page() else { return };
        let sel = page.sel.clone();
        if sel.node == usize::MAX {
            self.set_status("Select text in the editor first");
            return;
        }
        let Some(runs) = node_runs(page) else { return };
        let full = runs_to_string(&runs);
        let range = sel_char_range_of(&ctx, page);
        let text = match range.filter(|(a, b)| a != b) {
            Some((a, b)) => {
                let chars: Vec<char> = full.chars().collect();
                let (lo, hi) = (a.min(chars.len()).min(b), a.max(b).min(chars.len()));
                let (lo, hi) = (lo.min(hi), hi.max(lo));
                chars[lo..hi].iter().collect::<String>()
            }
            None => full.clone(),
        };
        if text.is_empty() {
            self.set_status("Nothing selected to cut");
            return;
        }
        let new_text = match range.filter(|(a, b)| a != b) {
            Some((a, b)) => {
                let chars: Vec<char> = full.chars().collect();
                let (lo, hi) = (a.min(chars.len()).min(b), a.max(b).min(chars.len()));
                let (lo, hi) = (lo.min(hi), hi.max(lo));
                chars[..lo].iter().collect::<String>()
                    + &chars[hi..].iter().collect::<String>()
            }
            None => String::new(),
        };
        self.clipboard = text.clone();
        ctx.output_mut(|o| o.copied_text = text);
        let page = self.page_mut().unwrap();
        page.snapshot_doc();
        let new_runs = edit_text(&node_runs(page).unwrap_or_default(), &new_text);
        if let Some(target) = node_runs_mut(page) {
            *target = new_runs;
        }
        page.mark_dirty();
        self.set_status("Cut");
    }

    pub fn copy_selection(&mut self) {
        let ctx = current_ctx();
        let Some(page) = self.page() else { return };
        let sel = page.sel.clone();
        if sel.node == usize::MAX {
            self.set_status("Select text in the editor first");
            return;
        }
        let Some(runs) = node_runs(page) else { return };
        let full = runs_to_string(&runs);
        let text = match sel_char_range_of(&ctx, page).filter(|(a, b)| a != b) {
            Some((a, b)) => {
                let chars: Vec<char> = full.chars().collect();
                let (lo, hi) = (a.min(chars.len()).min(b), a.max(b).min(chars.len()));
                let (lo, hi) = (lo.min(hi), hi.max(lo));
                chars[lo..hi].iter().collect::<String>()
            }
            None => full,
        };
        if !text.is_empty() {
            self.clipboard = text.clone();
            ctx.output_mut(|o| o.copied_text = text);
            self.set_status("Copied");
        }
    }

    pub fn paste_clipboard(&mut self) {
        let ctx = current_ctx();
        let text = self.clipboard.clone();
        if text.is_empty() {
            self.set_status("Clipboard is empty");
            return;
        }
        let editing = self.page().map(|p| p.sel.edit).unwrap_or(false);
        if editing {
            ctx.input_mut(|i| i.events.push(egui::Event::Text(text)));
            self.set_status("Pasted");
        } else {
            let Some(page) = self.page_mut() else { return };
            if page.sel.node == usize::MAX {
                self.set_status("Click a text block first");
                return;
            }
            page.snapshot_doc();
            if let Some(target) = node_runs_mut(page) {
                let mut new_runs = target.clone();
                new_runs.push(Run::plain(text));
                normalize_runs(&mut new_runs);
                *target = new_runs;
            }
            page.mark_dirty();
            self.set_status("Pasted at end of block");
        }
    }

    // ------------------------------------------------------------- find & replace

    pub fn open_find(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::Find {
            query: String::new(),
            case: false,
        });
    }

    pub fn open_replace(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::Replace {
            query: String::new(),
            replacement: String::new(),
            case: false,
        });
    }

    pub fn find_next(&mut self, query: String, case: bool) {
        if query.is_empty() {
            return;
        }
        let mode = self.page().map(|p| p.mode).unwrap_or(ViewMode::Design);
        if matches!(mode, ViewMode::Code | ViewMode::Split) {
            if let Some(page) = self.page_mut() {
                let hay = if case {
                    page.code.clone()
                } else {
                    page.code.to_ascii_lowercase()
                };
                let needle = if case {
                    query.clone()
                } else {
                    query.to_ascii_lowercase()
                };
                let start = page.code_cursor.min(hay.len().saturating_sub(1));
                let found = hay
                    .get(start + 1..)
                    .and_then(|h| h.find(&needle).map(|p| p + start + 1))
                    .or_else(|| hay.find(&needle));
                match found {
                    Some(pos) => {
                        page.code_cursor = pos;
                        let mut line = 1usize;
                        let mut col = 1usize;
                        for b in &page.code.as_bytes()[..pos] {
                            if *b == b'\n' {
                                line += 1;
                                col = 1;
                            } else {
                                col += 1;
                            }
                        }
                        self.set_status(format!("Found at line {}, col {}", line, col));
                    }
                    None => self.set_status(format!("'{}' not found", query)),
                }
            }
        } else {
            let Some(page) = self.page_mut() else { return };
            let needle = if case {
                query.clone()
            } else {
                query.to_ascii_lowercase()
            };
            let mut found: Option<(usize, usize)> = None;
            for (i, node) in page.doc.nodes.iter().enumerate() {
                let text = match node {
                    Node::Block(b) => b.text(),
                    Node::List { items, .. } => items
                        .iter()
                        .map(|it| runs_to_string(it))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    Node::Table(t) => t
                        .rows
                        .iter()
                        .flat_map(|r| r.cells.iter().map(|c| c.text()))
                        .collect::<Vec<_>>()
                        .join(" "),
                    _ => continue,
                };
                let hay = if case { text.clone() } else { text.to_ascii_lowercase() };
                if let Some(pos) = hay.find(&needle) {
                    found = Some((i, pos));
                    break;
                }
            }
            match found {
                Some((i, pos)) => {
                    page.sel.node = i;
                    page.sel.edit = true;
                    page.sel.cell = None;
                    page.sel.list_item = None;
                    page.sel.char_range = Some((pos, pos + query.len()));
                    self.set_status(format!("Found in element {}", i + 1));
                }
                None => self.set_status(format!("'{}' not found on this page", query)),
            }
        }
    }

    pub fn replace_one(&mut self, query: String, replacement: String, case: bool) {
        let mode = self.page().map(|p| p.mode).unwrap_or(ViewMode::Design);
        if matches!(mode, ViewMode::Code | ViewMode::Split) {
            self.find_next(query.clone(), case);
            if let Some(page) = self.page_mut() {
                let hay = if case {
                    page.code.clone()
                } else {
                    page.code.to_ascii_lowercase()
                };
                let needle = if case {
                    query.clone()
                } else {
                    query.to_ascii_lowercase()
                };
                let start = page.code_cursor.min(hay.len().saturating_sub(1));
                let pos = hay[start..]
                    .find(&needle)
                    .map(|p| p + start)
                    .or_else(|| hay.find(&needle));
                if let Some(abs) = pos {
                    page.snapshot_doc();
                    let end = (abs + query.len()).min(page.code.len());
                    page.code.replace_range(abs..end, &replacement);
                    page.code_dirty = true;
                    page.code_rev += 1;
                    page.dirty = true;
                    self.set_status("Replaced in source");
                } else {
                    self.set_status("Nothing to replace here");
                }
            }
        } else {
            let Some(page) = self.page_mut() else { return };
            if page.sel.node == usize::MAX {
                self.set_status("Select a block first");
                return;
            }
            let Some(runs) = node_runs(page) else { return };
            let mut new_runs = runs;
            let changed = replace_in_runs(&mut new_runs, &query, &replacement, case);
            if changed {
                page.snapshot_doc();
                if let Some(target) = node_runs_mut(page) {
                    *target = new_runs;
                }
                page.mark_dirty();
                self.set_status("Replaced");
            } else {
                self.set_status("No match in the selected block");
            }
        }
    }

    pub fn replace_all(&mut self, query: String, replacement: String, case: bool) {
        if query.is_empty() {
            return;
        }
        let mode = self.page().map(|p| p.mode).unwrap_or(ViewMode::Design);
        let mut count = 0usize;
        let Some(page) = self.page_mut() else { return };
        if matches!(mode, ViewMode::Code | ViewMode::Split) {
            page.snapshot_doc();
            count = count_occurrences(&page.code, &query, case);
            page.code = if case {
                page.code.replace(&query, &replacement)
            } else {
                replace_ci(&page.code, &query, &replacement)
            };
            page.code_dirty = true;
            page.code_rev += 1;
            page.dirty = true;
        } else {
            page.snapshot_doc();
            for node in page.doc.nodes.iter_mut() {
                match node {
                    Node::Block(b) => {
                        if replace_in_runs(&mut b.runs, &query, &replacement, case) {
                            count += 1;
                        }
                    }
                    Node::List { items, .. } => {
                        for it in items.iter_mut() {
                            if replace_in_runs(it, &query, &replacement, case) {
                                count += 1;
                            }
                        }
                    }
                    Node::Table(t) => {
                        for row in &mut t.rows {
                            for c in &mut row.cells {
                                if replace_in_runs(&mut c.runs, &query, &replacement, case) {
                                    count += 1;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            if count > 0 {
                page.mark_dirty();
            } else {
                page.undo_stack.pop();
            }
        }
        self.set_status(format!("Replaced {} occurrence(s)", count));
    }

    // ------------------------------------------------------------- insert dialogs

    pub fn open_page_properties(&mut self) {
        if let Some(page) = self.page() {
            self.dialog = Some(crate::dialogs::Dialog::PageProperties {
                title: page.doc.title.clone(),
                bg: page.doc.bg_color.clone().unwrap_or_default(),
                text: page.doc.text_color.clone().unwrap_or_default(),
                link: page.doc.link_color.clone().unwrap_or_default(),
                vlink: page.doc.vlink_color.clone().unwrap_or_default(),
                bgimg: page.doc.bg_image.clone().unwrap_or_default(),
            });
        }
    }

    pub fn apply_page_properties(
        &mut self,
        title: String,
        bg: String,
        text: String,
        link: String,
        vlink: String,
        bgimg: String,
    ) {
        if let Some(page) = self.page_mut() {
            page.push_undo();
            page.doc.title = title;
            page.doc.bg_color = normalize_opt_hex(&bg);
            page.doc.text_color = normalize_opt_hex(&text);
            page.doc.link_color = normalize_opt_hex(&link);
            page.doc.vlink_color = normalize_opt_hex(&vlink);
            page.doc.bg_image = if bgimg.trim().is_empty() {
                None
            } else {
                Some(bgimg.trim().to_owned())
            };
            page.synced_doc_rev = 0;
        }
        self.dialog = None;
        self.set_status("Page properties applied");
    }

    pub fn open_hyperlink(&mut self) {
        let ctx = current_ctx();
        let mut sel_text = String::new();
        let mut existing = String::new();
        if let Some(page) = self.page() {
            if let Some((a, b)) = sel_char_range_of(&ctx, page).filter(|(a, b)| a != b) {
                if let Some(Node::Block(bl)) = page.doc.nodes.get(page.sel.node) {
                    let full = runs_to_string(&bl.runs);
                    let chars: Vec<char> = full.chars().collect();
                    let (lo, hi) = (a.min(chars.len()).min(b), a.max(b).min(chars.len()));
                    let (lo, hi) = (lo.min(hi), hi.max(lo));
                    sel_text = chars[lo..hi].iter().collect();
                    let mut i = 0;
                    for r in &bl.runs {
                        let len = r.text.chars().count();
                        if i + len > lo && i < hi && r.link.is_some() {
                            existing = r.link.clone().unwrap();
                            break;
                        }
                        i += len;
                    }
                }
            }
        }
        self.dialog = Some(crate::dialogs::Dialog::Hyperlink {
            url: existing,
            text: sel_text,
        });
    }

    pub fn apply_hyperlink(&mut self, url: String, text: String) {
        self.dialog = None;
        if url.trim().is_empty() {
            self.apply_fmt(FmtCmd::Link(None));
            self.set_status("Hyperlink removed from selection");
            return;
        }
        let ctx = current_ctx();
        let has_sel = self
            .page()
            .and_then(|p| sel_char_range_of(&ctx, p))
            .map(|(a, b)| a != b)
            .unwrap_or(false);
        if has_sel {
            self.apply_fmt(FmtCmd::Link(Some(url.trim().to_owned())));
            self.set_status("Hyperlink applied to selection");
        } else {
            let Some(page) = self.page_mut() else { return };
            page.push_undo();
            let new_run = Run {
                text: if text.trim().is_empty() {
                    url.trim().to_owned()
                } else {
                    text.trim().to_owned()
                },
                underline: true,
                link: Some(url.trim().to_owned()),
                ..Run::plain("")
            };
            if page.sel.node != usize::MAX {
                if let Some(target) = node_runs_mut(page) {
                    target.push(new_run);
                }
            } else {
                page.doc.nodes.push(Node::Block(Block::paragraph(vec![new_run])));
            }
            page.mark_dirty();
            self.set_status("Hyperlink inserted");
        }
    }

    pub fn open_insert_image(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::InsertImage {
            path: String::new(),
            alt: String::new(),
            w: String::new(),
            h: String::new(),
        });
    }

    pub fn pick_image_for_dialog(&mut self) {
        let dir = self.dialog_dir();
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(
                "Images",
                &["gif", "png", "jpg", "jpeg", "bmp", "webp", "ico", "svg"],
            )
            .set_directory(&dir)
            .pick_file()
        {
            let display = p.display().to_string();
            if let Some(crate::dialogs::Dialog::InsertImage { path, .. }) = &mut self.dialog {
                *path = display;
            }
        }
    }

    pub fn apply_insert_image(&mut self, path: String, alt: String, w: String, h: String) {
        self.dialog = None;
        if path.trim().is_empty() {
            self.set_status("No image path given");
            return;
        }
        let src = PathBuf::from(path.trim());
        let mut rel = path.trim().to_owned();
        if src.exists() {
            let base: Option<PathBuf> = self
                .project_root
                .clone()
                .or_else(|| {
                    self.page()
                        .and_then(|p| p.path.as_ref())
                        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                });
            if let Some(base) = base {
                if let Some((_, r)) = file_manager::import_into_project(&base, &[src.clone()])
                    .into_iter()
                    .next()
                {
                    rel = r;
                }
            }
        }
        let width = w.trim().parse::<u32>().ok();
        let height = h.trim().parse::<u32>().ok();
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        insert_node_at_sel(
            page,
            Node::Image(ImageNode {
                src: rel,
                alt: alt.trim().to_owned(),
                width,
                height,
                href: None,
            }),
        );
        page.mark_dirty();
        self.set_status("Image inserted");
    }

    pub fn open_insert_table(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::InsertTable {
            rows: 3,
            cols: 3,
            border: 1,
            width: 80,
            bg: String::new(),
            caption: String::new(),
        });
    }

    pub fn apply_insert_table(
        &mut self,
        rows: usize,
        cols: usize,
        border: usize,
        width: usize,
        bg: String,
        caption: String,
    ) {
        self.dialog = None;
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        let t = TableNode {
            rows: (0..rows)
                .map(|_| TableRow {
                    cells: (0..cols).map(|_| TableCell::empty()).collect(),
                })
                .collect(),
            border: border as u32,
            width_pct: width as u32,
            bg: normalize_opt_hex(&bg),
            caption: if caption.trim().is_empty() {
                None
            } else {
                Some(caption.trim().to_owned())
            },
        };
        insert_node_at_sel(page, Node::Table(t));
        page.mark_dirty();
        self.set_status("Table inserted");
    }

    pub fn insert_rule(&mut self) {
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        insert_node_at_sel(page, Node::Rule);
        page.mark_dirty();
        self.set_status("Horizontal rule inserted");
    }

    pub fn open_insert_marquee(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::Marquee {
            text: "Scrolling text goes here!".to_owned(),
            speed: 5,
        });
    }

    pub fn apply_insert_marquee(&mut self, text: String, speed: u32) {
        self.dialog = None;
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        insert_node_at_sel(
            page,
            Node::Block(Block {
                kind: BlockKind::Marquee(speed.clamp(1, 50)),
                align: Align::Left,
                runs: vec![Run::plain(text.trim().to_owned())],
            }),
        );
        page.mark_dirty();
        self.set_status("Marquee inserted");
    }

    pub fn open_insert_counter(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::Counter {
            digits: "000042".to_owned(),
        });
    }

    pub fn apply_insert_counter(&mut self, digits: String) {
        self.dialog = None;
        let clean: String = digits
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(12)
            .collect();
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        insert_node_at_sel(
            page,
            Node::Counter(if clean.is_empty() {
                "000000".to_owned()
            } else {
                clean
            }),
        );
        page.mark_dirty();
        self.set_status("Visitor counter inserted");
    }

    // ------------------------------------------------------------- colors

    pub fn open_text_color(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::ColorPicker {
            title: "Text Color".to_owned(),
            hex: "#000000".to_owned(),
            target: crate::dialogs::ColorTarget::Text,
        });
    }

    pub fn open_highlight_color(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::ColorPicker {
            title: "Highlight Color".to_owned(),
            hex: "#FFFF00".to_owned(),
            target: crate::dialogs::ColorTarget::Highlight,
        });
    }

    pub fn apply_color(&mut self, hex: String, target: crate::dialogs::ColorTarget) {
        use crate::dialogs::ColorTarget as CT;
        self.dialog = None;
        let normalized = normalize_opt_hex(&hex);
        match target {
            CT::Text => self.apply_fmt(FmtCmd::Color(normalized)),
            CT::Highlight => self.apply_fmt(FmtCmd::Highlight(normalized)),
            CT::PageBg | CT::PageText | CT::PageLink | CT::PageVLink => {
                let Some(page) = self.page_mut() else { return };
                page.push_undo();
                match target {
                    CT::PageBg => page.doc.bg_color = normalized,
                    CT::PageText => page.doc.text_color = normalized,
                    CT::PageLink => page.doc.link_color = normalized,
                    CT::PageVLink => page.doc.vlink_color = normalized,
                    _ => {}
                }
                page.synced_doc_rev = 0;
                self.set_status("Color applied");
            }
            CT::TableBg(node) => {
                let is_table = self
                    .page()
                    .and_then(|p| p.doc.nodes.get(node))
                    .map(|n| matches!(n, Node::Table(_)))
                    .unwrap_or(false);
                if is_table {
                    let Some(page) = self.page_mut() else { return };
                    page.push_undo();
                    if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
                        t.bg = normalized;
                    }
                    page.mark_dirty();
                    self.set_status("Table color applied");
                }
            }
            CT::CellBg(node, r, c) => {
                self.apply_cell_bg(node, r, c, hex);
            }
        }
    }

    // ------------------------------------------------------------- structure commands

    pub fn make_heading(&mut self, level: u8) {
        let Some(page) = self.page_mut() else { return };
        let sel = page.sel.node;
        if sel == usize::MAX {
            self.set_status("Select a paragraph first");
            return;
        }
        page.push_undo();
        if let Some(Node::Block(b)) = page.doc.nodes.get_mut(sel) {
            b.kind = BlockKind::Heading(level.clamp(1, 6));
        }
        page.mark_dirty();
        self.set_status(format!("Heading {} applied", level));
    }

    pub fn make_paragraph(&mut self) {
        let Some(page) = self.page_mut() else { return };
        let sel = page.sel.node;
        if sel == usize::MAX {
            return;
        }
        page.push_undo();
        if let Some(Node::Block(b)) = page.doc.nodes.get_mut(sel) {
            b.kind = BlockKind::Paragraph;
        }
        page.mark_dirty();
    }

    pub fn set_align(&mut self, align: Align) {
        let Some(page) = self.page_mut() else { return };
        let sel = page.sel.node;
        if sel == usize::MAX {
            self.set_status("Select a block first");
            return;
        }
        page.push_undo();
        if let Some(Node::Block(b)) = page.doc.nodes.get_mut(sel) {
            b.align = align;
        }
        page.mark_dirty();
        self.set_status("Alignment changed");
    }

    pub fn make_list(&mut self, ordered: bool) {
        let Some(page) = self.page_mut() else { return };
        let sel = page.sel.node;
        if sel == usize::MAX || sel >= page.doc.nodes.len() {
            self.set_status("Select a paragraph first");
            return;
        }
        let is_block = matches!(page.doc.nodes.get(sel), Some(Node::Block(_)));
        page.push_undo();
        let node = &mut page.doc.nodes[sel];
        if is_block {
            if let Node::Block(b) = node {
                let mut items = vec![Vec::new()];
                normalize_runs(&mut b.runs);
                for r in b.runs.drain(..) {
                    let parts: Vec<&str> = r.text.split('\n').collect();
                    for (i, p) in parts.iter().enumerate() {
                        if i > 0 {
                            items.push(Vec::new());
                        }
                        if !p.is_empty() {
                            let mut rr = r.clone();
                            rr.text = p.to_string();
                            items.last_mut().unwrap().push(rr);
                        }
                    }
                }
                items.retain(|it| !runs_to_string(it).trim().is_empty());
                if items.is_empty() {
                    items = vec![vec![Run::plain("")]];
                }
                *node = Node::List { ordered, items };
            }
        } else if let Node::List { items, .. } = node {
            let mut runs = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    runs.push(Run::plain("\n"));
                }
                runs.extend(item.clone());
            }
            *node = Node::Block(Block::paragraph(runs));
        }
        page.mark_dirty();
        self.set_status(if ordered {
            "Numbered list applied"
        } else {
            "Bulleted list applied"
        });
    }

    // ------------------------------------------------------------- table commands

    fn sel_table(&self) -> Option<(usize, (usize, usize))> {
        let page = self.page()?;
        let sel = &page.sel;
        if sel.node != usize::MAX {
            if matches!(page.doc.nodes.get(sel.node), Some(Node::Table(_))) {
                return Some((sel.node, sel.cell.unwrap_or((0, 0))));
            }
            return None;
        }
        let idx = page
            .doc
            .nodes
            .iter()
            .position(|n| matches!(n, Node::Table(_)))?;
        Some((idx, (0, 0)))
    }

    pub fn table_insert_row(&mut self, below: bool) {
        let Some((node, (ri, _))) = self.sel_table() else {
            self.set_status("Click inside a table first (or insert one)");
            return;
        };
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
            let ncols = t.rows.first().map(|r| r.cells.len()).unwrap_or(2);
            let at = if below { ri + 1 } else { ri };
            t.rows.insert(
                at.min(t.rows.len()),
                TableRow {
                    cells: (0..ncols).map(|_| TableCell::empty()).collect(),
                },
            );
        }
        page.mark_dirty();
        self.set_status("Row inserted");
    }

    pub fn table_insert_col(&mut self, right: bool) {
        let Some((node, (_ri, ci))) = self.sel_table() else {
            self.set_status("Click inside a table first (or insert one)");
            return;
        };
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
            for row in &mut t.rows {
                let at = if right { ci + 1 } else { ci };
                row.cells.insert(at.min(row.cells.len()), TableCell::empty());
            }
        }
        page.mark_dirty();
        self.set_status("Column inserted");
    }

    pub fn table_delete_row(&mut self) {
        let Some((node, (ri, _))) = self.sel_table() else {
            self.set_status("Click inside a table first");
            return;
        };
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
            if t.rows.len() > 1 {
                t.rows.remove(ri.min(t.rows.len() - 1));
            }
        }
        page.mark_dirty();
        self.set_status("Row deleted");
    }

    pub fn table_delete_col(&mut self) {
        let Some((node, (_ri, ci))) = self.sel_table() else {
            self.set_status("Click inside a table first");
            return;
        };
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
            let min_cols = t.rows.iter().map(|r| r.cells.len()).min().unwrap_or(1);
            if min_cols > 1 {
                for row in &mut t.rows {
                    let at = ci.min(row.cells.len().saturating_sub(1));
                    row.cells.remove(at);
                }
            }
        }
        page.mark_dirty();
        self.set_status("Column deleted");
    }

    pub fn table_cell_bg(&mut self) {
        let Some((node, (ri, ci))) = self.sel_table() else {
            self.set_status("No table selected");
            return;
        };
        self.dialog = Some(crate::dialogs::Dialog::CellBg {
            node,
            row: ri,
            col: ci,
            hex: "#FFFFCC".to_owned(),
        });
    }

    pub fn apply_cell_bg(&mut self, node: usize, row: usize, col: usize, hex: String) {
        self.dialog = None;
        let is_table = self
            .page()
            .and_then(|p| p.doc.nodes.get(node))
            .map(|n| matches!(n, Node::Table(_)))
            .unwrap_or(false);
        if is_table {
            let Some(page) = self.page_mut() else { return };
            page.push_undo();
            if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
                if let Some(r) = t.rows.get_mut(row) {
                    if let Some(c) = r.cells.get_mut(col) {
                        c.bg = normalize_opt_hex(&hex);
                    }
                }
            }
            page.mark_dirty();
            self.set_status("Cell background applied");
        }
    }

    pub fn table_props_dialog(&mut self) {
        let Some((node, _)) = self.sel_table() else {
            self.set_status("Click a table first");
            return;
        };
        if let Some(page) = self.page() {
            if let Some(Node::Table(t)) = page.doc.nodes.get(node) {
                self.dialog = Some(crate::dialogs::Dialog::TableProps {
                    node,
                    border: t.border as usize,
                    width: t.width_pct as usize,
                    bg: t.bg.clone().unwrap_or_default(),
                    caption: t.caption.clone().unwrap_or_default(),
                });
                return;
            }
        }
        self.set_status("Click a table first");
    }

    pub fn apply_table_props(
        &mut self,
        node: usize,
        border: usize,
        width: usize,
        bg: String,
        caption: String,
    ) {
        self.dialog = None;
        let is_table = self
            .page()
            .and_then(|p| p.doc.nodes.get(node))
            .map(|n| matches!(n, Node::Table(_)))
            .unwrap_or(false);
        if is_table {
            let Some(page) = self.page_mut() else { return };
            page.push_undo();
            if let Some(Node::Table(t)) = page.doc.nodes.get_mut(node) {
                t.border = border as u32;
                t.width_pct = width as u32;
                t.bg = normalize_opt_hex(&bg);
                t.caption = if caption.trim().is_empty() {
                    None
                } else {
                    Some(caption.trim().to_owned())
                };
            }
            page.mark_dirty();
            self.set_status("Table properties applied");
        }
    }

    pub fn apply_image_props(&mut self, node: usize, alt: String, w: i32, h: i32, link: String) {
        self.dialog = None;
        let is_image = self
            .page()
            .and_then(|p| p.doc.nodes.get(node))
            .map(|n| matches!(n, Node::Image(_)))
            .unwrap_or(false);
        if is_image {
            let Some(page) = self.page_mut() else { return };
            page.push_undo();
            if let Some(Node::Image(img)) = page.doc.nodes.get_mut(node) {
                img.alt = alt;
                img.width = Some(w.max(1) as u32);
                img.height = Some(h.max(1) as u32);
                img.href = if link.trim().is_empty() {
                    None
                } else {
                    Some(link.trim().to_owned())
                };
            }
            page.mark_dirty();
            self.set_status("Image properties applied");
        }
    }

    // ------------------------------------------------------------- gallery & assets

    pub fn insert_gallery_asset(&mut self, idx: usize) {
        let gal = assets::gallery_assets();
        let Some(a) = gal.get(idx) else { return };
        let name = a.name.clone();
        let bytes = a.bytes.to_vec();
        let rel = format!("images/{}", name);
        let already = self
            .project_root
            .as_ref()
            .map(|root| root.join(&rel).exists())
            .unwrap_or(false);
        let Some(page) = self.page_mut() else { return };
        if !already && !page.pending.iter().any(|(r, _)| r == &rel) {
            page.pending.push((rel.clone(), bytes));
        }
        page.push_undo();
        insert_node_at_sel(
            page,
            Node::Image(ImageNode {
                src: rel,
                alt: name.trim_end_matches(".gif").to_owned(),
                width: None,
                height: None,
                href: None,
            }),
        );
        page.mark_dirty();
        self.set_status(format!("Inserted {}", name));
    }

    pub fn copy_gallery_asset_to_project(&mut self, idx: usize) {
        let gal = assets::gallery_assets();
        let Some(a) = gal.get(idx) else { return };
        let Some(root) = self.project_root.clone() else {
            self.set_status("Open a project first");
            return;
        };
        match file_manager::copy_bytes_into_project(&root, &a.name, a.bytes, "gallery-imports") {
            Some(rel) => {
                self.set_status(format!("Copied to {}", rel));
                self.cache.clear();
            }
            None => self.set_status("Copy failed"),
        }
    }

    pub fn insert_project_asset(&mut self, rel: &str) {
        let Some(page) = self.page_mut() else { return };
        page.push_undo();
        let name = rel.rsplit('/').next().unwrap_or(rel).to_owned();
        insert_node_at_sel(
            page,
            Node::Image(ImageNode {
                src: rel.to_owned(),
                alt: name.trim_end_matches(".gif").to_owned(),
                width: None,
                height: None,
                href: None,
            }),
        );
        page.mark_dirty();
        self.set_status(format!("Inserted {}", rel));
    }

    pub fn asset_rename_dialog(&mut self, rel: &str) {
        let Some(root) = self.project_root.clone() else { return };
        let old = root.join(rel);
        self.dialog = Some(crate::dialogs::Dialog::InputPath {
            title: "Rename".to_owned(),
            value: old.display().to_string(),
            purpose: PathPurpose::RenameAsset(old),
        });
    }

    pub fn asset_delete_confirm(&mut self, rel: &str) {
        self.dialog = Some(crate::dialogs::Dialog::Confirm {
            message: format!("Delete {} from the project?", rel),
            action: ConfirmAction::DeleteAsset(rel.to_owned()),
        });
    }

    pub fn asset_new_folder_dialog(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::InputPath {
            title: "New Collection".to_owned(),
            value: String::new(),
            purpose: PathPurpose::RenameAsset(PathBuf::from("NEWCOLLECTION")),
        });
    }

    pub fn project_rename_dialog(&mut self, path: &Path) {
        self.dialog = Some(crate::dialogs::Dialog::InputPath {
            title: "Rename".to_owned(),
            value: path.display().to_string(),
            purpose: PathPurpose::RenameAsset(path.to_path_buf()),
        });
    }

    pub fn project_delete_confirm(&mut self, path: &Path) {
        self.dialog = Some(crate::dialogs::Dialog::Confirm {
            message: format!("Delete {}? This cannot be undone.", path.display()),
            action: ConfirmAction::DeleteProjectFile(path.to_path_buf()),
        });
    }

    pub fn confirm_delete(&mut self, action: &ConfirmAction) {
        self.dialog = None;
        match action {
            ConfirmAction::DeleteAsset(rel) => {
                if let Some(root) = &self.project_root {
                    let full = root.join(rel);
                    if std::fs::remove_file(&full).is_ok() {
                        for page in &mut self.pages {
                            rewrite_image_src(&mut page.doc, rel, "");
                            page.mark_dirty();
                        }
                        self.cache.clear();
                        self.assets_pane.selected = None;
                        self.set_status(format!("Deleted {}", rel));
                    } else {
                        self.set_status(format!("Could not delete {}", rel));
                    }
                }
            }
            ConfirmAction::DeleteProjectFile(path) => {
                let lower = path.display().to_string().to_ascii_lowercase();
                let is_html = lower.ends_with(".htm") || lower.ends_with(".html");
                if std::fs::remove_file(path).is_ok() {
                    if is_html {
                        let mut i = 0;
                        while i < self.pages.len() {
                            if self.pages[i].path.as_deref() == Some(path.as_path()) {
                                self.force_close_page(i);
                            } else {
                                i += 1;
                            }
                        }
                    }
                    self.set_status("Deleted");
                } else {
                    self.set_status("Delete failed (folder or missing file?)");
                }
            }
            _ => {}
        }
    }

    pub fn apply_input_path(&mut self, value: String, purpose: PathPurpose) {
        self.dialog = None;
        let value = value.trim().to_owned();
        match purpose {
            PathPurpose::OpenFile => {
                if !value.is_empty() {
                    self.open_html_path(&PathBuf::from(&value));
                }
            }
            PathPurpose::SaveAs => {
                if !value.is_empty() {
                    let path = PathBuf::from(&value);
                    if let Some(page) = self.page_mut() {
                        page.path = Some(path.clone());
                    }
                    let idx = self.active;
                    self.save_page_at(idx);
                    if let Some(i) = self.pending_close.take() {
                        self.force_close_page(i);
                    }
                }
            }
            PathPurpose::OpenFolder => {
                if !value.is_empty() {
                    self.open_project(&PathBuf::from(&value));
                }
            }
            PathPurpose::ImportImages => {
                if !value.is_empty() {
                    self.import_images(&[PathBuf::from(&value)]);
                }
            }
            PathPurpose::RenameAsset(orig) => {
                if orig == PathBuf::from("NEWCOLLECTION") {
                    if let Some(root) = &self.project_root {
                        let dir = root.join("images").join(&value);
                        match std::fs::create_dir_all(&dir) {
                            Ok(()) => {
                                self.set_status(format!("Folder created: images/{}", value))
                            }
                            Err(e) => self.set_status(format!("Could not create folder: {}", e)),
                        }
                    } else {
                        self.set_status("Open a project first");
                    }
                    return;
                }
                if value.is_empty() || PathBuf::from(&value) == orig {
                    return;
                }
                let new_path = PathBuf::from(&value);
                match std::fs::rename(&orig, &new_path) {
                    Ok(()) => {
                        let old_rel = self
                            .project_root
                            .as_ref()
                            .and_then(|root| orig.strip_prefix(root).ok())
                            .map(|p| p.display().to_string().replace('\\', "/"));
                        let new_rel = self
                            .project_root
                            .as_ref()
                            .and_then(|root| new_path.strip_prefix(root).ok())
                            .map(|p| p.display().to_string().replace('\\', "/"));
                        if let (Some(old_rel), Some(new_rel)) = (old_rel, new_rel) {
                            if old_rel.starts_with("images/") {
                                for page in &mut self.pages {
                                    rewrite_image_src(&mut page.doc, &old_rel, &new_rel);
                                    page.mark_dirty();
                                }
                            } else {
                                for page in &mut self.pages {
                                    if page.path.as_deref() == Some(orig.as_path()) {
                                        page.path = Some(new_path.clone());
                                    }
                                }
                            }
                        }
                        self.cache.clear();
                        self.set_status("Renamed");
                    }
                    Err(e) => self.set_status(format!("Rename failed: {}", e)),
                }
            }
        }
    }

    // ------------------------------------------------------------- misc commands

    pub fn open_external(&mut self, url: &str) {
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", url])
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(url).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
        self.set_status(format!("Opening {} in your browser", url));
    }

    pub fn open_in_file_manager(&self, path: &Path) {
        file_manager::open_in_file_manager(path);
    }

    pub fn open_help(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::Help);
    }

    pub fn open_about(&mut self) {
        self.dialog = Some(crate::dialogs::Dialog::About);
    }

    pub fn open_options(&mut self) {
        let theme_idx = theme::XpTheme::ALL
            .iter()
            .position(|(_, t)| *t == self.theme())
            .unwrap_or(0);
        self.dialog = Some(crate::dialogs::Dialog::Options {
            theme_idx,
            code_size: self.settings.code_font_size,
            line_numbers: self.settings.show_line_numbers,
            autosave: self.settings.autosave,
        });
    }

    pub fn apply_options(
        &mut self,
        theme_idx: usize,
        code_size: f32,
        line_numbers: bool,
        autosave: bool,
    ) {
        self.dialog = None;
        if let Some((_, t)) = theme::XpTheme::ALL.get(theme_idx) {
            self.settings.theme = t.name().to_owned();
            let ctx = current_ctx();
            theme::apply(&ctx, *t);
        }
        self.settings.code_font_size = code_size;
        self.settings.show_line_numbers = line_numbers;
        self.settings.autosave = autosave;
        self.settings.save();
        self.set_status("Options saved");
    }

    // ------------------------------------------------------------- spellcheck

    pub fn run_spellcheck(&mut self) {
        let Some(page) = self.page() else { return };
        let text = page.doc.plain_text();
        let dict = crate::assets::dictionary_words();
        let custom: std::collections::HashSet<String> =
            self.settings.custom_words.iter().cloned().collect();
        let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for word in text.split(|c: char| !c.is_ascii_alphabetic() && c != '\'') {
            let w = word.trim_matches('\'').to_ascii_lowercase();
            if w.len() < 3 {
                continue;
            }
            if dict.contains(&w.as_str()) || custom.contains(&w) {
                continue;
            }
            *counts.entry(w).or_insert(0) += 1;
        }
        let mut order: Vec<String> = counts.keys().cloned().collect();
        order.sort();
        let words: Vec<crate::dialogs::SpellWord> = order
            .into_iter()
            .take(30)
            .map(|w| {
                let mut suggestions: Vec<String> = Vec::new();
                for dw in dict.iter() {
                    if edit_distance(&w, dw) <= 2 {
                        suggestions.push(dw.to_string());
                        if suggestions.len() >= 5 {
                            break;
                        }
                    }
                }
                let count = counts.get(&w).copied().unwrap_or(0);
                crate::dialogs::SpellWord {
                    word: w,
                    count,
                    suggestions,
                }
            })
            .collect();
        self.dialog = Some(crate::dialogs::Dialog::Spell { words });
    }

    pub fn spell_ignore(&mut self, idx: usize) {
        if let Some(crate::dialogs::Dialog::Spell { words }) = &mut self.dialog {
            if idx < words.len() {
                words.remove(idx);
            }
        }
    }

    pub fn spell_add(&mut self, idx: usize) {
        let word = if let Some(crate::dialogs::Dialog::Spell { words }) = &mut self.dialog {
            if idx < words.len() {
                Some(words.remove(idx).word)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(w) = word {
            self.settings.add_word(&w);
            self.settings.save();
        }
    }

    // ------------------------------------------------------------- labels for combos

    pub fn heading_label(&self) -> String {
        if let Some(page) = self.page() {
            if page.sel.node != usize::MAX {
                if let Some(Node::Block(b)) = page.doc.nodes.get(page.sel.node) {
                    return match b.kind {
                        BlockKind::Heading(l) => format!("Heading {}", l),
                        BlockKind::Paragraph => "Normal".to_owned(),
                        BlockKind::Marquee(_) => "Marquee".to_owned(),
                    };
                }
            }
        }
        "Normal".to_owned()
    }

    pub fn font_label(&self) -> String {
        let ctx = current_ctx();
        self.page()
            .and_then(|p| first_char_fmt(&ctx, p))
            .and_then(|f| f.font)
            .unwrap_or_else(|| "(default)".to_owned())
    }

    pub fn size_label(&self) -> String {
        let ctx = current_ctx();
        match self
            .page()
            .and_then(|p| first_char_fmt(&ctx, p))
            .and_then(|f| f.size)
        {
            Some(s) => format!("{} px", s),
            None => "14 px".to_owned(),
        }
    }

    /// (bold, italic, underline) state at the selection, so the B/I/U
    /// toolbar buttons can render as toggled.
    pub fn char_fmt_active(&self) -> (bool, bool, bool) {
        let ctx = current_ctx();
        self.page()
            .and_then(|p| first_char_fmt(&ctx, p))
            .map(|f| (f.bold, f.italic, f.underline))
            .unwrap_or((false, false, false))
    }

    // ------------------------------------------------------------- link handling

    pub fn handle_link(&mut self, url: &str) {
        if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")
        {
            self.open_external(url);
            return;
        }
        let mut target: Option<PathBuf> = None;
        if let Some(root) = &self.project_root {
            let p = root.join(url);
            if p.exists() {
                target = Some(p);
            }
        }
        if target.is_none() {
            if let Some(page) = self.page() {
                if let Some(pp) = &page.path {
                    if let Some(dir) = pp.parent() {
                        let p = dir.join(url);
                        if p.exists() {
                            target = Some(p);
                        }
                    }
                }
            }
        }
        match target {
            Some(p) if p.is_file() => self.open_html_path(&p),
            Some(p) => self.set_status(format!("Link target is a folder: {}", p.display())),
            None => self.set_status(format!("Link '{}' not found locally", url)),
        }
    }
}

// ================================================================ helpers

fn normalize_opt_hex(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    crate::html::parse_css_color(t)
}

fn insert_node_at_sel(page: &mut Page, node: Node) {
    let sel = page.sel.node;
    if sel != usize::MAX && sel < page.doc.nodes.len() {
        page.doc.nodes.insert(sel + 1, node);
    } else {
        page.doc.nodes.push(node);
    }
}

fn rewrite_image_src(doc: &mut Document, old_rel: &str, new_rel: &str) {
    for node in &mut doc.nodes {
        if let Node::Image(img) = node {
            if img.src == old_rel {
                img.src = new_rel.to_owned();
            }
        }
    }
    if doc.bg_image.as_deref() == Some(old_rel) {
        doc.bg_image = if new_rel.is_empty() {
            None
        } else {
            Some(new_rel.to_owned())
        };
    }
}

fn replace_in_runs(runs: &mut Vec<Run>, query: &str, replacement: &str, case: bool) -> bool {
    let mut changed = false;
    for r in runs.iter_mut() {
        let hit = if case {
            r.text.contains(query)
        } else {
            r.text
                .to_ascii_lowercase()
                .contains(&query.to_ascii_lowercase())
        };
        if hit {
            r.text = if case {
                r.text.replace(query, replacement)
            } else {
                replace_ci(&r.text, query, replacement)
            };
            changed = true;
        }
    }
    changed
}

fn replace_ci(hay: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(hay.len());
    let lower = hay.to_ascii_lowercase();
    let nlower = needle.to_ascii_lowercase();
    let mut i = 0;
    while let Some(pos) = lower[i..].find(&nlower) {
        let abs = i + pos;
        out.push_str(&hay[i..abs]);
        out.push_str(replacement);
        i = abs + needle.len();
    }
    if i <= hay.len() {
        out.push_str(&hay[i..]);
    }
    out
}

fn count_occurrences(hay: &str, needle: &str, case: bool) -> usize {
    if needle.is_empty() {
        return 0;
    }
    if case {
        hay.matches(needle).count()
    } else {
        let lower = hay.to_ascii_lowercase();
        let nlower = needle.to_ascii_lowercase();
        lower.matches(&nlower).count()
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len() > 20 || b.len() > 20 {
        return usize::MAX;
    }
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        dp[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[a.len()][b.len()]
}

// ================================================================ eframe App impl

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        set_egui_ctx(ctx);
        self.cache.tick(ctx);
        self.handle_shortcuts(ctx);
        self.handle_close_request(ctx);
        self.autosave_tick();

        let pal = theme::palette(self.theme());
        crate::toolbar::menu_bar(ctx, self);
        crate::toolbar::toolbars(ctx, self);

        if self.show_folders {
            egui::SidePanel::left("folder_panel")
                .resizable(true)
                .default_width(190.0)
                .min_width(120.0)
                .frame(
                    egui::Frame::none()
                        .fill(pal.panel_bg)
                        .inner_margin(egui::Margin::same(6.0)),
                )
                .show(ctx, |ui| {
                    file_manager::folder_list_pane(ui, ctx, self);
                });
        }

        if self.show_tasks {
            egui::SidePanel::right("task_pane")
                .resizable(true)
                .default_width(320.0)
                .min_width(220.0)
                .frame(
                    egui::Frame::none()
                        .fill(pal.panel_bg)
                        .inner_margin(egui::Margin::same(6.0)),
                )
                .show(ctx, |ui| {
                    task_pane(ui, ctx, self);
                });
        }

        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(22.0)
            .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(6.0, 3.0)))
            .show(ctx, |ui| {
                let p = theme::palette(self.theme());
                theme::paint_vgradient(ui.painter(), ui.max_rect(), p.status_bg, p.panel_bg);
                status_bar(ui, self);
            });

        egui::TopBottomPanel::bottom("view_tabs_bar")
            .exact_height(26.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.panel_bg)
                    .inner_margin(egui::Margin::symmetric(4.0, 2.0)),
            )
            .show(ctx, |ui| {
                crate::toolbar::view_tabs(ui, self);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                central_area(ui, ctx, self);
            });

        crate::dialogs::show(ctx, self);

        if let Some(page) = self.page() {
            let title = page.window_title();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        if self.started.elapsed() < Duration::from_millis(50) {
            if let Some([w, h]) = self.settings.window_size {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(w, h)));
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.settings.save();
    }
}

impl App {
    fn handle_shortcuts(&mut self, ctx: &Context) {
        use egui::Key;
        let mut action: Option<u8> = None;
        ctx.input(|i| {
            if !i.modifiers.ctrl {
                return;
            }
            let shift = i.modifiers.shift;
            let pairs = [
                (Key::N, 1u8),
                (Key::O, 2),
                (Key::S, if shift { 4 } else { 3 }),
                (Key::Z, 5),
                (Key::Y, 6),
                (Key::F, 7),
                (Key::H, 8),
                (Key::B, 9),
                (Key::I, 10),
                (Key::U, 11),
                (Key::K, 12),
            ];
            for (key, code) in pairs {
                if i.key_pressed(key) {
                    action = Some(code);
                }
            }
        });
        let mode = self.page().map(|p| p.mode).unwrap_or(ViewMode::Design);
        let in_code = matches!(mode, ViewMode::Code | ViewMode::Split);
        let editing = self.page().map(|p| p.sel.edit).unwrap_or(false);
        match action {
            Some(1) => self.new_page_dialog(),
            Some(2) => self.open_file_dialog(),
            Some(3) => self.save_current(),
            Some(4) => self.save_as_dialog(),
            Some(5) if !editing => self.undo(),
            Some(6) if !editing => self.redo(),
            Some(7) => self.open_find(),
            Some(8) => self.open_replace(),
            Some(9) if !in_code => self.toggle_bold(),
            Some(10) if !in_code => self.toggle_italic(),
            Some(11) if !in_code => self.toggle_underline(),
            Some(12) => self.open_hyperlink(),
            _ => {}
        }
    }

    fn handle_close_request(&mut self, ctx: &Context) {
        let closing = ctx.input(|i| i.viewport().close_requested());
        if !closing || self.force_close {
            return;
        }
        let any_dirty = self.pages.iter().any(|p| p.dirty);
        if any_dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialog = Some(crate::dialogs::Dialog::Confirm {
                message: "Save changes before exiting?".to_owned(),
                action: ConfirmAction::Exit,
            });
        } else {
            self.force_close = true;
        }
    }

    fn autosave_tick(&mut self) {
        if !self.settings.autosave {
            return;
        }
        if self.autosave_last.elapsed() > Duration::from_secs(30) {
            self.autosave_last = Instant::now();
            let dirty_idx: Vec<usize> = self
                .pages
                .iter()
                .enumerate()
                .filter(|(_, p)| p.dirty && p.path.is_some())
                .map(|(i, _)| i)
                .collect();
            let mut saved = 0;
            for i in dirty_idx {
                self.save_page_at(i);
                saved += 1;
            }
            if saved > 0 {
                self.set_status(format!("Auto-saved {} page(s)", saved));
            }
        }
    }
}

fn task_pane(ui: &mut egui::Ui, ctx: &Context, app: &mut App) {
    let p = theme::palette(app.theme());
    ui.horizontal(|ui| {
        let mut next = app.task_tab;
        for (i, label, icon) in [
            (0usize, "Gallery", "gallery"),
            (1, "Images", "image"),
            (2, "Project", "website"),
        ] {
            let btn = match crate::toolbar::tex_id(app, icon) {
                Some(id) => egui::Button::image_and_text(
                    egui::Image::new(egui::load::SizedTexture::new(id, Vec2::splat(13.0))),
                    RichText::new(format!(" {}", label)).size(12.0),
                ),
                None => egui::Button::new(RichText::new(format!(" {}", label)).size(12.0)),
            };
            let btn = btn
                .fill(if app.task_tab == i { p.accent } else { p.btn_face })
                .stroke(egui::Stroke::new(1.0_f32, p.border));
            if ui.add(btn).clicked() {
                next = i;
            }
        }
        app.task_tab = next;
    });
    ui.separator();
    match app.task_tab {
        1 => crate::asset_manager::assets_pane(ui, ctx, app),
        2 => project_pane(ui, app),
        _ => crate::gif_gallery::gallery_pane(ui, ctx, app),
    }
}

fn project_pane(ui: &mut egui::Ui, app: &mut App) {
    ui.label("Project pages");
    ui.separator();
    let Some(root) = app.project_root.clone() else {
        ui.weak("No project open.");
        if ui.button("Open Project Folder...").clicked() {
            app.open_project_dialog();
        }
        return;
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        let entries = file_manager::list_dir(&root);
        let mut open: Option<PathBuf> = None;
        for e in &entries {
            if e.is_html {
                if ui
                    .selectable_label(
                        false,
                        format!("{}  ({})", e.name, file_manager::format_size(e.size)),
                    )
                    .double_clicked()
                {
                    open = Some(e.path.clone());
                }
            }
        }
        if let Some(p) = open {
            app.open_html_path(&p);
        }
        if !entries.iter().any(|e| e.is_html) {
            ui.weak("No HTML pages yet.");
            if ui.button("New Page...").clicked() {
                app.new_page_dialog();
            }
        }
        ui.separator();
        if ui.button("Open folder in file manager").clicked() {
            app.open_in_file_manager(&root);
        }
        if ui.button("Open different folder...").clicked() {
            app.open_project_dialog();
        }
    });
}

fn status_bar(ui: &mut egui::Ui, app: &mut App) {
    let p = theme::palette(app.theme());
    ui.horizontal(|ui| {
        if let Some(page) = app.page() {
            ui.label(RichText::new(page.tab_title()).small().color(p.text));
            ui.separator();
            ui.label(RichText::new(mode_label(page.mode)).small());
            ui.separator();
            if !app.cursor_info.is_empty() {
                ui.label(RichText::new(app.cursor_info.clone()).small());
            } else if page.sel.node != usize::MAX {
                ui.label(
                    RichText::new(element_path(page))
                        .small()
                        .color(p.accent),
                );
            } else {
                ui.label(RichText::new("ready").small().color(p.weak_text));
            }
            ui.separator();
            if page.dirty {
                ui.label(
                    RichText::new("unsaved")
                        .small()
                        .color(Color32::from_rgb(170, 40, 40)),
                );
            } else {
                ui.label(RichText::new("saved").small().color(p.weak_text));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(app.status.clone()).small().color(p.weak_text));
        });
    });
}

fn mode_label(mode: ViewMode) -> &'static str {
    match mode {
        ViewMode::Design => "Design",
        ViewMode::Code => "Code",
        ViewMode::Split => "Split",
        ViewMode::Preview => "Preview",
    }
}

/// KompoZer-style element path for the status bar, e.g.
/// `body › table › cell 2,3` or `body › image "btn_email.gif"`.
fn element_path(page: &Page) -> String {
    let node = match page.doc.nodes.get(page.sel.node) {
        Some(n) => n,
        None => return "ready".to_owned(),
    };
    let path = match node {
        Node::Block(b) => match b.kind {
            BlockKind::Heading(level) => format!("body \u{203A} heading {}", level),
            BlockKind::Marquee(_) => "body \u{203A} marquee".to_owned(),
            BlockKind::Paragraph => "body \u{203A} paragraph".to_owned(),
        },
        Node::Image(img) => {
            let name = img.src.rsplit('/').next().unwrap_or(&img.src);
            format!("body \u{203A} image \u{201C}{}\u{201D}", name)
        }
        Node::List { ordered, .. } => {
            let li = page.sel.list_item.map(|i| i + 1).unwrap_or(1);
            format!(
                "body \u{203A} {} list \u{203A} item {}",
                if *ordered { "numbered" } else { "bulleted" },
                li
            )
        }
        Node::Table(_) => {
            let (r, c) = page.sel.cell.unwrap_or((0, 0));
            format!("body \u{203A} table \u{203A} cell {},{}", r + 1, c + 1)
        }
        Node::Rule => "body \u{203A} horizontal rule".to_owned(),
        Node::Counter(_) => "body \u{203A} visitor counter".to_owned(),
    };
    if page.sel.edit {
        if let Some((a, _)) = page.sel.char_range {
            return format!("{} \u{203A} char {}", path, a);
        }
    }
    path
}

fn central_area(ui: &mut egui::Ui, ctx: &Context, app: &mut App) {
    // page tabs at the top (like FrontPage 2003)
    ui.horizontal(|ui| {
        egui::ScrollArea::horizontal()
            .id_source("page_tabs")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let p = theme::palette(app.theme());
                    let titles: Vec<(usize, String, bool)> = app
                        .pages
                        .iter()
                        .enumerate()
                        .map(|(i, pg)| (i, pg.tab_title(), pg.dirty))
                        .collect();
                    for (i, title, dirty) in &titles {
                        let active = *i == app.active;
                        let label = if *dirty {
                            format!(" {}*", title)
                        } else {
                            format!(" {} ", title)
                        };
                        let btn = egui::Button::new(
                            RichText::new(label).size(12.0).color(if active {
                                p.accent_text
                            } else {
                                p.text
                            }),
                        )
                        .fill(if active { p.accent } else { p.btn_face })
                        .stroke(egui::Stroke::new(1.0_f32, p.border))
                        .rounding(egui::Rounding {
                            nw: 4.0,
                            ne: 4.0,
                            sw: 0.0,
                            se: 0.0,
                        });
                        if ui.add(btn).clicked() {
                            app.activate_page(*i);
                        }
                        let close = ui
                            .add(
                                egui::Button::new(RichText::new("x").small())
                                    .fill(Color32::TRANSPARENT)
                                    .frame(false),
                            )
                            .on_hover_text("Close page");
                        if close.clicked() {
                            app.close_page_request(*i);
                        }
                    }
                });
            });
    });
    ui.separator();

    if app.active >= app.pages.len() {
        return;
    }
    let idx = app.active;
    let zoom = app.zoom;
    let theme_name = app.theme();
    let project_root = app.project_root.clone();
    let mut out = EditorOut::default();
    let mut status_msg: Option<String> = None;
    let mut open_dialog: Option<crate::dialogs::Dialog> = None;
    let mut link_to_open: Option<String> = None;
    let mut cursor_info = String::new();

    // borrow split: everything below only touches pages/cache/settings
    {
        let App {
            pages, cache, settings, ..
        } = app;
        let page = &mut pages[idx];
        let page_dir = page
            .path
            .as_ref()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));

        match page.mode {
            ViewMode::Design => {
                egui::Frame::default()
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        crate::editor::show_design(
                            ui,
                            ctx,
                            &mut page.doc,
                            cache,
                            zoom,
                            &page.sel,
                            &mut out,
                            project_root.clone(),
                            page_dir.clone(),
                            &page.pending,
                        );
                    });
            }
            ViewMode::Code => {
                let mut changed = false;
                egui::Frame::default()
                    .fill(theme::palette(theme_name).editor_bg)
                    .inner_margin(egui::Margin::same(6.0))
                    .show(ui, |ui| {
                        cursor_info = crate::editor::show_code(
                            ui,
                            &mut page.code,
                            &mut changed,
                            &mut page.code_cursor,
                            settings.code_font_size,
                            settings.show_line_numbers,
                            &mut page.code_edit_mode,
                        );
                    });
                if changed {
                    page.code_dirty = true;
                    page.code_rev += 1;
                    page.dirty = true;
                }
            }
            ViewMode::Split => {
                let mut changed = false;
                ui.columns(2, |cols| {
                    egui::Frame::default()
                        .inner_margin(egui::Margin::same(10.0))
                        .show(&mut cols[0], |ui| {
                            crate::editor::show_design(
                                ui,
                                ctx,
                                &mut page.doc,
                                cache,
                                zoom,
                                &page.sel,
                                &mut out,
                                project_root.clone(),
                                page_dir.clone(),
                                &page.pending,
                            );
                        });
                    egui::Frame::default()
                        .fill(theme::palette(theme_name).editor_bg)
                        .inner_margin(egui::Margin::same(6.0))
                        .show(&mut cols[1], |ui| {
                            cursor_info = crate::editor::show_code(
                                ui,
                                &mut page.code,
                                &mut changed,
                                &mut page.code_cursor,
                                settings.code_font_size,
                                settings.show_line_numbers,
                                &mut page.code_edit_mode,
                            );
                        });
                });
                if changed {
                    page.code_dirty = true;
                    page.code_rev += 1;
                    page.dirty = true;
                }
            }
            ViewMode::Preview => {
                egui::Frame::default()
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        let doc = page.ensure_preview();
                        let mut links: Vec<String> = Vec::new();
                        crate::preview::show_preview(
                            ui,
                            ctx,
                            &doc,
                            cache,
                            zoom,
                            project_root.as_deref(),
                            page_dir.as_deref(),
                            &page.pending,
                            &mut links,
                        );
                        if let Some(link) = links.pop() {
                            link_to_open = Some(link);
                        }
                    });
            }
        }

        // process editor output (page-level mutations)
        let page = &mut pages[idx];
        if let Some(snap) = out.undo_snapshot.take() {
            page.apply_editor_snapshot(snap);
        }
        if out.doc_changed {
            page.dirty = true;
            page.doc_rev += 1;
        }
        if let Some(node) = out.select_node {
            page.sel.node = node;
            page.sel.edit = out.edit_focused;
            if out.image_clicked {
                page.sel.image_mode = true;
            } else if !out.edit_focused {
                page.sel.image_mode = false;
            }
            page.sel.list_item = out.list_item_hint.or_else(|| {
                ctx.data(|d| d.get_temp::<usize>(egui::Id::new(("list_item_sel", node))))
            });
            page.sel.cell = out.cell_hint.or_else(|| {
                ctx.data(|d| d.get_temp::<(usize, usize)>(egui::Id::new(("cell_sel", node))))
            });
            page.sel.char_range = ctx
                .data(|d| d.get_temp::<(usize, usize)>(egui::Id::new(("sel_range", node))));
        }
        if out.edit_lost {
            page.sel.edit = false;
            page.sel.char_range = None;
        }
        if let Some((i, dir)) = out.move_node {
            let j = if dir < 0 { i.saturating_sub(1) } else { i + 1 };
            if j < page.doc.nodes.len() && j != i {
                page.snapshot_doc();
                let n = page.doc.nodes.remove(i);
                page.doc.nodes.insert(j, n);
                page.mark_dirty();
                page.sel.node = j;
            }
        }
        if let Some(i) = out.delete_node {
            if i < page.doc.nodes.len() {
                page.snapshot_doc();
                page.doc.nodes.remove(i);
                page.mark_dirty();
                page.sel.node = usize::MAX;
                status_msg = Some("Element deleted".to_owned());
            }
        }
        if let Some((i, node)) = out.insert_node_after {
            if i < page.doc.nodes.len() {
                page.snapshot_doc();
                page.doc.nodes.insert(i + 1, node);
                page.mark_dirty();
                status_msg = Some("Element inserted".to_owned());
            }
        }
        if let Some(i) = out.open_image_props {
            if let Some(Node::Image(img)) = page.doc.nodes.get(i).cloned() {
                open_dialog = Some(crate::dialogs::Dialog::ImageProps {
                    node: i,
                    alt: img.alt,
                    w: img.width.unwrap_or(120) as i32,
                    h: img.height.unwrap_or(80) as i32,
                    link: img.href.unwrap_or_default(),
                });
            }
        }
        if let Some(i) = out.open_image_link {
            open_dialog = Some(crate::dialogs::Dialog::Hyperlink {
                url: String::new(),
                text: format!("image {}", i + 1),
            });
        }
        if let Some((node, r, c)) = out.open_cell_bg {
            open_dialog = Some(crate::dialogs::Dialog::CellBg {
                node,
                row: r,
                col: c,
                hex: "#FFFFCC".to_owned(),
            });
        }
        if let Some(node) = out.open_table_props {
            if let Some(Node::Table(t)) = page.doc.nodes.get(node).cloned() {
                open_dialog = Some(crate::dialogs::Dialog::TableProps {
                    node,
                    border: t.border as usize,
                    width: t.width_pct as usize,
                    bg: t.bg.unwrap_or_default(),
                    caption: t.caption.unwrap_or_default(),
                });
            }
        }

        // drag & drop from gallery / asset pane into design view
        let drop_at = ctx.data(|d| d.get_temp::<usize>(egui::Id::new("design_drop_at")));
        if let Some(at) = drop_at {
            let payload = ctx
                .data(|d| d.get_temp::<AssetPayload>(egui::Id::new("design_drop_payload")));
            if let Some(payload) = payload {
                let page = &mut pages[idx];
                match payload {
                    AssetPayload::Gallery(gi) => {
                        let gal = assets::gallery_assets();
                        if let Some(a) = gal.get(gi) {
                            let name = a.name.clone();
                            let bytes = a.bytes.to_vec();
                            let rel = format!("images/{}", name);
                            let already = project_root
                                .as_ref()
                                .map(|root| root.join(&rel).exists())
                                .unwrap_or(false);
                            if !already && !page.pending.iter().any(|(r, _)| r == &rel) {
                                page.pending.push((rel.clone(), bytes));
                            }
                            page.snapshot_doc();
                            page.doc.nodes.insert(
                                at.min(page.doc.nodes.len()),
                                Node::Image(ImageNode {
                                    src: rel,
                                    alt: name.trim_end_matches(".gif").to_owned(),
                                    width: None,
                                    height: None,
                                    href: None,
                                }),
                            );
                            page.mark_dirty();
                            status_msg = Some(format!("Dropped {}", name));
                        }
                    }
                    AssetPayload::ProjectFile(rel) => {
                        page.snapshot_doc();
                        page.doc.nodes.insert(
                            at.min(page.doc.nodes.len()),
                            Node::Image(ImageNode {
                                src: rel.clone(),
                                alt: rel.rsplit('/').next().unwrap_or(&rel).to_owned(),
                                width: None,
                                height: None,
                                href: None,
                            }),
                        );
                        page.mark_dirty();
                        status_msg = Some(format!("Dropped {}", rel));
                    }
                }
            }
            ctx.data_mut(|d| {
                d.remove::<usize>(egui::Id::new("design_drop_at"));
                d.remove::<AssetPayload>(egui::Id::new("design_drop_payload"));
            });
        }
    }

    // apply app-level side effects after the field borrows end
    if let Some(msg) = status_msg {
        app.set_status(msg);
    }
    if let Some(d) = open_dialog {
        app.dialog = Some(d);
    }
    if let Some(link) = link_to_open {
        app.handle_link(&link);
    }
    if !cursor_info.is_empty() {
        app.cursor_info = cursor_info;
    } else {
        app.cursor_info.clear();
    }
}
