//! FrontPage 2003 Reborn - a complete native desktop website editor
//! inspired by Microsoft FrontPage 2003, built with Rust + egui/eframe.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod asset_manager;
mod assets;
mod dialogs;
mod document;
mod editor;
mod file_manager;
mod gif_gallery;
mod html;
mod preview;
mod settings;
mod theme;
mod toolbar;

use eframe::egui;

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = assets::icon_bytes("app_icon.png")?;
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    Some(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn main() -> Result<(), eframe::Error> {
    let icon = load_app_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FrontPage 2003 Reborn")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([1024.0, 640.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(egui::IconData {
            width: icon.width,
            height: icon.height,
            rgba: icon.rgba,
        });
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "FrontPage 2003 Reborn",
        options,
        Box::new(|cc| Box::new(app::App::new(cc)) as Box<dyn eframe::App>),
    )
}
