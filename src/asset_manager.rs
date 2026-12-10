//! Asset management: texture cache, image/GIF decoding, project images pane.

use egui::{ColorImage, TextureHandle, TextureId, TextureOptions, Vec2};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::app::{App, AssetPayload};
use crate::assets;

// ---------------------------------------------------------------- decoding

pub struct AnimFrame {
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub delay_s: f32,
}

/// Decode a static image (png/jpg/bmp/gif-first-frame/webp) to RGBA.
pub fn decode_static(data: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(data).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    Some((rgba.into_raw(), w, h))
}

/// Decode an animated GIF into composited RGBA frames with delays.
/// Implements frame disposal (keep/background/previous). Caps frame count.
pub fn decode_animation(data: &[u8]) -> Option<(u32, u32, Vec<AnimFrame>)> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut dec = opts.read_info(Cursor::new(data)).ok()?;
    let (sw, sh) = (dec.width() as u32, dec.height() as u32);
    if sw == 0 || sh == 0 || sw * sh > 4_000_000 {
        return None;
    }
    let mut canvas = vec![0u8; (sw * sh * 4) as usize];
    let mut frames: Vec<AnimFrame> = Vec::new();
    let mut prev_canvas: Vec<u8> = Vec::new();
    let mut pending_dispose = gif::DisposalMethod::Any;

    while frames.len() < 240 {
        let frame = match dec.read_next_frame() {
            Ok(Some(f)) => f.clone(),
            Ok(None) => break,
            Err(_) => break,
        };
        // apply disposal of the previous frame
        match pending_dispose {
            gif::DisposalMethod::Background => {
                for px in canvas.chunks_mut(4) {
                    px[0] = 0;
                    px[1] = 0;
                    px[2] = 0;
                    px[3] = 0;
                }
            }
            gif::DisposalMethod::Previous => {
                if !prev_canvas.is_empty() {
                    canvas.copy_from_slice(&prev_canvas);
                }
            }
            _ => {}
        }
        if frame.dispose == gif::DisposalMethod::Previous {
            prev_canvas = canvas.clone();
        } else if frame.dispose == gif::DisposalMethod::Background {
            prev_canvas.clear();
        }

        // composite the frame (transparent pixels leave the canvas unchanged)
        let (fw, fh) = (frame.width as usize, frame.height as usize);
        let (fl, ft) = (frame.left as usize, frame.top as usize);
        for y in 0..fh.min(sh as usize - ft.min(sh as usize)) {
            for x in 0..fw.min(sw as usize - fl.min(sw as usize)) {
                let idx = ((ft + y) * sw as usize + (fl + x)) * 4;
                let sidx = (y * fw + x) * 4;
                if idx + 3 < canvas.len() && sidx + 3 < frame.buffer.len() {
                    let a = frame.buffer[sidx + 3];
                    if a != 0 {
                        canvas[idx] = frame.buffer[sidx];
                        canvas[idx + 1] = frame.buffer[sidx + 1];
                        canvas[idx + 2] = frame.buffer[sidx + 2];
                        canvas[idx + 3] = a;
                    }
                }
            }
        }
        pending_dispose = frame.dispose;
        frames.push(AnimFrame {
            rgba: canvas.clone(),
            w: sw,
            h: sh,
            delay_s: ((frame.delay as f32) / 100.0).clamp(0.02, 10.0),
        });
    }
    if frames.is_empty() {
        None
    } else {
        Some((sw, sh, frames))
    }
}

/// Cheap dimension probe without full decode.
pub fn image_size_of(data: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

pub fn image_size_of_file(path: &Path) -> Option<(u32, u32)> {
    image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

pub fn is_image_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".gif", ".png", ".jpg", ".jpeg", ".bmp", ".webp", ".ico", ".svg"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

pub fn is_svg(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".svg")
}

// ---------------------------------------------------------------- texture cache

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TexKey {
    File(PathBuf),
    Gallery(usize),
    /// Raw bytes of an image not yet written to disk (a pending page asset,
    /// e.g. a GIF just dropped from the gallery before the first save).
    Bytes(std::sync::Arc<Vec<u8>>, String),
}

pub enum TexState {
    Static {
        tex: TextureHandle,
        size: Vec2,
    },
    Anim {
        tex: TextureHandle,
        w: f32,
        h: f32,
        frames: Vec<AnimFrame>,
        cur: usize,
        next: Instant,
    },
    /// SVG or unreadable: flat placeholder
    Placeholder {
        tex: TextureHandle,
        size: Vec2,
        #[allow(dead_code)]
        label: String,
    },
}

pub struct TexInfo {
    pub id: TextureId,
    pub size: Vec2,
    pub animated: bool,
    #[allow(dead_code)]
    pub label: Option<String>,
}

pub struct TextureCache {
    map: HashMap<TexKey, TexState>,
    order: Vec<TexKey>,
}

const MAX_CACHED: usize = 320;
const MAX_ANIM_FRAMES_BYTES: usize = 64 * 1024 * 1024;

impl Default for TextureCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TextureCache {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: Vec::new(),
        }
    }

    fn remember(&mut self, key: TexKey, state: TexState) {
        self.order.push(key.clone());
        self.map.insert(key, state);
        if self.order.len() > MAX_CACHED {
            let oldest = self.order.remove(0);
            self.map.remove(&oldest);
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, key: &TexKey) -> Option<TexInfo> {
        if let Some(state) = self.map.get(key) {
            return Some(match state {
                TexState::Static { tex, size } => TexInfo {
                    id: tex.id(),
                    size: *size,
                    animated: false,
                    label: None,
                },
                TexState::Anim { tex, w, h, .. } => TexInfo {
                    id: tex.id(),
                    size: Vec2::new(*w, *h),
                    animated: true,
                    label: None,
                },
                TexState::Placeholder { tex, size, label } => TexInfo {
                    id: tex.id(),
                    size: *size,
                    animated: false,
                    label: Some(label.clone()),
                },
            });
        }

        // load
        let data: Option<Vec<u8>> = match key {
            TexKey::File(p) => std::fs::read(p).ok(),
            TexKey::Gallery(i) => assets::gallery_assets().get(*i).map(|a| a.bytes.to_vec()),
            TexKey::Bytes(b, _) => Some(b.as_ref().clone()),
        };
        let data = data?;

        let name = match key {
            TexKey::File(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            TexKey::Gallery(i) => assets::gallery_assets().get(*i).map(|a| a.name.clone()).unwrap_or_default(),
            TexKey::Bytes(_, n) => n.clone(),
        };

        // SVG: placeholder
        if is_svg(&name) {
            let (tex, size) = placeholder_texture(ctx, &name);
            self.remember(
                key.clone(),
                TexState::Placeholder {
                    tex,
                    size,
                    label: name,
                },
            );
            return self.get(ctx, key);
        }

        // animated GIF?
        if name.to_ascii_lowercase().ends_with(".gif") {
            if let Some((w, h, frames)) = decode_animation(&data) {
                let total: usize = frames.iter().map(|f| f.rgba.len()).sum();
                if total <= MAX_ANIM_FRAMES_BYTES {
                    let tex = ctx.load_texture(
                        format!("anim-{}", name),
                        ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            &frames[0].rgba,
                        ),
                        TextureOptions::LINEAR,
                    );
                    let delay = frames[0].delay_s;
                    self.remember(
                        key.clone(),
                        TexState::Anim {
                            tex,
                            w: w as f32,
                            h: h as f32,
                            frames,
                            cur: 0,
                            next: Instant::now() + Duration::from_secs_f32(delay),
                        },
                    );
                    return self.get(ctx, key);
                }
            }
        }

        // static
        if let Some((rgba, w, h)) = decode_static(&data) {
            if w > 0 && h > 0 {
                let tex = ctx.load_texture(
                    format!("img-{}", name),
                    ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
                    TextureOptions::LINEAR,
                );
                let size = Vec2::new(w as f32, h as f32);
                self.remember(key.clone(), TexState::Static { tex, size });
                return self.get(ctx, key);
            }
        }

        // unreadable: placeholder
        let (tex, size) = placeholder_texture(ctx, &name);
        self.remember(
            key.clone(),
            TexState::Placeholder {
                tex,
                size,
                label: name,
            },
        );
        self.get(ctx, key)
    }

    /// Advance animations; request repaint for the next due frame.
    pub fn tick(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let mut next_repaint: Option<Duration> = None;
        for state in self.map.values_mut() {
            if let TexState::Anim {
                tex,
                frames,
                cur,
                next,
                ..
            } = state
            {
                if now >= *next {
                    *cur = (*cur + 1) % frames.len().max(1);
                    let f = &frames[(*cur).min(frames.len().saturating_sub(1))];
                    tex.set(
                        ColorImage::from_rgba_unmultiplied([f.w as usize, f.h as usize], &f.rgba),
                        TextureOptions::LINEAR,
                    );
                    *next = now + Duration::from_secs_f32(f.delay_s);
                }
                let remain = *next - now;
                next_repaint = Some(match next_repaint {
                    Some(d) => d.min(remain),
                    None => remain,
                });
            }
        }
        if let Some(d) = next_repaint {
            ctx.request_repaint_after(d.max(Duration::from_millis(15)));
        }
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

fn placeholder_texture(ctx: &egui::Context, name: &str) -> (TextureHandle, Vec2) {
    let (w, h) = (96usize, 64usize);
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let border = x < 2 || y < 2 || x >= w - 2 || y >= h - 2;
            if border {
                px[i] = 120;
                px[i + 1] = 120;
                px[i + 2] = 140;
                px[i + 3] = 255;
            } else {
                px[i] = 232;
                px[i + 1] = 234;
                px[i + 2] = 244;
                px[i + 3] = 255;
            }
        }
    }
    (
        ctx.load_texture(
            format!("ph-{}", name),
            ColorImage::from_rgba_unmultiplied([w, h], &px),
            TextureOptions::LINEAR,
        ),
        Vec2::new(96.0, 64.0),
    )
}

// ---------------------------------------------------------------- project asset list

#[derive(Clone, Debug)]
pub struct AssetEntry {
    /// relative to project root, e.g. "images/cat.gif"
    pub rel: String,
    pub name: String,
    pub size_bytes: u64,
    pub dims: Option<(u32, u32)>,
    pub is_dir: bool,
}

pub fn list_project_images(root: &Path, sub: &str) -> Vec<AssetEntry> {
    let mut out = Vec::new();
    let dir = root.join("images").join(sub);
    let rd = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(_) => return out,
    };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().to_string();
        let rel = if sub.is_empty() {
            format!("images/{}", name)
        } else {
            format!("images/{}/{}", sub, name)
        };
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            out.push(AssetEntry {
                rel,
                name,
                size_bytes: 0,
                dims: None,
                is_dir: true,
            });
        } else if is_image_file(&name) {
            let meta = e.metadata().ok();
            let dims = {
                let mut d = None;
                if !is_svg(&name) {
                    if let Ok(bytes) = std::fs::read(e.path()) {
                        d = image_size_of(&bytes);
                    }
                }
                d
            };
            out.push(AssetEntry {
                rel,
                name,
                size_bytes: meta.map(|m| m.len()).unwrap_or(0),
                dims,
                is_dir: false,
            });
        }
    }
    out
}

// ---------------------------------------------------------------- assets pane UI

pub struct AssetsPane {
    pub search: String,
    pub subfolder: String,
    pub selected: Option<String>,
}

impl Default for AssetsPane {
    fn default() -> Self {
        Self {
            search: String::new(),
            subfolder: String::new(),
            selected: None,
        }
    }
}

fn icon_btn(ui: &mut egui::Ui, app: &App, name: &str, tip: &str) -> egui::Response {
    let r = match crate::toolbar::tex_id(app, name) {
        Some(id) => ui.add(egui::Button::image(egui::Image::new(
            egui::load::SizedTexture::new(id, Vec2::splat(15.0)),
        ))),
        None => ui.add(egui::Button::new(" ")),
    };
    r.on_hover_text(tip)
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

/// Right task pane: project images browser.
pub fn assets_pane(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut App) {
    ui.horizontal(|ui| {
        ui.label("Images");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_btn(ui, app, "import", "Import images from disk")
                .clicked()
            {
                app.import_images_dialog();
            }
            if icon_btn(ui, app, "refresh", "Refresh list").clicked() {
                app.cache.clear();
            }
        });
    });
    ui.separator();

    let Some(root) = app.project_root.clone() else {
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            ui.weak("No project open.");
            if ui.button("Open Project Folder...").clicked() {
                app.open_project_dialog();
            }
        });
        return;
    };

    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut app.assets_pane.search)
                .desired_width(140.0)
                .hint_text("filename"),
        );
    });

    // breadcrumb
    ui.horizontal(|ui| {
        if ui.small_button("images/").clicked() {
            app.assets_pane.subfolder.clear();
        }
        if !app.assets_pane.subfolder.is_empty() {
            ui.label("/");
            if ui.small_button(&app.assets_pane.subfolder).clicked() {
                app.assets_pane.subfolder = String::new();
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_btn(ui, app, "page", "New folder (collection)").clicked() {
                app.asset_new_folder_dialog();
            }
        });
    });

    ui.separator();

    let sub = app.assets_pane.subfolder.clone();
    let mut entries = list_project_images(&root, &sub);
    let search = app.assets_pane.search.to_ascii_lowercase();
    if !search.is_empty() {
        entries.retain(|e| e.name.to_ascii_lowercase().contains(&search));
    }

    let filter_sub = sub.clone();
    egui::ScrollArea::vertical()
        .id_source("assets_list")
        .show(ui, |ui| {
            if !filter_sub.is_empty() {
                if ui
                    .horizontal(|ui| {
                        if let Some(id) = crate::toolbar::tex_id(app, "folder") {
                            ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                id,
                                Vec2::splat(14.0),
                            )));
                        }
                        ui.label("..")
                    })
                    .response
                    .clicked()
                {
                    app.assets_pane.subfolder.clear();
                }
            }
            let mut to_insert: Option<String> = None;
            for e in &entries {
                if e.is_dir {
                    ui.horizontal(|ui| {
                        if let Some(id) = crate::toolbar::tex_id(app, "folder") {
                            ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                id,
                                Vec2::splat(14.0),
                            )));
                        }
                        if ui
                            .selectable_label(false, &e.name)
                            .on_hover_text("Open folder")
                            .clicked()
                        {
                            app.assets_pane.subfolder = e
                                .rel
                                .trim_start_matches("images/")
                                .trim_start_matches("images\\")
                                .to_owned();
                        }
                    });
                    continue;
                }
                let selected = app.assets_pane.selected.as_deref() == Some(e.rel.as_str());
                let resp = ui
                    .horizontal(|ui| {
                        let key = TexKey::File(root.join(&e.rel));
                        if let Some(info) = app.cache.get(ctx, &key) {
                            let mut size = info.size;
                            let scale = (30.0 / size.y.max(1.0)).min(1.0);
                            size *= scale;
                            ui.add(
                                egui::Image::new(egui::load::SizedTexture::new(info.id, size))
                                    .max_size(Vec2::new(56.0, 30.0)),
                            );
                        }
                        let label = if selected {
                            format!("{} (selected)", e.name)
                        } else {
                            e.name.clone()
                        };
                        ui.add(egui::Label::new(egui::RichText::new(&label).size(11.0)).selectable(false))
                            .on_hover_text(format!(
                                "{}  {}x{}  {}",
                                e.rel,
                                e.dims.map(|d| d.0).unwrap_or(0),
                                e.dims.map(|d| d.1).unwrap_or(0),
                                format_size(e.size_bytes)
                            ))
                    })
                    .response;
                let clicked = ui.interact(resp.rect, resp.id.with("cell"), egui::Sense::click());
                if clicked.clicked() {
                    app.assets_pane.selected = Some(e.rel.clone());
                }
                if clicked.double_clicked() {
                    to_insert = Some(e.rel.clone());
                }
                clicked.context_menu(|ui| {
                    if ui.button("Insert into page").clicked() {
                        to_insert = Some(e.rel.clone());
                        ui.close_menu();
                    }
                    if ui.button("Rename...").clicked() {
                        app.asset_rename_dialog(&e.rel);
                        ui.close_menu();
                    }
                    if ui.button("Delete...").clicked() {
                        app.asset_delete_confirm(&e.rel);
                        ui.close_menu();
                    }
                });
                // drag source
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ctx, AssetPayload::ProjectFile(e.rel.clone()));
                }
            }
            if let Some(rel) = to_insert {
                app.insert_project_asset(&rel);
            }
        });

    // selected info + buttons
    if let Some(sel) = app.assets_pane.selected.clone() {
        let path = root.join(&sel);
        let meta = std::fs::metadata(&path).ok();
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Insert").clicked() {
                app.insert_project_asset(&sel);
            }
            if ui.button("Rename").clicked() {
                app.asset_rename_dialog(&sel);
            }
            if ui.button("Delete").clicked() {
                app.asset_delete_confirm(&sel);
            }
        });
        if let Some(m) = meta {
            ui.weak(format!(
                "{}  {}",
                sel,
                format_size(m.len())
            ));
        }
        if let Some(dims) = image_size_of_file(&path) {
            ui.weak(format!("{} x {} px", dims.0, dims.1));
        }
        // preview
        let key = TexKey::File(path);
        if let Some(info) = app.cache.get(ctx, &key) {
            let mut size = info.size;
            let scale = ((ui.available_width() - 8.0) / size.x.max(1.0)).min(1.0);
            size *= scale;
            ui.add(
                egui::Image::new(egui::load::SizedTexture::new(info.id, size))
                    .max_size(Vec2::new(280.0, 200.0)),
            );
        }
    }
}

