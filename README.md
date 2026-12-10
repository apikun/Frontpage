# FrontPage 2003 Reborn

**A complete native Rust desktop website editor inspired by Microsoft FrontPage 2003 running on Windows XP.**

FrontPage 2003 Reborn lets you create authentic 1990s / early-2000s style websites — animated GIFs, 88x31 web buttons, under-construction banners, guestbooks, web rings, visitor counters, colorful tiled backgrounds, tables, hyperlinks — and exports **real HTML5** that works in ordinary browsers. It is a genuine, offline-capable desktop application built entirely with [egui](https://github.com/emilk/egui) + [eframe](https://github.com/emilk/egui/tree/master/crates/eframe). No Electron, no Tauri, no web stack, no network required.

![FrontPage 2003 Reborn](https://img.shields.io/badge/Rust-1.76%2B-orange) ![License](https://img.shields.io/badge/license-GPL--3.0-blue)

---

## Feature highlights

### Classic FrontPage 2003 interface
- Windows XP / Office 2003 look: gradient menu bar and toolbars, grey panels, thin borders, beveled buttons, classic dialogs, traditional status bar
- Three **theme options** in Tools → Options: Blue, Silver and Olive (the classic XP color schemes)
- Classic menu bar: **File, Edit, View, Insert, Format, Tools, Table, Window, Help** — every command is functional
- Two compact toolbars with hand-drawn pixel icons: standard toolbar (New, Open, Save, Save As, Undo, Redo, Cut, Copy, Paste, Hyperlink, Image, Table, Gallery, Find, Spelling, view modes, zoom) and formatting toolbar (heading combo, font family, font size, Bold, Italic, Underline, text color, highlight color, alignment, lists, rule, marquee, counter)
- Page tabs on top of the workspace (multiple open documents), Design / Code / Split / Preview **view tabs at the bottom** — just like FrontPage 2003
- Folder List pane on the left, Task Pane on the right (Gallery / Images / Project tabs)
- Status bar with document name, editing mode, cursor position, unsaved-changes indicator and status messages
- Zoom slider (50%–200%) for Design and Preview

### Design view — genuine visual HTML editing
- Structured document model: paragraphs, headings H1–H6, images, lists, tables, rules, marquees, visitor counters
- Click a block to select it, click again / double-click to edit its text inline
- Real **bold / italic rendering** (embedded DejaVu font variants), underline, text color, highlight, font family and per-run font sizes
- Text and background colors, centered / right-aligned blocks, ordered and unordered lists with editable items
- Editable table cells, insert/delete rows and columns, per-cell background colors, table properties (border, width %, caption, background)
- Image resizing (drag values, ±10 buttons, actual size), alt text and per-image hyperlinks
- Hyperlinks: select text → Insert Hyperlink applies it; Ctrl+Click a link in Design or Preview opens it (local pages open inside the editor)
- **Drag & drop GIFs from the gallery straight into the page** (drop zones between every element)
- All edits mutate the structured model and generate **actual HTML**, never a fake preview

### Code view
- Direct HTML source editing in a monospace editor
- **Syntax highlighting** powered by syntect (dark HTML theme)
- Line numbers gutter
- Double-click the highlighted view to start editing at (approximately) the clicked position
- Switching back to Design/Split re-parses the source into the document model — both views stay in sync
- Find and Replace (with match-case, wrap-around, Replace All)

### Preview
- Renders the document's **actual HTML source** through the built-in engine: headings, paragraphs, links (clickable), images, **animated GIFs**, tables, lists, background colors, tiled background images, marquees (animated!) and LED-style visitor counters
- Honest about its scope: it is a lightweight renderer for classic page features, not a full browser

### Retro GIF & Web Button gallery (offline, embedded)
- **72 original assets** across all 16 GeoCities-inspired categories: 88x31 Web Buttons, Animated Banners, Under Construction, Welcome GIFs, Email Buttons, Guestbook Buttons, Web Rings, Visitor Counters, Pixel Art, Animated Backgrounds, Construction Signs, Retro Decorations, Retro Icons, Internet Explorer Buttons, Best Viewed With Buttons, Miscellaneous GIFs
- Every asset is original artwork generated for this project — nothing copyrighted is redistributed
- Windows-XP-file-browser style task pane: thumbnail grid with live animated previews, category navigation, search box, favorites (persisted), filename + dimensions + size display, Insert button, Copy-to-project, Refresh
- **Animated GIFs stay animated everywhere** — gallery thumbnails, page canvas, preview — never converted to static images
- A **GifCities button** opens <https://gifcities.org/> in your external browser so you can hunt for more GIFs and import them into the local gallery folder. No scraping, no API assumptions — the local gallery works fully offline
- Import GIFs from disk into `images/gallery-imports/` inside your project

### Asset manager
- Browse the project `images/` folder with thumbnails, file sizes and dimensions
- Import multiple images at once (copied into `images/`), rename, delete, search
- Create custom collections (sub-folders) and navigate into them
- Insert any project image into the page with a click or drag

### Project & file management
- A project is a folder with `.htm`/`.html` pages and an `images/` folder — e.g.

  ```
  website/
  ├── index.html
  ├── about.html
  ├── links.html
  ├── guestbook.html
  └── images/
  ```

- **New Project** scaffolds exactly that structure with four themed starter pages
- Open Project Folder, Folder List pane, New Page (with 5 templates: Blank, Classic Home Page, Favorite Links, About Me, Guestbook)
- Save / Save As / Save All, Open Recent, unsaved-changes indicator, confirmation before discarding changes (page close and app exit)
- Embedded gallery assets are written into `images/` on save; all image references are **relative paths**, so the site is portable
- Renaming/deleting images automatically rewrites references inside open pages

### Page properties & retro extras
- Page Properties dialog: title, background color, text color, hyperlink + visited-link colors, background image (tiled)
- Insert **Marquee** (scrolling text — yes, real `<marquee>`, it still works in every major browser)
- Insert **Visitor Counter** (green LED box; exports as static styled HTML — a real counter needs a server, and the app is honest about that)
- Insert Table / Image / Hyperlink / Horizontal Rule dialogs, Find, Replace, Options, Spelling, Help, About
- Keyboard shortcuts: Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+Z, Ctrl+Y, Ctrl+F, Ctrl+H, Ctrl+B/I/U, Ctrl+K
- Basic spellcheck with a built-in English dictionary, suggestions, ignore list and a persistent custom dictionary

### Reliability
- Every visible button and menu command is wired to real behavior — no placeholders
- Malformed HTML is parsed gracefully (implied end tags, unmatched tags ignored, unclosed elements recovered)
- File errors are reported in the status bar, never silently discarded
- Undo/redo (100 levels) covers every mutation, including code→design round trips

---

## Changelog

### 1.1.0 — Polish release (UI patterns modeled after the open-source KompoZer/Nvu editors)
- Images inserted from the gallery render immediately, before the page is saved (pending assets are drawn from memory)
- Fixed images with an explicit width/height rendering squished in Preview
- Missing image files show a clear "missing image" placeholder in Design and Preview instead of raw text
- Design view draws a real white page canvas (or the page background color)
- Flat, full-width menu items like native menus (previously raised buttons)
- B/I/U toolbar buttons show the toggled state at the text selection
- Status bar shows a KompoZer-style element path (e.g. `body › table › cell 2,3`) instead of "element 9"
- Input fields are white XP-style (previously black); side panels and tab bar get proper light fills
- Dialogs open centered, close with Escape, right-aligned buttons, bold confirm messages
- Zoom presets (50–200%) combo in the toolbar; icons on the Design/Code/Split/Preview tabs
- Framed gallery preview; a Save All toolbar button appears when any page has unsaved changes

### 1.0.0 — Initial release

---

## Building

### Requirements
- **Rust 1.76 or newer** — install via [rustup](https://rustup.rs)
- Desktop OpenGL 2+ driver (eframe/glow backend)
- Linux/Windows/macOS supported (targeted: Linux + Windows)

### Build & run

```bash
cargo run --release
```

That's it — all assets (72 GIFs, 45 icons, fonts) are embedded in the binary; there are no runtime downloads.

### Linux build instructions

```bash
# Debian / Ubuntu
sudo apt update
sudo apt install -y build-essential git
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
git clone <this repo>
cd Frontpage
cargo build --release
./target/release/frontpage2003-reborn
```

Runtime libraries (already present on any desktop system; only needed on headless/minimal setups):

```bash
sudo apt install -y libxkbcommon-x11-0 libgl1 mesa-utils
```

Native file dialogs use the **xdg-desktop-portal** backend (no GTK build dependency). If a portal is unavailable (e.g. bare X11 sessions), the app automatically offers a *type-the-path* dialog instead — you are never blocked.

### Windows build instructions

```bash
winget install Rustlang.Rustup        # or download rustup-init.exe from rustup.rs
git clone <this repo>
cd Frontpage
cargo build --release
target\release\frontpage2003-reborn.exe
```

Windows uses the native `IFileDialog` dialogs (Common Controls v6). No extra runtime DLLs are needed.

### Cross-checking

```bash
cargo test          # 15 tests: HTML round-trip, entities, malformed HTML, assets, fonts
cargo build --release
```

---

## Usage guide

1. **Create a project** — File → New Project..., pick a folder. You get `index.html`, `about.html`, `links.html`, `guestbook.html` and `images/`.
2. **Design a page** — the Design view opens. Click any paragraph and type. Select text, then use the formatting toolbar. Insert → Table..., Insert → Image from Gallery..., or simply **drag a GIF from the gallery pane into the page**.
3. **Tweak the source** — switch to Code view, click *Edit*, change the HTML. Switch back to Design; the page model updates.
4. **Preview** — the Preview tab renders the real source, animations included.
5. **Save** — Ctrl+S. Embedded gallery GIFs you used are written into `images/`, references stay relative, and the exported file is clean HTML5 you can upload anywhere.
6. **More GIFs** — press *GifCities...* in the gallery pane to search gifcities.org in your browser; download what you like and use *Import GIF to Gallery...*.

## Architecture

```
src/
├── main.rs          eframe entry point, window + icon setup
├── app.rs           App/Page core state, commands, panels wiring, shortcuts, undo/redo
├── editor.rs        Design view (visual editor) + Code view (source editor)
├── document.rs      Structured document model (blocks, runs, tables, lists...)
├── html.rs          HTML5 generation + tolerant HTML parser (sync Design ⇄ Code)
├── preview.rs       Lightweight preview renderer (backgrounds, tables, marquee, GIFs)
├── toolbar.rs       Menu bar, standard + formatting toolbars, view tabs
├── dialogs.rs       All classic dialog boxes
├── file_manager.rs  Projects, page I/O, folder list, imports, templates
├── asset_manager.rs Texture cache, GIF/image decoding, project images pane
├── gif_gallery.rs   Embedded retro gallery (GifCities-inspired)
├── settings.rs      serde/serde_json persistence (recents, favorites, theme, dictionary)
├── theme.rs         XP/Office-2003 palettes and styling
└── assets.rs        Embedded gallery/icons/fonts via include_dir/include_bytes
```

The GUI, document model, HTML generation/parsing, preview rendering and asset management are fully separated; the document model is the single source of truth, and HTML is only ever generated from it or parsed into it.

## Honest limitations

- The Code view shows live syntax highlighting in read mode; while actively typing, the editor shows plain monospace text and returns to colored highlighting when you click away.
- The preview renderer covers classic page features (headings, paragraphs, links, images, animated GIFs, tables, lists, backgrounds, counters, marquees) — it is not a full browser engine, and does not pretend to be.
- Find & Replace in Design view matches within text runs; replacements never cross formatting boundaries.
- The visitor counter exports static HTML (no server, by design — the app is offline).
- SVG files can be imported and referenced; they are shown as placeholders in Design/Preview (rendering SVG requires an extra engine) but export correctly and render in browsers.
- The spellcheck dictionary is a built-in ~700-word English list; extend it via the Spelling dialog ("Add to dictionary").
- Native dialogs on Linux go through xdg-desktop-portal; a manual path dialog is the fallback.

## License

GPL-3.0 — see [LICENSE](LICENSE). The bundled DejaVu fonts carry their own permissive license in `assets/fonts/LICENSE_DEJAVU`. All gallery artwork is original generated content created for this project. This project is not affiliated with or endorsed by Microsoft.
