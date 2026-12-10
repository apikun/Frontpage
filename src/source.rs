//! Source mode: raw HTML editor with lightweight syntax highlighting.

use crate::app::App;
use egui::{
    epaint::text::{LayoutJob, TextFormat, TextWrapping},
    Color32, FontId,
};

const TAG_COL: Color32 = Color32::from_rgb(60, 100, 170);
const ATTR_COL: Color32 = Color32::from_rgb(160, 70, 50);
const STR_COL: Color32 = Color32::from_rgb(60, 130, 70);
const ENTITY_COL: Color32 = Color32::from_rgb(150, 90, 160);
const TEXT_COL: Color32 = Color32::from_rgb(45, 45, 45);

fn highlight(src: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap = TextWrapping {
        max_width: f32::INFINITY,
        ..Default::default()
    };
    let mono = FontId::monospace(12.5);
    let push = |job: &mut LayoutJob, text: &str, color: Color32| {
        if !text.is_empty() {
            job.append(
                text,
                0.0,
                TextFormat {
                    font_id: mono.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
    };
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut plain = String::new();
    while i < bytes.len() {
        let rest = &src[i..];
        if rest.starts_with('<') {
            push(&mut job, &plain, TEXT_COL);
            plain.clear();
            // tag until '>'
            let end = rest.find('>').map(|k| i + k + 1).unwrap_or(src.len());
            let tag = &src[i..end];
            let tagb = tag.as_bytes();
            let mut j = 0;
            while j < tagb.len() {
                let c = tagb[j] as char;
                if c.is_alphabetic() && (j == 0 || tagb[j - 1] == b'<' || tagb[j - 1] == b'/') {
                    let s = j;
                    while j < tagb.len() && (tagb[j] as char).is_alphanumeric() {
                        j += 1;
                    }
                    push(&mut job, &tag[s..j], TAG_COL);
                } else if c == '"' || c == '\'' {
                    let s = j;
                    j += 1;
                    while j < tagb.len() && tagb[j] as char != c {
                        j += 1;
                    }
                    j = (j + 1).min(tagb.len());
                    push(&mut job, &tag[s..j], STR_COL);
                } else if c.is_alphanumeric() || c == '-' {
                    let s = j;
                    while j < tagb.len() {
                        let cj = tagb[j] as char;
                        if cj.is_alphanumeric() || cj == '-' {
                            j += 1;
                        } else {
                            break;
                        }
                    }
                    push(&mut job, &tag[s..j], ATTR_COL);
                } else {
                    push(&mut job, &tag[j..j + 1], TAG_COL);
                    j += 1;
                }
            }
            i = end;
            continue;
        }
        if rest.starts_with('&') {
            let end = rest
                .find(';')
                .map(|k| i + k + 1)
                .filter(|e| e - i <= 10)
                .unwrap_or(i + 1);
            push(&mut job, &plain, TEXT_COL);
            plain.clear();
            push(&mut job, &src[i..end], ENTITY_COL);
            i = end;
            continue;
        }
        // accumulate plain char
        let ch_len = {
            let b = bytes[i];
            if b < 0x80 {
                1
            } else if b >> 5 == 0b110 {
                2
            } else if b >> 4 == 0b1110 {
                3
            } else {
                4
            }
        };
        plain.push_str(&src[i..i + ch_len]);
        i += ch_len;
    }
    push(&mut job, &plain, TEXT_COL);
    job
}

pub fn draw(ctx: &egui::Context, app: &mut App) {
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(egui::Color32::from_rgb(250, 250, 248)))
        .show(ctx, |ui| {
            if app.source_dirty {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "Source changed \u{2014} applied when you leave Source mode",
                        )
                        .small()
                        .color(egui::Color32::from_rgb(160, 110, 20)),
                    ),
                );
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| -> std::sync::Arc<egui::Galley> {
                        let mut job = highlight(buf.as_str());
                        if wrap > 0.0 && wrap.is_finite() {
                            job.wrap.max_width = wrap;
                        }
                        ui.ctx().fonts_mut(|f| f.layout_job(job))
                    };
                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut app.source_text)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(24)
                            .layouter(&mut layouter),
                    );
                    if resp.changed() {
                        app.source_dirty = true;
                    }
                });
            app.canvas_focused = false;
        });
}
