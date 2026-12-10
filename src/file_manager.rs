//! Project and file management: open/save HTML, project folders, importing
//! images, folder list pane, native dialogs (rfd) with manual path fallback.

use egui::{RichText, Vec2};
use std::path::{Path, PathBuf};

use crate::app::{App, Page, ViewMode};
use crate::asset_manager::is_image_file;
use crate::html;

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_html: bool,
    pub is_img: bool,
    pub size: u64,
}

// ---------------------------------------------------------------- rfd wrappers

pub fn pick_file_open(default_dir: Option<&Path>) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new()
        .add_filter("Web pages", &["html", "htm"])
        .add_filter("All files", &["*"]);
    if let Some(d) = default_dir {
        dlg = dlg.set_directory(d);
    }
    dlg.pick_file()
}

pub fn pick_file_save(default_dir: Option<&Path>, name: &str) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new()
        .add_filter("Web pages", &["html", "htm"])
        .set_file_name(name);
    if let Some(d) = default_dir {
        dlg = dlg.set_directory(d);
    }
    dlg.save_file()
}

pub fn pick_folder(default_dir: Option<&Path>) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new();
    if let Some(d) = default_dir {
        dlg = dlg.set_directory(d);
    }
    dlg.pick_folder()
}

pub fn pick_files(default_dir: Option<&Path>) -> Option<Vec<PathBuf>> {
    let mut dlg = rfd::FileDialog::new()
        .add_filter("Images", &["gif", "png", "jpg", "jpeg", "bmp", "webp", "ico", "svg"]);
    if let Some(d) = default_dir {
        dlg = dlg.set_directory(d);
    }
    dlg.pick_files()
}

// ---------------------------------------------------------------- files listing

pub fn list_dir(root: &Path) -> Vec<FileEntry> {
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(root) {
        Ok(rd) => rd,
        Err(_) => return out,
    };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| (e.file_type().map(|t| t.is_dir()).unwrap_or(false) == false, e.file_name()));
    for e in entries {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let is_html = name.to_ascii_lowercase().ends_with(".htm")
            || name.to_ascii_lowercase().ends_with(".html");
        let is_img = is_image_file(&name);
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(FileEntry {
            name,
            path: e.path(),
            is_dir,
            is_html,
            is_img,
            size,
        });
    }
    out
}

// ---------------------------------------------------------------- page io

pub fn write_page_files(page: &Page) -> std::io::Result<()> {
    let path = page
        .path
        .as_ref()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no path"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, page.html_source())?;
    // write pending assets (embedded gallery bytes) into images/ next to the page
    let base = path.parent().unwrap_or(Path::new("."));
    for (rel, bytes) in &page.pending {
        let full = base.join(rel);
        if let Some(dir) = full.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if !full.exists() {
            std::fs::write(full, bytes)?;
        }
    }
    Ok(())
}

/// Copy imported image files into the project images/ folder; returns rel paths.
pub fn import_into_project(root: &Path, files: &[PathBuf]) -> Vec<(PathBuf, String)> {
    let img_dir = root.join("images");
    let _ = std::fs::create_dir_all(&img_dir);
    let mut out = Vec::new();
    for f in files {
        let Some(name) = f.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        let dest = img_dir.join(&name);
        if dest.exists() {
            // avoid overwrites: prefix with import timestamp
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let stem = Path::new(&name)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or("image".to_owned());
            let ext = Path::new(&name)
                .extension()
                .map(|s| format!(".{}", s.to_string_lossy()))
                .unwrap_or_default();
            let alt = img_dir.join(format!("{}_import{}{}", stem, stamp, ext));
            if std::fs::copy(f, &alt).is_ok() {
                out.push((alt, format!("images/{}_import{}{}", stem, stamp, ext)));
            }
        } else if std::fs::copy(f, &dest).is_ok() {
            out.push((dest, format!("images/{}", name)));
        }
    }
    out
}

/// Copy embedded gallery bytes into the project images dir; returns rel path.
pub fn copy_bytes_into_project(root: &Path, name: &str, bytes: &[u8], subdir: &str) -> Option<String> {
    let dir = root.join("images").join(subdir);
    std::fs::create_dir_all(&dir).ok()?;
    let dest = dir.join(name);
    if !dest.exists() {
        std::fs::write(&dest, bytes).ok()?;
    }
    if subdir.is_empty() {
        Some(format!("images/{}", name))
    } else {
        Some(format!("images/{}/{}", subdir, name))
    }
}

// ---------------------------------------------------------------- project pane

pub fn folder_list_pane(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut App) {
    let p = crate::theme::palette(app.theme());
    ui.horizontal(|ui| {
        ui.add(egui::Image::new(egui::load::SizedTexture::new(
            crate::toolbar::tex_id(app, "folder").unwrap_or(egui::TextureId::Managed(0)),
            Vec2::splat(14.0),
        )));
        ui.label("Folder List");
    });
    ui.separator();

    let Some(root) = app.project_root.clone() else {
        ui.vertical_centered(|ui| {
            ui.add_space(10.0);
            ui.weak("No project open");
            if ui.button("Open Folder...").clicked() {
                app.open_project_dialog();
            }
            if ui.button("New Project...").clicked() {
                app.open_new_project_dialog();
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Recent projects:").small());
            for proj in app.settings.recent_projects.clone() {
                let name = Path::new(&proj)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or(proj.clone());
                if ui
                    .small_button(name)
                    .on_hover_text(&proj)
                    .clicked()
                {
                    let path = PathBuf::from(&proj);
                    app.open_project(&path);
                }
            }
        });
        return;
    };

    let label = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string());
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(egui::Image::new(egui::load::SizedTexture::new(
                    crate::toolbar::tex_id(app, "refresh").unwrap_or(egui::TextureId::Managed(0)),
                    Vec2::splat(14.0),
                )))
                .on_hover_text("Refresh")
                .clicked()
            {
                app.cache.clear();
            }
        });
    });
    if ui
        .small_button("New Page...")
        .on_hover_text("Create a new page in this project")
        .clicked()
    {
        app.new_page_dialog();
    }
    ui.separator();

    egui::ScrollArea::vertical()
        .id_source("folder_list")
        .show(ui, |ui| {
            let entries = list_dir(&root);
            let mut open_html: Option<PathBuf> = None;
            let mut open_folder: Option<PathBuf> = None;
            for e in &entries {
                let icon = if e.is_dir {
                    "folder"
                } else if e.is_img {
                    "image"
                } else if e.is_html {
                    "page"
                } else {
                    "page"
                };
                ui.horizontal(|ui| {
                    if let Some(id) = crate::toolbar::tex_id(app, icon) {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(id, Vec2::splat(14.0))));
                    }
                    let hover = if e.is_dir {
                        format!("{} (folder)", e.path.display())
                    } else {
                        format!("{} ({})", e.path.display(), format_size(e.size))
                    };
                    let resp = ui.selectable_label(false, &e.name).on_hover_text(hover);
                    if resp.clicked() {
                        if e.is_dir {
                            open_folder = Some(e.path.clone());
                        } else if e.is_html {
                            open_html = Some(e.path.clone());
                        }
                    }
                    resp.context_menu(|ui| {
                        if e.is_html && ui.button("Open").clicked() {
                            open_html = Some(e.path.clone());
                            ui.close_menu();
                        }
                        if ui.button("Rename...").clicked() {
                            app.project_rename_dialog(&e.path);
                            ui.close_menu();
                        }
                        if ui.button("Delete...").clicked() {
                            app.project_delete_confirm(&e.path);
                            ui.close_menu();
                        }
                        if ui.button("Open in system file manager").clicked() {
                            app.open_in_file_manager(&root);
                            ui.close_menu();
                        }
                    });
                });
            }
            if let Some(p) = open_html {
                app.open_html_path(&p);
            }
            if let Some(p) = open_folder {
                app.set_status(format!("Folder: {}", p.display()));
            }
        });

    // pages currently open
    ui.separator();
    ui.label(RichText::new("Open pages:").small());
    let titles: Vec<String> = app.pages.iter().map(|p| p.tab_title()).collect();
    for (i, t) in titles.iter().enumerate() {
        let active = i == app.active;
        if ui.selectable_label(active, t).clicked() {
            app.activate_page(i);
        }
    }
    ui.add_space(4.0);
    ui.weak(format!("Site: {}", root.display()));
    let _ = ctx;
    let _ = p;
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

// ---------------------------------------------------------------- templates

pub fn template_doc(template: usize, page_name: &str) -> (crate::document::Document, Vec<(String, Vec<u8>)>) {
    use crate::assets::gallery_assets;
    use crate::document::*;

    let gal = gallery_assets();
    let find = |name: &str| -> Option<(String, &'static [u8])> {
        gal.iter()
            .find(|a| a.name == name)
            .map(|a| (a.name.clone(), a.bytes))
    };
    let mut pending: Vec<(String, Vec<u8>)> = Vec::new();
    let img = |pending: &mut Vec<(String, Vec<u8>)>, name: &str| -> Option<String> {
        find(name).map(|(n, bytes)| {
            if !pending.iter().any(|(r, _)| r.ends_with(&n)) {
                pending.push((format!("images/{}", n), bytes.to_vec()));
            }
            format!("images/{}", n)
        })
    };

    let mut doc = Document::blank();
    doc.title = match template {
        1 => "Welcome to My Home Page".to_owned(),
        2 => "My Favorite Links".to_owned(),
        3 => "About Me".to_owned(),
        4 => "Guestbook".to_owned(),
        _ => "New Page".to_owned(),
    };
    let welcome = img(&mut pending, "welcome_rainbow.gif");
    let email = img(&mut pending, "email_me_wobble.gif");
    let gb_sign = img(&mut pending, "gb_sign_sparkle.gif");
    let bv = img(&mut pending, "bv_any_browser.gif");

    match template {
        1 => {
            doc.nodes.push(Node::Block(Block::heading(
                1,
                vec![Run {
                    text: "Welcome to My Home Page!".to_owned(),
                    color: Some("#CC0000".to_owned()),
                    ..Run::plain("")
                }],
            )));
            if let Some(src) = &welcome {
                doc.nodes.push(Node::Image(ImageNode {
                    src: src.clone(),
                    alt: "welcome".to_owned(),
                    width: None,
                    height: None,
                    href: None,
                }));
            }
            doc.nodes.push(Node::Block(Block {
                kind: BlockKind::Paragraph,
                align: Align::Center,
                runs: vec![
                    Run::plain("Hi! You have found my little corner of the web. "),
                    Run {
                        text: "This page is under construction".to_owned(),
                        italic: true,
                        ..Run::plain("")
                    },
                    Run::plain(" - check back soon!"),
                ],
            }));
            doc.nodes.push(Node::Rule);
            doc.nodes.push(Node::Block(Block::heading(2, vec![Run::plain("What you will find here")])));
            doc.nodes.push(Node::List {
                ordered: true,
                items: vec![
                    vec![Run {
                        text: "About me".to_owned(),
                        underline: true,
                        link: Some("about.html".to_owned()),
                        ..Run::plain("")
                    }],
                    vec![Run {
                        text: "My favorite links".to_owned(),
                        underline: true,
                        link: Some("links.html".to_owned()),
                        ..Run::plain("")
                    }],
                    vec![Run {
                        text: "Sign my guestbook".to_owned(),
                        underline: true,
                        link: Some("guestbook.html".to_owned()),
                        ..Run::plain("")
                    }],
                ],
            });
            doc.nodes.push(Node::Block(Block {
                kind: BlockKind::Marquee(5),
                align: Align::Left,
                runs: vec![Run::plain("*** Thanks for visiting! Come back soon! ***")],
            }));
            doc.nodes.push(Node::Counter("000042".to_owned()));
            doc.bg_color = Some("#FFFFFF".to_owned());
        }
        2 => {
            doc.nodes.push(Node::Block(Block::heading(1, vec![Run::plain("My Favorite Links")])));
            doc.nodes.push(Node::Block(Block::paragraph(vec![Run::plain(
                "Here are some of the coolest places on the web:",
            )])));
            doc.nodes.push(Node::List {
                ordered: false,
                items: vec![
                    vec![Run {
                        text: "GifCities - The GeoCities Animated GIF Search Engine".to_owned(),
                        underline: true,
                        link: Some("https://gifcities.org/".to_owned()),
                        ..Run::plain("")
                    }],
                    vec![Run {
                        text: "The Internet Archive".to_owned(),
                        underline: true,
                        link: Some("https://archive.org/".to_owned()),
                        ..Run::plain("")
                    }],
                    vec![Run {
                        text: "Wikipedia".to_owned(),
                        underline: true,
                        link: Some("https://en.wikipedia.org/".to_owned()),
                        ..Run::plain("")
                    }],
                ],
            });
            if let Some(src) = &bv {
                doc.nodes.push(Node::Image(ImageNode {
                    src: src.clone(),
                    alt: "Best viewed with any browser".to_owned(),
                    width: Some(88),
                    height: Some(31),
                    href: None,
                }));
            }
        }
        3 => {
            doc.nodes.push(Node::Block(Block::heading(1, vec![Run::plain("About Me")])));
            doc.nodes.push(Node::Block(Block::paragraph(vec![Run::plain(
                "Hi, welcome to my page! I made this website with FrontPage 2003 Reborn, a native Rust editor for classic web design.",
            )])));
            doc.nodes.push(Node::List {
                ordered: false,
                items: vec![
                    vec![Run::plain("Name: A Webmaster")],
                    vec![Run::plain("Hobbies: HTML, GIF collecting, 56k modems")],
                    vec![Run::plain("Favorite browser: all of them (any browser is the best browser)")],
                ],
            });
            if let Some(src) = &email {
                doc.nodes.push(Node::Image(ImageNode {
                    src: src.clone(),
                    alt: "Email me".to_owned(),
                    width: Some(110),
                    height: Some(40),
                    href: Some("mailto:webmaster@example.com".to_owned()),
                }));
            }
        }
        4 => {
            doc.nodes.push(Node::Block(Block::heading(1, vec![Run::plain("My Guestbook")])));
            if let Some(src) = &gb_sign {
                doc.nodes.push(Node::Image(ImageNode {
                    src: src.clone(),
                    alt: "Sign my guestbook".to_owned(),
                    width: None,
                    height: None,
                    href: None,
                }));
            }
            doc.nodes.push(Node::Block(Block::paragraph(vec![Run::plain(
                "Thanks for visiting! Leave a message so I know you stopped by:",
            )])));
            doc.nodes.push(Node::Table(TableNode {
                rows: vec![
                    TableRow {
                        cells: vec![
                            TableCell { runs: vec![Run { text: "Name".to_owned(), bold: true, ..Run::plain("") }], bg: Some("#CCCCFF".to_owned()), align: Align::Left },
                            TableCell { runs: vec![Run { text: "Message".to_owned(), bold: true, ..Run::plain("") }], bg: Some("#CCCCFF".to_owned()), align: Align::Left },
                        ],
                    },
                    TableRow {
                        cells: vec![
                            TableCell { runs: vec![Run::plain("WebSurfer99")], bg: None, align: Align::Left },
                            TableCell { runs: vec![Run::plain("Cool page! Greetings from the 56k brigade.")], bg: None, align: Align::Left },
                        ],
                    },
                    TableRow {
                        cells: vec![
                            TableCell { runs: vec![Run::plain("")], bg: None, align: Align::Left },
                            TableCell { runs: vec![Run::plain("")], bg: None, align: Align::Left },
                        ],
                    },
                ],
                border: 1,
                width_pct: 80,
                bg: None,
                caption: Some("Guestbook entries".to_owned()),
            }));
            if let Some(src) = &email {
                doc.nodes.push(Node::Image(ImageNode {
                    src: src.clone(),
                    alt: "Email me".to_owned(),
                    width: Some(110),
                    height: Some(40),
                    href: Some("mailto:webmaster@example.com".to_owned()),
                }));
            }
        }
        _ => {}
    }
    let _ = page_name;
    (doc, pending)
}

// ---------------------------------------------------------------- project creation

pub fn create_project_site(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(root.join("images"))?;
    let mut created = Vec::new();
    for (name, template) in [
        ("index.html", 1usize),
        ("about.html", 3),
        ("links.html", 2),
        ("guestbook.html", 4),
    ] {
        let (doc, pending) = template_doc(template, name);
        let path = root.join(name);
        std::fs::write(&path, html::render(&doc))?;
        for (rel, bytes) in &pending {
            let full = root.join(rel);
            if let Some(dir) = full.parent() {
                std::fs::create_dir_all(dir)?;
            }
            if !full.exists() {
                std::fs::write(full, bytes)?;
            }
        }
        created.push(path);
    }
    Ok(created)
}

// ---------------------------------------------------------------- misc helpers

pub fn open_in_file_manager(root: &Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(root).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(root).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(root).spawn();
}



/// Read an HTML file into a page (called by App::open_html_path).
pub fn load_page_from_disk(path: &Path) -> std::io::Result<Page> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let doc = html::parse(&text);
    let mut page = Page::from_doc(doc);
    page.path = Some(path.to_path_buf());
    page.dirty = false;
    page.mode = ViewMode::Design;
    Ok(page)
}
