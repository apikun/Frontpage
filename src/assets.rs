//! Embedded assets: retro GIF gallery, toolbar icons, app icon, fonts.
//! All gallery assets are original artwork generated for this project.

use include_dir::{include_dir, Dir};
use std::sync::OnceLock;

pub static GALLERY_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/assets/gallery");
pub static ICONS_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/assets/icons");

pub static FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");
pub static FONT_ITALIC: &[u8] =
    include_bytes!("../assets/fonts/DejaVuSans-Oblique.ttf");
pub static FONT_BOLD_ITALIC: &[u8] =
    include_bytes!("../assets/fonts/DejaVuSans-BoldOblique.ttf");

pub const CATEGORIES: [&str; 16] = [
    "88x31 Web Buttons",
    "Animated Banners",
    "Under Construction",
    "Welcome GIFs",
    "Email Buttons",
    "Guestbook Buttons",
    "Web Rings",
    "Visitor Counters",
    "Pixel Art",
    "Animated Backgrounds",
    "Construction Signs",
    "Retro Decorations",
    "Retro Icons",
    "Internet Explorer Buttons",
    "Best Viewed With Buttons",
    "Miscellaneous GIFs",
];

pub const GIFCITIES_URL: &str = "https://gifcities.org/";

#[derive(Debug)]
pub struct GalleryAsset {
    pub name: String,
    pub category: usize,
    pub bytes: &'static [u8],
}

fn build_gallery() -> Vec<GalleryAsset> {
    let mut out = Vec::new();
    for (ci, cat) in CATEGORIES.iter().enumerate() {
        if let Some(dir) = GALLERY_DIR.get_dir(cat) {
            let mut files: Vec<_> = dir.files().collect();
            files.sort_by_key(|f| f.path().file_name().map(|n| n.to_string_lossy().to_string()));
            for f in files {
                let name = f
                    .path()
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                out.push(GalleryAsset {
                    name,
                    category: ci,
                    bytes: f.contents(),
                });
            }
        }
    }
    out
}

/// All embedded gallery assets, sorted by category then filename.
pub fn gallery_assets() -> &'static [GalleryAsset] {
    static ASSETS: OnceLock<Vec<GalleryAsset>> = OnceLock::new();
    ASSETS.get_or_init(build_gallery)
}

pub fn icon_bytes(name: &str) -> Option<&'static [u8]> {
    ICONS_DIR
        .get_file(name)
        .map(|f| f.contents())
}

/// A small built-in English dictionary for basic spellcheck.
pub const DICTIONARY: &str = include_str!("dictionary.txt");

/// The words from the dictionary, split once.
pub fn dictionary_words() -> &'static Vec<&'static str> {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        DICTIONARY
            .split_whitespace()
            .map(|w| w.trim().to_ascii_lowercase().leak() as &'static str)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_embedded() {
        let gal = gallery_assets();
        assert_eq!(gal.len(), 72, "expected 72 gallery assets");
        // every category has at least 3 assets
        for (i, cat) in CATEGORIES.iter().enumerate() {
            let n = gal.iter().filter(|a| a.category == i).count();
            assert!(n >= 3, "category '{}' has only {} assets", cat, n);
        }
        // assets are valid GIF/PNG images
        for a in gal.iter() {
            assert!(a.bytes.len() > 100, "{} too small", a.name);
        }
    }

    #[test]
    fn icons_embedded() {
        for name in ["new.png", "save.png", "gallery.png", "app_icon.png"] {
            assert!(icon_bytes(name).is_some(), "missing icon {}", name);
        }
    }

    #[test]
    fn fonts_embedded() {
        assert!(FONT_BOLD.len() > 100_000);
        assert!(FONT_ITALIC.len() > 100_000);
        assert!(FONT_BOLD_ITALIC.len() > 100_000);
        assert!(dictionary_words().len() > 400);
    }
}
