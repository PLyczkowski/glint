<div align="center">

<img src="crates/glint/installer/logo.svg" width="96" alt="Slate Files logo">

# Slate Files

**A customized personal fork of [Glint](https://github.com/shadijhade/glint) — a fast, native file manager for Windows written in Rust and GPUI.**

[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4)](#build-from-source)
[![Rust and GPUI](https://img.shields.io/badge/Rust-GPUI-b7410e?logo=rust)](#build-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea44f)](LICENSE)

</div>

> **Fork note:** Slate Files is a downstream fork of [shadijhade/glint](https://github.com/shadijhade/glint). It keeps Glint's fast Rust/Win32 core, Instant Search service, previews, and Windows shell integration while tailoring the interface, layout, themes, tab workflow, and defaults for dense dual-pane daily use. Upstream improvements and bug fixes from Glint are cherry-picked downstream.

## What Slate Files changes

- **Compact, flat desktop chrome:** Streamlined 36 px top bar with a top-left sidebar toggle, hamburger menu, **New folder** and **Tools** menus on the left, open drag space in the center, and **View** dropdown + view mode controls on the right. The bottom bar is trimmed to half height with a crisp top separator, and the floating bottom action dock is removed.
- **Solid Dark and Light themes (Dark default):** Unified flat, solid-color Dark and Light palettes with a crisp teal accent and full-width high-contrast list selection borders, removing gradients and tinted washes. Extensible custom JSON themes are supported from Slate's themes folder.
- **Sharp visual details:** Hard-cornered Windows-yellow folder icons across all views (including live folder preview pockets in grid view), subtle alternating row stripes, 12 px trailing list padding, active-pane edge indicators, and a **Crisp** pixel-snapped text rendering option alongside **Smooth**.
- **Per-pane navigation bar:** Each pane gets its own navigation buttons, breadcrumb address bar, and search box directly below its tab strip and above its column headers.
- **Cleaner defaults for dense browsing:** Folder header banner, folder open/tab transition animations, inline folder peek on hover, color labels, Escape-to-minimize, and the automatic cross-pane compare banner are all gated behind Settings toggles (off by default).
- **Contextual folder menu:** **Paste** is always available in the folder background right-click menu.
- **Custom-build friendly:** Upstream auto-update prompts are disabled so local fork builds are never overwritten by upstream installers.

## Features added in Slate Files

- **Horizontal tabs with pinning and custom names:** Optional horizontal tab strip with outlined active tabs that blend seamlessly into the pane below, enlarged `+` button directly beside the rightmost tab, right-click **Rename tab**, and **Pin tab** (pinned tabs lock to their folder, opening navigated subfolders in a new tab).
- **Tab behavior customization:** Configurable default **New tab folder**, **Switch to newly opened tab** toggle (for middle-click / Ctrl+Enter), and optional **Windows shell icons on tabs**.
- **Per-folder view memory:** Remembers whether each folder was last viewed in List or Grid mode across tab closes and app restarts.
- **Drag-and-drop column reordering:** Click and hold any column header to drag it into a new position with smooth slide tweening, paired with neighbor-only column resizing.
- **Recursive `Files` column:** Optional right-aligned, sortable column displaying total recursive file counts inside each folder via the Instant Search index.
- **Global hide-filter patterns:** Hide clutter files and extensions globally across folders, toggled on/off with **Show hidden items** (`Ctrl+H`).
- **Universal Windows shell icons:** Fast cached Windows shell icons for shortcuts (with `.lnk` hidden), files, folders, and tabs.
- **Configurable list row spacing:** Four density presets (**Tight**, **Compact** default, **Medium**, **Spacious**) to tune vertical spacing between rows.
- **Zero-downtime live rebuild helper:** [`scripts/rebuild.ps1`](scripts/rebuild.ps1) builds a new release binary while the running copy stays open, then gracefully closes and relaunches it with open tabs and window layout restored.

## Core capabilities inherited from Glint

All of Glint's underlying performance and file-management features remain intact (including downstream-synced improvements):

- **Fast native browsing:** Single-pass Win32 folder reading, natural sorting, virtualized list/grid/columns/gallery views, per-tab tile zoom, and nameless image grid mode.
- **Instant folder sizes & disk usage map:** Automatic folder sizes in the list and interactive multi-level disk usage treemaps via the NTFS Instant Search service (or built-in `pdu`).
- **Fast search across names and file contents:** NTFS Master File Table + USN journal indexing for instant name search, plus `fd` and `ripgrep` for content search across code, PDFs, Office documents, and OCR'd images.
- **Rich previews & Quick Look (`Space`):** Code, Markdown, JSON/YAML/TOML trees, spreadsheets, PDFs, images, PSD/AI/EPS, Word/PowerPoint/OpenDocument, hex bytes, media autoplay, and native Windows preview handlers.
- **Customizable sidebar & bottom preview:** Hide individual places/drives/sections, drag-reorder sidebar items, dock the preview pane at the bottom of the sidebar, and scale the interface from 100% to 200%.
- **Compact right-click menu:** Tight context menu with Windows' native shell menu available beside it.
- **Fast file operations & tools:** Fast same-drive moves, multi-threaded small-file SSD copies, fast Recycle Bin delete/undo, native Windows `IFileOperation`, archives opened like folders (zip, 7z, rar, tar, iso), batch rename, dual-pane folder compare/sync, file compare, File Basket, File X-Ray checksums, Clean up, and Time Machine.

## Build from source

Requirements: Windows 10 (1809+) or Windows 11 (x64), [Rust](https://www.rust-lang.org/tools/install) (stable MSVC toolchain with Visual Studio C++ build tools), and [Node.js](https://nodejs.org/) 22+ for fetching bundled search tools (`ripgrep` and `fd`).

```powershell
git clone https://github.com/PLyczkowski/slate-files.git
cd slate-files
node scripts/fetch-tools.mjs
cargo build --release -p glint -p glint-index
```

The release binaries are written to `target\ui\release\Glint.exe` and `target\ui\release\glint-index.exe`.

To rebuild and seamlessly restart a live running instance without losing open tabs:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\rebuild.ps1
```

Verification checks:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
node scripts/check-imports.mjs
```

## Acknowledgments & License

- Built on **[Glint](https://github.com/shadijhade/glint)** by Shadi Jhade — all credit for the architecture, Rust/GPUI engine, Instant Search service, previews, and core features goes to the upstream Glint project.
- Uses [GPUI](https://www.gpui.rs/), [windows-rs](https://github.com/microsoft/windows-rs), [ripgrep](https://github.com/BurntSushi/ripgrep), [fd](https://github.com/sharkdp/fd), and [pdu](https://github.com/KSXGitHub/parallel-disk-usage).
- Licensed under the **MIT License** — see [LICENSE](LICENSE), [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md), and [THIRD_PARTY_CRATES.md](THIRD_PARTY_CRATES.md).
