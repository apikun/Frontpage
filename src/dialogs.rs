//! All modal dialogs, KompoZer-style.

use crate::app::{App, Dialog, PendingAction};
use crate::html;
use crate::icons::{icon_btn, Ico};
use crate::model::*;
use egui::{Color32, RichText};

const SPECIAL_CHARS: &[&str] = &[
    "\u{00a9}", "\u{00ae}", "\u{2122}", "\u{2026}", "\u{2013}", "\u{2014}", "\u{00ab}", "\u{00bb}",
    "\u{201c}", "\u{201d}", "\u{2018}", "\u{2019}", "\u{00d7}", "\u{00f7}", "\u{00b0}",
    "\u{00b1}", "\u{00bc}", "\u{00bd}", "\u{00be}", "\u{00e9}", "\u{00e8}", "\u{00e0}",
    "\u{00e7}", "\u{00fc}", "\u{00f6}", "\u{00e4}", "\u{00df}", "\u{00f1}", "\u{20ac}",
    "\u{00a3}", "\u{00a5}", "\u{00a2}",
];

const PALETTE: &[Color32] = &[
    Color32::BLACK,
    Color32::from_rgb(64, 64, 64),
    Color32::from_rgb(128, 128, 128),
    Color32::from_rgb(192, 192, 192),
    Color32::WHITE,
    Color32::from_rgb(204, 0, 0),
    Color32::from_rgb(255, 80, 40),
    Color32::from_rgb(255, 165, 0),
    Color32::from_rgb(255, 220, 80),
    Color32::from_rgb(90, 180, 60),
    Color32::from_rgb(0, 128, 0),
    Color32::from_rgb(60, 160, 180),
    Color32::from_rgb(62, 111, 168),
    Color32::from_rgb(40, 40, 160),
    Color32::from_rgb(140, 60, 180),
    Color32::from_rgb(200, 90, 160),
];

pub fn draw(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut title = String::new();
    match app.dialog.clone() {
        None => {}
        Some(d) => {
            title = dialog_title(&d).to_string();
            let mut win = egui::Window::new(RichText::new(&title).strong())
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .min_width(330.0)
                .default_width(340.0);
            win.show(ctx, |ui| {
                close = dialog_body(ui, app, &d);
            });
        }
    }
    if close {
        app.dialog = None;
    }
}

fn open_flag_of(_d: &Dialog) -> bool {
    true
}

fn dialog_title(d: &Dialog) -> &'static str {    match d {
        Dialog::Table { .. } => "Insert Table",
        Dialog::Image { .. } => "Image Properties",
        Dialog::Link { .. } => "Link Properties",
        Dialog::Anchor { .. } => "Named Anchor",
        Dialog::PageProps { .. } => "Page Title and Properties",
        Dialog::FindReplace { .. } => "Find and Replace",
        Dialog::Chars => "Insert Special Characters",
        Dialog::ColorPick { .. } => "Color",
        Dialog::Prefs { .. } => "Preferences",
        Dialog::Publish => "Publish",
        Dialog::SaveAs { .. } => "Save Page As",
        Dialog::About => "About KompoZer",
        Dialog::Help => "KompoZer Help",
        Dialog::Confirm { .. } => "Question",
    }
}

fn row_num(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 26.0], egui::Label::new(label));
        ui.add_sized([110.0, 26.0], egui::TextEdit::singleline(value));
    });
}

fn dialog_body(ui: &mut egui::Ui, app: &mut App, d: &Dialog) -> bool {
    let mut close = false;
    match d.clone() {
        Dialog::Table {
            mut rows,
            mut cols,
            mut border,
            mut spacing,
            mut padding,
            mut width,
            mut caption,
        } => {
            row_num(ui, "Rows:", &mut rows);
            row_num(ui, "Columns:", &mut cols);
            row_num(ui, "Border:", &mut border);
            row_num(ui, "Cell spacing:", &mut spacing);
            row_num(ui, "Cell padding:", &mut padding);
            row_num(ui, "Width (%):", &mut width);
            row_num(ui, "Caption:", &mut caption);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Insert Table").clicked() {
                    let get = |s: &String, def: usize| s.trim().parse::<usize>().unwrap_or(def);
                    let r = get(&rows, 3).clamp(1, 50);
                    let c = get(&cols, 3).clamp(1, 20);
                    let b = get(&border, 1).clamp(0, 5) as u8;
                    let sp = get(&spacing, 2).clamp(0, 10) as u8;
                    let pa = get(&padding, 2).clamp(0, 10) as u8;
                    let w = width.trim().parse::<u8>().ok().filter(|w| *w > 0 && *w <= 100);
                    let cap = if caption.trim().is_empty() {
                        None
                    } else {
                        Some(caption.trim().to_string())
                    };
                    app.act(|doc, sel| {
                        doc.insert_table(sel, r, c, b, sp, pa, w, cap);
                    });
                    app.selection_active = false;
                    app.request_reveal();
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
        Dialog::Image {
            mut src,
            mut alt,
            mut width,
            mut height,
        } => {
            row_num(ui, "Image location:", &mut src);
            row_num(ui, "Alternate text:", &mut alt);
            row_num(ui, "Width (px):", &mut width);
            row_num(ui, "Height (px):", &mut height);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Insert Image").clicked() {
                    if !src.trim().is_empty() {
                        let img = Img {
                            src: src.trim().to_string(),
                            alt: alt.trim().to_string(),
                            w: width.trim().parse().ok(),
                            h: height.trim().parse().ok(),
                        };
                        app.act(|doc, sel| doc.insert_image(sel, img));
                        app.request_reveal();
                    }
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
        Dialog::Link {
            mut href,
            mut text,
        } => {
            row_num(ui, "Link location:", &mut href);
            if text.is_empty() {
                row_num(ui, "Link text:", &mut text);
            } else {
                ui.label(format!("Link text: \u{201c}{}\u{201d}", text));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Insert Link").clicked() {
                    let h = href.trim().to_string();
                    let t = if text.trim().is_empty() { None } else { Some(text.trim().to_string()) };
                    app.act(|doc, sel| doc.insert_link(sel, &h, t));
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
        Dialog::Anchor { mut name } => {
            row_num(ui, "Anchor name:", &mut name);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Insert Anchor").clicked() {
                    if !name.trim().is_empty() {
                        let n = name.trim().to_string();
                        app.act(|doc, sel| doc.insert_anchor(sel, &n));
                    }
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
        Dialog::PageProps {
            mut title,
            mut author,
            mut description,
            mut bg,
            mut use_bg,
        } => {
            row_num(ui, "Page title:", &mut title);
            row_num(ui, "Author:", &mut author);
            ui.add_sized([320.0, 60.0], egui::TextEdit::multiline(&mut description).hint_text("Description"));
            ui.checkbox(&mut use_bg, "Custom background color");
            if use_bg {
                egui::color_picker::color_edit_button_srgba(ui, &mut bg, egui::color_picker::Alpha::Opaque);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    let t = title.trim().to_string();
                    let a = author.trim().to_string();
                    let ds = description.trim().to_string();
                    let bgc = if use_bg { Some(bg) } else { None };
                    app.act(|doc, _| {
                        doc.meta.title = t;
                        doc.meta.author = a;
                        doc.meta.description = ds;
                        doc.meta.bg = bgc;
                    });
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
        Dialog::FindReplace {
            mut needle,
            mut replacement,
            mut match_case,
        } => {
            row_num(ui, "Find:", &mut needle);
            row_num(ui, "Replace with:", &mut replacement);
            ui.checkbox(&mut match_case, "Match case");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Find Next").clicked() && !needle.is_empty() {
                    let from = app.sel.caret.unwrap_or(Pos::B { b: 0, off: 0 });
                    if let Some((a, b)) = app.doc.find_from(from, &needle, match_case) {
                        app.sel.caret = Some(b);
                        app.sel.anchor = Some(a);
                        app.selection_active = true;
                        app.request_reveal();
                    } else if let Some((a, b)) = app
                        .doc
                        .find_from(Pos::B { b: 0, off: 0 }, &needle, match_case)
                    {
                        app.sel.caret = Some(b);
                        app.sel.anchor = Some(a);
                        app.selection_active = true;
                        app.request_reveal();
                    } else {
                        app.toast_now("No matches found");
                    }
                }
                if ui.button("Replace All").clicked()
                    && !needle.is_empty()
                {
                    let n = needle.clone();
                    let r = replacement.clone();
                    let count = crate::model::count_replacements(&app.doc, &n, match_case);
                    if count > 0 {
                        app.act(|doc, _| {
                            let _ = doc.replace_all(&n, &r, match_case);
                        });
                    }
                    app.toast_now(&format!("Replaced {} occurrence(s)", count));
                    close = true;
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        }
        Dialog::Chars => {
            ui.label("Click a character to insert it:");
            egui::Grid::new("chars-grid").show(ui, |ui| {
                for chunk in SPECIAL_CHARS.chunks(8) {
                    for ch in chunk {
                        let txt = RichText::new(*ch).size(18.0);
                        if ui
                            .add(
                                egui::Button::new(txt)
                                    .min_size(egui::Vec2::new(38.0, 34.0)),
                            )
                            .clicked()
                        {
                            app.insert_chars(ch);
                            close = true;
                        }
                    }
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            if ui.button("Close").clicked() {
                close = true;
            }
        }
        Dialog::ColorPick { bg } => {
            let mut color = if bg {
                app.pending.bg.unwrap_or(Color32::YELLOW)
            } else {
                app.pending.color.unwrap_or(Color32::BLACK)
            };
            egui::color_picker::color_edit_button_srgba(ui, &mut color, egui::color_picker::Alpha::Opaque);
            ui.add_space(4.0);
            egui::Grid::new("palette").show(ui, |ui| {
                for chunk in PALETTE.chunks(8) {
                    for c in chunk {
                        let cc = *c;
                        let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(30.0), egui::Sense::click());
                        ui.painter().rect_filled(rect, 3.0, cc);
                        if resp.clicked() {
                            color = cc;
                            close = true;
                        }
                    }
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    close = true;
                }
                if ui.button("Remove color").clicked() {
                    color = Color32::TRANSPARENT;
                    close = true;
                }
            });
            if close {
                let delta = if bg {
                    SDelta::Bg(if color == Color32::TRANSPARENT { None } else { Some(color) })
                } else {
                    SDelta::Color(if color == Color32::TRANSPARENT { None } else { Some(color) })
                };
                app.apply_delta_menu(delta);
            }
        }
        Dialog::Prefs { mut editor_size } => {
            row_num(ui, "Editor text size:", &mut editor_size);
            if let Ok(v) = editor_size.trim().parse::<f32>() {
                app.base_size = v.clamp(10.0, 28.0);
            }
            ui.label("Applies to Normal / HTML Tags / Preview.");
            ui.add_space(6.0);
            if ui.button("OK").clicked() {
                close = true;
            }
        }
        Dialog::Publish => {
            crate::publish::poll(app);
            let ftp = &mut app.ftp;
            row_num(ui, "Server (host):", &mut ftp.host);
            row_num(ui, "Port:", &mut ftp.port);
            row_num(ui, "User name:", &mut ftp.user);
            row_num(ui, "Password:", &mut ftp.pass);
            row_num(ui, "Directory:", &mut ftp.dir);
            if let Some(st) = &ftp.status {
                ui.label(
                    RichText::new(st)
                        .small()
                        .color(if ftp.ok { Color32::from_rgb(40, 120, 40) } else { Color32::from_rgb(150, 40, 40) }),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!app.ftp.busy, egui::Button::new("Publish"))
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    crate::publish::publish(app, &ctx);
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        }
        Dialog::SaveAs { mut name } => {
            row_num(ui, "File name:", &mut name);
            ui.label(RichText::new("Saved into the app's site folder (Site Manager).").small());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    match app.save_as(&name) {
                        Ok(()) => close = true,
                        Err(e) => app.toast_now(&e),
                    }
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
        Dialog::About => {
            ui.vertical_centered(|ui| {
                let tex = app.icons.tex(ui.ctx(), Ico::Launcher);
                ui.add(egui::Image::new(&tex).max_size(egui::Vec2::splat(72.0)));
                ui.add_space(4.0);
                ui.label(RichText::new("KompoZer for Android").heading());
                ui.label(RichText::new("Version 2.0.0").small());
                ui.add_space(6.0);
                ui.label(
                    RichText::new("A complete Rust + egui rewrite of the KompoZer web authoring tool, tuned for small touch screens.")
                        .small(),
                );
                ui.add_space(6.0);
                ui.label(RichText::new("Based on KompoZer 0.8 / Nvu / Mozilla Composer.").small());
                ui.label(RichText::new("MPL-2.0 \u{00b7} Built with egui + glow.").small());
            });
            ui.add_space(8.0);
            if ui.button("Close").clicked() {
                close = true;
            }
        }
        Dialog::Help => {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new("Getting started").strong());
                ui.label("\u{2022} Double-tap a word to select it. Drag to extend the selection.");
                ui.label("\u{2022} Tap anywhere to place the caret and start typing.");
                ui.label("\u{2022} Use the toolbars for text styles, lists, colors, images, links and tables.");
                ui.label("\u{2022} Switch editing modes with the tabs at the bottom: Normal, HTML Tags, Source and Preview.");
                ui.label("\u{2022} Open the Site Manager (folder icon) to create, open, rename or delete pages.");
                ui.label("\u{2022} Publish your page over FTP from Tools \u{2192} Publish.");
                ui.add_space(6.0);
                ui.label(RichText::new("Small-screen tips").strong());
                ui.label("\u{2022} Toolbars scroll horizontally \u{2014} swipe them.");
                ui.label("\u{2022} Hide toolbars via View menu for more room.");
                ui.label("\u{2022} Zoom the page from the View menu or status bar.");
            });
            if ui.button("Close").clicked() {
                close = true;
            }
        }
        Dialog::Confirm { message, pending } => {
            ui.label(message);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    match app.path.clone() {
                        Some(_) => {
                            let _ = app.save();
                        }
                        None => {
                            app.dialog = Some(Dialog::SaveAs { name: "page".into() });
                        }
                    }
                    match pending.clone() {
                        PendingAction::NewPage => {
                            app.new_page();
                            app.toast_now("New page created");
                        }
                        PendingAction::OpenFile(rel) => {
                            if app.open_file(&rel).is_ok() {
                                app.toast_now("Page opened");
                            }
                        }
                        PendingAction::NoneYet => {}
                    }
                    close = true;
                }
                if ui.button("Don't save").clicked() {
                    match pending {
                        PendingAction::NewPage => {
                            app.new_page();
                            app.toast_now("New page created");
                        }
                        PendingAction::OpenFile(rel) => {
                            if app.open_file(&rel).is_ok() {
                                app.toast_now("Page opened");
                            }
                        }
                        PendingAction::NoneYet => {}
                    }
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        }
    }
    close
}

