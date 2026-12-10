//! KompoZer-classic look: palette, fonts, egui style setup.

use crate::model::Face;
use egui::{Color32, FontData, FontDefinitions, FontFamily, Style, Vec2, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(62, 111, 168); // KompoZer blue
pub const ACCENT_DARK: Color32 = Color32::from_rgb(38, 74, 117);
pub const HEADER_BG: Color32 = Color32::from_rgb(52, 86, 125);
pub const CHROME: Color32 = Color32::from_rgb(236, 234, 228); // toolbar bg
pub const CHROME_RAISED: Color32 = Color32::from_rgb(248, 247, 243);
pub const BORDER: Color32 = Color32::from_rgb(178, 176, 168);
pub const INK: Color32 = Color32::from_rgb(45, 45, 43);
pub const CANVAS_BG: Color32 = Color32::from_rgb(142, 141, 136);
pub const PAGE_BG: Color32 = Color32::WHITE;
pub const SEL_BG: Color32 = Color32::from_rgba_premultiplied(62, 111, 168, 90);
pub const LINK: Color32 = Color32::from_rgb(0, 0, 204);
pub const TAB_BG: Color32 = Color32::from_rgb(210, 208, 200);
pub const BTN_PRESSED: Color32 = Color32::from_rgb(206, 219, 235);

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Liberation families for the canvas (Times/Arial/Courier metric-compatible)
    const SANS: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Regular.ttf");
    const SANS_B: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Bold.ttf");
    const SANS_I: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Italic.ttf");
    const SANS_BI: &[u8] = include_bytes!("../assets/fonts/LiberationSans-BoldItalic.ttf");
    const SERIF: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf");
    const SERIF_B: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf");
    const SERIF_I: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Italic.ttf");
    const SERIF_BI: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-BoldItalic.ttf");
    const MONO: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Regular.ttf");
    const MONO_B: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Bold.ttf");
    const MONO_I: &[u8] = include_bytes!("../assets/fonts/LiberationMono-Italic.ttf");
    const MONO_BI: &[u8] = include_bytes!("../assets/fonts/LiberationMono-BoldItalic.ttf");

    let pairs: &[(&str, &[u8])] = &[
        ("LibSans", SANS),
        ("LibSansB", SANS_B),
        ("LibSansI", SANS_I),
        ("LibSansBI", SANS_BI),
        ("LibSerif", SERIF),
        ("LibSerifB", SERIF_B),
        ("LibSerifI", SERIF_I),
        ("LibSerifBI", SERIF_BI),
        ("LibMono", MONO),
        ("LibMonoB", MONO_B),
        ("LibMonoI", MONO_I),
        ("LibMonoBI", MONO_BI),
    ];
    for (name, data) in pairs {
        fonts
            .font_data
            .insert(name.to_string(), FontData::from_static(data).into());
        fonts
            .families
            .insert(FontFamily::Name((*name).into()), vec![name.to_string()]);
    }
    ctx.set_fonts(fonts);
}

/// Resolve canvas font family for a Face + bold/italic combination.
pub fn family_for(face: Option<Face>, bold: bool, italic: bool) -> FontFamily {
    let name = match (face, bold, italic) {
        (Some(Face::Sans), false, false) => "LibSans",
        (Some(Face::Sans), true, false) => "LibSansB",
        (Some(Face::Sans), false, true) => "LibSansI",
        (Some(Face::Sans), true, true) => "LibSansBI",
        (Some(Face::Serif), false, false) => "LibSerif",
        (Some(Face::Serif), true, false) => "LibSerifB",
        (Some(Face::Serif), false, true) => "LibSerifI",
        (Some(Face::Serif), true, true) => "LibSerifBI",
        (Some(Face::Mono), false, false) => "LibMono",
        (Some(Face::Mono), true, false) => "LibMonoB",
        (Some(Face::Mono), false, true) => "LibMonoI",
        (Some(Face::Mono), true, true) => "LibMonoBI",
        (None, false, false) => return FontFamily::Proportional,
        (None, true, false) => "LibSansB",
        (None, false, true) => "LibSansI",
        (None, true, true) => "LibSansBI",
    };
    FontFamily::Name(name.into())
}

pub fn setup_style(ctx: &egui::Context) {
    setup_fonts(ctx);
    let mut style = Style::default();
    let v = Visuals {
        window_stroke: egui::Stroke::new(1.0, BORDER),
        window_fill: CHROME_RAISED,
        panel_fill: CHROME,
        extreme_bg_color: Color32::from_rgb(250, 250, 248),
        faint_bg_color: Color32::from_rgb(232, 231, 226),
        selection: egui::style::Selection {
            bg_fill: ACCENT.linear_multiply(0.45),
            stroke: egui::Stroke::new(1.0, ACCENT),
        },
        widgets: egui::style::Widgets {
            noninteractive: egui::style::WidgetVisuals {
                bg_fill: CHROME,
                weak_bg_fill: CHROME,
                bg_stroke: egui::Stroke::new(1.0, BORDER),
                fg_stroke: egui::Stroke::new(1.0, INK),
                corner_radius: 2.0.into(),
                expansion: 0.0,
            },
            inactive: egui::style::WidgetVisuals {
                bg_fill: CHROME_RAISED,
                weak_bg_fill: CHROME_RAISED,
                bg_stroke: egui::Stroke::new(1.0, BORDER),
                fg_stroke: egui::Stroke::new(1.0, INK),
                corner_radius: 3.0.into(),
                expansion: 0.0,
            },
            hovered: egui::style::WidgetVisuals {
                bg_fill: Color32::from_rgb(224, 231, 240),
                weak_bg_fill: Color32::from_rgb(224, 231, 240),
                bg_stroke: egui::Stroke::new(1.0, ACCENT),
                fg_stroke: egui::Stroke::new(1.0, Color32::BLACK),
                corner_radius: 3.0.into(),
                expansion: 1.0,
            },
            active: egui::style::WidgetVisuals {
                bg_fill: BTN_PRESSED,
                weak_bg_fill: BTN_PRESSED,
                bg_stroke: egui::Stroke::new(1.0, ACCENT_DARK),
                fg_stroke: egui::Stroke::new(1.0, Color32::BLACK),
                corner_radius: 3.0.into(),
                expansion: 1.0,
            },
            open: egui::style::WidgetVisuals {
                bg_fill: CHROME_RAISED,
                weak_bg_fill: CHROME_RAISED,
                bg_stroke: egui::Stroke::new(1.0, BORDER),
                fg_stroke: egui::Stroke::new(1.0, INK),
                corner_radius: 3.0.into(),
                expansion: 0.0,
            },
        },
        override_text_color: Some(INK),
        ..Default::default()
    };
    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(4.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(4);
    style.text_styles = [
        (
            egui::TextStyle::Body,
            egui::FontId::new(14.5, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(14.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(11.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Heading,
            egui::FontId::new(20.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(13.0, FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Name("Menu".into()),
            egui::FontId::new(15.5, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Name("Status".into()),
            egui::FontId::new(11.5, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Name("Title".into()),
            egui::FontId::new(15.0, FontFamily::Proportional),
        ),
    ]
    .into();
    ctx.set_style(style);
}


