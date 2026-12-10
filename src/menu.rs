//! KompoZer menu structure (File/Edit/View/Insert/Format/Table/Tools/Help) for the drawer.

use crate::app::App;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuId {
    File,
    Edit,
    View,
    Insert,
    Format,
    Table,
    Tools,
    Help,
}

impl MenuId {
    pub const ALL: [MenuId; 8] = [
        MenuId::File,
        MenuId::Edit,
        MenuId::View,
        MenuId::Insert,
        MenuId::Format,
        MenuId::Table,
        MenuId::Tools,
        MenuId::Help,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            MenuId::File => "File",
            MenuId::Edit => "Edit",
            MenuId::View => "View",
            MenuId::Insert => "Insert",
            MenuId::Format => "Format",
            MenuId::Table => "Table",
            MenuId::Tools => "Tools",
            MenuId::Help => "Help",
        }
    }
}

pub enum Action {
    None,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub enabled: bool,
    pub checked: Option<bool>,
    pub action: MenuAction,
    pub separator_after: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuAction {
    New,
    Open,
    Save,
    SaveAs,
    Revert,
    PageProps,
    PublishAs,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    FindReplace,
    ClearStyles,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleComp,
    ToggleFmt,
    ToggleSite,
    ModeNormal,
    ModeTags,
    ModeSource,
    ModePreview,
    Image,
    TableIns,
    Link,
    Anchor,
    HLine,
    SpecialChars,
    Date,
    Bold,
    Italic,
    Underline,
    Strike,
    Sup,
    Sub,
    Size(crate::model::Size),
    Color,
    Paragraph,
    ListBulleted,
    ListNumbered,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Indent,
    Outdent,
    RowAbove,
    RowBelow,
    ColLeft,
    ColRight,
    TableDelRow,
    TableDelCol,
    TableDelTable,
    WordCount,
    Prefs,
    Publish,
    About,
    HelpContent,
    ColorText,
    ColorBg,
}

fn push(out: &mut Vec<MenuItem>, label: &str, action: MenuAction, enabled: bool) {
    out.push(MenuItem {
        label: label.to_string(),
        enabled,
        checked: None,
        action,
        separator_after: false,
    });
}

fn push_sep(out: &mut Vec<MenuItem>) {
    if let Some(last) = out.last_mut() {
        last.separator_after = true;
    }
}

pub fn items(app: &App, menu: MenuId) -> Vec<MenuItem> {
    let sel = app.sel.has_selection();
    let mut out = Vec::new();


    match menu {
        MenuId::File => {
            push(&mut out, "New", MenuAction::New, true);
            push(&mut out, "Open...", MenuAction::Open, true);
            push_sep(&mut out);
            push(&mut out, "Save", MenuAction::Save, app.dirty);
            push(&mut out, "Save As...", MenuAction::SaveAs, true);
            push(&mut out, "Revert", MenuAction::Revert, app.path.is_some() && app.dirty);
            push_sep(&mut out);
            push(&mut out, "Page Title and Properties...", MenuAction::PageProps, true);
            push(&mut out, "Publish As...", MenuAction::PublishAs, true);
        }
        MenuId::Edit => {
            push(&mut out, "Undo", MenuAction::Undo, !app.undo.is_empty());
            push(&mut out, "Redo", MenuAction::Redo, !app.redo.is_empty());
            push_sep(&mut out);
            push(&mut out, "Cut", MenuAction::Cut, sel);
            push(&mut out, "Copy", MenuAction::Copy, sel);
            push(&mut out, "Paste", MenuAction::Paste, !app.clipboard.is_empty());
            push(&mut out, "Delete", MenuAction::Delete, sel);
            push_sep(&mut out);
            push(&mut out, "Select All", MenuAction::SelectAll, true);
            push(&mut out, "Find and Replace...", MenuAction::FindReplace, true);
            push_sep(&mut out);
            push(&mut out, "Remove All Text Styles", MenuAction::ClearStyles, sel);
        }
        MenuId::View => {
            push(&mut out, "Zoom In", MenuAction::ZoomIn, true);
            push(&mut out, "Zoom Out", MenuAction::ZoomOut, true);
            push(&mut out, "Reset Zoom", MenuAction::ZoomReset, app.zoom != 1.0);
            push_sep(&mut out);
            let mut it = MenuItem {
                label: "Composition Toolbar".into(),
                enabled: true,
                checked: Some(app.show_comp),
                action: MenuAction::ToggleComp,
                separator_after: false,
            };
            out.push(it);
            it = MenuItem {
                label: "Format Toolbar".into(),
                enabled: true,
                checked: Some(app.show_fmt),
                action: MenuAction::ToggleFmt,
                separator_after: true,
            };
            out.push(it);
            out.push(MenuItem {
                label: "Show Site Manager".into(),
                enabled: true,
                checked: Some(app.site_open),
                action: MenuAction::ToggleSite,
                separator_after: true,
            });
            for (label, m, action) in [
                ("Normal", crate::app::Mode::Normal, MenuAction::ModeNormal),
                ("HTML Tags", crate::app::Mode::Tags, MenuAction::ModeTags),
                ("Source", crate::app::Mode::Source, MenuAction::ModeSource),
                ("Preview", crate::app::Mode::Preview, MenuAction::ModePreview),
            ] {
                out.push(MenuItem {
                    label: label.into(),
                    enabled: true,
                    checked: Some(app.mode == m),
                    action,
                    separator_after: false,
                });
            }
        }
        MenuId::Insert => {
            push(&mut out, "Image...", MenuAction::Image, app.mode != crate::app::Mode::Preview);
            push(&mut out, "Table...", MenuAction::TableIns, app.mode != crate::app::Mode::Preview);
            push(&mut out, "Link...", MenuAction::Link, app.mode != crate::app::Mode::Preview);
            push(&mut out, "Named Anchor...", MenuAction::Anchor, app.mode != crate::app::Mode::Preview);
            push(&mut out, "Horizontal Line", MenuAction::HLine, app.mode != crate::app::Mode::Preview);
            push_sep(&mut out);
            push(&mut out, "Special Characters...", MenuAction::SpecialChars, app.mode != crate::app::Mode::Preview);
            push(&mut out, "Date and Time", MenuAction::Date, app.mode != crate::app::Mode::Preview);
        }
        MenuId::Format => {
            push(&mut out, "Bold", MenuAction::Bold, true);
            push(&mut out, "Italic", MenuAction::Italic, true);
            push(&mut out, "Underline", MenuAction::Underline, true);
            push(&mut out, "Strikethrough", MenuAction::Strike, true);
            push(&mut out, "Superscript", MenuAction::Sup, true);
            push(&mut out, "Subscript", MenuAction::Sub, true);
            push_sep(&mut out);
            push(&mut out, "Text Color...", MenuAction::ColorText, true);
            push(&mut out, "Highlight Color...", MenuAction::ColorBg, true);
            push_sep(&mut out);
            for (label, sz) in [
                ("xx-small", crate::model::Size::Xxs),
                ("x-small", crate::model::Size::Xs),
                ("small", crate::model::Size::S),
                ("medium", crate::model::Size::M),
                ("large", crate::model::Size::L),
                ("x-large", crate::model::Size::Xl),
                ("xx-large", crate::model::Size::Xxl),
            ] {
                out.push(MenuItem {
                    label: label.into(),
                    enabled: true,
                    checked: Some(typing_size(app) == Some(sz)),
                    action: MenuAction::Size(sz),
                    separator_after: false,
                });
            }
            push_sep(&mut out);
            push(&mut out, "Text Color...", MenuAction::ColorText, true);
            push(&mut out, "Paragraph Style...", MenuAction::Paragraph, true);
            push_sep(&mut out);
            push(&mut out, "Bulleted List", MenuAction::ListBulleted, true);
            push(&mut out, "Numbered List", MenuAction::ListNumbered, true);
            push_sep(&mut out);
            push(&mut out, "Align Left", MenuAction::AlignLeft, true);
            push(&mut out, "Align Center", MenuAction::AlignCenter, true);
            push(&mut out, "Align Right", MenuAction::AlignRight, true);
            push_sep(&mut out);
            push(&mut out, "Increase Indent", MenuAction::Indent, true);
            push(&mut out, "Decrease Indent", MenuAction::Outdent, true);
        }
        MenuId::Table => {
            let in_table = matches!(app.sel.caret, Some(crate::model::Pos::C { .. }));
            push(&mut out, "Insert Table...", MenuAction::TableIns, true);
            push_sep(&mut out);
            push(&mut out, "Insert Row Above", MenuAction::RowAbove, in_table);
            push(&mut out, "Insert Row Below", MenuAction::RowBelow, in_table);
            push(&mut out, "Insert Column to the Left", MenuAction::ColLeft, in_table);
            push(&mut out, "Insert Column to the Right", MenuAction::ColRight, in_table);
            push_sep(&mut out);
            push(&mut out, "Delete Row(s)", MenuAction::TableDelRow, in_table);
            push(&mut out, "Delete Column(s)", MenuAction::TableDelCol, in_table);
            push(&mut out, "Delete Table", MenuAction::TableDelTable, in_table);
        }
        MenuId::Tools => {
            push(&mut out, "Word Count", MenuAction::WordCount, true);
            push(&mut out, "Publish...", MenuAction::Publish, true);
            push(&mut out, "Preferences...", MenuAction::Prefs, true);
        }
        MenuId::Help => {
            push(&mut out, "KompoZer Help", MenuAction::HelpContent, true);
            push(&mut out, "About KompoZer...", MenuAction::About, true);
        }
    }
    push_sep(&mut out);
    out
}

fn typing_size(app: &App) -> Option<crate::model::Size> {
    app.pending.size
}

/// Perform a menu action on the app.
pub fn perform(app: &mut App, action: MenuAction) {
    use crate::app::{Dialog, Mode, PendingAction};
    use crate::model::{HAlign, SDelta, Size as Sz};
    match action {
        MenuAction::New => {
            if app.dirty {
                app.dialog = Some(Dialog::Confirm {
                    message: "Save changes to the current page?".into(),
                    pending: PendingAction::NewPage,
                });
            } else {
                app.new_page();
            }
        }
        MenuAction::Open => {
            app.menu_open = false;
            app.menu_root = None;
            app.site_open = true;
            app.site_tab = crate::app::SiteTab::Local;
        }
        MenuAction::Save => {
            if app.mode == Mode::Source {
                app.apply_source();
            }
            if app.path.is_none() {
                app.dialog = Some(Dialog::SaveAs { name: "page".into() });
            } else {
                let _ = app.save();
            }
        }
        MenuAction::SaveAs => {
            app.dialog = Some(Dialog::SaveAs {
                name: app
                    .path
                    .as_deref()
                    .and_then(|p| p.rsplit('/').next())
                    .unwrap_or("page")
                    .to_string(),
            });
        }
        MenuAction::Revert => {
            if let Some(p) = app.path.clone() {
                if app.open_file(&p).is_ok() {
                    app.toast_now("Page reverted");
                }
            }
        }
        MenuAction::PageProps => {
            app.dialog = Some(Dialog::PageProps {
                title: app.doc.meta.title.clone(),
                author: app.doc.meta.author.clone(),
                description: app.doc.meta.description.clone(),
                bg: app.doc.meta.bg.unwrap_or(egui::Color32::WHITE),
                use_bg: app.doc.meta.bg.is_some(),
            });
        }
        MenuAction::PublishAs => {
            app.dialog = Some(Dialog::Publish);
        }
        MenuAction::Undo => app.undo(),
        MenuAction::Redo => app.redo(),
        MenuAction::Cut => app.cut_selection(),
        MenuAction::Copy => app.copy_selection(),
        MenuAction::Paste => app.paste(),
        MenuAction::Delete => {
            app.act(|doc, sel| {
                doc.delete_selection(sel);
            });
        }
        MenuAction::SelectAll => app.select_all(),
        MenuAction::FindReplace => {
            app.dialog = Some(Dialog::FindReplace {
                needle: String::new(),
                replacement: String::new(),
                match_case: false,
            });
        }
        MenuAction::ClearStyles => {
            app.act(|doc, sel| doc.clear_styles(sel));
        }
        MenuAction::ZoomIn => app.zoom = (app.zoom * 1.25).min(3.0),
        MenuAction::ZoomOut => app.zoom = (app.zoom / 1.25).max(0.5),
        MenuAction::ZoomReset => app.zoom = 1.0,
        MenuAction::ToggleComp => app.show_comp = !app.show_comp,
        MenuAction::ToggleFmt => app.show_fmt = !app.show_fmt,
        MenuAction::ToggleSite => {
            app.site_open = !app.site_open;
            app.menu_open = false;
        }
        MenuAction::ModeNormal => app.enter_mode(Mode::Normal),
        MenuAction::ModeTags => app.enter_mode(Mode::Tags),
        MenuAction::ModeSource => app.enter_mode(Mode::Source),
        MenuAction::ModePreview => app.enter_mode(Mode::Preview),
        MenuAction::Image => {
            app.dialog = Some(Dialog::Image {
                src: String::new(),
                alt: String::new(),
                width: String::new(),
                height: String::new(),
            });
        }
        MenuAction::TableIns => {
            app.dialog = Some(Dialog::Table {
                rows: "3".into(),
                cols: "3".into(),
                border: "1".into(),
                spacing: "2".into(),
                padding: "2".into(),
                width: "100".into(),
                caption: String::new(),
            });
        }
        MenuAction::Link => {
            let text = match app.sel.range() {
                Some((s, e)) if s != e && s.block() == e.block() => {
                    let t = app.doc.blocks.get(s.block()).and_then(|b| b.as_text());
                    t.map(|t| {
                        let chars: Vec<char> = t.text.chars().collect();
                        chars[s.off().min(e.off())..e.off().max(s.off())]
                            .iter()
                            .collect::<String>()
                    })
                    .unwrap_or_default()
                }
                _ => String::new(),
            };
            app.dialog = Some(Dialog::Link {
                href: "https://".into(),
                text,
            });
        }
        MenuAction::Anchor => {
            app.dialog = Some(Dialog::Anchor {
                name: "anchor1".into(),
            });
        }
        MenuAction::HLine => {
            app.act(|doc, sel| doc.insert_rule(sel));
        }
        MenuAction::SpecialChars => {
            app.dialog = Some(Dialog::Chars);
        }
        MenuAction::Date => {
            let now = chrono_like_now();
            app.insert_chars(&now);
        }
        MenuAction::Bold => app.apply_delta_menu(SDelta::Bold(!app.pending.bold)),
        MenuAction::Italic => app.apply_delta_menu(SDelta::Italic(!app.pending.italic)),
        MenuAction::Underline => app.apply_delta_menu(SDelta::Underline(!app.pending.underline)),
        MenuAction::Strike => app.apply_delta_menu(SDelta::Strike(!app.pending.strike)),
        MenuAction::Sup => app.apply_delta_menu(SDelta::Sup(!app.pending.sup)),
        MenuAction::Sub => app.apply_delta_menu(SDelta::Sub(!app.pending.sub)),
        MenuAction::Size(sz) => app.apply_delta_menu(SDelta::Size(sz)),
        MenuAction::Color => app.dialog = Some(Dialog::ColorPick { bg: false }),
        MenuAction::ColorText => app.dialog = Some(Dialog::ColorPick { bg: false }),
        MenuAction::ColorBg => app.dialog = Some(Dialog::ColorPick { bg: true }),
        MenuAction::Paragraph => {
            app.act(|doc, sel| doc.set_kind(sel, crate::model::BlockKind::Paragraph));
        }
        MenuAction::ListBulleted => {
            app.act(|doc, sel| doc.toggle_list(sel, false));
        }
        MenuAction::ListNumbered => {
            app.act(|doc, sel| doc.toggle_list(sel, true));
        }
        MenuAction::AlignLeft => app.act(|doc, sel| doc.set_align(sel, HAlign::Left)),
        MenuAction::AlignCenter => app.act(|doc, sel| doc.set_align(sel, HAlign::Center)),
        MenuAction::AlignRight => app.act(|doc, sel| doc.set_align(sel, HAlign::Right)),
        MenuAction::Indent => app.act(|doc, sel| doc.indent(sel, 1)),
        MenuAction::Outdent => app.act(|doc, sel| doc.indent(sel, -1)),
        MenuAction::RowAbove => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::RowAbove));
        }
        MenuAction::RowBelow => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::RowBelow));
        }
        MenuAction::ColLeft => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::ColLeft));
        }
        MenuAction::ColRight => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::ColRight));
        }
        MenuAction::TableDelRow => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::DelRow));
        }
        MenuAction::TableDelCol => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::DelCol));
        }
        MenuAction::TableDelTable => {
            app.act(|doc, sel| doc.table_op(sel, crate::model::TableOp::DelTable));
        }
        MenuAction::WordCount => {
            let text = app.doc.plain_text();
            let words = text.split_whitespace().count();
            let chars = text.chars().count();
            app.toast_now(&format!("{} words, {} characters", words, chars));
        }
        MenuAction::Prefs => {
            app.dialog = Some(Dialog::Prefs {
                editor_size: format!("{}", app.base_size as i32),
            });
        }
        MenuAction::Publish => {
            app.dialog = Some(Dialog::Publish);
        }
        MenuAction::About => {
            app.dialog = Some(Dialog::About);
        }
        MenuAction::HelpContent => {
            app.dialog = Some(Dialog::Help);
        }
    }
    app.menu_open = false;
    app.menu_root = None;
}

pub fn chrono_like_now() -> String {
    // No chrono dependency: use std::time to build UTC date string.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = secs / 86400;
    let (y, mo, d) = civil_from_days(days as i64);
    format!("{}-{:02}-{:02}", y, mo, d)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
