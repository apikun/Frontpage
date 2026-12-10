//! Design view: the genuine visual editor. Code view: HTML source editing
//! with line numbers and syntect highlighting.

use egui::{Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, TextEdit, Vec2};
use egui::text::{CCursorRange, CursorRange};

use crate::asset_manager::{TexKey, TextureCache};
use crate::document::*;
use crate::preview::{resolve_path, FlowCtx};
use crate::theme;

/// Everything the editor reports back to the app after a frame.
#[derive(Default)]
pub struct EditorOut {
    /// Pre-mutation document snapshot for undo (set right before mutating).
    pub undo_snapshot: Option<Document>,
    /// Document content changed (dirty + re-sync needed).
    pub doc_changed: bool,
    /// Node index now "selected" (cursor position for inserts).
    pub select_node: Option<usize>,
    /// An image was clicked (enables the resize property bar).
    pub image_clicked: bool,
    /// An inline editor lost focus this frame (exit edit mode).
    pub edit_lost: bool,
    /// An inline editor was focused this frame (enter edit mode).
    pub edit_focused: bool,
    pub cursor_info: String,
    pub clicked_link: Option<String>,
    pub move_node: Option<(usize, i8)>,
    pub delete_node: Option<usize>,
    pub insert_node_after: Option<(usize, Node)>,
    pub open_image_props: Option<usize>,
    pub open_image_link: Option<usize>,
    pub open_cell_bg: Option<(usize, usize, usize)>,
    pub open_table_props: Option<usize>,
    pub list_item_hint: Option<usize>,
    pub cell_hint: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct EditorSel {
    pub node: usize,
    pub edit: bool,
    pub list_item: Option<usize>,
    pub cell: Option<(usize, usize)>,
    pub char_range: Option<(usize, usize)>,
    pub image_mode: bool,
}

impl Default for EditorSel {
    fn default() -> Self {
        Self {
            node: usize::MAX,
            edit: false,
            list_item: None,
            cell: None,
            char_range: None,
            image_mode: false,
        }
    }
}

struct DC<'a> {
    cache: &'a mut TextureCache,
    ctx: &'a egui::Context,
    zoom: f32,
    sel: &'a EditorSel,
    out: &'a mut EditorOut,
    project_root: Option<std::path::PathBuf>,
    page_dir: Option<std::path::PathBuf>,
    pending: &'a [(String, Vec<u8>)],
    text_color: Color32,
    link_color: Color32,
    doc_for_undo: &'a Document,
}

impl<'a> DC<'a> {
    fn snapshot(&mut self) {
        if self.out.undo_snapshot.is_none() {
            self.out.undo_snapshot = Some(self.doc_for_undo.clone());
        }
    }
    fn changed(&mut self) {
        self.out.doc_changed = true;
    }
}

/// Local event collector for one widget (avoids nested closures over DC).
#[allow(dead_code)]
#[derive(Default)]
struct Ev {
    edit_lost: bool,
    commit: Option<Vec<Run>>,
    cursor_info: Option<String>,
    sel_range: Option<(usize, usize)>,
    link: Option<String>,
    select: bool,
    edit_focus: bool,
    cell_rects: Vec<(usize, usize, Rect)>,
    cell_click: Option<(usize, usize)>,
    remove_item: Option<usize>,
    add_item: bool,
}

/// The Design tab: a structured, fully editable visual representation.
#[allow(clippy::too_many_arguments)]
pub fn show_design(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    doc: &mut Document,
    cache: &mut TextureCache,
    zoom: f32,
    sel: &EditorSel,
    out: &mut EditorOut,
    project_root: Option<std::path::PathBuf>,
    page_dir: Option<std::path::PathBuf>,
    pending: &[(String, Vec<u8>)],
) {
    let text_color = doc
        .text_color
        .as_deref()
        .and_then(theme::hex_to_color32)
        .unwrap_or(Color32::BLACK);
    let link_color = doc
        .link_color
        .as_deref()
        .and_then(theme::hex_to_color32)
        .unwrap_or(Color32::from_rgb(0, 0, 238));

    // the page canvas: white (or the page background color) like a real page
    let canvas_bg = doc
        .bg_color
        .as_deref()
        .and_then(theme::hex_to_color32)
        .unwrap_or(Color32::WHITE);
    ui.painter().rect_filled(ui.max_rect(), 0.0, canvas_bg);

    // tile background image if set
    if let Some(img) = doc.bg_image.clone() {
        if let Some(path) = resolve_path(&img, project_root.as_deref(), page_dir.as_deref()) {
            let key = TexKey::File(path);
            if let Some(info) = cache.get(ctx, &key) {
                let painter = ui.painter();
                let full = ui.max_rect();
                let (tw, th) = (info.size.x.max(1.0), info.size.y.max(1.0));
                let mut y = full.top();
                let mut guard = 0;
                while y < full.bottom() && guard < 200 {
                    let mut x = full.left();
                    while x < full.right() && guard < 200 {
                        painter.image(
                            info.id,
                            Rect::from_min_size(Pos2::new(x, y), Vec2::new(tw, th)),
                            Rect::from_min_size(Pos2::ZERO, Vec2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        x += tw;
                        guard += 1;
                    }
                    y += th;
                    guard += 1;
                }
            }
        }
    }

    // pre-frame snapshot used as the undo source for this frame's mutations
    let frame_undo_source = doc.clone();
    let mut dc = DC {
        cache,
        ctx,
        zoom,
        sel,
        out,
        project_root,
        page_dir,
        pending,
        text_color,
        link_color,
        doc_for_undo: &frame_undo_source,
    };

    egui::ScrollArea::vertical()
        .id_source("design_area")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(6.0);

            if doc.nodes.is_empty() {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::click());
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Click here and start typing - or drag GIFs from the gallery",
                    FontId::new(13.0, FontFamily::Proportional),
                    Color32::from_rgb(150, 150, 160),
                );
                if resp.clicked() {
                    doc.nodes
                        .push(Node::Block(Block::paragraph(vec![Run::plain("")])));
                    dc.out.select_node = Some(0);
                    dc.out.edit_focused = true;
                    dc.out.doc_changed = true;
                }
            }

            let count = doc.nodes.len();
            for i in 0..count {
                drop_zone(ui, &mut dc, i);
                let (_left, node) = doc.nodes.split_at_mut(i);
                let node = &mut node[0];
                render_node(ui, &mut dc, node, i);
            }
            drop_zone(ui, &mut dc, count);
            ui.add_space(10.0);
        });
}

fn drop_zone(ui: &mut egui::Ui, dc: &mut DC, index: usize) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());
    if let Some(payload) = egui::DragAndDrop::payload::<crate::app::AssetPayload>(ui.ctx()) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, 2.0, Color32::from_rgb(49, 106, 197));
            if ui.input(|i| i.pointer.any_released()) {
                dc.out.select_node = Some(index);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("design_drop_at"), index);
                    d.insert_temp(egui::Id::new("design_drop_payload"), (*payload).clone());
                });
                egui::DragAndDrop::clear_payload(ui.ctx());
            }
        } else if resp.contains_pointer() {
            ui.painter()
                .rect_filled(rect, 2.0, Color32::from_rgb(160, 190, 235));
        }
    }
}

fn render_node(ui: &mut egui::Ui, dc: &mut DC, node: &mut Node, i: usize) {
    match node {
        Node::Block(b) => render_block(ui, dc, b, i),
        Node::Image(img) => render_image(ui, dc, img, i),
        Node::List { ordered, items } => render_list(ui, dc, ordered, items, i),
        Node::Table(t) => render_table(ui, dc, t, i),
        Node::Rule => {
            let width = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 8.0), Sense::click());
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), rect.center().y),
                    Pos2::new(rect.right(), rect.center().y),
                ],
                Stroke::new(1.0_f32, Color32::from_rgb(128, 128, 128)),
            );
            if dc.sel.node == i {
                ui.painter().rect_stroke(
                    rect.expand(2.0),
                    2.0,
                    Stroke::new(1.2_f32, Color32::from_rgb(49, 106, 197)),
                );
            }
            let resp = ui.interact(rect, egui::Id::new(("rule", i)), Sense::click());
            if resp.clicked() {
                dc.out.select_node = Some(i);
            }
            resp.context_menu(|ui| node_menu(ui, i, dc));
        }
        Node::Counter(digits) => {
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(digits.len() as f32 * 10.0 * dc.zoom + 16.0, 26.0 * dc.zoom),
                Sense::click(),
            );
            ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
            ui.painter()
                .rect_stroke(rect, 0.0, Stroke::new(2.0_f32, Color32::from_rgb(128, 128, 128)));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                digits,
                FontId::new(15.0 * dc.zoom.max(0.5), FontFamily::Monospace),
                Color32::from_rgb(0, 255, 0),
            );
            let resp = resp.on_hover_text("Visitor counter (static text in exported HTML)");
            if resp.clicked() {
                dc.out.select_node = Some(i);
            }
            if dc.sel.node == i {
                ui.painter().rect_stroke(
                    rect.expand(2.0),
                    2.0,
                    Stroke::new(1.2_f32, Color32::from_rgb(49, 106, 197)),
                );
            }
            resp.context_menu(|ui| node_menu(ui, i, dc));
        }
    }
}

fn node_menu(ui: &mut egui::Ui, i: usize, dc: &mut DC) {
    if ui.button("Move Up").clicked() {
        dc.out.move_node = Some((i, -1));
        ui.close_menu();
    }
    if ui.button("Move Down").clicked() {
        dc.out.move_node = Some((i, 1));
        ui.close_menu();
    }
    if ui.button("Delete").clicked() {
        dc.out.delete_node = Some(i);
        ui.close_menu();
    }
    ui.separator();
    if ui.button("Insert Horizontal Rule after").clicked() {
        dc.out.insert_node_after = Some((i, Node::Rule));
        ui.close_menu();
    }
    if ui.button("Insert Visitor Counter after").clicked() {
        dc.out.insert_node_after = Some((i, Node::Counter("000042".to_owned())));
        ui.close_menu();
    }
}

// --------------------------------------------------------------- text blocks

fn family_for(run: &Run) -> FontFamily {
    match run.font.as_deref() {
        Some(name) if name.to_ascii_lowercase().contains("courier") => FontFamily::Monospace,
        _ => match (run.bold, run.italic) {
            (true, true) => FontFamily::Name("fp-bolditalic".into()),
            (true, false) => FontFamily::Name("fp-bold".into()),
            (false, true) => FontFamily::Name("fp-italic".into()),
            _ => FontFamily::Proportional,
        },
    }
}

fn heading_base(kind: BlockKind) -> f32 {
    match kind {
        BlockKind::Heading(level) => match level {
            1 => 28.0,
            2 => 22.0,
            3 => 18.0,
            4 => 16.0,
            5 => 14.0,
            _ => 12.0,
        },
        _ => 14.0,
    }
}

fn render_block(ui: &mut egui::Ui, dc: &mut DC, block: &mut Block, i: usize) {
    let is_selected = dc.sel.node == i;
    let editing = is_selected && dc.sel.edit;
    let base_size = heading_base(block.kind) * dc.zoom;
    let tag = match block.kind {
        BlockKind::Heading(level) => format!("H{}", level),
        BlockKind::Marquee(_) => "MARQUEE".to_owned(),
        BlockKind::Paragraph => String::new(),
    };
    let text_color = dc.text_color;
    let link_color = dc.link_color;
    let _zoom = dc.zoom;

    let mut ev = Ev::default();
    #[allow(unused_assignments)]
    let mut frame_rect = Rect::NOTHING;

    ui.with_layout(
        match block.align {
            Align::Left => egui::Layout::top_down_justified(egui::Align::LEFT),
            Align::Center => egui::Layout::top_down(egui::Align::Center),
            Align::Right => egui::Layout::top_down(egui::Align::RIGHT),
        },
        |ui| {
            ui.set_min_width(ui.available_width());
            if is_selected && !tag.is_empty() && !editing {
                ui.label(
                    egui::RichText::new(tag.clone())
                        .small()
                        .color(Color32::from_rgb(120, 130, 160)),
                );
            }
            if editing {
                let old = runs_to_string(&block.runs);
                let mut buf = old.clone();
                let out = TextEdit::multiline(&mut buf)
                    .desired_width(ui.available_width().max(60.0))
                    .frame(false)
                    .text_color(text_color)
                    .id(egui::Id::new(("block_edit", i)))
                    .show(ui);
                if let Some(cr) = &out.cursor_range {
                    let (a, b) = char_range(cr);
                    ev.cursor_info =
                        Some(format!("Block {} | Char {}", i + 1, cr.primary.ccursor.index));
                    if a != b {
                        ev.sel_range = Some((a, b));
                    }
                } else {
                    ev.cursor_info = Some(format!("Block {}", i + 1));
                }
                if out.response.lost_focus() {
                    if buf != old {
                        ev.commit = Some(edit_text(&block.runs, &buf));
                    }
                    ev.edit_lost = true;
                }
            } else {
                let f = FlowCtx {
                    text_color,
                    link_color,
                    zoom: base_size / 14.0,
                };
                let link = painted_runs(ui, &block.runs, &f, i);
                if let Some(href) = link {
                    ev.link = Some(href);
                }
            }
        },
    );
    frame_rect = ui.min_rect();

    if is_selected && !editing {
        ui.painter().rect_stroke(
            frame_rect.expand(2.0),
            2.0,
            Stroke::new(1.2_f32, Color32::from_rgb(49, 106, 197)),
        );
    }

    let full_resp = ui.interact(
        frame_rect.expand(4.0),
        egui::Id::new(("block", i)),
        Sense::click(),
    );
    if full_resp.double_clicked() {
        dc.out.select_node = Some(i);
        dc.out.edit_focused = true;
    } else if full_resp.clicked() && !editing {
        dc.out.select_node = Some(i);
        dc.out.edit_focused = false;
    }
    full_resp.context_menu(|ui| node_menu(ui, i, dc));

    // merge events
    if let Some(runs) = ev.commit {
        dc.snapshot();
        block.runs = runs;
        dc.changed();
    }
    if let Some(ci) = ev.cursor_info {
        dc.out.cursor_info = ci;
    }
    if let Some((a, b)) = ev.sel_range {
        dc.ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(("sel_range", i)), (a, b));
        });
    }
    if let Some(href) = ev.link {
        dc.out.clicked_link = Some(href);
    }
    if ev.edit_lost {
        dc.out.edit_lost = true;
    }
    if let BlockKind::Marquee(_) = block.kind {
        dc.ctx
            .request_repaint_after(std::time::Duration::from_millis(40));
    }
}

/// Paint runs and report ctrl-clicked links.
fn painted_runs(ui: &mut egui::Ui, runs: &[Run], f: &FlowCtx, i: usize) -> Option<String> {
    let mut clicked: Option<String> = None;
    let lines = split_runs(runs);
    for line in &lines {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for run in line {
                if run.text.is_empty() {
                    continue;
                }
                let size = run.size.unwrap_or(14).max(6) as f32 * f.zoom;
                let family = family_for(run);
                let color = run
                    .color
                    .as_deref()
                    .and_then(theme::hex_to_color32)
                    .unwrap_or(f.text_color);
                let is_link = run.link.is_some();
                let run_color = if is_link { f.link_color } else { color };
                let galley = ui.painter().layout_no_wrap(
                    run.text.clone(),
                    FontId::new(size, family),
                    run_color,
                );
                let sz = galley.size();
                let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());
                if let Some(bg) = &run.bg {
                    if let Some(c) = theme::hex_to_color32(bg) {
                        ui.painter().rect_filled(rect, 0.0, c);
                    }
                }
                ui.painter().galley(rect.min, galley, run_color);
                if run.underline || is_link {
                    let y = rect.bottom() - 1.0;
                    ui.painter().line_segment(
                        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                        Stroke::new(1.0_f32, run_color),
                    );
                }
                if is_link && resp.clicked() {
                    let ctrl = ui.input(|inp| inp.modifiers.ctrl);
                    if ctrl {
                        clicked = run.link.clone();
                    } else {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(egui::Id::new(("link_click", i)), run.link.clone())
                        });
                    }
                }
            }
        });
    }
    let _ = i;
    clicked
}

fn split_runs(runs: &[Run]) -> Vec<Vec<Run>> {
    let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
    for r in runs {
        let parts: Vec<&str> = r.text.split('\n').collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                lines.push(Vec::new());
            }
            if !part.is_empty() {
                let mut rr = r.clone();
                rr.text = part.to_string();
                lines.last_mut().unwrap().push(rr);
            }
        }
    }
    lines
}

fn char_range(cr: &CursorRange) -> (usize, usize) {
    let a = cr.primary.ccursor.index;
    let b = cr.secondary.ccursor.index;
    (a.min(b), a.max(b))
}

// --------------------------------------------------------------- images

fn render_image(ui: &mut egui::Ui, dc: &mut DC, img: &mut ImageNode, i: usize) {
    let is_selected = dc.sel.node == i;
    let image_mode = dc.sel.image_mode;
    let key_opt = crate::preview::resolve_image_key(
        &img.src,
        dc.project_root.as_deref(),
        dc.page_dir.as_deref(),
        dc.pending,
    );
    let info = key_opt.as_ref().and_then(|k| dc.cache.get(dc.ctx, k));
    let (nat_w, nat_h) = match &info {
        Some(inf) => (inf.size.x, inf.size.y),
        None => (120.0, 80.0),
    };

    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
        match &info {
            Some(inf) => {
                let w = img.width.map(|v| v as f32).unwrap_or(inf.size.x) * dc.zoom;
                let h = img.height.map(|v| v as f32).unwrap_or(inf.size.y) * dc.zoom;
                let (rect, resp) = ui
                    .allocate_exact_size(Vec2::new(w.max(8.0), h.max(8.0)), Sense::click());
                ui.painter().image(
                    inf.id,
                    rect,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                resp.on_hover_text(format!("{} ({})", img.alt, img.src));
            }
            None => {
                crate::preview::missing_image_box(ui, &img.src, &img.alt, dc.zoom);
            }
        }
    });

    // selection interaction uses the area we just laid out
    let area_rect = ui.min_rect();
    let resp = ui.interact(area_rect, egui::Id::new(("image", i)), Sense::click());
    if resp.clicked() {
        dc.out.select_node = Some(i);
        dc.out.image_clicked = true;
        dc.out.edit_focused = false;
    }
    if is_selected {
        ui.painter().rect_stroke(
            area_rect.expand(3.0),
            2.0,
            Stroke::new(1.5_f32, Color32::from_rgb(49, 106, 197)),
        );
    }
    resp.context_menu(|ui| {
        if ui.button("Image Properties...").clicked() {
            dc.out.open_image_props = Some(i);
            ui.close_menu();
        }
        node_menu(ui, i, dc);
    });

    if is_selected && image_mode {
        let mut dirty = false;
        ui.horizontal(|ui| {
            ui.label("W:");
            let mut wv = img.width.unwrap_or(nat_w as u32) as i32;
            if ui
                .add(egui::DragValue::new(&mut wv).speed(1.0).clamp_range(1..=4000))
                .changed()
            {
                img.width = Some(wv.max(1) as u32);
                dirty = true;
            }
            ui.label("H:");
            let mut hv = img.height.unwrap_or(nat_h as u32) as i32;
            if ui
                .add(egui::DragValue::new(&mut hv).speed(1.0).clamp_range(1..=4000))
                .changed()
            {
                img.height = Some(hv.max(1) as u32);
                dirty = true;
            }
            if ui.small_button("Actual size").clicked() {
                img.width = None;
                img.height = None;
                dirty = true;
            }
            if ui.small_button("+10").clicked() {
                img.width = Some(img.width.unwrap_or(nat_w as u32) + 10);
                img.height = Some(img.height.unwrap_or(nat_h as u32) + 10);
                dirty = true;
            }
            if ui.small_button("-10").clicked() {
                img.width = Some(img.width.unwrap_or(nat_w as u32).saturating_sub(10).max(1));
                img.height = Some(img.height.unwrap_or(nat_h as u32).saturating_sub(10).max(1));
                dirty = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Alt:");
            if ui.text_edit_singleline(&mut img.alt).changed() {
                dirty = true;
            }
            if ui.button("Link...").clicked() {
                dc.out.open_image_link = Some(i);
            }
        });
        if dirty {
            dc.snapshot();
            dc.changed();
        }
    }
}

// --------------------------------------------------------------- lists

fn render_list(
    ui: &mut egui::Ui,
    dc: &mut DC,
    ordered: &bool,
    items: &mut Vec<Vec<Run>>,
    i: usize,
) {
    let is_selected = dc.sel.node == i;
    let editing_enabled = is_selected && dc.sel.edit;
    let sel_item = dc.sel.list_item;
    let text_color = dc.text_color;
    let link_color = dc.link_color;
    let zoom = dc.zoom;

    let mut ev = Ev::default();
    let mut remove_item: Option<usize> = None;

    for (li, item) in items.iter_mut().enumerate() {
        let editing = editing_enabled && sel_item == Some(li);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let marker = if *ordered {
                format!("{}.", li + 1)
            } else {
                "\u{2022}".to_owned()
            };
            ui.label(
                egui::RichText::new(marker)
                    .size(14.0 * zoom)
                    .color(text_color),
            );
            if editing {
                let old = runs_to_string(item);
                let mut buf = old.clone();
                let out = TextEdit::multiline(&mut buf)
                    .desired_width((ui.available_width() * 0.8).max(80.0))
                    .frame(false)
                    .text_color(text_color)
                    .id(egui::Id::new(("item_edit", i, li)))
                    .show(ui);
                if let Some(cr) = &out.cursor_range {
                    let (a, b) = char_range(cr);
                    ev.cursor_info = Some(format!(
                        "List item {} | Char {}",
                        li + 1,
                        cr.primary.ccursor.index
                    ));
                    if a != b {
                        ev.sel_range = Some((a, b));
                    }
                }
                if out.response.lost_focus() {
                    if buf != old {
                        ev.commit = Some(edit_text(item, &buf));
                        ev.select = false;
                    }
                    ev.edit_lost = true;
                }
            } else {
                let f = FlowCtx {
                    text_color,
                    link_color,
                    zoom,
                };
                let link = painted_runs(ui, item, &f, i);
                if let Some(href) = link {
                    ev.link = Some(href);
                }
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 16.0), Sense::click());
                let _ = rect;
                if resp.clicked() {
                    ev.select = true;
                    ev.edit_focus = true;
                }
            }
            if is_selected && ui.small_button("x").on_hover_text("Remove item").clicked() {
                remove_item = Some(li);
            }
        });
    }

    if is_selected {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            if ui.small_button("add item").clicked() {
                ev.add_item = true;
            }
        });
        ui.painter().rect_stroke(
            ui.min_rect().expand(2.0),
            2.0,
            Stroke::new(1.2_f32, Color32::from_rgb(49, 106, 197)),
        );
    }
    ui.interact(ui.min_rect(), egui::Id::new(("list", i)), Sense::click())
        .context_menu(|ui| node_menu(ui, i, dc));

    // merge
    if let Some(li) = remove_item {
        if items.len() > 1 {
            dc.snapshot();
            items.remove(li);
            dc.changed();
        }
    }
    if ev.add_item {
        dc.snapshot();
        items.push(vec![Run::plain("")]);
        dc.changed();
        dc.out.select_node = Some(i);
        dc.out.edit_focused = true;
        dc.out.list_item_hint = Some(items.len() - 1);
    }
    if let Some(runs) = ev.commit {
        // commit applies to the currently edited item
        let li = sel_item.unwrap_or(0).min(items.len().saturating_sub(1));
        dc.snapshot();
        items[li] = runs;
        dc.changed();
    }
    if let Some(ci) = ev.cursor_info {
        dc.out.cursor_info = ci;
    }
    if let Some((a, b)) = ev.sel_range {
        dc.ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(("sel_range", i)), (a, b));
        });
    }
    if let Some(href) = ev.link {
        dc.out.clicked_link = Some(href);
    }
    if ev.select {
        dc.out.select_node = Some(i);
        dc.out.edit_focused = ev.edit_focus;
    }
    if ev.edit_lost {
        dc.out.edit_lost = true;
    }
}

// --------------------------------------------------------------- tables

fn render_table(ui: &mut egui::Ui, dc: &mut DC, t: &mut TableNode, i: usize) {
    let is_selected = dc.sel.node == i;
    let editing_enabled = is_selected && dc.sel.edit;
    let sel_cell = dc.sel.cell;
    let border_c = if t.border > 0 {
        Color32::from_rgb(80, 80, 80)
    } else {
        Color32::TRANSPARENT
    };
    let tbl_bg = t.bg.as_deref().and_then(theme::hex_to_color32);
    let text_color = dc.text_color;
    let link_color = dc.link_color;
    let zoom = dc.zoom;

    if let Some(cap) = t.caption.clone() {
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(cap).size(12.0 * zoom));
        });
    }

    let mut ev = Ev::default();
    let mut clear_cell: Option<(usize, usize)> = None;

    /// per-cell collector (avoids nested mutable borrows)
    struct CellEv {
        commit: Option<Vec<Run>>,
        cursor_info: Option<String>,
        sel_range: Option<(usize, usize)>,
        link: Option<String>,
        click: Option<(usize, usize)>,
        edit_focus: bool,
        edit_lost: bool,
    }
    impl Default for CellEv {
        fn default() -> Self {
            Self {
                commit: None,
                cursor_info: None,
                sel_range: None,
                link: None,
                click: None,
                edit_focus: false,
                edit_lost: false,
            }
        }
    }

    for (ri, row) in t.rows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            for (ci, cell) in row.cells.iter_mut().enumerate() {
                let sel_here = editing_enabled && sel_cell == Some((ri, ci));
                let cell_bg = cell
                    .bg
                    .as_deref()
                    .and_then(theme::hex_to_color32)
                    .or(tbl_bg)
                    .unwrap_or(Color32::WHITE);
                let avail_w = ui.available_width().max(300.0);
                let w = (avail_w * 0.24).clamp(70.0, 240.0);

                let inner = egui::Frame::default()
                    .fill(cell_bg)
                    .stroke(Stroke::new(if t.border > 0 { 1.0 } else { 0.0_f32 }, border_c))
                    .inner_margin(4.0);
                let mut cev = CellEv::default();
                // Frame::show is a closure - keep DC out of it; use cev
                let fr = inner.show(ui, |ui| {
                    ui.set_min_size(Vec2::new(w - 8.0, 0.0));
                    if sel_here {
                        let old = cell.text();
                        let mut buf = old.clone();
                        let out = TextEdit::multiline(&mut buf)
                            .desired_width(w - 12.0)
                            .frame(false)
                            .text_color(text_color)
                            .id(egui::Id::new(("cell_edit", i, ri, ci)))
                            .show(ui);
                        if let Some(cr) = &out.cursor_range {
                            let (a, b) = char_range(cr);
                            cev.cursor_info = Some(format!(
                                "Cell {},{} | Char {}",
                                ri + 1,
                                ci + 1,
                                cr.primary.ccursor.index
                            ));
                            if a != b {
                                cev.sel_range = Some((a, b));
                            }
                        }
                        if out.response.lost_focus() {
                            if buf != old {
                                cev.commit = Some(edit_text(&cell.runs, &buf));
                            }
                            cev.edit_lost = true;
                        }
                    } else {
                        let f = FlowCtx {
                            text_color,
                            link_color,
                            zoom,
                        };
                        let link = painted_runs(ui, &cell.runs, &f, i);
                        if let Some(href) = link {
                            cev.link = Some(href);
                        }
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(w - 12.0, 14.0), Sense::click());
                        let _ = rect;
                        if resp.clicked() {
                            cev.click = Some((ri, ci));
                            cev.edit_focus = true;
                        }
                    }
                });
                let frame_rect = fr.response.rect;
                ev.cell_rects.push((ri, ci, frame_rect));
                if let Some(runs) = cev.commit {
                    ev.commit = Some(runs);
                }
                if let Some(cinfo) = cev.cursor_info {
                    ev.cursor_info = Some(cinfo);
                }
                if let Some(sr) = cev.sel_range {
                    ev.sel_range = Some(sr);
                }
                if let Some(l) = cev.link {
                    ev.link = Some(l);
                }
                if let Some(cl) = cev.click {
                    ev.cell_click = Some(cl);
                }
                if cev.edit_focus {
                    ev.edit_focus = true;
                }
                if cev.edit_lost {
                    ev.edit_lost = true;
                }
            }
        });
    }

    // per-cell interactions (outside closures so DC is borrowed once)
    for (ri, ci, rect) in ev.cell_rects.clone() {
        let resp = ui.interact(
            rect,
            egui::Id::new(("cell", i, ri, ci)),
            Sense::click(),
        );
        if resp.clicked() && !(editing_enabled && sel_cell == Some((ri, ci))) {
            dc.out.select_node = Some(i);
            dc.out.cell_hint = Some((ri, ci));
            dc.out.edit_focused = false;
        }
        resp.context_menu(|ui| {
            ui.label(format!("Cell {},{}", ri + 1, ci + 1));
            if ui.button("Cell background...").clicked() {
                dc.out.open_cell_bg = Some((i, ri, ci));
                ui.close_menu();
            }
            if ui.button("Clear cell text").clicked() {
                clear_cell = Some((ri, ci));
                ui.close_menu();
            }
        });
    }

    if is_selected {
        let mut dirty = false;
        ui.horizontal(|ui| {
            if ui
                .small_button("+ Row")
                .on_hover_text("Add row at the bottom")
                .clicked()
            {
                let ncols = t.rows.first().map(|r| r.cells.len()).unwrap_or(2);
                t.rows.push(TableRow {
                    cells: (0..ncols).map(|_| TableCell::empty()).collect(),
                });
                dirty = true;
            }
            if ui.small_button("+ Col").clicked() {
                for row in &mut t.rows {
                    row.cells.push(TableCell::empty());
                }
                dirty = true;
            }
            if ui.small_button("- Row").clicked() && t.rows.len() > 1 {
                t.rows.pop();
                dirty = true;
            }
            if ui.small_button("- Col").clicked() {
                let min_cols = t.rows.iter().map(|r| r.cells.len()).min().unwrap_or(1);
                if min_cols > 1 {
                    for row in &mut t.rows {
                        row.cells.pop();
                    }
                    dirty = true;
                }
            }
            if ui.small_button("Table properties...").clicked() {
                dc.out.open_table_props = Some(i);
            }
        });
        if dirty {
            dc.snapshot();
            dc.changed();
        }
        ui.painter().rect_stroke(
            ui.min_rect().expand(2.0),
            2.0,
            Stroke::new(1.2_f32, Color32::from_rgb(49, 106, 197)),
        );
    }
    ui.add_space(2.0);

    if let Some((ri, ci)) = clear_cell {
        if let Some(row) = t.rows.get_mut(ri) {
            if let Some(cell) = row.cells.get_mut(ci) {
                dc.snapshot();
                cell.runs = vec![Run::plain("")];
                dc.changed();
            }
        }
    }
    if let Some(runs) = ev.commit {
        let (ri, ci) = sel_cell.unwrap_or((0, 0));
        if let Some(row) = t.rows.get_mut(ri) {
            if let Some(cell) = row.cells.get_mut(ci) {
                dc.snapshot();
                cell.runs = runs;
                dc.changed();
            }
        }
    }
    if let Some(ci_info) = ev.cursor_info {
        dc.out.cursor_info = ci_info;
    }
    if let Some((a, b)) = ev.sel_range {
        dc.ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(("sel_range", i)), (a, b));
        });
    }
    if let Some(href) = ev.link {
        dc.out.clicked_link = Some(href);
    }
    if let Some(cell) = ev.cell_click {
        dc.out.select_node = Some(i);
        dc.out.cell_hint = Some(cell);
        dc.out.edit_focused = true;
    }
    if ev.edit_lost {
        dc.out.edit_lost = true;
    }
}

// ================================================================ CODE VIEW

/// The Code tab. Returns (status line).
pub fn show_code(
    ui: &mut egui::Ui,
    page_code: &mut String,
    code_changed: &mut bool,
    cursor: &mut usize,
    code_font_size: f32,
    show_line_numbers: bool,
    edit_mode: &mut bool,
) -> String {
    let mut status = String::new();
    egui::ScrollArea::both()
        .id_source("code_area")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(if *edit_mode {
                        "EDIT MODE - typing changes the source directly"
                    } else {
                        "HIGHLIGHTED VIEW - click Edit (or double-click the code) to start typing"
                    })
                    .small()
                    .color(Color32::from_rgb(150, 160, 180)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.toggle_value(edit_mode, "Edit")
                        .on_hover_text("Toggle between highlighted view and direct editing");
                });
            });
            ui.separator();

            let theme = egui_extras::syntax_highlighting::CodeTheme::dark();
            let mut job =
                egui_extras::syntax_highlighting::highlight(ui.ctx(), &theme, page_code, "html");
            job.wrap.max_width = f32::INFINITY;
            let galley = ui.ctx().fonts(|f| f.layout_job(job));
            let mono = FontId::new(code_font_size, FontFamily::Monospace);
            let char_w = ui
                .ctx()
                .fonts(|f| {
                    f.layout_no_wrap("0".repeat(20), mono, Color32::WHITE)
                        .size()
                        .x
                        / 20.0
                })
                .max(1.0);
            let line_h = galley
                .rows
                .first()
                .map(|r| r.rect.height())
                .unwrap_or(code_font_size * 1.3);

            if !*edit_mode {
                let text_left = ui.max_rect().left() + if show_line_numbers { 52.0 } else { 8.0 };
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(
                        (galley.size().x + 120.0).max(ui.available_width()),
                        galley.size().y + line_h * 1.5,
                    ),
                    Sense::click(),
                );
                let painter = ui.painter_at(ui.max_rect());
                if show_line_numbers {
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(ui.max_rect().left(), ui.max_rect().top()),
                            Pos2::new(ui.max_rect().left() + 44.0, ui.max_rect().bottom()),
                        ),
                        0.0,
                        Color32::from_rgb(32, 34, 44),
                    );
                }
                let mut line_no = 1u32;
                let base_y = rect.min.y;
                for row in galley.rows.iter() {
                    let y = base_y + row.rect.min.y;
                    if show_line_numbers && !row.glyphs.is_empty() {
                        painter.text(
                            Pos2::new(ui.max_rect().left() + 40.0, y + row.rect.height() / 2.0),
                            egui::Align2::RIGHT_CENTER,
                            format!("{}", line_no),
                            FontId::new(
                                (code_font_size - 1.0).max(8.0),
                                FontFamily::Monospace,
                            ),
                            Color32::from_rgb(110, 120, 140),
                        );
                    }
                    if row.ends_with_newline {
                        line_no += 1;
                    }
                }
                painter.galley(
                    Pos2::new(text_left, base_y),
                    galley.clone(),
                    Color32::from_rgb(216, 220, 230),
                );
                if resp.double_clicked() {
                    if let Some(pos) = ui.input(|i| i.pointer.press_origin()) {
                        let rel_y = (pos.y - base_y).max(0.0);
                        let row_idx = (rel_y / line_h.max(1.0)) as usize;
                        let mut char_idx = 0usize;
                        let mut line = 0usize;
                        for row in galley.rows.iter() {
                            if line >= row_idx {
                                break;
                            }
                            if row.ends_with_newline {
                                char_idx += 1;
                                line += 1;
                            }
                        }
                        let rel_x = (pos.x - text_left).max(0.0);
                        let col = (rel_x / char_w) as usize;
                        char_idx +=
                            col.min(galley.rows.get(row_idx).map(|r| r.glyphs.len()).unwrap_or(0));
                        *cursor = char_idx.min(page_code.len());
                    }
                    *edit_mode = true;
                }
                let (line, col) = line_col(page_code, *cursor);
                status = format!("Line {}, Col {}", line, col);
            } else {
                let edit_id = egui::Id::new("code_edit");
                let mut state =
                    egui::widgets::text_edit::TextEditState::load(ui.ctx(), edit_id)
                        .unwrap_or_default();
                #[allow(deprecated)]
                state.set_ccursor_range(Some(CCursorRange::one(egui::text::CCursor::new(
                    (*cursor).min(page_code.len()),
                ))));
                state.store(ui.ctx(), edit_id);

                let before = page_code.clone();
                let edit = TextEdit::multiline(page_code)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .code_editor()
                    .frame(false)
                    .id(edit_id)
                    .show(ui);
                if *page_code != before {
                    *code_changed = true;
                }
                if let Some(cr) = &edit.cursor_range {
                    *cursor = cr.primary.ccursor.index.min(page_code.len());
                }
                if show_line_numbers {
                    let painter = ui.painter_at(ui.max_rect());
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(ui.max_rect().left(), ui.max_rect().top()),
                            Pos2::new(ui.max_rect().left() + 44.0, ui.max_rect().bottom()),
                        ),
                        0.0,
                        Color32::from_rgb(32, 34, 44),
                    );
                    let mut line_no = 1u32;
                    for row in edit.galley.rows.iter() {
                        if row.glyphs.is_empty() && !row.ends_with_newline {
                            continue;
                        }
                        let y = edit.galley_pos.y + row.rect.min.y;
                        painter.text(
                            Pos2::new(ui.max_rect().left() + 40.0, y + row.rect.height() / 2.0),
                            egui::Align2::RIGHT_CENTER,
                            format!("{}", line_no),
                            FontId::new(
                                (code_font_size - 1.0).max(8.0),
                                FontFamily::Monospace,
                            ),
                            Color32::from_rgb(110, 120, 140),
                        );
                        if row.ends_with_newline {
                            line_no += 1;
                        }
                    }
                }
                let (line, col) = line_col(page_code, *cursor);
                status = format!("Line {}, Col {}", line, col);
            }
        });
    status
}

fn line_col(text: &str, upto: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    let bytes = text.as_bytes();
    let upto = upto.min(bytes.len());
    for b in &bytes[..upto] {
        if *b == b'\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}
