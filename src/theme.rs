//! Windows XP / Office 2003 style theming for egui.

use egui::{Color32, FontFamily, Rounding, Stroke, TextStyle, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum XpTheme {
    Blue,
    Silver,
    Olive,
}

impl XpTheme {
    pub fn from_name(name: &str) -> Self {
        match name {
            "silver" => Self::Silver,
            "olive" => Self::Olive,
            _ => Self::Blue,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Silver => "silver",
            Self::Olive => "olive",
        }
    }
    pub const ALL: [(&'static str, XpTheme); 3] = [
        ("Blue", XpTheme::Blue),
        ("Silver", XpTheme::Silver),
        ("Olive", XpTheme::Olive),
    ];
}

#[allow(dead_code)]
pub struct Palette {
    pub chrome_top: Color32,
    pub chrome_bottom: Color32,
    pub panel_bg: Color32,
    pub window_bg: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub menu_highlight: Color32,
    pub btn_face: Color32,
    pub btn_hover: Color32,
    pub btn_active: Color32,
    pub text: Color32,
    pub weak_text: Color32,
    pub status_bg: Color32,
    pub editor_bg: Color32,
    pub editor_gutter: Color32,
    pub editor_text: Color32,
}

pub fn palette(theme: XpTheme) -> Palette {
    match theme {
        XpTheme::Blue => Palette {
            chrome_top: Color32::from_rgb(238, 243, 252),
            chrome_bottom: Color32::from_rgb(198, 216, 240),
            panel_bg: Color32::from_rgb(240, 244, 250),
            window_bg: Color32::from_rgb(240, 244, 250),
            border: Color32::from_rgb(120, 140, 170),
            accent: Color32::from_rgb(49, 106, 197),
            accent_text: Color32::from_rgb(255, 255, 255),
            menu_highlight: Color32::from_rgb(49, 106, 197),
            btn_face: Color32::from_rgb(235, 239, 248),
            btn_hover: Color32::from_rgb(210, 227, 250),
            btn_active: Color32::from_rgb(182, 204, 240),
            text: Color32::from_rgb(20, 24, 32),
            weak_text: Color32::from_rgb(90, 100, 118),
            status_bg: Color32::from_rgb(226, 232, 244),
            editor_bg: Color32::from_rgb(24, 26, 34),
            editor_gutter: Color32::from_rgb(32, 34, 44),
            editor_text: Color32::from_rgb(216, 220, 230),
        },
        XpTheme::Silver => Palette {
            chrome_top: Color32::from_rgb(244, 244, 248),
            chrome_bottom: Color32::from_rgb(208, 210, 218),
            panel_bg: Color32::from_rgb(242, 242, 246),
            window_bg: Color32::from_rgb(242, 242, 246),
            border: Color32::from_rgb(140, 140, 150),
            accent: Color32::from_rgb(122, 122, 160),
            accent_text: Color32::from_rgb(255, 255, 255),
            menu_highlight: Color32::from_rgb(90, 95, 140),
            btn_face: Color32::from_rgb(240, 240, 244),
            btn_hover: Color32::from_rgb(216, 219, 232),
            btn_active: Color32::from_rgb(196, 198, 214),
            text: Color32::from_rgb(22, 22, 26),
            weak_text: Color32::from_rgb(96, 96, 104),
            status_bg: Color32::from_rgb(228, 228, 234),
            editor_bg: Color32::from_rgb(26, 26, 30),
            editor_gutter: Color32::from_rgb(34, 34, 40),
            editor_text: Color32::from_rgb(218, 218, 224),
        },
        XpTheme::Olive => Palette {
            chrome_top: Color32::from_rgb(242, 244, 232),
            chrome_bottom: Color32::from_rgb(206, 212, 184),
            panel_bg: Color32::from_rgb(240, 242, 230),
            window_bg: Color32::from_rgb(240, 242, 230),
            border: Color32::from_rgb(130, 140, 110),
            accent: Color32::from_rgb(110, 128, 68),
            accent_text: Color32::from_rgb(255, 255, 255),
            menu_highlight: Color32::from_rgb(105, 122, 62),
            btn_face: Color32::from_rgb(238, 240, 226),
            btn_hover: Color32::from_rgb(214, 224, 186),
            btn_active: Color32::from_rgb(192, 206, 158),
            text: Color32::from_rgb(24, 28, 18),
            weak_text: Color32::from_rgb(96, 104, 78),
            status_bg: Color32::from_rgb(226, 230, 208),
            editor_bg: Color32::from_rgb(24, 28, 20),
            editor_gutter: Color32::from_rgb(33, 38, 29),
            editor_text: Color32::from_rgb(216, 222, 206),
        },
    }
}

/// Apply the XP look to the egui context.
pub fn apply(ctx: &egui::Context, theme: XpTheme) {
    let p = palette(theme);
    ctx.style_mut(|style| {
        let v = &mut style.visuals;
        v.override_text_color = Some(p.text);
        v.window_fill = p.window_bg;
        v.panel_fill = p.panel_bg;
        // Input fields (TextEdit backgrounds) and the eframe clear color stay
        // white, like classic XP forms. The Code view paints its own dark
        // background explicitly and is unaffected.
        v.extreme_bg_color = Color32::from_rgb(255, 255, 255);
        v.faint_bg_color = Color32::from_rgb(246, 248, 252);
        v.window_rounding = Rounding::same(0.0);
        v.menu_rounding = Rounding::same(0.0);
        v.window_stroke = Stroke::new(1.0_f32, p.border);
        v.widgets.noninteractive.bg_fill = p.panel_bg;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        v.widgets.inactive.bg_fill = p.btn_face;
        v.widgets.inactive.weak_bg_fill = p.btn_face;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(150, 160, 180));
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.hovered.weak_bg_fill = p.btn_hover;
        v.widgets.hovered.bg_fill = p.btn_hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.active.weak_bg_fill = p.btn_active;
        v.widgets.active.bg_fill = p.btn_active;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.selection.bg_fill = p.menu_highlight;
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        v.hyperlink_color = Color32::from_rgb(0, 0, 238);
        v.text_cursor_preview = true;

        style.spacing.item_spacing = Vec2::new(4.0, 3.0);
        style.spacing.button_padding = Vec2::new(6.0, 2.0);
        style.spacing.menu_margin = egui::Margin::symmetric(4.0, 2.0);
        style.spacing.menu_spacing = 1.0;
        style.spacing.indent = 18.0;
        style.spacing.icon_width_inner = 14.0;

        style.text_styles.insert(
            TextStyle::Body,
            egui::FontId::new(12.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            egui::FontId::new(12.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            egui::FontId::new(10.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            egui::FontId::new(15.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            egui::FontId::new(12.5, FontFamily::Monospace),
        );
    });
}

/// Paint a vertical two-stop gradient (used for chrome bars).
#[allow(dead_code)]
pub fn paint_vgradient(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    let i = mesh.vertices.len() as u32 - 4;
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Parse `#rgb` / `#rrggbb` into a Color32 (un-multiplied values).
pub fn hex_to_color32(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() == 3 {
        let v: Vec<u32> = s.chars().filter_map(|c| c.to_digit(16)).collect();
        if v.len() == 3 {
            return Some(Color32::from_rgb(
                (v[0] * 17) as u8,
                (v[1] * 17) as u8,
                (v[2] * 17) as u8,
            ));
        }
    }
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        return Some(Color32::from_rgb(r, g, b));
    }
    None
}

#[allow(dead_code)]
pub fn color32_to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// The classic 16 web-safe colors + a few extras (name, hex).
pub const WEB_COLORS: [(&str, &str); 24] = [
    ("White", "#FFFFFF"),
    ("Silver", "#C0C0C0"),
    ("Gray", "#808080"),
    ("Black", "#000000"),
    ("Red", "#FF0000"),
    ("Maroon", "#800000"),
    ("Yellow", "#FFFF00"),
    ("Olive", "#808000"),
    ("Lime", "#00FF00"),
    ("Green", "#008000"),
    ("Aqua", "#00FFFF"),
    ("Teal", "#008080"),
    ("Blue", "#0000FF"),
    ("Navy", "#000080"),
    ("Fuchsia", "#FF00FF"),
    ("Purple", "#800080"),
    ("Orange", "#FFA500"),
    ("Gold", "#FFD700"),
    ("Pink", "#FFC0CB"),
    ("Beige", "#F5F5DC"),
    ("Coral", "#FF7F50"),
    ("Khaki", "#F0E68C"),
    ("Lavender", "#E6E6FA"),
    ("SkyBlue", "#87CEEB"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = hex_to_color32("#FF8000").unwrap();
        assert_eq!((c.r(), c.g(), c.b()), (255, 128, 0));
        assert_eq!(color32_to_hex(c), "#FF8000");
        let c3 = hex_to_color32("#0F0").unwrap();
        assert_eq!((c3.r(), c3.g(), c3.b()), (0, 255, 0));
        assert!(hex_to_color32("#12345").is_none());
    }
}
