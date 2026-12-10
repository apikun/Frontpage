//! Classic FrontPage-style menu bar and toolbars.

use egui::load::SizedTexture;
use egui::{Button, Image, RichText, Vec2};

use crate::app::{App, ViewMode};
use crate::document::{Align, FmtCmd};

#[allow(dead_code)]
pub fn tex<'t>(app: &'t App, name: &str) -> Option<&'t egui::TextureHandle> {
    app.icons.get(name)
}

pub fn tex_id(app: &App, name: &str) -> Option<egui::TextureId> {
    app.icons.get(name).map(|t| t.id())
}

fn icon_image(app: &App, name: &str, size: f32) -> Option<Image<'static>> {
    tex_id(app, name).map(|id| Image::new(SizedTexture::new(id, Vec2::splat(size))))
}

fn btn_with_icon(app: &App, name: &str, label: &str) -> Button<'static> {
    match icon_image(app, name, 14.0) {
        Some(img) => Button::image_and_text(img, label),
        None => Button::new(label),
    }
}

fn icon_button(ui: &mut egui::Ui, app: &App, name: &str, tip: &str) -> egui::Response {
    let r = match icon_image(app, name, 16.0) {
        Some(img) => ui.add(Button::image(img)),
        None => ui.add(Button::new(" ")),
    };
    r.on_hover_text(tip.replace('\n', " - "))
}

fn icon_button_enabled(
    ui: &mut egui::Ui,
    app: &App,
    name: &str,
    tip: &str,
    enabled: bool,
) -> egui::Response {
    let r = match icon_image(app, name, 16.0) {
        Some(img) => ui.add_enabled(enabled, Button::image(img)),
        None => ui.add_enabled(enabled, Button::new(" ")),
    };
    r.on_hover_text(tip.replace('\n', " - "))
        .on_disabled_hover_text(tip.replace('\n', " - "))
}


fn icon_text_button(ui: &mut egui::Ui, app: &App, name: &str, label: &str, tip: &str) -> egui::Response {
    let btn = match icon_image(app, name, 14.0) {
        Some(img) => Button::image_and_text(img, label),
        None => Button::new(label),
    };
    ui.add(btn).on_hover_text(tip)
}

// =============================================================== MENU BAR

pub fn menu_bar(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::top("menu_bar_panel")
        .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(6.0, 2.0)))
        .show(ctx, |ui| {
            let p = crate::theme::palette(app.theme());
            crate::theme::paint_vgradient(ui.painter(), ui.max_rect(), p.chrome_top, p.chrome_bottom);
            egui::menu::bar(ui, |ui| {
                file_menu(ui, app);
                edit_menu(ui, app);
                view_menu(ui, app);
                insert_menu(ui, app);
                format_menu(ui, app);
                tools_menu(ui, app);
                table_menu(ui, app);
                window_menu(ui, app);
                help_menu(ui, app);
            });
        });
}

fn file_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("File", |ui| {
        if ui.add(Button::new("New Page...").shortcut_text("Ctrl+N")).clicked() {
            app.new_page_dialog();
            ui.close_menu();
        }
        if ui.button("New Project...").clicked() {
            app.open_new_project_dialog();
            ui.close_menu();
        }
        ui.separator();
        if ui.add(Button::new("Open File...").shortcut_text("Ctrl+O")).clicked() {
            app.open_file_dialog();
            ui.close_menu();
        }
        if ui.button("Open Project Folder...").clicked() {
            app.open_project_dialog();
            ui.close_menu();
        }
        ui.menu_button("Open Recent", |ui| {
            let recents = app.settings.recent_files.clone();
            if recents.is_empty() {
                ui.weak("(empty)");
            }
            for r in &recents {
                let name = std::path::Path::new(r)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| r.clone());
                let path = r.clone();
                if ui.button(name).clicked() {
                    app.open_html_path(&std::path::PathBuf::from(&path));
                    ui.close_menu();
                }
            }
        });
        ui.separator();
        if ui.add(Button::new("Save").shortcut_text("Ctrl+S")).clicked() {
            app.save_current();
            ui.close_menu();
        }
        if ui.add(Button::new("Save As...").shortcut_text("Ctrl+Shift+S")).clicked() {
            app.save_as_dialog();
            ui.close_menu();
        }
        if ui.button("Save All").clicked() {
            app.save_all();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Import Images...").clicked() {
            app.import_images_dialog();
            ui.close_menu();
        }
        if ui.button("Import GIF to Gallery...").clicked() {
            app.import_gif_to_gallery_dialog();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Close Page").clicked() {
            let idx = app.active;
            app.close_page_request(idx);
            ui.close_menu();
        }
        if ui.button("Exit").clicked() {
            app.request_exit();
            ui.close_menu();
        }
    });
}

fn edit_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Edit", |ui| {
        if ui.add(Button::new("Undo").shortcut_text("Ctrl+Z")).clicked() {
            app.undo();
            ui.close_menu();
        }
        if ui.add(Button::new("Redo").shortcut_text("Ctrl+Y")).clicked() {
            app.redo();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Cut").clicked() {
            app.cut_selection();
            ui.close_menu();
        }
        if ui.button("Copy").clicked() {
            app.copy_selection();
            ui.close_menu();
        }
        if ui.button("Paste").clicked() {
            app.paste_clipboard();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Select All").clicked() {
            app.set_status("Press Ctrl+A inside the editor to select all text");
            ui.close_menu();
        }
        ui.separator();
        if ui.add(Button::new("Find...").shortcut_text("Ctrl+F")).clicked() {
            app.open_find();
            ui.close_menu();
        }
        if ui.add(Button::new("Replace...").shortcut_text("Ctrl+H")).clicked() {
            app.open_replace();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Page Properties...").clicked() {
            app.open_page_properties();
            ui.close_menu();
        }
    });
}

fn view_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("View", |ui| {
        for (mode, label, icon) in [
            (ViewMode::Design, "Design", "design"),
            (ViewMode::Code, "Code", "code"),
            (ViewMode::Split, "Split", "split"),
            (ViewMode::Preview, "Preview", "preview"),
        ] {
            if ui.add(btn_with_icon(app, icon, label)).clicked() {
                app.set_mode(mode);
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.checkbox(&mut app.show_folders, "Folder List").changed() {
            app.settings.show_folders = app.show_folders;
            app.settings.save();
        }
        if ui.checkbox(&mut app.show_tasks, "Task Pane").changed() {
            app.settings.show_task_pane = app.show_tasks;
            app.settings.save();
        }
        ui.separator();
        ui.menu_button("Zoom", |ui| {
            for z in [0.5, 0.75, 1.0, 1.5, 2.0] {
                if ui
                    .selectable_label(app.zoom == z, format!("{}%", (z * 100.0) as u32))
                    .clicked()
                {
                    app.zoom = z;
                    ui.close_menu();
                }
            }
        });
    });
}

fn insert_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Insert", |ui| {
        if ui.add(btn_with_icon(app, "image", "Image from File...")).clicked() {
            app.open_insert_image();
            ui.close_menu();
        }
        if ui.add(btn_with_icon(app, "gallery", "Image from Gallery...")).clicked() {
            app.show_tasks = true;
            app.set_status("Pick a GIF in the Gallery pane and press Insert");
            ui.close_menu();
        }
        if ui.add(btn_with_icon(app, "link", "Hyperlink...")).clicked() {
            app.open_hyperlink();
            ui.close_menu();
        }
        if ui.add(btn_with_icon(app, "table", "Table...")).clicked() {
            app.open_insert_table();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Horizontal Rule").clicked() {
            app.insert_rule();
            ui.close_menu();
        }
        if ui.button("Marquee (scrolling text)...").clicked() {
            app.open_insert_marquee();
            ui.close_menu();
        }
        if ui.button("Visitor Counter...").clicked() {
            app.open_insert_counter();
            ui.close_menu();
        }
    });
}

fn format_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Format", |ui| {
        ui.menu_button("Heading", |ui| {
            for level in 1..=6u8 {
                if ui.button(format!("Heading {}", level)).clicked() {
                    app.make_heading(level);
                    ui.close_menu();
                }
            }
            if ui.button("Normal (paragraph)").clicked() {
                app.make_paragraph();
                ui.close_menu();
            }
        });
        ui.menu_button("Font", |ui| {
            for f in [
                "Arial",
                "Verdana",
                "Tahoma",
                "Times New Roman",
                "Georgia",
                "Courier New",
                "Comic Sans MS",
                "Trebuchet MS",
                "Impact",
            ] {
                if ui.button(f).clicked() {
                    app.apply_fmt(FmtCmd::Font(Some(f.to_owned())));
                    ui.close_menu();
                }
            }
        });
        ui.menu_button("Size", |ui| {
            for s in [8u16, 10, 12, 14, 18, 24, 36] {
                if ui.button(format!("{} px", s)).clicked() {
                    app.apply_fmt(FmtCmd::Size(Some(s)));
                    ui.close_menu();
                }
            }
        });
        ui.separator();
        if ui.button("Bold").clicked() {
            app.toggle_bold();
            ui.close_menu();
        }
        if ui.button("Italic").clicked() {
            app.toggle_italic();
            ui.close_menu();
        }
        if ui.button("Underline").clicked() {
            app.toggle_underline();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Text Color...").clicked() {
            app.open_text_color();
            ui.close_menu();
        }
        if ui.button("Highlight...").clicked() {
            app.open_highlight_color();
            ui.close_menu();
        }
        if ui.button("Remove Formatting").clicked() {
            app.apply_fmt(FmtCmd::ClearFormatting);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Align Left").clicked() {
            app.set_align(Align::Left);
            ui.close_menu();
        }
        if ui.button("Center").clicked() {
            app.set_align(Align::Center);
            ui.close_menu();
        }
        if ui.button("Align Right").clicked() {
            app.set_align(Align::Right);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Bullets").clicked() {
            app.make_list(false);
            ui.close_menu();
        }
        if ui.button("Numbering").clicked() {
            app.make_list(true);
            ui.close_menu();
        }
    });
}

fn tools_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Tools", |ui| {
        if ui.add(btn_with_icon(app, "spell", "Spelling...")).clicked() {
            app.run_spellcheck();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Options...").clicked() {
            app.open_options();
            ui.close_menu();
        }
        if ui.button("GifCities in Browser").clicked() {
            app.open_external(crate::assets::GIFCITIES_URL);
            ui.close_menu();
        }
        ui.separator();
        if ui
            .button("Enter Path Manually...")
            .on_hover_text("Open a file by typing its path (useful if native dialogs are unavailable)")
            .clicked()
        {
            app.open_input_path_dialog();
            ui.close_menu();
        }
    });
}

fn table_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Table", |ui| {
        if ui.button("Insert Table...").clicked() {
            app.open_insert_table();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Insert Row Above").clicked() {
            app.table_insert_row(false);
            ui.close_menu();
        }
        if ui.button("Insert Row Below").clicked() {
            app.table_insert_row(true);
            ui.close_menu();
        }
        if ui.button("Insert Column Left").clicked() {
            app.table_insert_col(false);
            ui.close_menu();
        }
        if ui.button("Insert Column Right").clicked() {
            app.table_insert_col(true);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Delete Row").clicked() {
            app.table_delete_row();
            ui.close_menu();
        }
        if ui.button("Delete Column").clicked() {
            app.table_delete_col();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Cell Properties...").clicked() {
            app.table_cell_bg();
            ui.close_menu();
        }
        if ui.button("Table Properties...").clicked() {
            app.table_props_dialog();
            ui.close_menu();
        }
    });
}

fn window_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Window", |ui| {
        let titles: Vec<(usize, String)> = app
            .pages
            .iter()
            .enumerate()
            .map(|(i, p)| (i, format!("{}. {}", i + 1, p.tab_title())))
            .collect();
        for (i, t) in &titles {
            if ui.selectable_label(*i == app.active, t).clicked() {
                app.activate_page(*i);
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.button("Close Page").clicked() {
            let idx = app.active;
            app.close_page_request(idx);
            ui.close_menu();
        }
    });
}

fn help_menu(ui: &mut egui::Ui, app: &mut App) {
    ui.menu_button("Help", |ui| {
        if ui.button("Help Topics...").clicked() {
            app.open_help();
            ui.close_menu();
        }
        if ui.button("About FrontPage 2003 Reborn...").clicked() {
            app.open_about();
            ui.close_menu();
        }
    });
}

// =============================================================== TOOLBARS

pub fn toolbars(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::top("std_toolbar")
        .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(6.0, 3.0)))
        .show(ctx, |ui| {
            let p = crate::theme::palette(app.theme());
            crate::theme::paint_vgradient(ui.painter(), ui.max_rect(), p.chrome_top, p.chrome_bottom);
            ui.horizontal(|ui| {
                let (dirty, can_undo, can_redo, cur_mode) = app
                    .page()
                    .map(|p| (p.dirty, !p.undo_stack.is_empty(), !p.redo_stack.is_empty(), p.mode))
                    .unwrap_or((false, false, false, ViewMode::Design));

                if icon_button(ui, app, "new", "New Page\nCtrl+N").clicked() {
                    app.new_page_dialog();
                }
                if icon_button(ui, app, "open", "Open File\nCtrl+O").clicked() {
                    app.open_file_dialog();
                }
                let save_tip = if dirty {
                    "Save (page has unsaved changes)\nCtrl+S"
                } else {
                    "Save\nCtrl+S"
                };
                if icon_button(ui, app, "save", save_tip).clicked() {
                    app.save_current();
                }
                if icon_button(ui, app, "saveas", "Save As\nCtrl+Shift+S").clicked() {
                    app.save_as_dialog();
                }
                ui.separator();
                if icon_button_enabled(ui, app, "undo", "Undo\nCtrl+Z", can_undo).clicked() {
                    app.undo();
                }
                if icon_button_enabled(ui, app, "redo", "Redo\nCtrl+Y", can_redo).clicked() {
                    app.redo();
                }
                ui.separator();
                if icon_button(ui, app, "cut", "Cut").clicked() {
                    app.cut_selection();
                }
                if icon_button(ui, app, "copy", "Copy").clicked() {
                    app.copy_selection();
                }
                if icon_button(ui, app, "paste", "Paste").clicked() {
                    app.paste_clipboard();
                }
                ui.separator();
                if icon_button(ui, app, "link", "Insert Hyperlink\nCtrl+K").clicked() {
                    app.open_hyperlink();
                }
                if icon_button(ui, app, "image", "Insert Image from File").clicked() {
                    app.open_insert_image();
                }
                if icon_button(ui, app, "table", "Insert Table").clicked() {
                    app.open_insert_table();
                }
                if icon_button(ui, app, "gallery", "GIF Gallery").clicked() {
                    app.show_tasks = true;
                    app.set_status("Gallery opened in the Task Pane");
                }
                ui.separator();
                if icon_button(ui, app, "find", "Find\nCtrl+F").clicked() {
                    app.open_find();
                }
                if icon_button(ui, app, "spell", "Spelling").clicked() {
                    app.run_spellcheck();
                }
                ui.separator();
                for (mode, icon, tip) in [
                    (ViewMode::Design, "design", "Design view"),
                    (ViewMode::Code, "code", "Code view"),
                    (ViewMode::Split, "split", "Split view"),
                    (ViewMode::Preview, "preview", "Preview"),
                ] {
                    let active = cur_mode == mode;
                    let mut btn = match icon_image(app, icon, 16.0) {
                        Some(img) => Button::image(img),
                        None => Button::new(" "),
                    };
                    if active {
                        btn = btn.fill(p.btn_active);
                    }
                    if ui.add(btn).on_hover_text(tip).clicked() {
                        app.set_mode(mode);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut z = app.zoom;
                    let s = egui::Slider::new(&mut z, 0.5..=2.0).text("Zoom");
                    if ui.add(s).changed() {
                        app.zoom = z;
                    }
                });
            });
        });

    // formatting toolbar
    egui::TopBottomPanel::top("fmt_toolbar")
        .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(6.0, 3.0)))
        .show(ctx, |ui| {
            let p = crate::theme::palette(app.theme());
            crate::theme::paint_vgradient(ui.painter(), ui.max_rect(), p.chrome_top, p.chrome_bottom);
            ui.horizontal(|ui| {
                // heading selector (Normal / H1..H6)
                let cur_label = app.heading_label();
                egui::ComboBox::from_id_source("fmt_heading")
                    .selected_text(cur_label.clone())
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        let options: [(&str, Option<u8>); 7] = [
                            ("Normal", None),
                            ("Heading 1", Some(1)),
                            ("Heading 2", Some(2)),
                            ("Heading 3", Some(3)),
                            ("Heading 4", Some(4)),
                            ("Heading 5", Some(5)),
                            ("Heading 6", Some(6)),
                        ];
                        for (label, level) in options {
                            let sel = cur_label == label;
                            if ui.selectable_label(sel, label).clicked() {
                                match level {
                                    Some(l) => app.make_heading(l),
                                    None => app.make_paragraph(),
                                }
                            }
                        }
                    });

                // font family
                let cur_font = app.font_label();
                egui::ComboBox::from_id_source("fmt_font")
                    .selected_text(cur_font.clone())
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for f in [
                            "(default)",
                            "Arial",
                            "Verdana",
                            "Tahoma",
                            "Times New Roman",
                            "Georgia",
                            "Courier New",
                            "Comic Sans MS",
                            "Trebuchet MS",
                            "Impact",
                        ] {
                            let sel = cur_font == f;
                            if ui.selectable_label(sel, f).clicked() {
                                if f == "(default)" {
                                    app.apply_fmt(FmtCmd::Font(None));
                                } else {
                                    app.apply_fmt(FmtCmd::Font(Some(f.to_owned())));
                                }
                            }
                        }
                    });

                // font size
                let cur_size = app.size_label();
                egui::ComboBox::from_id_source("fmt_size")
                    .selected_text(cur_size.clone())
                    .width(70.0)
                    .show_ui(ui, |ui| {
                        for s in [8u16, 10, 12, 14, 18, 24, 36] {
                            let sel = cur_size == format!("{} px", s);
                            if ui.selectable_label(sel, format!("{} px", s)).clicked() {
                                app.apply_fmt(FmtCmd::Size(Some(s)));
                            }
                        }
                    });

                ui.separator();
                if icon_button(ui, app, "bold", "Bold\nCtrl+B").clicked() {
                    app.toggle_bold();
                }
                if icon_button(ui, app, "italic", "Italic\nCtrl+I").clicked() {
                    app.toggle_italic();
                }
                if icon_button(ui, app, "underline", "Underline\nCtrl+U").clicked() {
                    app.toggle_underline();
                }
                ui.separator();
                if icon_text_button(ui, app, "fontcolor", "A", "Text Color").clicked() {
                    app.open_text_color();
                }
                if icon_text_button(ui, app, "highlight", "A", "Highlight Color").clicked() {
                    app.open_highlight_color();
                }
                ui.separator();
                if icon_button(ui, app, "alignleft", "Align Left").clicked() {
                    app.set_align(Align::Left);
                }
                if icon_button(ui, app, "aligncenter", "Center").clicked() {
                    app.set_align(Align::Center);
                }
                if icon_button(ui, app, "alignright", "Align Right").clicked() {
                    app.set_align(Align::Right);
                }
                ui.separator();
                if icon_button(ui, app, "bullets", "Bulleted List").clicked() {
                    app.make_list(false);
                }
                if icon_button(ui, app, "numbers", "Numbered List").clicked() {
                    app.make_list(true);
                }
                ui.separator();
                if icon_button(ui, app, "rule", "Horizontal Rule").clicked() {
                    app.insert_rule();
                }
                if icon_button(ui, app, "marquee", "Marquee").clicked() {
                    app.open_insert_marquee();
                }
                if icon_button(ui, app, "counter", "Visitor Counter").clicked() {
                    app.open_insert_counter();
                }
            });
        });
}

/// The bottom strip with the classic Design/Code/Split/Preview tabs.
pub fn view_tabs(ui: &mut egui::Ui, app: &mut App) {
    let p = crate::theme::palette(app.theme());
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        let page = app.page();
        let cur = page.map(|p| p.mode);
        for (mode, label) in [
            (ViewMode::Design, "Design"),
            (ViewMode::Code, "Code"),
            (ViewMode::Split, "Split"),
            (ViewMode::Preview, "Preview"),
        ] {
            let active = cur == Some(mode);
            let text = RichText::new(format!(" {} ", label)).size(12.5);
            let text = if active {
                text.strong().color(p.accent_text)
            } else {
                text
            };
            let btn = Button::new(text)
                .fill(if active { p.accent } else { p.btn_face })
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .rounding(egui::Rounding::same(3.0));
            if ui.add(btn).clicked() {
                app.set_mode(mode);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(page) = app.page() {
                if page.dirty {
                    ui.label(
                        RichText::new("UNSAVED CHANGES")
                            .small()
                            .color(Color32::from_rgb(170, 40, 40)),
                    );
                }
                ui.label(RichText::new(page.tab_title()).small());
            }
        });
    });
}

use egui::Color32;
