//! Root UI: header, toolbars, canvas, status bar, mode tabs, drawers, dialogs, toast.

use crate::app::{App, Mode, SiteTab};
use crate::canvas;
use crate::icons::{icon_btn, Ico};
use crate::menu::{self, MenuId};
use crate::theme;
use egui::{Align, Align2, Color32, RichText, Vec2};

pub fn draw(ctx: &egui::Context, app: &mut App) {
    crate::publish::poll(app);
    // toast expiry
    if let Some((_, t, dur)) = &app.toast {
        if t.elapsed().as_secs_f64() > *dur {
            app.toast = None;
        }
    }

    draw_header(ctx, app);
    if app.mode != Mode::Source && app.show_comp {
        draw_composition_toolbar(ctx, app);
    }
    if (app.mode == Mode::Normal || app.mode == Mode::Tags) && app.show_fmt {
        draw_format_toolbar(ctx, app);
    }
    draw_mode_tabs(ctx, app);
    draw_status_bar(ctx, app);

    match app.mode {
        Mode::Source => crate::source::draw(ctx, app),
        _ => canvas::draw(ctx, app),
    }

    if app.menu_open {
        draw_menu_drawer(ctx, app);
    }
    if app.site_open {
        draw_site_drawer(ctx, app);
    }
    crate::dialogs::draw(ctx, app);
    draw_toast(ctx, app);
}

// ---------------------------------------------------------------------------
// header
// ---------------------------------------------------------------------------

fn draw_header(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::top("header")
        .exact_height(44.0)
        .frame(egui::Frame::none().fill(theme::HEADER_BG))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(2.0);
                if icon_btn(ui, &mut app.icons, Ico::Menu, 40.0, true).clicked() {
                    app.menu_open = !app.menu_open;
                    app.site_open = false;
                }
                let title = if app.dirty {
                    format!("\u{25cf} {}", app.page_title())
                } else {
                    app.page_title()
                };
                ui.label(
                    RichText::new(title)
                        .color(Color32::WHITE)
                        .size(15.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(2.0);
                    if icon_btn(ui, &mut app.icons, Ico::Save, 40.0, true).clicked() {
                        menu::perform(app, menu::MenuAction::Save);
                    }
                    if icon_btn(ui, &mut app.icons, Ico::SiteManager, 40.0, true).clicked() {
                        app.site_open = !app.site_open;
                        app.menu_open = false;
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// composition toolbar
// ---------------------------------------------------------------------------

fn btn_comp(ui: &mut egui::Ui, app: &mut App, ico: Ico, enabled: bool, tip: &str) -> bool {
    let r = icon_btn(ui, &mut app.icons, ico, 38.0, enabled);
    r.on_hover_text(tip).clicked()
}

fn draw_composition_toolbar(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::top("composition")
        .exact_height(44.0)
        .frame(egui::Frame::none().fill(theme::CHROME).stroke(egui::Stroke::new(1.0, theme::BORDER)))
        .show(ctx, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("comp-scroll")
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.add_space(2.0);
                        let editing = app.mode != Mode::Preview;
                        if btn_comp(ui, app, Ico::New, true, "New page") {
                            menu::perform(app, menu::MenuAction::New);
                        }
                        if btn_comp(ui, app, Ico::Open, true, "Open (Site Manager)") {
                            app.site_open = true;
                            app.site_tab = SiteTab::Local;
                        }
                        if btn_comp(ui, app, Ico::Save, app.dirty, "Save") {
                            menu::perform(app, menu::MenuAction::Save);
                        }
                        ui.add_space(2.0);
                        if btn_comp(ui, app, Ico::Publish, true, "Publish (FTP)") {
                            app.dialog = Some(crate::app::Dialog::Publish);
                        }
                        if btn_comp(ui, app, Ico::Browse, true, "Browse (Preview mode)") {
                            app.enter_mode(Mode::Preview);
                        }
                        ui.add_space(2.0);
                        if btn_comp(ui, app, Ico::Undo, !app.undo.is_empty(), "Undo") {
                            app.undo();
                        }
                        if btn_comp(ui, app, Ico::Redo, !app.redo.is_empty(), "Redo") {
                            app.redo();
                        }
                        ui.add_space(2.0);
                        if btn_comp(ui, app, Ico::Cut, app.sel.has_selection(), "Cut") {
                            app.cut_selection();
                        }
                        if btn_comp(ui, app, Ico::Copy, app.sel.has_selection(), "Copy") {
                            app.copy_selection();
                        }
                        if btn_comp(ui, app, Ico::Paste, !app.clipboard.is_empty(), "Paste") {
                            app.paste();
                        }
                        ui.add_space(2.0);
                        if btn_comp(ui, app, Ico::Find, true, "Find and Replace") {
                            app.dialog = Some(crate::app::Dialog::FindReplace {
                                needle: String::new(),
                                replacement: String::new(),
                                match_case: false,
                            });
                        }
                        ui.add_space(2.0);
                        if btn_comp(ui, app, Ico::Image, editing, "Insert image") {
                            app.dialog = Some(crate::app::Dialog::Image {
                                src: String::new(),
                                alt: String::new(),
                                width: String::new(),
                                height: String::new(),
                            });
                        }
                        if btn_comp(ui, app, Ico::Link, editing, "Insert link") {
                            menu::perform(app, menu::MenuAction::Link);
                        }
                        if btn_comp(ui, app, Ico::Anchor, editing, "Named anchor") {
                            app.dialog = Some(crate::app::Dialog::Anchor {
                                name: "anchor1".into(),
                            });
                        }
                        if btn_comp(ui, app, Ico::HLine, editing, "Horizontal line") {
                            app.act(|doc, sel| doc.insert_rule(sel));
                        }
                        if btn_comp(ui, app, Ico::Table, editing, "Insert table") {
                            app.dialog = Some(crate::app::Dialog::Table {
                                rows: "3".into(),
                                cols: "3".into(),
                                border: "1".into(),
                                spacing: "2".into(),
                                padding: "2".into(),
                                width: "100".into(),
                                caption: String::new(),
                            });
                        }
                        if btn_comp(ui, app, Ico::Ul, editing, "Bulleted list") {
                            app.act(|doc, sel| doc.toggle_list(sel, false));
                        }
                        if btn_comp(ui, app, Ico::Ol, editing, "Numbered list") {
                            app.act(|doc, sel| doc.toggle_list(sel, true));
                        }
                        ui.add_space(4.0);
                    });
                });
        });
}

// ---------------------------------------------------------------------------
// format toolbar
// ---------------------------------------------------------------------------

fn draw_format_toolbar(ctx: &egui::Context, app: &mut App) {
    use crate::model::{BlockKind, Face, HAlign, SDelta, Size};
    egui::TopBottomPanel::top("format")
        .frame(egui::Frame::none().fill(theme::CHROME).stroke(egui::Stroke::new(1.0, theme::BORDER)))
        .show(ctx, |ui| {
            // row A: paragraph / font / size dropdowns
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                let caret_kind = app
                    .sel
                    .caret
                    .and_then(|c| app.doc.blocks.get(c.block()))
                    .and_then(|b| b.as_text())
                    .map(|t| t.kind);
                let current = caret_kind.unwrap_or(BlockKind::Paragraph);
                let kind_label = |k: BlockKind| -> String {
                    match k {
                        BlockKind::Paragraph => "Body Text".into(),
                        BlockKind::Heading(1) => "Heading 1".into(),
                        BlockKind::Heading(2) => "Heading 2".into(),
                        BlockKind::Heading(3) => "Heading 3".into(),
                        BlockKind::Heading(4) => "Heading 4".into(),
                        BlockKind::Heading(5) => "Heading 5".into(),
                        BlockKind::Heading(6) => "Heading 6".into(),
                        BlockKind::Preformatted => "Preformatted".into(),
                        BlockKind::ListItem(false) => "List Item".into(),
                        BlockKind::ListItem(true) => "Numbered Item".into(),
                        _ => "Body Text".into(),
                    }
                };
                let kinds = [
                    BlockKind::Paragraph,
                    BlockKind::Heading(1),
                    BlockKind::Heading(2),
                    BlockKind::Heading(3),
                    BlockKind::Heading(4),
                    BlockKind::Heading(5),
                    BlockKind::Heading(6),
                    BlockKind::Preformatted,
                ];
                egui::ComboBox::from_id_salt("para-combo")
                    .selected_text(kind_label(current))
                    .width(112.0)
                    .show_ui(ui, |ui| {
                        for k in kinds {
                            let sel = current == k;
                            if ui
                                .selectable_label(sel, kind_label(k))
                                .clicked()
                            {
                                app.act(|doc, s| doc.set_kind(s, k));
                            }
                        }
                    });
                let face = app.pending.face;
                let face_label = match face {
                    None => "Variable Width",
                    Some(Face::Sans) => "Helvetica / Arial",
                    Some(Face::Serif) => "Times / Serif",
                    Some(Face::Mono) => "Courier / Fixed",
                };
                egui::ComboBox::from_id_salt("font-combo")
                    .selected_text(face_label)
                    .width(118.0)
                    .show_ui(ui, |ui| {
                        let choices: [(Option<Face>, &str); 4] = [
                            (None, "Variable Width"),
                            (Some(Face::Sans), "Helvetica / Arial"),
                            (Some(Face::Serif), "Times / Serif"),
                            (Some(Face::Mono), "Courier / Fixed"),
                        ];
                        for (f, label) in choices {
                            if ui.selectable_label(face == f, label).clicked() {
                                app.apply_delta_menu(SDelta::Face(f));
                            }
                        }
                    });
                let size = app.pending.size;
                let size_label = size.map(|s| s.label()).unwrap_or("Default size");
                egui::ComboBox::from_id_salt("size-combo")
                    .selected_text(size_label)
                    .width(96.0)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(size.is_none(), "Default size").clicked() {
                            // set to M (html medium = default look)
                            app.apply_delta_menu(SDelta::Size(Size::M));
                        }
                        for sz in [
                            Size::Xxs,
                            Size::Xs,
                            Size::S,
                            Size::L,
                            Size::Xl,
                            Size::Xxl,
                            Size::Xxxl,
                        ] {
                            if ui
                                .selectable_label(size == Some(sz), sz.label())
                                .clicked()
                            {
                                app.apply_delta_menu(SDelta::Size(sz));
                            }
                        }
                    });
            });
            ui.add_space(2.0);
            // row B: B I U S, colors, indent, align
            ui.horizontal(|ui| {
                ui.add_space(2.0);
                let pend_bold = app.pending.bold;
                let pend_italic = app.pending.italic;
                let pend_underline = app.pending.underline;
                let pend_strike = app.pending.strike;
                let pend_color = app.pending.color;
                let pend_bg = app.pending.bg;
                if icon_toggle(ui, &mut app.icons, Ico::Bold, pend_bold, "Bold").clicked() {
                    app.apply_delta_menu(SDelta::Bold(!pend_bold));
                }
                if icon_toggle(ui, &mut app.icons, Ico::Italic, pend_italic, "Italic").clicked() {
                    app.apply_delta_menu(SDelta::Italic(!pend_italic));
                }
                if icon_toggle(ui, &mut app.icons, Ico::Underline, pend_underline, "Underline").clicked() {
                    app.apply_delta_menu(SDelta::Underline(!pend_underline));
                }
                if icon_toggle(ui, &mut app.icons, Ico::Strike, pend_strike, "Strikethrough").clicked() {
                    app.apply_delta_menu(SDelta::Strike(!pend_strike));
                }
                ui.add_space(2.0);
                // text color swatch button
                let col_btn = |ui: &mut egui::Ui, c: Color32, tip: &str| -> bool {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
                    ui.painter().rect_filled(rect.shrink(6.0).with_min_y(rect.center().y), 1.0, c);
                    ui.painter().rect(rect, 2.0, Color32::TRANSPARENT, egui::Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
                    resp.on_hover_text(tip).clicked()
                };
                if col_btn(ui, pend_color.unwrap_or(Color32::BLACK), "Text color") {
                    app.dialog = Some(crate::app::Dialog::ColorPick { bg: false });
                }
                if col_btn(ui, pend_bg.unwrap_or(Color32::from_rgb(255, 255, 120)), "Highlight color") {
                    app.dialog = Some(crate::app::Dialog::ColorPick { bg: true });
                }
                ui.add_space(2.0);
                if icon_btn(ui, &mut app.icons, Ico::Outdent, 36.0, true).clicked() {
                    app.act(|doc, sel| doc.indent(sel, -1));
                }
                if icon_btn(ui, &mut app.icons, Ico::Indent, 36.0, true).clicked() {
                    app.act(|doc, sel| doc.indent(sel, 1));
                }
                ui.add_space(2.0);
                let cur_align = app
                    .sel
                    .caret
                    .and_then(|c| app.doc.blocks.get(c.block()))
                    .and_then(|b| b.as_text())
                    .map(|t| t.align)
                    .unwrap_or(HAlign::Left);
                if icon_toggle(ui, &mut app.icons, Ico::AlignL, cur_align == HAlign::Left, "Align left").clicked() {
                    app.act(|doc, sel| doc.set_align(sel, HAlign::Left));
                }
                if icon_toggle(ui, &mut app.icons, Ico::AlignC, cur_align == HAlign::Center, "Align center").clicked() {
                    app.act(|doc, sel| doc.set_align(sel, HAlign::Center));
                }
                if icon_toggle(ui, &mut app.icons, Ico::AlignR, cur_align == HAlign::Right, "Align right").clicked() {
                    app.act(|doc, sel| doc.set_align(sel, HAlign::Right));
                }
                ui.add_space(4.0);
            });
            ui.add_space(2.0);
        });
}

fn icon_toggle(ui: &mut egui::Ui, icons: &mut crate::icons::Icons, ico: Ico, active: bool, tip: &str) -> egui::Response {
    let tex = icons.tex(ui.ctx(), ico);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
    if active {
        ui.painter().rect_filled(rect, 3.0, theme::BTN_PRESSED);
        ui.painter().rect(rect, 3.0, Color32::TRANSPARENT, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(224, 231, 240));
    }
    let pad = 7.0;
    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
    ui.painter().image(tex.id(), rect.shrink(pad), uv, Color32::WHITE);
    resp.on_hover_text(tip)
}

// ---------------------------------------------------------------------------
// status bar
// ---------------------------------------------------------------------------

fn draw_status_bar(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::bottom("status")
        .exact_height(24.0)
        .frame(egui::Frame::none().fill(theme::TAB_BG).stroke(egui::Stroke::new(1.0, theme::BORDER)))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(6.0);
                let path = app.caret_tag_path().join(" \u{25b8} ");
                ui.label(
                    RichText::new(path)
                        .text_style(egui::TextStyle::Name("Status".into()))
                        .color(theme::INK),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(4.0);
                    let zoom_pct = format!("{}%", (app.zoom * 100.0).round() as i32);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(zoom_pct).text_style(egui::TextStyle::Name("Status".into())))
                                .small(),
                        )
                        .clicked()
                    {
                        // cycle zoom
                        app.zoom = if app.zoom >= 1.75 {
                            0.75
                        } else {
                            app.zoom * 1.25
                        };
                    }
                    let mode_hint = match app.mode {
                        Mode::Normal => "Normal",
                        Mode::Tags => "HTML Tags",
                        Mode::Source => "Source",
                        Mode::Preview => "Preview",
                    };
                    ui.label(
                        RichText::new(mode_hint)
                            .text_style(egui::TextStyle::Name("Status".into()))
                            .color(theme::ACCENT_DARK),
                    );
                });
            });
        });
}

// ---------------------------------------------------------------------------
// mode tabs
// ---------------------------------------------------------------------------

fn draw_mode_tabs(ctx: &egui::Context, app: &mut App) {
    use egui::TopBottomPanel;
    TopBottomPanel::bottom("tabs")
        .exact_height(46.0)
        .frame(egui::Frame::none().fill(theme::TAB_BG))
        .show(ctx, |ui| {
            ui.add_space(3.0);
            ui.columns(4, |cols| {
                let defs: [(Ico, &str, Mode); 4] = [
                    (Ico::Normal, "Normal", Mode::Normal),
                    (Ico::Tags, "HTML Tags", Mode::Tags),
                    (Ico::Source, "Source", Mode::Source),
                    (Ico::Preview, "Preview", Mode::Preview),
                ];
                for (i, col) in cols.iter_mut().enumerate() {
                    let (ico, label, mode) = defs[i];
                    let active = app.mode == mode;
                    let tex = app.icons.tex(col.ctx(), ico);
                    let resp = col
                        .add_sized(
                            col.available_size(),
                            egui::Button::image_and_text(
                                egui::Image::new(&tex).max_width(18.0),
                                RichText::new(label).size(13.5),
                            ),
                        )
                        .on_hover_text(format!("Switch to {} mode", label));
                    if active {
                        col.painter().rect_filled(
                            resp.rect,
                            3.0,
                            Color32::from_rgba_premultiplied(62, 111, 168, 60),
                        );
                        col.painter().rect(
                            resp.rect,
                            3.0,
                            Color32::TRANSPARENT,
                            egui::Stroke::new(1.5, theme::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() {
                        app.enter_mode(mode);
                    }
                }
            });
            ui.add_space(2.0);
        });
}

// ---------------------------------------------------------------------------
// menu drawer
// ---------------------------------------------------------------------------

fn draw_menu_drawer(ctx: &egui::Context, app: &mut App) {
    // dim backdrop
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("menu-backdrop"))
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(0, 0, 0, 90));
            if resp.clicked() {
                app.menu_open = false;
                app.menu_root = None;
            }
        });
    let root = app.menu_root;
    egui::Area::new(egui::Id::new("menu-drawer"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(theme::CHROME_RAISED)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.set_height(screen.height());
                    // header
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new("KompoZer").strong().size(16.0).color(theme::ACCENT_DARK));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if icon_btn(ui, &mut app.icons, Ico::Close, 34.0, true).clicked() {
                                app.menu_open = false;
                                app.menu_root = None;
                            }
                        });
                    });
                    ui.separator();
                    match root {
                        None => {
                            for m in MenuId::ALL {
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(288.0, 42.0),
                                    egui::Sense::click(),
                                );
                                let hovered = resp.hovered();
                                ui.painter()
                                    .rect_filled(rect, 2.0, if hovered { Color32::from_rgb(224, 231, 240) } else { Color32::TRANSPARENT });
                                ui.painter().text(
                                    rect.left_center() + Vec2::new(12.0, 0.0),
                                    Align2::LEFT_CENTER,
                                    m.label(),
                                    egui::FontId::proportional(16.0),
                                    theme::INK,
                                );
                                ui.painter().text(
                                    rect.right_center() - Vec2::new(12.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    "\u{203a}",
                                    egui::FontId::proportional(18.0),
                                    theme::BORDER,
                                );
                                if resp.clicked() {
                                    app.menu_root = Some(m);
                                }
                            }
                        }
                        Some(m) => {
                            ui.horizontal(|ui| {
                                if ui.button("\u{2039} Back").clicked() {
                                    app.menu_root = None;
                                }
                                ui.label(RichText::new(m.label()).strong());
                            });
                            ui.separator();
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for item in menu::items(app, m) {
                                        if item.separator_after {
                                            ui.separator();
                                        }
                                        let mut label = RichText::new(&item.label)
                                            .text_style(egui::TextStyle::Name("Menu".into()));
                                        if let Some(checked) = item.checked {
                                            if checked {
                                                label = RichText::new(format!("\u{2713} {}", item.label))
                                                    .text_style(egui::TextStyle::Name("Menu".into()))
                                                    .strong()
                                                    .color(theme::ACCENT);
                                            }
                                        }
                                        let btn = egui::Button::new(label)
                                            .fill(Color32::TRANSPARENT)
                                            .min_size(Vec2::new(276.0, 38.0));
                                        let r = ui.add_enabled(item.enabled, btn);
                                        if r.clicked() && item.enabled {
                                            menu::perform(app, item.action);
                                        }
                                    }
                                });
                        }
                    }
                });
        });
}

// ---------------------------------------------------------------------------
// site manager drawer
// ---------------------------------------------------------------------------

fn draw_site_drawer(ctx: &egui::Context, app: &mut App) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("site-backdrop"))
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(0, 0, 0, 90));
            if resp.clicked() {
                app.site_open = false;
            }
        });
    egui::Area::new(egui::Id::new("site-drawer"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(theme::CHROME_RAISED)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .show(ui, |ui| {
                    ui.set_width(320.0);
                    ui.set_height(screen.height());
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        let tex = app.icons.tex(ui.ctx(), Ico::SiteManager);
                        ui.add(egui::Image::new(&tex).max_width(18.0));
                        ui.label(RichText::new("Site Manager").strong().size(16.0).color(theme::ACCENT_DARK));
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if icon_btn(ui, &mut app.icons, Ico::Close, 34.0, true).clicked() {
                                app.site_open = false;
                            }
                        });
                    });
                    ui.separator();
                    // tabs local / remote
                    let local_ico = app.icons.tex(ui.ctx(), Ico::FolderLocal);
                    let remote_ico = app.icons.tex(ui.ctx(), Ico::FolderRemote);
                    ui.columns(2, |cols| {
                        if cols[0]
                            .add_sized(
                                [cols[0].available_width(), 38.0],
                                egui::Button::image_and_text(
                                    egui::Image::new(&local_ico).max_width(16.0),
                                    RichText::new("Local").size(14.0),
                                ),
                            )
                            .clicked()
                        {
                            app.site_tab = SiteTab::Local;
                        }
                        if cols[1]
                            .add_sized(
                                [cols[1].available_width(), 38.0],
                                egui::Button::image_and_text(
                                    egui::Image::new(&remote_ico).max_width(16.0),
                                    RichText::new("Remote").size(14.0),
                                ),
                            )
                            .clicked()
                        {
                            app.site_tab = SiteTab::Remote;
                        }
                    });
                    ui.separator();
                    match app.site_tab {
                        SiteTab::Local => {
                            // toolbar
                            ui.horizontal(|ui| {
                                if icon_btn(ui, &mut app.icons, Ico::New, 34.0, true).on_hover_text("New page").clicked() {
                                    if app.dirty {
                                        app.dialog = Some(crate::app::Dialog::Confirm {
                                            message: "Save changes to the current page?".into(),
                                            pending: crate::app::PendingAction::NewPage,
                                        });
                                        app.site_open = false;
                                    } else {
                                        app.new_page();
                                        app.toast_now("New page created");
                                    }
                                }
                                if icon_btn(ui, &mut app.icons, Ico::Rename, 34.0, app.path.is_some()).on_hover_text("Save page as").clicked() {
                                    app.dialog = Some(crate::app::Dialog::SaveAs {
                                        name: app
                                            .path
                                            .as_deref()
                                            .and_then(|p| p.rsplit('/').next())
                                            .unwrap_or("page")
                                            .to_string(),
                                    });
                                }
                                if icon_btn(ui, &mut app.icons, Ico::Remove, 34.0, app.path.is_some()).on_hover_text("Delete current page").clicked() {
                                    if let Some(p) = app.path.clone() {
                                        app.delete_file(&p);
                                        app.doc = crate::html::from_html(crate::app::DEFAULT_PAGE);
                                        app.path = None;
                                        app.sync_source();
                                    }
                                }
                                if icon_btn(ui, &mut app.icons, Ico::Upload, 34.0, true).on_hover_text("Publish page (FTP)").clicked() {
                                    app.dialog = Some(crate::app::Dialog::Publish);
                                    app.site_open = false;
                                }
                                if icon_btn(ui, &mut app.icons, Ico::Reload, 34.0, true).on_hover_text("Reload file list").clicked() {
                                    app.toast_now("File list refreshed");
                                }
                            });
                            ui.separator();
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for site in app.sites() {
                                        // site header
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(300.0, 34.0),
                                            egui::Sense::click(),
                                        );
                                        let tex = app.icons.tex(ui.ctx(), Ico::FolderLocal);
                                        ui.painter().image(
                                            tex.id(),
                                            rect.shrink(7.0),
                                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                        ui.painter().text(
                                            rect.left_center() + Vec2::new(38.0, 0.0),
                                            Align2::LEFT_CENTER,
                                            format!("site: {}", site),
                                            egui::FontId::proportional(14.5),
                                            theme::ACCENT_DARK,
                                        );
                                        let _ = resp;
                                        ui.separator();
                                        for file in app.site_files(&site) {
                                            let fname = file.rsplit('/').next().unwrap_or(&file).to_string();
                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(300.0, 34.0),
                                                egui::Sense::click(),
                                            );
                                            let ico = if fname.ends_with(".html") || fname.ends_with(".htm") {
                                                Ico::DocHtml
                                            } else {
                                                Ico::DocText
                                            };
                                            let tex = app.icons.tex(ui.ctx(), ico);
                                            ui.painter().image(
                                                tex.id(),
                                                rect.shrink(8.0),
                                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                            let is_open = app.path.as_deref() == Some(file.as_str());
                                            ui.painter().text(
                                                rect.left_center() + Vec2::new(36.0, 0.0),
                                                Align2::LEFT_CENTER,
                                                fname,
                                                egui::FontId::proportional(14.0),
                                                if is_open { theme::ACCENT } else { theme::INK },
                                            );
                                            if is_open {
                                                ui.painter().rect_filled(rect, 2.0, Color32::from_rgba_premultiplied(62, 111, 168, 50));
                                            }
                                            if resp.clicked() {
                                                if app.dirty {
                                                    app.dialog = Some(crate::app::Dialog::Confirm {
                                                        message: "Save changes to the current page?".into(),
                                                        pending: crate::app::PendingAction::OpenFile(file.clone()),
                                                    });
                                                    app.site_open = false;
                                                } else if app.open_file(&file).is_ok() {
                                                    app.toast_now("Page opened");
                                                    app.site_open = false;
                                                }
                                            }
                                        }
                                    }
                                    ui.add_space(20.0);
                                    if ui
                                        .button("+ New site folder")
                                        .clicked()
                                    {
                                        let n = format!("site{}", app.sites().len() + 1);
                                        let _ = std::fs::create_dir_all(app.data_dir.join("sites").join(&n));
                                        app.toast_now(&format!("Site '{}' created", n));
                                    }
                                });
                        }
                        SiteTab::Remote => {
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if app.ftp.remote.is_empty() {
                                        ui.add_space(20.0);
                                        ui.label(
                                            RichText::new("No remote listing.\nPublish to an FTP server to see its files here.")
                                                .small(),
                                        );
                                    } else {
                                        for f in &app.ftp.remote {
                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(300.0, 34.0),
                                                egui::Sense::click(),
                                            );
                                            let tex = app.icons.tex(ui.ctx(), Ico::FolderRemote);
                                            ui.painter().image(
                                                tex.id(),
                                                rect.shrink(8.0),
                                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                            ui.painter().text(
                                                rect.left_center() + Vec2::new(36.0, 0.0),
                                                Align2::LEFT_CENTER,
                                                f,
                                                egui::FontId::proportional(13.5),
                                                theme::INK,
                                            );
                                            let _ = resp;
                                        }
                                    }
                                    ui.add_space(12.0);
                                    if ui.button("Publish current page...").clicked() {
                                        app.dialog = Some(crate::app::Dialog::Publish);
                                        app.site_open = false;
                                    }
                                });
                        }
                    }
                });
        });
}

// ---------------------------------------------------------------------------
// toast
// ---------------------------------------------------------------------------

fn draw_toast(ctx: &egui::Context, app: &App) {
    if let Some((msg, t, dur)) = &app.toast {
        let elapsed = t.elapsed().as_secs_f64();
        let alpha = ((1.0 - elapsed / dur) * 230.0).clamp(0.0, 230.0) as u8;
        let screen = ctx.screen_rect();
        let text = RichText::new(msg).size(14.0).color(Color32::WHITE);
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -58.0])
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(Color32::from_rgba_premultiplied(30, 34, 42, alpha))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(text);
                    });
            });
    }
}
