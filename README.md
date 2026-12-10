# KompoZer for Android

A **complete rewrite in Rust + egui** of [KompoZer](https://sourceforge.net/p/kompozer/code/ci/default/tree/) — the classic open-source web authoring tool (Nvu / Mozilla Composer descendant) — rebuilt as a native Android app, with the KompoZer UI re-imagined for small touch screens such as the **Samsung Galaxy A06 5G** (720x1600, ~360dp wide).

This is not a wrapper or a web view: the whole editor is Rust, rendered with egui (glow/GLES2), packaged as a single `cdylib` inside a plain `NativeActivity` APK with **no Java code** (`android:hasCode="false"`).

## Screenshots

| Normal editing | HTML Tags mode | Source mode | Preview |
| --- | --- | --- | --- |
| ![Normal](screenshots/01-normal.png) | ![Tags](screenshots/10-tags.png) | ![Source](screenshots/09-source.png) | ![Preview](screenshots/11-preview.png) |

| KompoZer menus | Insert Table | Site Manager | About |
| --- | --- | --- | --- |
| ![File menu](screenshots/03-menu-file.png) | ![Table](screenshots/07-table-dialog.png) | ![Site Manager](screenshots/06-site-manager.png) | ![About](screenshots/13-about.png) |

## KompoZer UI, phone-sized

The desktop UI is faithfully adapted rather than discarded:

- **Header bar** — hamburger menu, page title (with dirty marker), Site Manager and Save.
- **Composition toolbar** — the classic icon row (New, Open, Save, Publish, Browse, Undo, Redo, Cut, Copy, Paste, Find, Image, Link, Anchor, H.Line, Table, Lists) using the **original KompoZer theme icons**, horizontally scrollable.
- **Format toolbar** — Paragraph style, Font face and Font size dropdowns; Bold / Italic / Underline / Strikethrough; text color and highlight; indent / outdent; alignment — two compact rows.
- **Edit-mode tabs** at the bottom edge: **Normal | HTML Tags | Source | Preview**, exactly like KompoZer's four editing modes (with tag chips drawn in the margin in HTML Tags mode).
- **Status bar** with the element path (`body ▸ p ▸ a`) and zoom control.
- **Site Manager** as a slide-in drawer: local sites/pages with document icons, plus a Remote tab fed by FTP listings.
- **Full KompoZer menu tree** (File / Edit / View / Insert / Format / Table / Tools / Help) in a two-stage drawer.

## Feature list

- Block editing: paragraphs, headings 1-6, preformatted, blockquotes, bulleted/numbered lists, horizontal rules, alignment.
- Inline formatting: bold, italic, underline, strikethrough, sub/superscript, font face/size, text color, highlight, links, named anchors, inline images.
- Tables: insert with border/spacing/padding/width/caption, th headers, insert/delete rows and columns.
- Editing: tap-to-place caret, double-tap word select, drag-extend selection, undo/redo (100 steps), internal clipboard, find & replace.
- Four editing modes with live HTML round-trip (KompoZer-era markup: `<font>`, `bgcolor`, align attributes — tolerant parser also reads modern CSS-ish markup).
- **FTP publishing** (Tools → Publish) on a background thread — upload the page, list the remote directory into the Site Manager.
- Page Title & Properties (title/author/description/background), word count, special characters, date insert, offline Help, zoom.
- Touch-first: 38-44dp touch targets, drag-to-scroll canvas (disabled while selecting), soft keyboard shown automatically while the caret is active, `adjustResize` layout.

## Build

Desktop APK pipeline (no Gradle):

```sh
# prerequisites: Rust, Android NDK r27b, Android build-tools 34 + platform android-34, JDK
export PATH=$HOME/.cargo/bin:$PATH
bash scripts/build_apk.sh          # -> KompoZer-Android.apk (arm64-v8a)
```

What it does: `cargo build --release --lib --target aarch64-linux-android` → `aapt2` compiles the manifest/resources → the `libkompozer.so` is zipped in → `zipalign` → `apksigner` (debug keystore, generated on first run).

Run the same UI on desktop (phone-sized window):

```sh
cargo run --release             # desktop preview window (412x892)
cargo run --release --bin screenshot   # render the screenshot set headlessly
```

## Project layout

```
src/model.rs    document model: blocks, styled spans, caret/selection, all editing ops
src/html.rs     HTML generator + tolerant parser (entities, font/span styles, tables)
src/canvas.rs   WYSIWYG canvas: layout, caret, selection, tag chips, images, touch input
src/source.rs   Source mode with lightweight HTML syntax highlighting
src/ui.rs       header, toolbars, status bar, mode tabs, menu drawer, Site Manager, toast
src/menu.rs     the KompoZer menu tree + actions
src/dialogs.rs  Table/Image/Link/Anchor/PageProps/Find/Prefs/Publish/About/Help dialogs
src/publish.rs  FTP publish (suppaftp) on a worker thread
src/icons.rs    authentic KompoZer theme PNGs (from the KompoZer source tree) + generated extras
src/theme.rs    KompoZer-classic palette, Liberation font families (Times/Arial/Courier metrics)
src/bin/screenshot.rs  headless renderer (software rasterizer) for the screenshots
```

## Notes & limitations

- arm64-v8a only. Remote images are shown as placeholders (the app is offline-friendly); local and `data:` URI images render.
- Publishing uses plain FTP (port 21). Credentials are kept in memory only.
- The internal clipboard covers in-app copy/paste; the system clipboard needs a JNI bridge and is not wired up.

## License

MPL-2.0. KompoZer's icons and design language are used as the visual reference for this port; KompoZer is a KompoZer project (https://kompozer.sourceforge.io).
