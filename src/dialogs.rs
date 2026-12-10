//! All classic dialog boxes: New Page, Hyperlink, Insert Image/Table,
//! Page Properties, Find/Replace, Options, Spelling, About, Help, and more.

use egui::{Color32, RichText, Vec2};

use crate::app::{App, ConfirmAction, PathPurpose};
use crate::theme;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum ColorTarget {
    Text,
    Highlight,
    PageBg,
    PageText,
    PageLink,
    PageVLink,
    TableBg(usize),
    CellBg(usize, usize, usize),
}

#[derive(Clone, Debug)]
pub struct SpellWord {
    pub word: String,
    pub count: usize,
    pub suggestions: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Dialog {
    NewPage {
        name: String,
        template: usize,
    },
    NewProject {
        name: String,
    },
    Hyperlink {
        url: String,
        text: String,
    },
    InsertImage {
        path: String,
        alt: String,
        w: String,
        h: String,
    },
    InsertTable {
        rows: usize,
        cols: usize,
        border: usize,
        width: usize,
        bg: String,
        caption: String,
    },
    PageProperties {
        title: String,
        bg: String,
        text: String,
        link: String,
        vlink: String,
        bgimg: String,
    },
    ColorPicker {
        title: String,
        hex: String,
        target: ColorTarget,
    },
    Find {
        query: String,
        case: bool,
    },
    Replace {
        query: String,
        replacement: String,
        case: bool,
    },
    Options {
        theme_idx: usize,
        code_size: f32,
        line_numbers: bool,
        autosave: bool,
    },
    Spell {
        words: Vec<SpellWord>,
    },
    About,
    Help,
    InputPath {
        title: String,
        value: String,
        purpose: PathPurpose,
    },
    Confirm {
        message: String,
        action: ConfirmAction,
    },
    Marquee {
        text: String,
        speed: u32,
    },
    Counter {
        digits: String,
    },
    CellBg {
        node: usize,
        row: usize,
        col: usize,
        hex: String,
    },
    TableProps {
        node: usize,
        border: usize,
        width: usize,
        bg: String,
        caption: String,
    },
    ImageProps {
        node: usize,
        alt: String,
        w: i32,
        h: i32,
        link: String,
    },
}

impl Dialog {
    pub fn title(&self) -> &'static str {
        match self {
            Dialog::NewPage { .. } => "New Page",
            Dialog::NewProject { .. } => "New Project",
            Dialog::Hyperlink { .. } => "Insert Hyperlink",
            Dialog::InsertImage { .. } => "Insert Image",
            Dialog::InsertTable { .. } => "Insert Table",
            Dialog::PageProperties { .. } => "Page Properties",
            Dialog::ColorPicker { title, .. } => match title.as_str() {
                "Text Color" => "Text Color",
                "Highlight Color" => "Highlight Color",
                _ => "Color",
            },
            Dialog::Find { .. } => "Find",
            Dialog::Replace { .. } => "Find and Replace",
            Dialog::Options { .. } => "Options",
            Dialog::Spell { .. } => "Spelling",
            Dialog::About => "About FrontPage 2003 Reborn",
            Dialog::Help => "Help Topics",
            Dialog::InputPath { title, .. } => match title.as_str() {
                "Open File" => "Open File",
                "Save As" => "Save As",
                "Open Project" => "Open Project",
                "Import Images" => "Import Images",
                "Rename" => "Rename",
                _ => "Path",
            },
            Dialog::Confirm { .. } => "Confirm",
            Dialog::Marquee { .. } => "Insert Marquee",
            Dialog::Counter { .. } => "Insert Visitor Counter",
            Dialog::CellBg { .. } => "Cell Background",
            Dialog::TableProps { .. } => "Table Properties",
            Dialog::ImageProps { .. } => "Image Properties",
        }
    }

    pub fn width(&self) -> f32 {
        match self {
            Dialog::About | Dialog::Help => 520.0,
            Dialog::Spell { .. } => 480.0,
            Dialog::InsertTable { .. } | Dialog::PageProperties { .. } => 420.0,
            _ => 380.0,
        }
    }
}

fn hex_row(ui: &mut egui::Ui, hex: &mut String) {
    ui.horizontal(|ui| {
        ui.label("Hex (#RRGGBB):");
        ui.add(egui::TextEdit::singleline(hex).desired_width(90.0));
        if let Some(c) = theme::hex_to_color32(hex) {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, c);
            ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, Color32::GRAY));
        }
    });
}

fn swatches(ui: &mut egui::Ui, hex: &mut String) {
    ui.label("Web-safe palette:");
    egui::Grid::new("swatches")
        .num_columns(12)
        .spacing([3.0, 3.0])
        .show(ui, |ui| {
            for (_, h) in theme::WEB_COLORS {
                let c = theme::hex_to_color32(h).unwrap();
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::click());
                ui.painter().rect_filled(rect, 2.0, c);
                ui.painter()
                    .rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, Color32::GRAY));
                if resp.clicked() {
                    *hex = h.to_owned();
                }
            }
            ui.end_row();
        });
}

fn ok_cancel(ui: &mut egui::Ui, ok_label: &str) -> (bool, bool) {
    let mut ok = false;
    let mut cancel = false;
    ui.add_space(6.0);
    ui.separator();
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui
            .add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 24.0)))
            .clicked()
        {
            cancel = true;
        }
        if ui
            .add(egui::Button::new(ok_label).min_size(Vec2::new(80.0, 24.0)))
            .clicked()
        {
            ok = true;
        }
    });
    (ok, cancel)
}

/// Draw the currently open dialog. Returns nothing; actions go straight to app.
pub fn show(ctx: &egui::Context, app: &mut App) {
    let Some(mut dialog) = app.dialog.take() else {
        return;
    };
    let mut open = true;
    let width = dialog.width();
    // center the dialog over the window (like a classic modal)
    let scr = ctx.screen_rect();
    let pos = egui::pos2(scr.center().x - width * 0.5, (scr.height() * 0.22).max(40.0));
    egui::Window::new(RichText::new(dialog.title()).strong())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(width)
        .default_pos(pos)
        .show(ctx, |ui| draw(ui, app, &mut dialog));
    // Escape closes/cancels the dialog
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if open && !esc {
        app.dialog = Some(dialog);
    }
}

fn draw(ui: &mut egui::Ui, app: &mut App, dialog: &mut Dialog) {
    match dialog {
        Dialog::NewPage { name, template } => {
            ui.label("Page name:");
            ui.add(
                egui::TextEdit::singleline(name)
                    .desired_width(220.0)
                    .hint_text("new_page_1.htm"),
            );
            ui.add_space(6.0);
            ui.label("Choose a template:");
            let templates = [
                ("Blank page", "Just an empty page"),
                ("Classic Home Page", "Welcome GIF, headings, links table, counter"),
                ("Favorite Links", "Numbered list of cool links"),
                ("About Me", "All about you with email button"),
                ("Guestbook", "Signature table with email button"),
            ];
            for (i, (title, desc)) in templates.iter().enumerate() {
                if ui
                    .radio_value(template, i, title.to_string())
                    .clicked()
                {
                    // nothing extra
                }
                ui.weak(RichText::new(format!("   {}", desc)).small());
            }
            if ok_cancel(ui, "Create").0 {
                app.create_page(name.clone(), *template);
            }
        }
        Dialog::NewProject { name } => {
            ui.label("Project folder name (created inside the chosen directory):");
            ui.add(egui::TextEdit::singleline(name).desired_width(220.0));
            ui.weak("The project will contain index.html, about.html, links.html, guestbook.html and an images folder.");
            if ok_cancel(ui, "Create Project").0 {
                app.create_project(name.clone());
            }
        }
        Dialog::Hyperlink { url, text } => {
            ui.label("URL (or a page name like about.html):");
            ui.add(egui::TextEdit::singleline(url).desired_width(320.0));
            ui.add_space(4.0);
            ui.label("Text to display (used when inserting a new link):");
            ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
            ui.weak("With text selected in Design view, OK applies the link to that text.");
            if ok_cancel(ui, "OK").0 {
                app.apply_hyperlink(url.clone(), text.clone());
            }
        }
        Dialog::InsertImage { path, alt, w, h } => {
            ui.label("Image path (file on disk, e.g. images/welcome.gif):");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(path).desired_width(250.0));
                if ui.button("Browse...").clicked() {
                    app.pick_image_for_dialog();
                }
            });
            ui.add_space(4.0);
            ui.label("Alternate text:");
            ui.add(egui::TextEdit::singleline(alt).desired_width(320.0));
            ui.horizontal(|ui| {
                ui.label("Width:");
                ui.add(egui::TextEdit::singleline(w).desired_width(50.0));
                ui.label("Height:");
                ui.add(egui::TextEdit::singleline(h).desired_width(50.0));
                ui.weak("(blank = natural size)");
            });
            if ok_cancel(ui, "Insert").0 {
                app.apply_insert_image(path.clone(), alt.clone(), w.clone(), h.clone());
            }
        }
        Dialog::InsertTable { rows, cols, border, width, bg, caption } => {
            egui::Grid::new("tbl_fields").num_columns(2).show(ui, |ui| {
                ui.label("Rows:");
                ui.add(egui::DragValue::new(rows).clamp_range(1..=50));
                ui.end_row();
                ui.label("Columns:");
                ui.add(egui::DragValue::new(cols).clamp_range(1..=20));
                ui.end_row();
                ui.label("Border width:");
                ui.add(egui::DragValue::new(border).clamp_range(0..=10));
                ui.end_row();
                ui.label("Width (% of page):");
                ui.add(egui::DragValue::new(width).clamp_range(10..=100));
                ui.end_row();
            });
            hex_row(ui, bg);
            ui.label("Caption (optional):");
            ui.add(egui::TextEdit::singleline(caption).desired_width(320.0));
            if ok_cancel(ui, "Insert").0 {
                app.apply_insert_table(*rows, *cols, *border, *width, bg.clone(), caption.clone());
            }
        }
        Dialog::PageProperties { title, bg, text, link, vlink, bgimg } => {
            ui.label("Page title:");
            ui.add(egui::TextEdit::singleline(title).desired_width(320.0));
            ui.add_space(6.0);
            ui.label("Background color:");
            hex_row(ui, bg);
            swatches(ui, bg);
            ui.label("Text color:");
            hex_row(ui, text);
            ui.label("Hyperlink color:");
            hex_row(ui, link);
            ui.label("Visited link color:");
            hex_row(ui, vlink);
            ui.label("Background image (relative path):");
            ui.add(egui::TextEdit::singleline(bgimg).desired_width(320.0));
            if ok_cancel(ui, "OK").0 {
                app.apply_page_properties(
                    title.clone(),
                    bg.clone(),
                    text.clone(),
                    link.clone(),
                    vlink.clone(),
                    bgimg.clone(),
                );
            }
        }
        Dialog::ColorPicker { title, hex, target } => {
            ui.label(title.clone());
            hex_row(ui, hex);
            swatches(ui, hex);
            if ok_cancel(ui, "Apply").0 {
                app.apply_color(hex.clone(), target.clone());
            }
        }
        Dialog::Find { query, case } => {
            ui.label("Find what:");
            ui.add(egui::TextEdit::singleline(query).desired_width(300.0));
            ui.checkbox(case, "Match case");
            ui.add_space(4.0);
            ui.weak("Searches Code view when active, otherwise the whole page.");
            ui.horizontal(|ui| {
                if ui.button("Find Next").clicked() {
                    app.find_next(query.clone(), *case);
                }
                if ui.button("Close").clicked() {
                    app.dialog = None;
                }
            });
        }
        Dialog::Replace { query, replacement, case } => {
            ui.label("Find what:");
            ui.add(egui::TextEdit::singleline(query).desired_width(300.0));
            ui.label("Replace with:");
            ui.add(egui::TextEdit::singleline(replacement).desired_width(300.0));
            ui.checkbox(case, "Match case");
            ui.horizontal(|ui| {
                if ui.button("Find Next").clicked() {
                    app.find_next(query.clone(), *case);
                }
                if ui.button("Replace").clicked() {
                    app.replace_one(query.clone(), replacement.clone(), *case);
                }
                if ui.button("Replace All").clicked() {
                    app.replace_all(query.clone(), replacement.clone(), *case);
                }
            });
        }
        Dialog::Options { theme_idx, code_size, line_numbers, autosave } => {
            ui.label("Theme:");
            ui.horizontal(|ui| {
                for (i, (name, _t)) in theme::XpTheme::ALL.iter().enumerate() {
                    ui.radio_value(theme_idx, i, name.to_string());
                }
            });
            ui.add_space(4.0);
            ui.add(egui::Slider::new(code_size, 10.0..=20.0).text("Code font size"));
            ui.checkbox(line_numbers, "Show line numbers in Code view");
            ui.checkbox(autosave, "Auto-save every 30 seconds (when a path is known)");
            ui.add_space(6.0);
            if ok_cancel(ui, "OK").0 {
                app.apply_options(*theme_idx, *code_size, *line_numbers, *autosave);
            }
        }
        Dialog::Spell { words } => {
            if words.is_empty() {
                ui.label("No suspicious words found. Spelling looks fine!");
                if ui.button("Close").clicked() {
                    app.dialog = None;
                }
            } else {
                ui.label(format!(
                    "{} word(s) not in the built-in dictionary:",
                    words.len()
                ));
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    let mut ignore_idx: Option<usize> = None;
                    let mut add_idx: Option<usize> = None;
                    for (i, w) in words.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&w.word).strong());
                            ui.weak(format!("x{}", w.count));
                            if !w.suggestions.is_empty() {
                                ui.weak(format!(
                                    "suggestions: {}",
                                    w.suggestions.join(", ")
                                ));
                            }
                            if ui.small_button("Ignore").clicked() {
                                ignore_idx = Some(i);
                            }
                            if ui.small_button("Add to dictionary").clicked() {
                                add_idx = Some(i);
                            }
                        });
                    }
                    if let Some(i) = ignore_idx {
                        app.spell_ignore(i);
                    }
                    if let Some(i) = add_idx {
                        app.spell_add(i);
                    }
                });
                if ui.button("Close").clicked() {
                    app.dialog = None;
                }
            }
        }
        Dialog::About => {
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("FrontPage 2003 Reborn").heading().strong());
                ui.label("Version 1.1.0");
                ui.add_space(6.0);
                ui.label("A complete native Rust website editor inspired by");
                ui.label("Microsoft FrontPage 2003 on Windows XP.");
                ui.add_space(6.0);
                ui.weak("Built with egui, eframe, syntect, image, gif and rfd.");
                ui.weak("Not affiliated with or endorsed by Microsoft.");
                ui.weak("All gallery assets are original artwork.");
                ui.add_space(8.0);
                if ui.button("OK").clicked() {
                    app.dialog = None;
                }
            });
        }
        Dialog::Help => {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                ui.label(RichText::new("Quick start").strong());
                ui.weak("- Design view: click a paragraph to edit it. Double-click enters edit mode.");
                ui.weak("- Select text in Design view, then use the toolbar to format it.");
                ui.weak("- Drag GIFs from the gallery (right pane) into the page.");
                ui.weak("- Code view: click Edit to type HTML directly; changes sync back.");
                ui.weak("- Preview renders the real HTML source.");
                ui.add_space(8.0);
                ui.label(RichText::new("Keyboard shortcuts").strong());
                for (k, d) in [
                    ("Ctrl+N", "New page"),
                    ("Ctrl+O", "Open file"),
                    ("Ctrl+S", "Save"),
                    ("Ctrl+Shift+S", "Save as"),
                    ("Ctrl+Z", "Undo"),
                    ("Ctrl+Y", "Redo"),
                    ("Ctrl+F", "Find"),
                    ("Ctrl+H", "Replace"),
                    ("Ctrl+B / I / U", "Bold / Italic / Underline"),
                    ("Ctrl+K", "Insert hyperlink"),
                ] {
                    ui.label(format!("{}  -  {}", k, d));
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Projects").strong());
                ui.weak("A project is a folder containing .htm/.html pages and an images/ folder.");
                ui.weak("Saving a page writes real HTML5 plus any embedded gallery assets it uses.");
                ui.weak("Imported GIFs land in images/gallery-imports so pages stay portable.");
                ui.add_space(6.0);
                if ui.button("Close").clicked() {
                    app.dialog = None;
                }
            });
        }
        Dialog::InputPath { title: _, value, purpose } => {
            ui.label("Full path:");
            ui.add(egui::TextEdit::singleline(value).desired_width(360.0));
            ui.weak("(type the absolute path and press OK)");
            let purpose = purpose.clone();
            if ok_cancel(ui, "OK").0 {
                app.apply_input_path(value.clone(), purpose);
            }
        }
        Dialog::Confirm { message, action } => {
            ui.label(RichText::new(message.clone()).strong());
            ui.add_space(8.0);
            let action = action.clone();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match action {
                    ConfirmAction::ClosePage(_) => {
                        if ui
                            .add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 24.0)))
                            .clicked()
                        {
                            app.dialog = None;
                        }
                        if ui
                            .add(
                                egui::Button::new("Don't Save")
                                    .min_size(Vec2::new(80.0, 24.0)),
                            )
                            .clicked()
                        {
                            app.confirm_close(false, &action);
                        }
                        if ui
                            .add(
                                egui::Button::new("Save").min_size(Vec2::new(80.0, 24.0)),
                            )
                            .clicked()
                        {
                            app.confirm_close(true, &action);
                        }
                    }
                    ConfirmAction::Exit => {
                        if ui
                            .add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 24.0)))
                            .clicked()
                        {
                            app.dialog = None;
                        }
                        if ui
                            .add(
                                egui::Button::new("Exit without saving")
                                    .min_size(Vec2::new(120.0, 24.0)),
                            )
                            .clicked()
                        {
                            app.confirm_exit(false);
                        }
                        if ui
                            .add(
                                egui::Button::new("Save All & Exit")
                                    .min_size(Vec2::new(110.0, 24.0)),
                            )
                            .clicked()
                        {
                            app.confirm_exit(true);
                        }
                    }
                    _ => {
                        if ui
                            .add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 24.0)))
                            .clicked()
                        {
                            app.dialog = None;
                        }
                        if ui
                            .add(
                                egui::Button::new("Yes, delete it")
                                    .min_size(Vec2::new(100.0, 24.0)),
                            )
                            .clicked()
                        {
                            app.confirm_delete(&action);
                        }
                    }
                }
            });
        }
        Dialog::Marquee { text, speed } => {
            ui.label("Marquee text:");
            ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
            ui.add(egui::Slider::new(speed, 1..=20).text("Scroll speed"));
            ui.weak("<marquee> is nostalgic and still works in every major browser.");
            if ok_cancel(ui, "Insert").0 {
                app.apply_insert_marquee(text.clone(), *speed);
            }
        }
        Dialog::Counter { digits } => {
            ui.label("Counter digits:");
            ui.add(egui::TextEdit::singleline(digits).desired_width(160.0));
            ui.horizontal(|ui| {
                if ui.button("Random 6 digits").clicked() {
                    *digits = format!("{:06}", (std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.subsec_millis() as usize + d.as_secs() as usize)
                        .unwrap_or(42))
                        % 1_000_000);
                }
                if ui.button("Clear").clicked() {
                    digits.clear();
                }
            });
            ui.weak("Exports as a green LED-style box; it is static HTML.");
            if ok_cancel(ui, "Insert").0 {
                app.apply_insert_counter(digits.clone());
            }
        }
        Dialog::CellBg { node, row, col, hex } => {
            ui.label(format!("Background for cell {},{}", *row + 1, *col + 1));
            hex_row(ui, hex);
            swatches(ui, hex);
            if ok_cancel(ui, "Apply").0 {
                app.apply_cell_bg(*node, *row, *col, hex.clone());
            }
        }
        Dialog::TableProps { node, border, width, bg, caption } => {
            egui::Grid::new("tblprops").num_columns(2).show(ui, |ui| {
                ui.label("Border width:");
                ui.add(egui::DragValue::new(border).clamp_range(0..=10));
                ui.end_row();
                ui.label("Width (% of page):");
                ui.add(egui::DragValue::new(width).clamp_range(10..=100));
                ui.end_row();
            });
            hex_row(ui, bg);
            ui.label("Caption:");
            ui.add(egui::TextEdit::singleline(caption).desired_width(300.0));
            let node = *node;
            if ok_cancel(ui, "OK").0 {
                app.apply_table_props(node, *border, *width, bg.clone(), caption.clone());
            }
        }
        Dialog::ImageProps { node, alt, w, h, link } => {
            ui.label("Alternate text:");
            ui.add(egui::TextEdit::singleline(alt).desired_width(300.0));
            ui.horizontal(|ui| {
                ui.label("Width:");
                ui.add(egui::DragValue::new(w).clamp_range(1..=4000));
                ui.label("Height:");
                ui.add(egui::DragValue::new(h).clamp_range(1..=4000));
            });
            ui.label("Hyperlink (optional):");
            ui.add(egui::TextEdit::singleline(link).desired_width(300.0));
            let node = *node;
            if ok_cancel(ui, "OK").0 {
                app.apply_image_props(node, alt.clone(), *w, *h, link.clone());
            }
        }
    }
}
