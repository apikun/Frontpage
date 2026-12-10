//! Headless screenshot harness: renders the real UI at phone resolution (360x800dp @2x)
//! to PNGs under download/screenshots/ using a small software rasterizer. No GPU needed.

use kompozer::app::{App, Dialog, Mode, SiteTab};
use kompozer::theme;
use std::collections::HashMap;

const W_DP: f32 = 360.0;
const H_DP: f32 = 800.0;
const PPP: f32 = 2.0;

#[derive(Clone)]
struct Tex {
    w: usize,
    h: usize,
    data: Vec<[u8; 4]>, // premultiplied RGBA
}

struct Raster {
    w: usize,
    h: usize,
    buf: Vec<[u8; 4]>,
    textures: HashMap<egui::TextureId, Tex>,
}

impl Raster {
    fn new(w: usize, h: usize) -> Self {
        Raster {
            w,
            h,
            buf: vec![[0, 0, 0, 255]; w * h],
            textures: HashMap::new(),
        }
    }

    fn apply_texture(&mut self, id: egui::TextureId, delta: &egui::epaint::ImageDelta) {
        let img = match &delta.image {
            egui::ImageData::Color(c) => c,
        };
        let [w, h] = img.size;
        let pixels: Vec<[u8; 4]> = img
            .pixels
            .iter()
            .map(|p| [p.r(), p.g(), p.b(), p.a()])
            .collect();
        match delta.pos {
            None => {
                self.textures.insert(id, Tex { w, h, data: pixels });
            }
            Some([x, y]) => {
                let tex = self.textures.entry(id).or_insert(Tex {
                    w,
                    h,
                    data: vec![[0, 0, 0, 0]; w * h],
                });
                for j in 0..h {
                    for i in 0..w {
                        let tx = x + i;
                        let ty = y + j;
                        if tx < tex.w && ty < tex.h {
                            tex.data[ty * tex.w + tx] = pixels[j * w + i];
                        }
                    }
                }
            }
        }
    }

    fn sample(&self, tex: &Tex, u: f32, v: f32) -> [f32; 4] {
        // bilinear, premultiplied values
        let x = u.clamp(0.0, 1.0) * (tex.w as f32 - 1.0);
        let y = v.clamp(0.0, 1.0) * (tex.h as f32 - 1.0);
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x0 + 1).min(tex.w - 1);
        let y1 = (y0 + 1).min(tex.h - 1);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let mut acc = [0.0f32; 4];
        for &(px, py, wgt) in [
            (x0, y0, (1.0 - fx) * (1.0 - fy)),
            (x1, y0, fx * (1.0 - fy)),
            (x0, y1, (1.0 - fx) * fy),
            (x1, y1, fx * fy),
        ]
        .iter()
        {
            let d = tex.data[py * tex.w + px];
            for k in 0..4 {
                acc[k] += d[k] as f32 * wgt;
            }
        }
        acc
    }

    fn draw_mesh(&mut self, clip: egui::Rect, mesh: &egui::Mesh) {
        let (x0, y0, x1, y1) = (
            (clip.left() * PPP).floor().max(0.0) as usize,
            (clip.top() * PPP).floor().max(0.0) as usize,
            ((clip.right() * PPP).ceil().min(self.w as f32)) as usize,
            ((clip.bottom() * PPP).ceil().min(self.h as f32)) as usize,
        );
        let tex = self.textures.get(&mesh.texture_id).cloned();
        let white = Tex {
            w: 1,
            h: 1,
            data: vec![[255, 255, 255, 255]],
        };
        let tex_ref: &Tex = tex.as_ref().unwrap_or(&white);
        // uv normalization heuristic: text meshes use texel coords (>1)
        let uv_max = mesh
            .vertices
            .iter()
            .map(|v| v.uv.x.max(v.uv.y))
            .fold(0.0f32, f32::max);
        let texel = uv_max > 1.6;
        let tw = tex_ref.w as f32;
        let th = tex_ref.h as f32;

        let idx = &mesh.indices;
        for tri in idx.chunks(3) {
            if tri.len() < 3 {
                continue;
            }
            let va = &mesh.vertices[tri[0] as usize];
            let vb = &mesh.vertices[tri[1] as usize];
            let vc = &mesh.vertices[tri[2] as usize];
            // screen space (pixels)
            let ax = va.pos.x * PPP;
            let ay = va.pos.y * PPP;
            let bx = vb.pos.x * PPP;
            let by = vb.pos.y * PPP;
            let cx = vc.pos.x * PPP;
            let cy = vc.pos.y * PPP;
            let area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
            if area.abs() < 0.0001 {
                continue;
            }
            let inv = 1.0 / area;
            let min_x = ax.min(bx).min(cx).floor().max(x0 as f32) as usize;
            let max_x = ax.max(bx).max(cx).ceil().min(x1 as f32) as usize;
            let min_y = ay.min(by).min(cy).floor().max(y0 as f32) as usize;
            let max_y = ay.max(by).max(cy).ceil().min(y1 as f32) as usize;
            if min_x >= max_x || min_y >= max_y {
                continue;
            }
            for py in min_y..max_y {
                for px in min_x..max_x {
                    let sx = px as f32 + 0.5;
                    let sy = py as f32 + 0.5;
                    let wa = ((bx - sx) * (cy - sy) - (cx - sx) * (by - sy)) * inv;
                    let wb = ((cx - sx) * (ay - sy) - (ax - sx) * (cy - sy)) * inv;
                    let wc = 1.0 - wa - wb;
                    if wa < -0.0004 || wb < -0.0004 || wc < -0.0004 {
                        continue;
                    }
                    // premultiplied color interpolation
                    let mut pr = va.color.r() as f32 * wa + vb.color.r() as f32 * wb + vc.color.r() as f32 * wc;
                    let mut pg = va.color.g() as f32 * wa + vb.color.g() as f32 * wb + vc.color.g() as f32 * wc;
                    let mut pb = va.color.b() as f32 * wa + vb.color.b() as f32 * wb + vc.color.b() as f32 * wc;
                    let mut pa = va.color.a() as f32 * wa + vb.color.a() as f32 * wb + vc.color.a() as f32 * wc;
                    // texture
                    let mut u = va.uv.x * wa + vb.uv.x * wb + vc.uv.x * wc;
                    let mut v = va.uv.y * wa + vb.uv.y * wb + vc.uv.y * wc;
                    if texel {
                        u /= tw;
                        v /= th;
                    }
                    let t = self.sample(tex_ref, u, v);
                    pr *= t[0] / 255.0;
                    pg *= t[1] / 255.0;
                    pb *= t[2] / 255.0;
                    pa *= t[3] / 255.0;
                    // src-over premultiplied blend
                    let ia = 255.0 - pa.min(255.0);
                    let di = self.buf[py * self.w + px];
                    let r = (pr + di[0] as f32 * ia / 255.0).min(255.0) as u8;
                    let g = (pg + di[1] as f32 * ia / 255.0).min(255.0) as u8;
                    let b = (pb + di[2] as f32 * ia / 255.0).min(255.0) as u8;
                    let a = (pa + di[3] as f32 * ia / 255.0).min(255.0) as u8;
                    self.buf[py * self.w + px] = [r, g, b, a];
                }
            }
        }
    }
}

fn main() {
    let out_dir = std::path::PathBuf::from("/home/z/my-project/download/screenshots");
    std::fs::create_dir_all(&out_dir).unwrap();

    let ctx = egui::Context::default();
    theme::setup_style(&ctx);
    let data_dir = std::env::temp_dir().join("kz_screenshot_data");
    let _ = std::fs::create_dir_all(&data_dir.join("sites/default"));
    let mut app = App::new(data_dir);

    let screen = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::Vec2::new(W_DP, H_DP),
    );

    let scenarios: Vec<(&str, Box<dyn Fn(&mut App)>)> = vec![
        ("01-normal", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.show_comp = true;
            app.show_fmt = true;
            app.sel = crate_sel(1, 20);
        })),
        ("02-selection", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            // select the word "complete" in the first paragraph
            select_word_in(app, "complete");
        })),
        ("03-menu-file", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.menu_open = true;
            app.menu_root = Some(kompozer::menu::MenuId::File);
        })),
        ("04-menu-insert", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.menu_open = true;
            app.menu_root = Some(kompozer::menu::MenuId::Insert);
        })),
        ("05-menu-format", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.menu_open = true;
            app.menu_root = Some(kompozer::menu::MenuId::Format);
        })),
        ("06-site-manager", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.site_open = true;
            app.site_tab = SiteTab::Local;
        })),
        ("07-table-dialog", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.dialog = Some(Dialog::Table {
                rows: "3".into(),
                cols: "3".into(),
                border: "1".into(),
                spacing: "2".into(),
                padding: "2".into(),
                width: "100".into(),
                caption: String::new(),
            });
        })),
        ("08-image-dialog", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.dialog = Some(Dialog::Image {
                src: "https://example.com/photo.jpg".into(),
                alt: "A sample photo".into(),
                width: "320".into(),
                height: "200".into(),
            });
        })),
        ("09-source", Box::new(|app: &mut App| {
            app.enter_mode(Mode::Source);
        })),
        ("10-tags", Box::new(|app: &mut App| {
            app.enter_mode(Mode::Tags);
            app.sel = crate_sel(1, 8);
        })),
        ("11-preview", Box::new(|app: &mut App| {
            app.enter_mode(Mode::Preview);
        })),
        ("12-publish", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.dialog = Some(Dialog::Publish);
        })),
        ("13-about", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.dialog = Some(Dialog::About);
        })),
        ("14-wide", Box::new(|app: &mut App| {
            app.mode = Mode::Normal;
            app.sel = crate_sel(1, 20);
        })),
    ];

    for (name, setup) in scenarios {
        let ctx = egui::Context::default();
        theme::setup_style(&ctx);
        ctx.set_pixels_per_point(PPP);
        // fresh app per scenario (textures are context-bound)
        let data_dir_i = std::env::temp_dir().join("kz_screenshot_data");
        let mut app = App::new(data_dir_i);
        // warm-up frames
        let wide = name == "14-wide";
        let sw = if wide { 411.0 } else { W_DP };
        let sh = if wide { 892.0 } else { H_DP };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(sw, sh));
        let mut raster = Raster::new((sw * PPP) as usize, (sh * PPP) as usize);
        for pass in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(1.0 + pass as f64 * 0.1),
                ..Default::default()
            };
            ctx.begin_pass(input);
            setup(&mut app);
            kompozer::ui::draw(&ctx, &mut app);
            let full = ctx.end_pass();
            for (id, delta) in &full.textures_delta.set {
                raster.apply_texture(*id, delta);
            }
            if pass >= 2 {
                let prims = ctx.tessellate(full.shapes, PPP);
                for p in prims {
                    match p.primitive {
                        egui::epaint::Primitive::Mesh(mesh) => {
                            raster.draw_mesh(p.clip_rect, &mesh);
                        }
                        egui::epaint::Primitive::Callback(_) => {}
                    }
                }
                let mut img = image::RgbaImage::new(raster.w as u32, raster.h as u32);
                for (i, px) in raster.buf.iter().enumerate() {
                    let x = (i % raster.w) as u32;
                    let y = (i / raster.w) as u32;
                    img.put_pixel(x, y, image::Rgba([px[0], px[1], px[2], 255]));
                }
                let path = out_dir.join(format!("{}.png", name));
                img.save(&path).unwrap();
                println!("saved {}", path.display());
            }
        }
        // reset app for next scenario
        app.dialog = None;
        app.menu_open = false;
        app.menu_root = None;
        app.site_open = false;
        app.selection_active = false;
        app.enter_mode(Mode::Normal);
    }
    println!("done");
}

fn crate_sel(b: usize, off: usize) -> kompozer::model::SelState {
    kompozer::model::SelState {
        caret: Some(kompozer::model::Pos::B { b, off }),
        anchor: None,
    }
}

fn select_word_in(app: &mut App, word: &str) {
    for (bi, block) in app.doc.blocks.clone().iter().enumerate() {
        if let kompozer::model::Block::Text(t) = block {
            if let Some(idx) = t.text.find(word) {
                let start = t.text[..idx].chars().count();
                let len = word.chars().count();
                app.sel = kompozer::model::SelState {
                    caret: Some(kompozer::model::Pos::B { b: bi, off: start + len }),
                    anchor: Some(kompozer::model::Pos::B { b: bi, off: start }),
                };
                app.selection_active = true;
                return;
            }
        }
    }
}
