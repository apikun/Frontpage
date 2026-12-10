//! Preview view: renders the actual HTML source (parsed through html::parse)
//! with a lightweight egui-based renderer. Supports headings, paragraphs,
//! links, images (incl. animated GIFs), tables, lists, background colors and
//! images, text formatting, marquees and counters.

use egui::{Align as EguiAlign, Color32, FontFamily, FontId, Layout, Rect, Sense, Stroke, Vec2};

use crate::asset_manager::{TexKey, TextureCache};
use crate::document::*;
use crate::theme;

pub struct FlowCtx {
    pub text_color: Color32,
    pub link_color: Color32,
    pub zoom: f32,
}

/// Render runs as flowing text; returns the clicked link (if clickable).
pub fn flow_runs(
    ui: &mut egui::Ui,
    runs: &[Run],
    f: &FlowCtx,
    clickable: bool,
) -> Option<String> {
    let mut clicked: Option<String> = None;
    let lines: Vec<Vec<Run>> = split_lines(runs);
    for (li, line) in lines.iter().enumerate() {
        if li > 0 {
            ui.add_space(1.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for run in line {
                let size = run.size.unwrap_or(14).max(6) as f32 * f.zoom;
                let family = match run.font.as_deref() {
                    Some(name) if name.to_ascii_lowercase().contains("courier") => {
                        FontFamily::Monospace
                    }
                    _ => match (run.bold, run.italic) {
                        (true, true) => FontFamily::Name("fp-bolditalic".into()),
                        (true, false) => FontFamily::Name("fp-bold".into()),
                        (false, true) => FontFamily::Name("fp-italic".into()),
                        _ => FontFamily::Proportional,
                    },
                };
                let color = run
                    .color
                    .as_deref()
                    .and_then(theme::hex_to_color32)
                    .unwrap_or(f.text_color);
                let font = FontId::new(size, family);
                let is_link = run.link.is_some();
                let run_color = if is_link { f.link_color } else { color };

                if run.text.is_empty() {
                    continue;
                }
                let galley = ui
                    .painter()
                    .layout_no_wrap(run.text.clone(), font, run_color);
                let sz = galley.size();
                let (rect, resp) = ui.allocate_exact_size(sz, {
                    if clickable && is_link {
                        Sense::click()
                    } else {
                        Sense::hover()
                    }
                });
                // background highlight
                if let Some(bg) = &run.bg {
                    if let Some(c) = theme::hex_to_color32(bg) {
                        ui.painter().rect_filled(rect, 0.0, c);
                    }
                }
                ui.painter().galley(rect.min, galley.clone(), run_color);
                // manual underline (egui has no per-run underline on painted galleys)
                if run.underline || is_link {
                    let y = rect.bottom() - 1.0;
                    ui.painter().line_segment(
                        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                        egui::Stroke::new(1.0_f32, run_color),
                    );
                }
                if clickable && is_link && resp.clicked() {
                    clicked = run.link.clone();
                }
            }
        });
    }
    clicked
}

fn split_lines(runs: &[Run]) -> Vec<Vec<Run>> {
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

fn align_layout(align: Align) -> Layout {
    match align {
        Align::Left => Layout::top_down_justified(egui::Align::LEFT),
        Align::Center => Layout::top_down(EguiAlign::Center),
        Align::Right => Layout::top_down(EguiAlign::RIGHT),
    }
}

fn heading_size(level: u8, zoom: f32) -> f32 {
    let base = match level {
        1 => 28.0,
        2 => 22.0,
        3 => 18.0,
        4 => 16.0,
        5 => 14.0,
        _ => 12.0,
    };
    base * zoom
}

/// The Preview tab.
#[allow(clippy::too_many_arguments)]
pub fn show_preview(ui: &mut egui::Ui, ctx: &egui::Context, doc: &Document, cache: &mut TextureCache, zoom: f32, project_root: Option<&std::path::Path>, page_dir: Option<&std::path::Path>, pending: &[(String, Vec<u8>)], open_link: &mut Vec<String>) {
    let bg = doc
        .bg_color
        .as_deref()
        .and_then(theme::hex_to_color32)
        .unwrap_or(Color32::WHITE);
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
    let f = FlowCtx {
        text_color,
        link_color,
        zoom,
    };

    // page background color
    let painter0 = ui.painter();
    painter0.rect_filled(ui.max_rect(), 0.0, bg);

    // background image tiling
    let mut bg_key: Option<TexKey> = None;
    if let Some(img) = &doc.bg_image {
        if let Some(path) = resolve_path(img, project_root, page_dir) {
            bg_key = Some(TexKey::File(path));
        }
    }
    if let Some(key) = &bg_key {
        if let Some(info) = cache.get(ctx, key) {
            let painter = ui.painter();
            let full = ui.max_rect();
            let (tw, th) = (info.size.x.max(1.0), info.size.y.max(1.0));
            let mut y = full.top();
            let mut guard = 0;
            while y < full.bottom() && guard < 300 {
                let mut x = full.left();
                while x < full.right() && guard < 300 {
                    painter.image(
                        info.id,
                        Rect::from_min_size(
                            egui::pos2(x, y),
                            Vec2::new(tw.min(full.width()), th.min(full.height())),
                        ),
                        Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1.0, 1.0)),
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

    let mut has_marquee = false;
    let mut clicked_link: Option<String> = None;
    egui::ScrollArea::vertical()
        .id_source("preview_area")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);
            for node in &doc.nodes {
                match node {
                    Node::Block(b) => {
                        if let BlockKind::Marquee(_) = b.kind {
                            has_marquee = true;
                        }
                        match b.kind {
                            BlockKind::Heading(level) => {
                                let f2 = FlowCtx {
                                    text_color,
                                    link_color,
                                    zoom: zoom * heading_size(level, 1.0) / 14.0,
                                };
                                ui.with_layout(align_layout(b.align), |ui| {
                                    if let Some(l) = flow_runs(ui, &b.runs, &f2, true) {
                                        clicked_link = Some(l);
                                    }
                                });
                                ui.add_space(2.0);
                            }
                            BlockKind::Paragraph => {
                                ui.with_layout(align_layout(b.align), |ui| {
                                    if let Some(l) = flow_runs(ui, &b.runs, &f, true) {
                                        clicked_link = Some(l);
                                    }
                                });
                                ui.add_space(2.0);
                            }
                            BlockKind::Marquee(speed) => {
                                marquee(ui, b, text_color, zoom, speed);
                            }
                        }
                    }
                    Node::Image(img) => {
                        ui.with_layout(align_layout(Align::Center), |ui| {
                            let key_opt = resolve_image_key(
                                &img.src,
                                project_root,
                                page_dir,
                                pending,
                            );
                            let info = key_opt.as_ref().and_then(|k| cache.get(ctx, k));
                            if let Some(inf) = info {
                                // Size: explicit width/height win; otherwise keep
                                // the natural aspect ratio.
                                let (w, h) = match (img.width, img.height) {
                                    (Some(w), Some(h)) => (w as f32, h as f32),
                                    (Some(w), None) => {
                                        (w as f32, w as f32 * inf.size.y / inf.size.x.max(1.0))
                                    }
                                    (None, Some(h)) => {
                                        (h as f32 * inf.size.x / inf.size.y.max(1.0), h as f32)
                                    }
                                    _ => (inf.size.x, inf.size.y),
                                };
                                let size =
                                    Vec2::new((w * zoom).max(4.0), (h * zoom).max(4.0));
                                let (rect, resp) =
                                    ui.allocate_exact_size(size, Sense::hover());
                                ui.painter().image(
                                    inf.id,
                                    rect,
                                    Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        Vec2::new(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                                resp.on_hover_text(&img.alt);
                            } else {
                                missing_image_box(ui, &img.src, &img.alt, zoom);
                            }
                        });
                    }
                    Node::List { ordered, items } => {
                        let marker_font = FontId::new(14.0 * zoom, FontFamily::Proportional);
                        for (i, item) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_space(16.0 * zoom);
                                let marker = if *ordered {
                                    format!("{}.", i + 1)
                                } else {
                                    "\u{2022}".to_owned()
                                };
                                ui.painter().text(
                                    ui.cursor().min,
                                    egui::Align2::LEFT_TOP,
                                    marker,
                                    marker_font.clone(),
                                    text_color,
                                );
                                ui.allocate_space(Vec2::new(18.0 * zoom, 14.0 * zoom));
                                if let Some(l) = flow_runs(ui, item, &f, true) {
                                    clicked_link = Some(l);
                                }
                            });
                        }
                        ui.add_space(2.0);
                    }
                    Node::Table(t) => {
                        let avail = ui.available_width() * (t.width_pct as f32 / 100.0).clamp(0.2, 1.0);
                        let border_c = if t.border > 0 {
                            Color32::from_rgb(80, 80, 80)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let tbl_bg = t.bg.as_deref().and_then(theme::hex_to_color32);
                        egui::Grid::new(egui::Id::new("preview_table").with(ui.next_auto_id()))
                            .num_columns(t.rows.iter().map(|r| r.cells.len()).max().unwrap_or(1))
                            .min_col_width(8.0)
                            .spacing([0.0, 0.0])
                            .show(ui, |ui| {
                                if let Some(cap) = &t.caption {
                                    ui.with_layout(align_layout(Align::Center), |ui| {
                                        ui.label(egui::RichText::new(cap).size(12.0 * zoom));
                                    });
                                    ui.end_row();
                                }
                                for row in &t.rows {
                                    for cell in &row.cells {
                                        let cell_bg = cell
                                            .bg
                                            .as_deref()
                                            .and_then(theme::hex_to_color32)
                                            .or(tbl_bg);
                                        egui::Frame::default()
                                            .fill(cell_bg.unwrap_or(Color32::TRANSPARENT))
                                            .stroke(egui::Stroke::new(if t.border > 0 { 1.0 } else { 0.0_f32 }, border_c))
                                            .inner_margin(4.0)
                                            .show(ui, |ui| {
                                                ui.set_min_width(avail / t.rows.first().map(|r| r.cells.len()).unwrap_or(1).max(1) as f32 * 0.5);
                                                let cf = FlowCtx {
                                                    text_color,
                                                    link_color,
                                                    zoom,
                                                };
                                                flow_runs(ui, &cell.runs, &cf, true);
                                            });
                                    }
                                    ui.end_row();
                                }
                            });
                        ui.add_space(2.0);
                    }
                    Node::Rule => {
                        let width = ui.available_width();
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                egui::pos2(rect.left(), rect.center().y),
                                egui::pos2(rect.right(), rect.center().y),
                            ],
                            egui::Stroke::new(1.0_f32, Color32::from_rgb(128, 128, 128)),
                        );
                    }
                    Node::Counter(digits) => {
                        ui.with_layout(align_layout(Align::Left), |ui| {
                            let font = FontId::new(15.0 * zoom, FontFamily::Monospace);
                            let galley = ui
                                .painter()
                                .layout_no_wrap(digits.clone(), font, Color32::from_rgb(0, 255, 0));
                            let mut size = galley.size();
                            size += Vec2::new(16.0, 10.0);
                            let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
                            ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
                            ui.painter().rect_stroke(
                                rect,
                                0.0,
                                egui::Stroke::new(2.0_f32, Color32::from_rgb(128, 128, 128)),
                            );
                            ui.painter().galley(
                                rect.min + Vec2::new(8.0, 5.0),
                                galley,
                                Color32::from_rgb(0, 255, 0),
                            );
                            resp.on_hover_text("Visitor counter");
                        });
                    }
                }
            }
            ui.add_space(8.0);
        });

    if has_marquee {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    if let Some(l) = clicked_link {
        open_link.push(l);
    }
}

fn marquee(ui: &mut egui::Ui, b: &Block, text_color: Color32, zoom: f32, speed: u32) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 20.0 * zoom), Sense::hover());
    resp.on_hover_text("<marquee>");
    let painter = ui.painter_at(rect);
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0_f32, Color32::from_rgb(180, 180, 180)));
    let text = crate::document::runs_to_string(&b.runs);
    let font = FontId::new(14.0 * zoom, FontFamily::Proportional);
    let galley = painter.layout_no_wrap(text, font, text_color);
    let tw = galley.size().x.max(1.0);
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f32())
        .unwrap_or(0.0);
    let total = tw + width + 40.0;
    let x = width - ((elapsed * speed as f32 * 12.0) % total);
    let clip = rect;
    painter.with_clip_rect(clip).galley(
        egui::pos2(rect.left() + x.max(0.0), rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
}

/// Resolve an image source to a texture key, preferring assets that only
/// exist in memory (pending) so freshly inserted images render before the
/// page is saved.
pub fn resolve_image_key(
    src: &str,
    project_root: Option<&std::path::Path>,
    page_dir: Option<&std::path::Path>,
    pending: &[(String, Vec<u8>)],
) -> Option<TexKey> {
    for (rel, bytes) in pending {
        if rel == src {
            let name = src.rsplit('/').next().unwrap_or(src).to_owned();
            return Some(TexKey::Bytes(std::sync::Arc::new(bytes.clone()), name));
        }
    }
    resolve_path(src, project_root, page_dir).map(TexKey::File)
}

/// Placeholder shown when an image file cannot be found at all.
pub fn missing_image_box(ui: &mut egui::Ui, src: &str, alt: &str, zoom: f32) {
    let w = (150.0 * zoom).max(60.0);
    let h = (54.0 * zoom).max(30.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, Color32::from_rgb(250, 247, 238));
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, Color32::from_rgb(196, 148, 58)));
    let name = src.rsplit('/').next().unwrap_or(src);
    painter.text(
        egui::pos2(rect.center().x, rect.center().y - 8.0 * zoom),
        egui::Align2::CENTER_CENTER,
        "missing image",
        FontId::new(11.0 * zoom.max(0.6), FontFamily::Proportional),
        Color32::from_rgb(150, 108, 30),
    );
    painter.text(
        egui::pos2(rect.center().x, rect.center().y + 9.0 * zoom),
        egui::Align2::CENTER_CENTER,
        name,
        FontId::new(10.0 * zoom.max(0.6), FontFamily::Proportional),
        Color32::from_rgb(130, 130, 140),
    );
    resp.on_hover_text(format!("{}\n{}", alt, src));
}

pub fn resolve_path(
    src: &str,
    project_root: Option<&std::path::Path>,
    page_dir: Option<&std::path::Path>,
) -> Option<std::path::PathBuf> {
    if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:") {
        return None;
    }
    let p = std::path::Path::new(src);
    if p.is_absolute() {
        return std::fs::metadata(p).is_ok().then(|| p.to_path_buf());
    }
    if let Some(root) = project_root {
        let full = root.join(src);
        if full.exists() {
            return Some(full);
        }
    }
    if let Some(dir) = page_dir {
        let full = dir.join(src);
        if full.exists() {
            return Some(full);
        }
    }
    None
}
