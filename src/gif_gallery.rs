//! The built-in retro GIF & web button gallery (GifCities-inspired),
//! embedded into the binary and browsable offline.

use egui::Vec2;
use std::path::PathBuf;

use crate::app::{App, AssetPayload};
use crate::asset_manager::TexKey;
use crate::assets;

pub struct GalleryState {
    pub category: usize,
    pub search: String,
    pub fav_only: bool,
    pub selected: Option<usize>,
}

impl Default for GalleryState {
    fn default() -> Self {
        Self {
            category: 0,
            search: String::new(),
            fav_only: false,
            selected: None,
        }
    }
}

fn all_categories_item() -> &'static str {
    "All Categories"
}

/// Left-bottom area of the right task pane: the embedded gallery.
pub fn gallery_pane(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut App) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_source("gallery_cat")
            .selected_text(category_label(app.gallery.category))
            .width(ui.available_width() - 64.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.gallery.category, 99, all_categories_item());
                for (i, cat) in assets::CATEGORIES.iter().enumerate() {
                    ui.selectable_value(&mut app.gallery.category, i, *cat);
                }
            });
        let refresh_btn = match crate::toolbar::tex_id(app, "refresh") {
            Some(id) => egui::Button::image(egui::Image::new(egui::load::SizedTexture::new(
                id,
                Vec2::splat(15.0),
            ))),
            None => egui::Button::new(" "),
        };
        if ui
            .add(refresh_btn)
            .on_hover_text("Refresh thumbnails")
            .clicked()
        {
            app.cache.clear();
        }
    });

    ui.horizontal(|ui| {
        ui.label("Find:");
        ui.add(
            egui::TextEdit::singleline(&mut app.gallery.search)
                .desired_width(120.0)
                .hint_text("search GIFs"),
        );
        ui.toggle_value(&mut app.gallery.fav_only, "Favs");
    });

    ui.separator();

    let items: Vec<usize> = {
        let gal = assets::gallery_assets();
        let search = app.gallery.search.to_ascii_lowercase();
        gal.iter()
            .enumerate()
            .filter(|(_, a)| {
                let cat_ok = app.gallery.category == 99 || a.category == app.gallery.category;
                let fav_ok = !app.gallery.fav_only
                    || app.settings.is_favorite(&a.name);
                let search_ok = search.is_empty()
                    || a.name.to_ascii_lowercase().contains(&search)
                    || assets::CATEGORIES[a.category].to_ascii_lowercase().contains(&search);
                cat_ok && fav_ok && search_ok
            })
            .map(|(i, _)| i)
            .collect()
    };

    egui::ScrollArea::vertical()
        .id_source("gallery_grid")
        .show(ui, |ui| {
            let mut insert_requested: Option<usize> = None;
            let width = ui.available_width() - 12.0;
            let cell_w = 96.0;
            let cols = ((width / cell_w).floor() as usize).max(1);
            egui::Grid::new("gallery_cells")
                .num_columns(cols)
                .spacing([6.0, 8.0])
                .show(ui, |ui| {
                    let mut in_row = 0usize;
                    for idx in &items {
                        in_row += 1;
                        gallery_cell(ui, ctx, app, *idx, &mut insert_requested);
                        if in_row % cols == 0 {
                            ui.end_row();
                        }
                    }
                    if in_row % cols != 0 {
                        ui.end_row();
                    }
                });
            if let Some(idx) = insert_requested {
                app.insert_gallery_asset(idx);
            }
            if items.is_empty() {
                ui.weak("No GIFs match your search.");
            }
        });

    ui.separator();
    if let Some(idx) = app.gallery.selected {
        let gal = assets::gallery_assets();
        if let Some(a) = gal.get(idx) {
            ui.horizontal(|ui| {
                ui.label(&a.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let fav = app.settings.is_favorite(&a.name);
                    let star_btn = match crate::toolbar::tex_id(app, "star") {
                        Some(id) => egui::Button::image(egui::Image::new(
                            egui::load::SizedTexture::new(id, Vec2::splat(14.0)),
                        )),
                        None => egui::Button::new("*"),
                    };
                    if ui
                        .add(star_btn)
                        .on_hover_text(if fav {
                            "Remove from favorites"
                        } else {
                            "Add to favorites"
                        })
                        .clicked()
                    {
                        app.settings.toggle_favorite(&a.name);
                        app.settings.save();
                    }
                });
            });
            let key = TexKey::Gallery(idx);
            if let Some(info) = app.cache.get(ctx, &key) {
                let mut size = info.size;
                let scale = ((ui.available_width() - 28.0) / size.x.max(1.0)).min(1.0);
                size *= scale;
                egui::Frame::default()
                    .fill(egui::Color32::WHITE)
                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(150, 160, 185)))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Image::new(egui::load::SizedTexture::new(info.id, size))
                                .max_size(Vec2::new(280.0, 180.0)),
                        );
                    });
                ui.weak(format!(
                    "{}x{} px  {}  {}  {}",
                    info.size.x as u32,
                    info.size.y as u32,
                    format_kb(a.bytes.len()),
                    if info.animated { "animated GIF" } else { "static image" },
                    assets::CATEGORIES[a.category],
                ));
            }
            ui.horizontal(|ui| {
                if ui.button("Insert").clicked() {
                    app.insert_gallery_asset(idx);
                }
                if ui.button("Copy to project").clicked() {
                    app.copy_gallery_asset_to_project(idx);
                }
            });
        }
    } else {
        ui.weak("Click a GIF to preview it, then press Insert.");
    }

    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .button("GifCities...")
            .on_hover_text("Open gifcities.org in your browser to find more GIFs")
            .clicked()
        {
            app.open_external(assets::GIFCITIES_URL);
        }
        if ui.button("Import GIF...").on_hover_text("Import a GIF file from your computer into the local gallery folder").clicked() {
            app.import_gif_to_gallery_dialog();
        }
    });
    ui.weak("Drag GIFs from here into the page to place them.");

    // local gallery folder import target hint
    if let Some(root) = app.project_root.clone() {
        let local = local_gallery_dir(&root);
        ui.weak(format!("Imported GIFs go to: {}", local.display()));
    }
}

pub fn local_gallery_dir(root: &PathBuf) -> PathBuf {
    root.join("images").join("gallery-imports")
}

fn format_kb(bytes: usize) -> String {
    if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn category_label(cat: usize) -> String {
    if cat == 99 {
        all_categories_item().to_owned()
    } else {
        assets::CATEGORIES
            .get(cat)
            .map(|s| s.to_string())
            .unwrap_or_else(|| all_categories_item().to_owned())
    }
}

fn gallery_cell(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    app: &mut App,
    idx: usize,
    insert_requested: &mut Option<usize>,
) {
    let a = &assets::gallery_assets()[idx];
    let key = TexKey::Gallery(idx);
    let selected = app.gallery.selected == Some(idx);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(92.0, 78.0), egui::Sense::click_and_drag());

    // thumbnail
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(246, 248, 252));
    if let Some(info) = app.cache.get(ctx, &key) {
        let mut size = info.size;
        let scale = ((rect.width() - 6.0) / size.x.max(1.0))
            .min((rect.height() - 22.0) / size.y.max(1.0))
            .min(1.6);
        size *= scale;
        let pos = egui::Pos2::new(
            rect.center().x - size.x / 2.0,
            rect.min.y + 3.0 + (rect.height() - 22.0 - size.y).max(0.0) / 2.0,
        );
        painter.image(
            info.id,
            egui::Rect::from_min_size(pos, size),
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "...",
            egui::FontId::proportional(12.0),
            egui::Color32::GRAY,
        );
    }
    // selection border
    if selected {
        painter.rect_stroke(rect, 2.0, egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(49, 106, 197)));
    }
    // name
    painter.text(
        egui::Pos2::new(rect.left() + 2.0, rect.bottom() - 7.0),
        egui::Align2::LEFT_CENTER,
        truncate(&a.name, 16),
        egui::FontId::new(9.5, egui::FontFamily::Proportional),
        egui::Color32::from_rgb(40, 44, 60),
    );
    // favorite dot
    if app.settings.is_favorite(&a.name) {
        painter.text(
            egui::Pos2::new(rect.right() - 5.0, rect.top() + 6.0),
            egui::Align2::CENTER_CENTER,
            "*",
            egui::FontId::proportional(12.0),
            egui::Color32::from_rgb(230, 170, 20),
        );
    }

    if resp.clicked() {
        app.gallery.selected = Some(idx);
    }
    if resp.double_clicked() {
        *insert_requested = Some(idx);
    }
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(ctx, AssetPayload::Gallery(idx));
    }
    let resp = resp.on_hover_text(format!(
        "{}  [{}]",
        a.name,
        assets::CATEGORIES[a.category]
    ));
    resp.context_menu(|ui| {
        if ui.button("Insert into page").clicked() {
            *insert_requested = Some(idx);
            ui.close_menu();
        }
        if ui.button(if app.settings.is_favorite(&a.name) { "Remove favorite" } else { "Add favorite" }).clicked() {
            app.settings.toggle_favorite(&a.name);
            app.settings.save();
            ui.close_menu();
        }
        if ui.button("Copy to project images/").clicked() {
            app.copy_gallery_asset_to_project(idx);
            ui.close_menu();
        }
    });
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        format!("{}...", s.chars().take(max.saturating_sub(3)).collect::<String>())
    }
}

