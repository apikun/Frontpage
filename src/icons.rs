//! Icon system: authentic KompoZer theme PNGs + generated companions, loaded as egui textures.

use crate::theme;
use egui::{Color32, Rect, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ico {
    New,
    Open,
    Save,
    Publish,
    Browse,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Find,
    Image,
    Link,
    Anchor,
    HLine,
    Table,
    Ul,
    Ol,
    Bold,
    Italic,
    Underline,
    Strike,
    Sub,
    Sup,
    TextColor,
    Highlight,
    Indent,
    Outdent,
    AlignL,
    AlignC,
    AlignR,
    SiteManager,
    Normal,
    Tags,
    Source,
    Preview,
    Reload,
    Remove,
    Rename,
    Upload,
    FolderLocal,
    FolderRemote,
    DocHtml,
    DocBlank,
    DocText,
    DocImage,
    Close,
    Menu,
    Gear,
    Help,
    Launcher,
}

fn bytes_of(ico: Ico) -> &'static [u8] {
    match ico {
        Ico::New => include_bytes!("../assets/icons/new.png"),
        Ico::Open => include_bytes!("../assets/icons/open.png"),
        Ico::Save => include_bytes!("../assets/icons/save.png"),
        Ico::Publish => include_bytes!("../assets/icons/publish.png"),
        Ico::Browse => include_bytes!("../assets/icons/browser.png"),
        Ico::Undo => include_bytes!("../assets/icons/edit-undo.png"),
        Ico::Redo => include_bytes!("../assets/icons/edit-redo.png"),
        Ico::Cut => include_bytes!("../assets/icons/cut.png"),
        Ico::Copy => include_bytes!("../assets/icons/copy.png"),
        Ico::Paste => include_bytes!("../assets/icons/paste.png"),
        Ico::Find => include_bytes!("../assets/icons/find.png"),
        Ico::Image => include_bytes!("../assets/icons/image.png"),
        Ico::Link => include_bytes!("../assets/icons/link.png"),
        Ico::Anchor => include_bytes!("../assets/icons/anchor.png"),
        Ico::HLine => include_bytes!("../assets/icons/hline.png"),
        Ico::Table => include_bytes!("../assets/icons/table.png"),
        Ico::Ul => include_bytes!("../assets/icons/gen/ul.png"),
        Ico::Ol => include_bytes!("../assets/icons/gen/ol.png"),
        Ico::Bold => include_bytes!("../assets/icons/gen/bold.png"),
        Ico::Italic => include_bytes!("../assets/icons/gen/italic.png"),
        Ico::Underline => include_bytes!("../assets/icons/gen/underline.png"),
        Ico::Strike => include_bytes!("../assets/icons/gen/strike.png"),
        Ico::Sub => include_bytes!("../assets/icons/gen/sub.png"),
        Ico::Sup => include_bytes!("../assets/icons/gen/sup.png"),
        Ico::TextColor => include_bytes!("../assets/icons/gen/textcolor.png"),
        Ico::Highlight => include_bytes!("../assets/icons/highlight.png"),
        Ico::Indent => include_bytes!("../assets/icons/gen/indent.png"),
        Ico::Outdent => include_bytes!("../assets/icons/gen/outdent.png"),
        Ico::AlignL => include_bytes!("../assets/icons/gen/alignl.png"),
        Ico::AlignC => include_bytes!("../assets/icons/gen/alignc.png"),
        Ico::AlignR => include_bytes!("../assets/icons/gen/alignr.png"),
        Ico::SiteManager => include_bytes!("../assets/icons/sitemanager.png"),
        Ico::Normal => include_bytes!("../assets/icons/editmode-design.png"),
        Ico::Tags => include_bytes!("../assets/icons/editmode-html.png"),
        Ico::Source => include_bytes!("../assets/icons/gen/source.png"),
        Ico::Preview => include_bytes!("../assets/icons/preview.png"),
        Ico::Reload => include_bytes!("../assets/icons/reload.png"),
        Ico::Remove => include_bytes!("../assets/icons/remove.png"),
        Ico::Rename => include_bytes!("../assets/icons/rename.png"),
        Ico::Upload => include_bytes!("../assets/icons/upload.png"),
        Ico::FolderLocal => include_bytes!("../assets/icons/folder-local.png"),
        Ico::FolderRemote => include_bytes!("../assets/icons/folder-remote.png"),
        Ico::DocHtml => include_bytes!("../assets/icons/document-html.png"),
        Ico::DocBlank => include_bytes!("../assets/icons/document-blank.png"),
        Ico::DocText => include_bytes!("../assets/icons/document-text.png"),
        Ico::DocImage => include_bytes!("../assets/icons/document-image.png"),
        Ico::Close => include_bytes!("../assets/icons/close-button.png"),
        Ico::Menu => include_bytes!("../assets/icons/gen/menu.png"),
        Ico::Gear => include_bytes!("../assets/icons/gen/gear.png"),
        Ico::Help => include_bytes!("../assets/icons/gen/help.png"),
        Ico::Launcher => include_bytes!("../res/drawable/ic_launcher.png"),
    }
}

pub struct Icons {
    map: HashMap<Ico, TextureHandle>,
}

impl Default for Icons {
    fn default() -> Self {
        Self::new()
    }
}

impl Icons {
    pub fn new() -> Self {
        Icons {
            map: HashMap::new(),
        }
    }

    pub fn tex(&mut self, ctx: &egui::Context, ico: Ico) -> TextureHandle {
        if let Some(t) = self.map.get(&ico) {
            return t.clone();
        }
        let bytes = bytes_of(ico);
        let img = image::load_from_memory(bytes)
            .expect("embedded icon must decode")
            .to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color = egui::ColorImage::from_rgba_premultiplied(
            size,
            &img.pixels()
                .flat_map(|p| [p[0], p[1], p[2], p[3]])
                .collect::<Vec<u8>>(),
        );
        let handle = ctx.load_texture(format!("ico-{:?}", ico), color, TextureOptions::LINEAR);
        self.map.insert(ico, handle.clone());
        handle
    }

    pub fn purge(&mut self) {
        self.map.clear();
    }
}

/// Icon-only button (touch sized). `enabled=false` renders faded and inert.
pub fn icon_btn(
    ui: &mut egui::Ui,
    icons: &mut Icons,
    ico: Ico,
    size: f32,
    enabled: bool,
) -> egui::Response {
    let tex = icons.tex(ui.ctx(), ico);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::splat(size),
        if enabled { egui::Sense::click() } else { egui::Sense::hover() },
    );
    if enabled {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect.expand(1.0), 3.0, Color32::from_rgb(224, 231, 240));
        }
        if resp.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(rect.expand(1.0), 3.0, theme::BTN_PRESSED);
        }
    }
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgba_premultiplied(255, 255, 255, 70)
    };
    let pad = size * 0.14;
    let img_rect = rect.shrink2(Vec2::splat(pad));
    let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
    ui.painter().image(tex.id(), img_rect, uv, tint);
    resp
}

/// Icon + label button (menus, dialogs).
pub fn icon_label_btn(
    ui: &mut egui::Ui,
    icons: &mut Icons,
    ico: Ico,
    label: &str,
    enabled: bool,
    active: bool,
) -> egui::Response {
    let tex = icons.tex(ui.ctx(), ico);
    let img = egui::Image::new(&tex).max_width(18.0);
    let btn = egui::Button::image_and_text(img, egui::RichText::new(label).size(14.0));
    let resp = ui.add_enabled(enabled, btn);
    if active {
        ui.painter()
            .rect_filled(resp.rect, 3.0, theme::BTN_PRESSED);
    }
    resp
}
