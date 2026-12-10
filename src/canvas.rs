//! WYSIWYG canvas: Normal / HTML-Tags / Preview rendering, caret, selection, touch input.

use crate::app::{App, Mode};
use crate::model::*;
use crate::theme;
use egui::{
    epaint::text::{LayoutJob, TextFormat as TF, TextWrapping},
    Align, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2,
};
use egui::text::CCursor;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum PKind {
    B(usize),
    C(usize, usize, usize),
}

#[derive(Clone)]
pub struct BlockLayout {
    pub kind: PKind,
    pub rect: Rect,
    pub galley: Arc<egui::Galley>,
    pub text_len: usize,
}

fn heading_scale(h: u8) -> f32 {
    match h {
        1 => 2.0,
        2 => 1.6,
        3 => 1.35,
        4 => 1.15,
        5 => 1.0,
        _ => 0.92,
    }
}

fn base_px(app: &App) -> f32 {
    (app.base_size * app.zoom).round().max(8.0)
}

fn style_px(st: &Style, base: f32) -> f32 {
    st.size.map(|s| s.px(base)).unwrap_or(base)
}

#[allow(clippy::too_many_arguments)]
fn build_job(
    tb: &TextBlock,
    width: f32,
    base: f32,
    default_color: Color32,
    tags_mode: bool,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap = TextWrapping {
        max_width: width,
        max_rows: usize::MAX,
        break_anywhere: false,
        overflow_character: None,
    };
    job.halign = match tb.align {
        HAlign::Left => Align::LEFT,
        HAlign::Center => Align::Center,
        HAlign::Right => Align::RIGHT,
    };
    let chars: Vec<char> = tb.text.chars().collect();
    let len = chars.len();
    let mut styles: Vec<Style> = vec![Style::default(); len];
    for sp in &tb.spans {
        if sp.s == sp.e {
            continue;
        }
        for i in sp.s..sp.e.min(len) {
            styles[i] = styles[i].merged(&sp.st);
        }
    }
    // walk runs
    let mut i = 0;
    while i < len {
        let st = styles[i].clone();
        let mut j = i + 1;
        while j < len && styles[j] == st {
            j += 1;
        }
        let is_img = st.image.is_some() || chars[i] == '\u{FFFC}';
        let mut px = style_px(&st, base);
        if is_img {
            px = base;
        }
        if let BlockKind::Heading(h) = tb.kind {
            px = (px * heading_scale(h)).round();
        }
        let color = st
            .color
            .unwrap_or(if default_color == Color32::WHITE {
                Color32::BLACK
            } else {
                default_color
            });
        let family = if is_img {
            egui::FontFamily::Monospace
        } else {
            theme::family_for(st.face, st.bold, st.italic)
        };
        let mut fmt = TF {
            font_id: FontId::new(px, family),
            color,
            underline: Stroke::NONE,
            strikethrough: if st.strike {
                Stroke::new((px / 16.0).max(1.0), color)
            } else {
                Stroke::NONE
            },
            background: st.bg.unwrap_or(Color32::TRANSPARENT),
            ..Default::default()
        };
        if st.underline || (st.link.is_some() && !tags_mode) {
            fmt.underline = Stroke::new((px / 14.0).max(1.0), theme::LINK);
        } else if st.link.is_some() && tags_mode {
            fmt.underline = Stroke::new((px / 14.0).max(1.0), Color32::from_rgb(0, 150, 0));
        }
        let text: String = chars[i..j].iter().collect();
        job.append(&text, 0.0, fmt);
        i = j;
    }
    if len == 0 {
        // empty block still needs one section for caret metrics
        let fmt = TF {
            font_id: FontId::new(
                if let BlockKind::Heading(h) = tb.kind {
                    base * heading_scale(h)
                } else {
                    base
                },
                theme::family_for(None, false, false),
            ),
            color: default_color,
            ..Default::default()
        };
        job.append(" ", 0.0, fmt);
    }
    job
}

fn sel_rects_in_galley(
    gal: &egui::Galley,
    origin: Pos2,
    a: usize,
    b: usize,
) -> Vec<Rect> {
    let mut out = Vec::new();
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let mut ci = 0usize;
    for row in &gal.rows {
        let gcount = row.row.glyphs.len();
        let n = gcount + if row.row.ends_with_newline { 1 } else { 0 };
        let rs = ci;
        let re = ci + n;
        ci = re;
        if b > rs && a < re {
            let sa = a.max(rs) - rs;
            let sb = b.min(re) - rs;
            let glyphs = &row.row.glyphs;
            let x0 = if sa == 0 {
                0.0
            } else if sa <= glyphs.len() {
                glyphs[sa - 1].pos.x + glyphs[sa - 1].advance_width
            } else {
                row.row.size.x
            };
            let x1 = if sb == 0 {
                0.0
            } else if sb <= glyphs.len() {
                glyphs[sb - 1].pos.x + glyphs[sb - 1].advance_width
            } else {
                row.row.size.x
            };
            let r = row.rect();
            let (xa, xb) = (x0.min(x1), x0.max(x1));
            let rect = Rect::from_min_max(
                Pos2::new(origin.x + xa, origin.y + r.top()),
                Pos2::new(origin.x + xb.max(xa + 2.0), origin.y + r.bottom()),
            );
            out.push(rect);
        }
        if re > b {
            break;
        }
    }
    out
}

fn caret_rect_in_galley(gal: &egui::Galley, origin: Pos2, off: usize) -> Rect {
    let cur = CCursor {
        index: off,
        prefer_next_row: true,
    };
    let r = gal.pos_from_cursor(cur);
    Rect::from_min_max(
        Pos2::new(origin.x + r.left(), origin.y + r.top()),
        Pos2::new(origin.x + r.left() + 1.5, origin.y + r.bottom()),
    )
}

fn hit_galley(gal: &egui::Galley, origin: Pos2, p: Pos2) -> usize {
    let local = p - origin;
    let cur = gal.cursor_from_pos(local);
    cur.index
}

fn select_word(text: &str, off: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let off = off.min(len);
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == '\'';
    if off >= len || !is_word(chars[off]) {
        // find previous word start
        let mut s = off;
        while s > 0 && !is_word(chars[s - 1]) {
            s -= 1;
        }
        let mut e = s;
        while e < len && is_word(chars[e]) {
            e += 1;
        }
        return (s, e);
    }
    let mut s = off;
    while s > 0 && is_word(chars[s - 1]) {
        s -= 1;
    }
    let mut e = off + 1;
    while e < len && is_word(chars[e]) {
        e += 1;
    }
    (s, e)
}

struct CellPaint {
    rect: Rect,
    pos: Pos,
    galley: Arc<egui::Galley>,
    origin: Pos2,
}

/// Draw the editing canvas for the current mode. Returns layouts for hit-testing.
pub fn draw(ctx: &egui::Context, app: &mut App) {
    let editable = matches!(app.mode, Mode::Normal | Mode::Tags);
    let tags_mode = app.mode == Mode::Tags;
    let base = base_px(app);

    let mut layouts: Vec<BlockLayout> = Vec::new();
    let mut needs_reveal = app.take_reveal();

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(theme::CANVAS_BG))
        .show(ctx, |ui| {
            let avail_w = ui.available_width();
            let tag_margin = if tags_mode { 42.0 } else { 0.0 };
            let page_w = (avail_w - 16.0).min(720.0);
            let page_x = ui.cursor().left() + (avail_w - page_w) / 2.0;
            let page_pad = 14.0;
            let content_w = page_w - 2.0 * page_pad - tag_margin;

            let scroll = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .drag_to_scroll(!app.selection_active)
                .id_salt("canvas-scroll");
            scroll.show(ui, |ui| {
                // top padding
                ui.add_space(10.0);
                let page_start = ui.cursor().top();
                let mut y = page_start;
                let page_left = page_x + page_pad;
                let text_left = page_left + tag_margin;
                let mut cell_paints: Vec<CellPaint> = Vec::new();

                let default_color = app.doc.meta.text_color.unwrap_or(Color32::BLACK);

                // page background (size from previous frame to keep paint order right)
                let page_bg = if app.mode == Mode::Preview {
                    app.doc.meta.bg.unwrap_or(theme::PAGE_BG)
                } else {
                    theme::PAGE_BG
                };
                let page_rect_prev = Rect::from_min_size(
                    Pos2::new(page_x, page_start),
                    Vec2::new(page_w, app.last_page_height.max(220.0)),
                );
                ui.painter().rect(
                    page_rect_prev,
                    1.0,
                    page_bg,
                    Stroke::new(1.0, theme::BORDER),
                    egui::StrokeKind::Outside,
                );

                for (bi, block) in app.doc.blocks.clone().iter().enumerate() {
                    match block {
                        Block::Text(tb) => {
                            let indent = tb.quote as f32 * 18.0;
                            let job = build_job(tb, content_w - indent, base, default_color, tags_mode);
                            let galley = ctx.fonts_mut(|f| f.layout_job(job));
                            let gsize = galley.size();
                            let spacing_before = match tb.kind {
                                BlockKind::Heading(_) => 8.0,
                                BlockKind::Preformatted => 6.0,
                                BlockKind::ListItem(_) => 1.0,
                                BlockKind::Paragraph => 5.0,
                            };
                            y += spacing_before;
                            let origin = Pos2::new(text_left + indent, y);
                            let rect = Rect::from_min_size(origin, gsize);
                            let (alloc_rect, resp) =
                                ui.allocate_exact_size(gsize + Vec2::new(2.0, 2.0), Sense::click());
                            let _ = alloc_rect;
                            // paint background spans first (galley draws bg via format.background)
                            ui.painter().galley(origin, galley.clone(), default_color);
                            // tags-mode chips
                            if tags_mode {
                                let chip = tag_chip_name(tb.kind);
                                paint_tag_chip(
                                    ui,
                                    Pos2::new(page_left, y + 1.0),
                                    &chip,
                                    chip_color(tb.kind),
                                );
                            }
                            // list markers
                            if let BlockKind::ListItem(ordered) = tb.kind {
                                let first_line_h = galley
                                    .rows
                                    .first()
                                    .map(|r| r.rect().height())
                                    .unwrap_or(base * 1.3);
                                let marker = if ordered { "1." } else { "\u{2022}" };
                                let mfmt = TF {
                                    font_id: FontId::new(
                                        (base * 0.9).round(),
                                        theme::family_for(None, false, false),
                                    ),
                                    color: default_color,
                                    ..Default::default()
                                };
                                let mut mj = LayoutJob::default();
                                mj.append(marker, 0.0, mfmt);
                                let mgal = ctx.fonts_mut(|f| f.layout_job(mj));
                                let mpos = Pos2::new(
                                    text_left + indent - mgal.size().x - 6.0,
                                    y + first_line_h * 0.5 - mgal.size().y * 0.5,
                                );
                                // ordered list numbering: approximate per-block count of preceding items
                                let mut num = 1;
                                if ordered {
                                    for k in (0..bi).rev() {
                                        if let Some(Block::Text(p)) = app.doc.blocks.get(k) {
                                            if matches!(p.kind, BlockKind::ListItem(true)) {
                                                num += 1;
                                            } else {
                                                break;
                                            }
                                        } else {
                                            break;
                                        }
                                    }
                                    let mut mj2 = LayoutJob::default();
                                    mj2.append(
                                        &format!("{}.", num),
                                        0.0,
                                        TF {
                                            font_id: FontId::new(
                                                (base * 0.9).round(),
                                                theme::family_for(None, false, false),
                                            ),
                                            color: default_color,
                                            ..Default::default()
                                        },
                                    );
                                    let mg2 = ctx.fonts_mut(|f| f.layout_job(mj2));
                                    let mpos2 = Pos2::new(
                                        text_left + indent - mg2.size().x - 6.0,
                                        y + first_line_h * 0.5 - mg2.size().y * 0.5,
                                    );
                                    ui.painter().galley(mpos2, mg2, default_color);
                                } else {
                                    ui.painter().galley(mpos, mgal, default_color);
                                }
                            }
                            // images
                            paint_images(ctx, app, tb, &galley, origin, ui, base);
                            // inline tag chips in tags mode for links/anchors/images
                            if tags_mode {
                                paint_inline_chips(ui, tb, &galley, origin);
                            }
                            layouts.push(BlockLayout {
                                kind: PKind::B(bi),
                                rect,
                                galley,
                                text_len: tb.char_len(),
                            });
                            y = rect.bottom();
                            if resp.clicked() && editable && !app.selection_active {
                                let off = hit_galley(&layouts.last().unwrap().galley, origin, resp.interact_pointer_pos().unwrap_or(rect.min));
                                app.sel.caret = Some(Pos::B { b: bi, off });
                                app.sel.anchor = None;
                                needs_reveal = true;
                                app.canvas_focused = true;
                            } else if resp.double_clicked() && editable {
                                let p = resp.interact_pointer_pos().unwrap_or(rect.min);
                                let off = hit_galley(&layouts.last().unwrap().galley, origin, p);
                                let (s, e) = select_word(&tb.text, off);
                                if e > s {
                                    app.sel.caret = Some(Pos::B { b: bi, off: e });
                                    app.sel.anchor = Some(Pos::B { b: bi, off: s });
                                    app.selection_active = true;
                                    app.canvas_focused = true;
                                }
                            }
                        }
                        Block::Rule => {
                            let h = 18.0;
                            let (alloc_rect, _resp) = ui.allocate_exact_size(
                                Vec2::new(content_w, h),
                                Sense::click(),
                            );
                            let cy = y + h / 2.0;
                            ui.painter().line_segment(
                                [
                                    Pos2::new(text_left, cy),
                                    Pos2::new(text_left + content_w, cy),
                                ],
                                Stroke::new(1.5, Color32::from_rgb(120, 120, 120)),
                            );
                            if tags_mode {
                                paint_tag_chip(ui, Pos2::new(page_left, y), "hr", Color32::from_rgb(180, 160, 60));
                            }
                            y += h;
                        }
                        Block::Table(t) => {
                            let cols = t.cols().max(1);
                            let rows_n = t.rows.len().max(1);
                            let cell_pad = 4.0;
                            let col_w = (content_w - 2.0 * cell_pad * cols as f32) / cols as f32;
                            // layout all cells
                            let mut heights: Vec<f32> = Vec::with_capacity(rows_n);
                            let mut cell_galleys: Vec<Vec<Arc<egui::Galley>>> =
                                Vec::with_capacity(rows_n);
                            for row in &t.rows {
                                let mut hmax = base * 1.3;
                                let mut gs = Vec::new();
                                for (ci_, cell) in row.iter().enumerate() {
                                    let tb = cell.to_tb();
                                    let job = build_job(
                                        &tb,
                                        col_w - 2.0,
                                        base * 0.95,
                                        default_color,
                                        tags_mode,
                                    );
                                    let gal = ctx.fonts_mut(|f| f.layout_job(job));
                                    hmax = hmax.max(gal.size().y);
                                    gs.push(gal);
                                    let _ = ci_;
                                }
                                while gs.len() < cols {
                                    let tb = Cell::empty().to_tb();
                                    let job =
                                        build_job(&tb, col_w - 2.0, base * 0.95, default_color, tags_mode);
                                    gs.push(ctx.fonts_mut(|f| f.layout_job(job)));
                                }
                                heights.push(hmax + 2.0 * cell_pad);
                                cell_galleys.push(gs);
                            }
                            let caption_h = t
                                .caption
                                .as_ref()
                                .map(|_| base * 1.4 + 4.0)
                                .unwrap_or(0.0);
                            let total_h: f32 = heights.iter().sum::<f32>() + caption_h + 4.0;
                            let (alloc_rect, resp) = ui.allocate_exact_size(
                                Vec2::new(content_w, total_h),
                                Sense::click(),
                            );
                            let ty = y;
                            if let Some(cap) = &t.caption {
                                let fmt = TF {
                                    font_id: FontId::new(
                                        (base * 0.85).round(),
                                        theme::family_for(None, false, true),
                                    ),
                                    color: default_color,
                                    ..Default::default()
                                };
                                let mut j = LayoutJob::default();
                                j.wrap = TextWrapping {
                                    max_width: content_w,
                                    ..Default::default()
                                };
                                j.halign = Align::Center;
                                j.append(cap.as_str(), 0.0, fmt);
                                let g = ctx.fonts_mut(|f| f.layout_job(j));
                                let cpos = Pos2::new(text_left, y);
                                ui.painter().galley(cpos, g, default_color);
                                y += caption_h;
                            }
                            let stroke_w = if t.border == 0 { 0.5 } else { 1.0 };
                            let stroke = Stroke::new(stroke_w, Color32::from_rgb(110, 110, 110));
                            let mut cy = y;
                            for (ri, h) in heights.iter().enumerate() {
                                let mut cx = text_left;
                                for (ci_, gal) in cell_galleys[ri].iter().enumerate() {
                                    let crect = Rect::from_min_size(
                                        Pos2::new(cx, cy),
                                        Vec2::new(col_w + 2.0 * cell_pad, *h),
                                    );
                                    ui.painter().rect(crect, 0.0, Color32::TRANSPARENT, stroke, egui::StrokeKind::Inside);
                                    let is_header = t
                                        .rows
                                        .get(ri)
                                        .and_then(|r| r.get(ci_))
                                        .map(|c| c.header)
                                        .unwrap_or(false);
                                    if is_header {
                                        ui.painter().rect_filled(crect, 0.0, Color32::from_rgba_premultiplied(200, 205, 215, 120));
                                    }
                                    let gpos = Pos2::new(
                                        cx + cell_pad,
                                        cy + cell_pad + ((*h - 2.0 * cell_pad) - gal.size().y) * 0.5,
                                    );
                                    ui.painter().galley(gpos, gal.clone(), default_color);
                                    cell_paints.push(CellPaint {
                                        rect: crect,
                                        pos: Pos::C { b: bi, r: ri, c: ci_, off: 0 },
                                        galley: gal.clone(),
                                        origin: gpos,
                                    });
                                    cx += col_w + 2.0 * cell_pad;
                                }
                                cy += *h;
                            }
                            let _ = rows_n;
                            y = cy + 4.0;
                            if resp.clicked() && editable && !app.selection_active {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    for cp in &cell_paints {
                                        if cp.rect.contains(p) {
                                            let off = hit_galley(&cp.galley, cp.origin, p);
                                            app.sel.caret = Some(cp.pos.with_off(off));
                                            app.sel.anchor = None;
                                            needs_reveal = true;
                                            app.canvas_focused = true;
                                            break;
                                        }
                                    }
                                }
                            } else if resp.double_clicked() && editable {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    for cp in &cell_paints {
                                        if cp.rect.contains(p) {
                                            let off = hit_galley(&cp.galley, cp.origin, p);
                                            let cell_text = app
                                                .doc
                                                .blocks
                                                .get(bi)
                                                .and_then(|b| match b {
                                                    Block::Table(t) => t.rows.get(cp.pos_cell_r()).and_then(|r| r.get(cp.pos_cell_c())),
                                                    _ => None,
                                                })
                                                .map(|c| c.text.clone())
                                                .unwrap_or_default();
                                            let (s, e) = select_word(&cell_text, off);
                                            if e > s {
                                                app.sel.caret =
                                                    Some(cp.pos.with_off(e));
                                                app.sel.anchor =
                                                    Some(cp.pos.with_off(s));
                                                app.selection_active = true;
                                            }
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // filler tap area (whitespace below content)
                {
                    let filler_h = ui.available_height().min(320.0).max(80.0);
                    let (_fr, fresp) =
                        ui.allocate_exact_size(Vec2::new(content_w, filler_h), Sense::click());
                    if fresp.clicked() && editable && !app.selection_active {
                        app.sel.caret = Some(app.doc.end_pos());
                        app.sel.anchor = None;
                        app.canvas_focused = true;
                    }
                }

                // bottom padding of the page
                let page_h = (y + 16.0) - page_start;
                app.last_page_height = page_h.max(220.0);
                let _ = page_h;

                // caret + selection painted last
                let caret_rect_opt = if editable {
                    paint_caret_and_selection(ui.painter(), ctx, app, &layouts, &cell_paints)
                } else {
                    None
                };

                // dragging selection (raw pointer)
                if app.selection_active && editable {
                    handle_selection_drag(ctx, app, &layouts, &cell_paints);
                }

                // reveal caret
                if needs_reveal {
                    if let Some(r) = caret_rect_opt {
                        ui.scroll_to_rect(r.expand(20.0), Some(egui::Align::Center));
                    }
                }
            });

            // IME visibility
            if editable && app.dialog.is_none() && app.canvas_focused {
                ctx.output_mut(|o| o.mutable_text_under_cursor = true);
            }
            if editable && app.dialog.is_none() {
                // caret blink keeps painting
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        });

    if editable && app.dialog.is_none() {
        handle_key_events(ctx, app);
    }

    app.store_reveal(needs_reveal);
    app.last_layouts = layouts;
}

impl CellPaint {
    fn pos_cell_r(&self) -> usize {
        match self.pos {
            Pos::C { r, .. } => r,
            _ => 0,
        }
    }
    fn pos_cell_c(&self) -> usize {
        match self.pos {
            Pos::C { c, .. } => c,
            _ => 0,
        }
    }
}

fn tag_chip_name(kind: BlockKind) -> String {
    match kind {
        BlockKind::Paragraph => "p".into(),
        BlockKind::Heading(h) => format!("h{}", h),
        BlockKind::Preformatted => "pre".into(),
        BlockKind::ListItem(false) => "li".into(),
        BlockKind::ListItem(true) => "li".into(),
    }
}

fn chip_color(kind: BlockKind) -> Color32 {
    match kind {
        BlockKind::Heading(_) => Color32::from_rgb(205, 170, 60),
        BlockKind::Preformatted => Color32::from_rgb(150, 150, 170),
        BlockKind::ListItem(_) => Color32::from_rgb(120, 160, 200),
        BlockKind::Paragraph => Color32::from_rgb(180, 175, 120),
    }
}

fn paint_tag_chip(ui: &egui::Ui, pos: Pos2, label: &str, color: Color32) {
    let painter = ui.painter();
    let fmt = TF {
        font_id: FontId::new(10.0, egui::FontFamily::Monospace),
        color: Color32::BLACK,
        ..Default::default()
    };
    let mut j = LayoutJob::default();
    j.append(label, 0.0, fmt);
    let g = ui.ctx().fonts_mut(|f| f.layout_job(j));
    let size = Vec2::new(g.size().x + 8.0, 14.0);
    let rect = Rect::from_min_size(pos, size);
    painter.rect(rect, 2.0, color, Stroke::new(1.0, Color32::from_rgb(90, 85, 60)), egui::StrokeKind::Inside);
    painter.galley(
        Pos2::new(rect.left() + 4.0, rect.center().y - g.size().y / 2.0),
        g,
        Color32::BLACK,
    );
}

fn paint_inline_chips(ui: &egui::Ui, tb: &TextBlock, gal: &egui::Galley, origin: Pos2) {
    let painter = ui.painter();
    for sp in &tb.spans {
        if sp.st.link.is_some() && sp.s < sp.e {
            if let Some(r) = gal_glyph_rect(gal, sp.s) {
                let pos = Pos2::new(origin.x + r.left(), origin.y + r.top() - 12.0);
                paint_tag_chip(ui, pos, "a", Color32::from_rgb(120, 190, 120));
            }
        }
        if sp.st.anchor.is_some() {
            if let Some(r) = gal_glyph_rect(gal, sp.s) {
                let pos = Pos2::new(origin.x + r.left(), origin.y + r.top() - 12.0);
                paint_tag_chip(ui, pos, "a#", Color32::from_rgb(190, 140, 190));
            }
        }
        if sp.st.image.is_some() {
            if let Some(r) = gal_glyph_rect(gal, sp.s) {
                let pos = Pos2::new(origin.x + r.left(), origin.y + r.top() - 12.0);
                paint_tag_chip(ui, pos, "img", Color32::from_rgb(150, 170, 200));
            }
        }
    }
}

fn gal_glyph_rect(gal: &egui::Galley, char_index: usize) -> Option<Rect> {
    let mut ci = 0usize;
    for row in &gal.rows {
        let gcount = row.row.glyphs.len();
        if char_index < ci + gcount {
            let g = &row.row.glyphs[char_index - ci];
            let r = row.rect();
            return Some(Rect::from_min_max(
                Pos2::new(r.left() + g.pos.x, r.top()),
                Pos2::new(r.left() + g.pos.x + g.advance_width.max(2.0), r.bottom()),
            ));
        }
        ci += gcount + if row.row.ends_with_newline { 1 } else { 0 };
    }
    None
}

fn paint_images(
    ctx: &egui::Context,
    app: &mut App,
    tb: &TextBlock,
    gal: &egui::Galley,
    origin: Pos2,
    ui: &egui::Ui,
    base: f32,
) {
    for sp in &tb.spans {
        if let Some(img) = &sp.st.image {
            if let Some(r) = gal_glyph_rect(gal, sp.s) {
                let tex = load_image_texture(ctx, app, &img.src);
                match tex {
                    Some(t) => {
                        let size = Vec2::new(
                            img.w.map(|w| w as f32).unwrap_or(64.0).min(r.width().max(1.0)),
                            img.h.map(|h| h as f32).unwrap_or(48.0),
                        );
                        let rect = Rect::from_min_size(
                            Pos2::new(origin.x + r.left(), origin.y + r.top()),
                            size,
                        );
                        let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
                        ui.painter()
                            .image(t.id(), rect, uv, Color32::WHITE);
                        ui.painter().rect(
                            rect,
                            0.0,
                            Color32::TRANSPARENT,
                            Stroke::new(1.0, theme::BORDER),
                            egui::StrokeKind::Outside,
                        );
                    }
                    None => {
                        // placeholder frame
                        let h = img.h.map(|x| x as f32).unwrap_or(base * 2.2);
                        let w = img.w.map(|x| x as f32).unwrap_or(base * 3.0);
                        let rect = Rect::from_min_size(
                            Pos2::new(origin.x + r.left(), origin.y + r.top()),
                            Vec2::new(w.max(r.width().max(base * 2.0)), h),
                        );
                        ui.painter().rect(
                            rect,
                            2.0,
                            Color32::from_rgb(235, 238, 244),
                            Stroke::new(1.0, Color32::from_rgb(150, 150, 165)),
                            egui::StrokeKind::Inside,
                        );
                        // mountain glyph placeholder
                        let c = rect.center();
                        ui.painter().line_segment(
                            [
                                Pos2::new(rect.left() + 6.0, c.y + 7.0),
                                Pos2::new(c.x - 2.0, c.y - 8.0),
                            ],
                            Stroke::new(1.5, Color32::from_rgb(120, 130, 150)),
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(c.x - 2.0, c.y - 8.0),
                                Pos2::new(rect.right() - 6.0, c.y + 7.0),
                            ],
                            Stroke::new(1.5, Color32::from_rgb(120, 130, 150)),
                        );
                        if !img.alt.is_empty() {
                            let fmt = TF {
                                font_id: FontId::new(10.0, egui::FontFamily::Proportional),
                                color: Color32::from_rgb(90, 95, 110),
                                ..Default::default()
                            };
                            let mut j = LayoutJob::default();
                            j.wrap = TextWrapping {
                                max_width: rect.width() - 8.0,
                                max_rows: 1,
                                break_anywhere: true,
                                overflow_character: Some('\u{2026}'),
                            };
                            j.append(&img.alt, 0.0, fmt);
                            let g = ctx.fonts_mut(|f| f.layout_job(j));
                            ui.painter().galley(
                                Pos2::new(rect.left() + 4.0, rect.bottom() - g.size().y - 2.0),
                                g,
                                Color32::from_rgb(90, 95, 110),
                            );
                        }
                    }
                }
            }
        }
    }
}

fn load_image_texture(ctx: &egui::Context, app: &mut App, src: &str) -> Option<egui::TextureHandle> {
    use std::collections::hash_map::Entry;
    match app.img_cache.entry(src.to_string()) {
        Entry::Occupied(o) => o.get().clone(),
        Entry::Vacant(v) => {
            let bytes: Option<Vec<u8>> = if let Some(data) = src.strip_prefix("data:") {
                // data:image/png;base64,....
                let mut parts = data.splitn(2, ',');
                let _mime = parts.next();
                let payload = parts.next()?;
                base64_decode(payload)
            } else if src.starts_with("http://") || src.starts_with("https://") {
                None // remote images are not fetched (offline-capable app)
            } else {
                let path = app.data_dir.join("sites").join(src);
                std::fs::read(path).ok()
            };
            let handle = bytes.and_then(|b| {
                image::load_from_memory(&b).ok().map(|img| {
                    let img = img.to_rgba8();
                    let size = [img.width() as usize, img.height() as usize];
                    let ci = egui::ColorImage::from_rgba_premultiplied(
                        size,
                        &img.pixels()
                            .flat_map(|p| [p[0], p[1], p[2], p[3]])
                            .collect::<Vec<u8>>(),
                    );
                    ctx.load_texture("img", ci, egui::TextureOptions::LINEAR)
                })
            });
            v.insert(handle)
                .clone()
        }
    }
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for ch in s.bytes() {
        if ch == b'=' || ch == b'\n' || ch == b'\r' {
            continue;
        }
        let v = TABLE.iter().position(|&c| c == ch)? as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn paint_caret_and_selection(
    painter: &egui::Painter,
    ctx: &egui::Context,
    app: &App,
    layouts: &[BlockLayout],
    cells: &[CellPaint],
) -> Option<Rect> {
    let mut caret_out: Option<Rect> = None;
    let (start, end) = match app.sel.range() {
        Some(r) => r,
        None => return None,
    };
    if start != end {
        // selection shading
        let shade = |rect: Rect| {
            painter.rect_filled(rect, 0.0, theme::SEL_BG);
        };
        for l in layouts {
            let lo = pos_for_layout(l);
            if lo.block() != start.block() && lo.block() != end.block() {
                continue;
            }
            let same_block = start.block() == end.block();
            if same_block && lo.block() == start.block() && matches_pos_kind(&l.kind, start) {
                let a = start.off().min(end.off());
                let b = start.off().max(end.off());
                for r in sel_rects_in_galley(&l.galley, l.rect.min, a, b) {
                    shade(r);
                }
            } else if !same_block {
                let (lo_off, hi_off) = if lo.block() == start.block() {
                    (start.off(), l.text_len)
                } else {
                    (0, end.off())
                };
                for r in sel_rects_in_galley(&l.galley, l.rect.min, lo_off, hi_off) {
                    shade(r);
                }
            }
        }
        // selection in table cells
        for cp in cells {
            if cp.pos.block() == start.block() && start.block() == end.block() {
                let a = start.off().min(end.off());
                let b = start.off().max(end.off());
                for r in sel_rects_in_galley(&cp.galley, cp.origin, a, b) {
                    shade(r);
                }
            }
        }
    }
    // caret line
    if !app.sel.has_selection() {
        if let Some(caret) = app.sel.caret {
            let time = ctx.input(|i| i.time);
            let blink_on = (time * 2.0).fract() < 1.0 || ctx.input(|i| i.pointer.any_down());
            if blink_on {
                let mut rect: Option<Rect> = None;
                match caret {
                    Pos::B { .. } => {
                        for l in layouts {
                            if matches_pos_kind(&l.kind, caret) {
                                rect = Some(caret_rect_in_galley(&l.galley, l.rect.min, caret.off()));
                                break;
                            }
                        }
                    }
                    Pos::C { .. } => {
                        for cp in cells {
                            if same_cell(cp.pos, caret) {
                                rect = Some(caret_rect_in_galley(&cp.galley, cp.origin, caret.off()));
                                break;
                            }
                        }
                    }
                }
                if let Some(r) = rect {
                    painter.rect_filled(r, 1.0, theme::ACCENT);
                    caret_out = Some(r);
                }
            }
        }
    }
    caret_out
}

impl BlockLayout {
    #[allow(dead_code)]
    fn pos_kind_block(&self) -> usize {
        match self.kind {
            PKind::B(b) => b,
            PKind::C(b, _, _) => b,
        }
    }
}

fn matches_pos_kind(kind: &PKind, pos: Pos) -> bool {
    match (kind, pos) {
        (PKind::B(b), Pos::B { b: pb, .. }) => *b == pb,
        (PKind::C(b, r, c), Pos::C { b: pb, r: pr, c: pc, .. }) => {
            *b == pb && *r == pr && *c == pc
        }
        _ => false,
    }
}

fn same_cell(a: Pos, b: Pos) -> bool {
    matches!(
        (a, b),
        (Pos::C { b: ab, r: ar, c: ac, .. }, Pos::C { b: bb, r: br, c: bc, .. })
            if ab == bb && ar == br && ac == bc
    )
}

fn pos_for_layout(l: &BlockLayout) -> Pos {
    match &l.kind {
        PKind::B(b) => Pos::B { b: *b, off: 0 },
        PKind::C(b, r, c) => Pos::C {
            b: *b,
            r: *r,
            c: *c,
            off: 0,
        },
    }
}

fn handle_selection_drag(
    ctx: &egui::Context,
    app: &mut App,
    layouts: &[BlockLayout],
    cells: &[CellPaint],
) {
    let (down, pos, delta) = ctx.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
            i.pointer.delta(),
        )
    });
    if !down {
        return;
    }
    if delta.length() < 0.5 {
        return;
    }
    if let Some(p) = pos {
        // hit test
        for l in layouts {
            if l.rect.expand(4.0).contains(p) {
                let off = hit_galley(&l.galley, l.rect.min, p);
                app.sel.caret = Some(pos_for_layout(l).with_off(off));
                return;
            }
        }
        for cp in cells {
            if cp.rect.contains(p) {
                let off = hit_galley(&cp.galley, cp.origin, p);
                app.sel.caret = Some(cp.pos.with_off(off));
                return;
            }
        }
    }
}

fn handle_key_events(ctx: &egui::Context, app: &mut App) {
    let events = ctx.input(|i| i.events.clone());
    let mut moved = false;
    for ev in events {
        match ev {
            egui::Event::Text(t) => {
                if !t.is_empty() {
                    app.insert_chars(&t);
                    moved = true;
                }
            }
            egui::Event::Ime(egui::ImeEvent::Commit(t)) => {
                if !t.is_empty() {
                    app.insert_chars(&t);
                    moved = true;
                }
            }
            egui::Event::Key {
                key, pressed, repeat: _, modifiers, ..
            } => {
                if !pressed {
                    continue;
                }
                use egui::Key::*;
                let ctrl = modifiers.ctrl || modifiers.mac_cmd;
                match key {
                    Backspace => {
                        app.act(|doc, sel| {
                            doc.backspace(sel);
                        });
                        moved = true;
                    }
                    Delete => {
                        app.act(|doc, sel| {
                            if !sel.has_selection() {
                                // delete forward: move right then backspace
                                doc.move_caret(sel, true, false);
                            }
                            doc.backspace(sel);
                        });
                        moved = true;
                    }
                    Enter => {
                        app.act(|doc, sel| {
                            doc.enter(sel);
                        });
                        moved = true;
                    }
                    ArrowLeft => {
                        app.act(|doc, sel| doc.move_caret(sel, false, modifiers.shift));
                        moved = true;
                    }
                    ArrowRight => {
                        app.act(|doc, sel| doc.move_caret(sel, true, modifiers.shift));
                        moved = true;
                    }
                    ArrowUp => {
                        // approximation: move to previous block
                        app.act(|doc, sel| {
                            if let Some(c) = sel.caret {
                                let p = doc.pos_before(c);
                                // try to move up two blocks quickly via prev of prev
                                sel.caret = Some(p);
                                sel.anchor = if modifiers.shift {
                                    sel.anchor.or(Some(c))
                                } else {
                                    None
                                };
                            }
                        });
                        moved = true;
                    }
                    ArrowDown => {
                        app.act(|doc, sel| {
                            if let Some(c) = sel.caret {
                                let p = doc.pos_after(c);
                                sel.caret = Some(p);
                                sel.anchor = if modifiers.shift {
                                    sel.anchor.or(Some(c))
                                } else {
                                    None
                                };
                            }
                        });
                        moved = true;
                    }
                    Home => {
                        app.act(|doc, sel| {
                            if let Some(c) = sel.caret {
                                sel.caret = Some(c.with_off(0));
                                sel.anchor = if modifiers.shift {
                                    sel.anchor.or(Some(c))
                                } else {
                                    None
                                };
                            }
                        });
                        moved = true;
                    }
                    End => {
                        app.act(|doc, sel| {
                            if let Some(c) = sel.caret {
                                let l = doc.text_len_at(c);
                                sel.caret = Some(c.with_off(l));
                                sel.anchor = if modifiers.shift {
                                    sel.anchor.or(Some(c))
                                } else {
                                    None
                                };
                            }
                        });
                        moved = true;
                    }
                    A if ctrl => {
                        app.select_all();
                        moved = true;
                    }
                    C if ctrl => app.copy_selection(),
                    X if ctrl => app.cut_selection(),
                    V if ctrl => app.paste(),
                    Z if ctrl => {
                        if modifiers.shift {
                            app.redo();
                        } else {
                            app.undo();
                        }
                        moved = true;
                    }
                    Y if ctrl => {
                        app.redo();
                        moved = true;
                    }
                    _ => {}
                }
            }
            egui::Event::Paste(text) => {
                if !text.is_empty() {
                    app.insert_chars(&text);
                    moved = true;
                }
            }
            egui::Event::Copy => app.copy_selection(),
            egui::Event::Cut => app.cut_selection(),
            _ => {}
        }
    }
    let _ = moved;
}
