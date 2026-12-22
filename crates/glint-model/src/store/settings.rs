//! Glint's settings: their types, defaults and the order they are saved in.

use super::saved_paths::{PathOut, PathsOut, read_paths};
use crate::columns::ColumnId;
use crate::custom::{CustomCommand, read_commands};
use crate::entries::{Sort, SortKey};
use crate::grid::TileSize;
use crate::groups::GroupBy;
use crate::marks::{Label, default_labels};
use crate::path_json;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::PathBuf;

/// The interface's theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// The dark palette whatever Windows' mode is.
    Dark,
    /// The light palette whatever Windows' mode is.
    Light,
    /// The palette that matches Windows' app color mode.
    System,
}

/// Windows 11's Mica behind the title bar and the sidebar, or a solid window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    /// Windows 11's Mica material.
    Mica,
    /// An opaque window background.
    Solid,
}

/// Glint's pink, or the accent color chosen in Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    /// Glint's own pink.
    Glint,
    /// The accent color set in Windows.
    Windows,
}

/// The text size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontSize {
    /// The smallest text size.
    Small,
    /// The default text size.
    Medium,
    /// Larger than the default.
    Large,
    /// The largest text size.
    ExtraLarge,
}

/// How heavy text is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextWeight {
    /// Each text as it is meant, which for most of it is regular.
    #[default]
    Regular,
    /// What is regular is semibold, and what stands out bold.
    Semibold,
    /// All of it is bold.
    Bold,
}

impl TextWeight {
    /// How much heavier than meant each text is, up to bold, in the units fonts are weighed in (regular is 400 and bold
    /// 700).
    #[must_use]
    pub const fn raise(self) -> u16 {
        match self {
            Self::Regular => 0,
            Self::Semibold => 200,
            Self::Bold => 300,
        }
    }
}

/// How text glyphs are rasterized on screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextRendering {
    /// Default smooth subpixel positioning.
    #[default]
    Smooth,
    /// Classic pixel-snapped hinting for sharper small UI text.
    Crisp,
}

/// Vertical spacing between rows in the file list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowSpacing {
    /// Ultra-dense list rows (~5 px gap between icons).
    Tight,
    /// Default list rows (half the original vertical gap between icons).
    #[default]
    Compact,
    /// Balanced list rows.
    Medium,
    /// Spacious list rows (Glint's original 2 rem height).
    Spacious,
}

/// How large the interface is drawn, in percent of what the scale set in Windows asks for: 100, the default, to 200. A
/// number outside these, which only an edited file has, is the nearest of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct InterfaceSize(u16);

impl InterfaceSize {
    /// The sizes Settings offers.
    pub const OFFERED: [Self; 5] = [Self(100), Self(125), Self(150), Self(175), Self(200)];

    /// The size in percent.
    #[must_use]
    pub const fn percent(self) -> u16 {
        self.0
    }

    /// How many times as large as Windows asks for: 1.25 for 125 percent.
    #[must_use]
    pub fn times(self) -> f32 {
        f32::from(self.0) / 100.
    }
}

impl Default for InterfaceSize {
    fn default() -> Self {
        Self(100)
    }
}

impl From<u16> for InterfaceSize {
    fn from(percent: u16) -> Self {
        Self(percent.clamp(100, 200))
    }
}

impl From<InterfaceSize> for u16 {
    fn from(size: InterfaceSize) -> Self {
        size.0
    }
}

/// Where Glint opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartFolder {
    /// The home folder, the default.
    Home,
    /// The This PC page.
    ThisPc,
    /// The Recent files page.
    Recent,
    /// The folder that was open when Glint last closed, or the home folder when none is remembered.
    Last,
}

/// The list's columns whose width can be dragged (the name takes what's left).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Column {
    /// The modified-date column.
    Date,
    /// The file type's name.
    Type,
    /// The file size.
    Size,
    /// The date a photo was taken.
    Taken,
    /// The pixel size of pictures and videos.
    Dimensions,
    /// The length of audio and video.
    Duration,
    /// The artist from an audio file's tags.
    Artist,
    /// The album from an audio file's tags.
    Album,
    /// The item's label.
    Label,
    /// The item's tags.
    Tags,
    /// The first line of the item's comment.
    Comment,
    /// Recursive file count inside a folder.
    Files,
}

/// Widths dragged in the list's header, in pixels; unset: the default (`Partial<Record<Column, number>>`).
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct ColumnWidths {
    /// The modified-date column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<f64>,
    /// The type column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<f64>,
    /// The size column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// The taken-date column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<f64>,
    /// The dimensions column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<f64>,
    /// The duration column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// The artist column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<f64>,
    /// The album column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<f64>,
    /// The label column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<f64>,
    /// The tags column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<f64>,
    /// The comment column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<f64>,
    /// The files-count column's width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<f64>,
}

/// Glint's settings. They are saved flat, in the order of the `lenient_deserialize!` list below, whichever group a
/// switch is kept in here (`Serialize` is written out for that). Clean up's group is the one object, `cleanup`,
/// written only once it differs from the default.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own that a person turns on or off"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The interface theme, `Light` by default.
    pub theme: Theme,
    /// Optional named color scheme (built-in like `"slate"`, or a custom `<id>.json` in the themes folder).
    /// `None` uses the default Light/Dark/System palette. Not written while `None`.
    pub color_scheme: Option<String>,
    /// The window backdrop, Mica by default.
    pub backdrop: Backdrop,
    /// Where the accent color comes from, Glint's pink by default.
    pub accent: Accent,
    /// The text size, `Medium` by default.
    pub font_size: FontSize,
    /// How heavy text is, `Regular` by default. Not written while it is.
    pub text_weight: TextWeight,
    /// The font family of everything but code. Empty, which isn't written, for Glint's own.
    pub font: String,
    /// The font family of code, paths and other text whose characters are all as wide. Empty for Glint's own.
    pub code_font: String,
    /// How large the interface is drawn, text included, 100 percent by default.
    pub interface_size: InterfaceSize,
    /// How text glyphs are rendered (`Smooth` by default). Not written while default.
    pub text_rendering: TextRendering,
    /// Vertical spacing between rows in the file list, `Compact` by default. Not written while default.
    pub row_spacing: RowSpacing,
    /// The most matching lines a text search returns, 10 000 by default. `None` means no limit.
    pub max_results: Option<u64>,
    /// Program used to open files; empty = system default.
    pub editor_path: PathBuf,
    /// Glob patterns the text search skips, such as folder names and `*.dll`. The default lists build output,
    /// binary formats and lock files.
    pub exclusions: Vec<String>,
    /// The most entries each history list keeps, 1000 by default. At least 10 are always kept.
    pub max_history_items: u32,
    // Files
    /// Where Glint opens when it has neither launch arguments nor tabs to restore, `Home` by default.
    pub start_folder: StartFolder,
    /// Optional folder (or special place like `"This PC"` or `"Home"`) opened by a new tab (`Ctrl+T` / `+`).
    /// Empty opens the current tab's folder. Not written while empty.
    pub new_tab_folder: PathBuf,
    /// Whether the list shows items that Windows marks as hidden, off by default.
    pub show_hidden: bool,
    /// Wildcard patterns of file and folder names hidden from normal folder listings while `show_hidden` is off
    /// (for example `*.import` or `desktop.ini`). Not written while empty.
    pub hide_patterns: Vec<String>,
    /// Whether folders sort before files whatever the sort key, on by default.
    pub folders_first: bool,
    /// Group by in the list: headers over each kind, date, size, type or label.
    pub group_by: GroupBy,
    /// The columns the list shows after the name, in order. The default is Modified, Type and Size.
    pub list_columns: Vec<ColumnId>,
    /// Gallery: folders whose photos and videos it shows, besides Pictures and Videos.
    pub gallery_folders: Vec<PathBuf>,
    /// How big the grid's tiles are, in every tab that wasn't zoomed to a size of its own.
    pub tile_size: TileSize,
    /// The sort of a folder that has no view of its own, by name ascending by default.
    pub sort: Sort,
    // Find files (fd)
    /// Whether find-files searches leave out what `.gitignore` files list, off by default.
    pub find_respect_ignore: bool,
    /// The most files and folders a find returns, 50 000 by default. `None` means no limit.
    pub find_max_results: Option<u64>,
    /// Names that find, quick search and the pane comparison skip, `node_modules` and `.git` by default.
    pub find_exclusions: Vec<String>,
    // Quick search: a shortcut from anywhere (None: off)
    /// The global shortcut that opens quick search from any application, `Ctrl+Alt+F` by default. `None` turns it off.
    pub quick_shortcut: Option<String>,
    /// Widths dragged in the list's header.
    pub columns: ColumnWidths,
    /// The preview pane's width in pixels (None: the default).
    pub preview_width: Option<f64>,
    /// Where the preview pane is: beside the files by default.
    pub preview_place: PreviewPlace,
    /// The preview pane's height in pixels at the foot of the sidebar, once it was dragged.
    pub preview_height: Option<f64>,
    /// Dual-pane view: the first pane's share of the width (None: half).
    pub dual_split: Option<f64>,
    /// The disk-usage map's Growth colors: what grew in the last this many days (1, 7 or 30).
    pub growth_days: u32,
    /// Whether color labels are enabled (row tints, label pills, shortcuts, menus, and sidebar section), off by default.
    pub color_labels: bool,
    /// The labels a file can carry, in their order (Settings → Files → Labels).
    pub labels: Vec<Label>,
    /// The sidebar's sections that are folded to their title, by that title as the code names it ("Tags").
    pub sidebar_folded: Vec<String>,
    /// The places and sections hidden from the sidebar, each by its code ([`crate::sidebar::SidebarPart::code`]).
    /// Not written while none is.
    pub sidebar_hidden: Vec<String>,
    /// The sidebar's sections in the order they were put in, each by its code
    /// ([`crate::sidebar::SidebarSection::code`]). Not written while they stand as they come.
    pub sidebar_order: Vec<String>,
    /// The item menu's "Rename as": patterns of the batch renamer, applied in one press (`{now:yyyyMMdd}_{name}`).
    pub quick_renames: Vec<String>,
    /// New's quick folders: the names a folder made in one press gets, dates in them (`{now:yyyy-MM-dd}`).
    pub quick_folders: Vec<String>,
    /// The person's own commands in the right-click menus, in their order there. Not written while there are none.
    pub custom_commands: Vec<CustomCommand>,
    /// What the text search shows and asks.
    pub text_search: TextSearchSettings,
    /// Previews of files.
    pub preview: PreviewSettings,
    /// The strip under a preview.
    pub strip: StripSettings,
    /// What a folder keeps and shows of its own.
    pub folder: FolderSettings,
    /// What the grid's tiles show.
    pub grid: GridSettings,
    /// What Quick Look does when it opens.
    pub quick_look: QuickLookSettings,
    /// How Glint starts and stays.
    pub startup: StartupSettings,
    /// The sidebar.
    pub sidebar: SidebarSettings,
    /// Copying and deleting.
    pub file_ops: FileOpSettings,
    /// Copying and moving without the queue.
    pub transfers: TransferSettings,
    /// Cleaning up a folder.
    pub cleanup: CleanupSettings,
    /// Comparing the two panes.
    pub compare: CompareSettings,
    /// The app itself.
    pub app: AppSettings,
}

/// What the text search shows and asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSearchSettings {
    /// Whether preview shows line numbers beside text, on by default.
    pub show_line_numbers: bool,
    /// Whether text searches are recorded in the search history, on by default.
    pub save_search_history: bool,
}

/// Previews of files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewSettings {
    /// Whether the preview pane is shown beside the list, on by default.
    pub show_preview_pane: bool,
    /// Small thumbnails of pictures and videos in the list's icon column.
    pub list_thumbnails: bool,
    /// Whether Windows' previewers show the files that Glint doesn't show itself, on by default.
    pub windows_previewers: bool,
}

/// The strip under a preview: what of it was left open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripSettings {
    /// Whether the details are open as rows rather than folded to one line, off by default.
    pub details_open: bool,
    /// Whether the label dots stay out rather than folded into the label, off by default.
    pub labels_open: bool,
}

/// What a folder keeps and shows of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "four independent folder view flags")]
pub struct FolderSettings {
    /// Each folder keeps its own columns, sort and view; off, every folder has `list_columns` and `sort`.
    pub per_folder_views: bool,
    /// A folder's README.md above its list, and whether it's open (or folded to its title).
    pub show_readme: bool,
    /// Whether the README above the list is open rather than folded to its title, off by default.
    pub readme_open: bool,
    /// Show the large folder title and file-type category pills banner above each pane's file list, off by default.
    pub show_folder_header: bool,
}

/// What the grid's tiles show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSettings {
    /// Whether a folder's tile shows the first pictures in it, on by default.
    pub folder_pictures: bool,
    /// Whether a tile says its item's name under the picture, on by default.
    pub names: bool,
}

/// What Quick Look does when Space opens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickLookSettings {
    /// Whether a song or a video starts playing at once, on by default.
    pub plays: bool,
    /// Whether pictures open at 100% actual size (cropping if larger than the window) instead of fitting, on by default.
    pub actual_size: bool,
}

/// Where the preview pane is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewPlace {
    /// Beside the files, at the window's end edge.
    #[default]
    Files,
    /// At the foot of the sidebar.
    Sidebar,
}

/// How Glint starts and stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "four independent startup and tab flags")]
pub struct StartupSettings {
    /// Reopen last time's tabs and panes; `start_folder` when there are none.
    pub restore_tabs: bool,
    /// Whether closing the window leaves Glint running in the tray, off by default.
    pub keep_in_tray: bool,
    /// Whether Glint starts when the user signs in to Windows, off by default. It takes effect only with
    /// `keep_in_tray`.
    pub start_with_windows: bool,
    /// Switch to the newly opened tab when opening a folder in a new tab (e.g. middle-click), on by default.
    pub focus_new_tab: bool,
}

/// The sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "six independent sidebar and tab display flags"
)]
pub struct SidebarSettings {
    /// The sidebar's folder tree: drives, Quick access and pinned folders open to show their folders.
    pub folder_tree: bool,
    /// The tree opens down to the folder shown, as File Explorer's "Expand to open folder".
    pub tree_follows: bool,
    /// The sidebar's Quick access as tiles, two to a line; off, one place a line, each with the folder tree's
    /// arrow.
    pub sidebar_tiles: bool,
    /// Show each pane's open tabs in a horizontal bar above its files instead of in the sidebar rail.
    pub horizontal_tabs: bool,
    /// Show Windows' shell icons on tabs for folders and drives instead of Glint's colored folder icons.
    pub windows_tab_icons: bool,
    /// Whether the left sidebar rail is visible, on by default.
    pub shown: bool,
}

/// Copying and moving without the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferSettings {
    /// Glint copies and moves what it can itself, and leaves the rest to Windows.
    pub fast: bool,
}

/// Copying and deleting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileOpSettings {
    /// Copies and moves go through Glint's copy queue rather than Windows' copy dialog.
    pub copy_queue: bool,
    /// The queue reads each copy back to check it against its original.
    pub verify_copies: bool,
    /// Ask before moving to the Recycle Bin (permanent deletes always ask).
    pub confirm_delete: bool,
}

/// Cleaning up a folder: what the Clean up dialog keeps between runs. Saved as one object, `cleanup`, and only once
/// something differs from the default, so a file from before it stays as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupSettings {
    /// The kind the dialog picked last, by its name ("Big", "Junk"...). `None` before one was picked.
    pub last_kind: Option<String>,
    /// Paths or names the person never wants listed.
    pub keep: Vec<String>,
    /// Whether recycling what is chosen asks first, on by default.
    pub confirm_before_recycle: bool,
    /// The size in bytes at or above which a file counts as big. `None` uses the dialog's own threshold.
    pub big_at_least: Option<u64>,
    /// Whether the dialog looks ahead at what it will show, on by default.
    pub prefetch: bool,
}

impl Default for CleanupSettings {
    fn default() -> Self {
        CleanupSettings {
            last_kind: None,
            keep: Vec::new(),
            confirm_before_recycle: true,
            big_at_least: None,
            prefetch: true,
        }
    }
}

/// Comparing the two panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompareSettings {
    /// Whether the pane comparison includes subfolders, off by default.
    pub subfolders: bool,
    /// Whether the pane comparison reads file contents when sizes and dates don't settle it, off by default.
    pub contents: bool,
}

/// The app itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "five independent app behavior flags")]
pub struct AppSettings {
    /// Updates download in the background and install on quitting Glint or after a start with Windows (Settings →
    /// About); off, Glint only says a new version is out.
    pub auto_update: bool,
    /// Subtle tactile cues on Precision Touchpads (zoom detents, boundary bumps, File Basket snaps, checksum match).
    pub haptics: bool,
    /// Zoom and transition animations when opening folders or switching tabs, off by default.
    pub folder_animations: bool,
    /// Pressing Escape with no active dialog, menu, search, or selection minimizes the window, off by default.
    pub escape_minimizes: bool,
    /// Inline folder peek summary and file-type bar shown on hover or keyboard focus, off by default.
    pub folder_peek: bool,
    /// What XYplorer's `tag.dat` gains comes into Glint when Glint starts or comes to the front.
    /// Off until chosen.
    pub follow_xyplorer: bool,
}

/// What the text search skips until the user says otherwise: build output and dependencies, binary formats, lock files.
fn default_exclusions() -> Vec<String> {
    [
        // Folders
        "node_modules",
        ".git",
        "dist",
        "build",
        "bin",
        "obj",
        ".vs",
        ".idea",
        "__pycache__",
        ".cache",
        "vendor",
        "packages",
        ".nuget",
        "coverage",
        // Binary/Executable files
        "*.exe",
        "*.dll",
        "*.so",
        "*.dylib",
        "*.pdb",
        "*.lib",
        "*.a",
        "*.o",
        // Images
        "*.png",
        "*.jpg",
        "*.jpeg",
        "*.gif",
        "*.ico",
        "*.svg",
        "*.webp",
        "*.bmp",
        // Archives
        "*.zip",
        "*.rar",
        "*.7z",
        "*.tar",
        "*.gz",
        // Other binary formats
        "*.pdf",
        "*.woff",
        "*.woff2",
        "*.ttf",
        "*.eot",
        // Lock files
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

impl Default for Settings {
    #[expect(clippy::too_many_lines, reason = "a plain list, one line for each setting")]
    fn default() -> Self {
        let strings = |items: &[&str]| items.iter().map(|s| (*s).to_string()).collect::<Vec<String>>();
        Settings {
            theme: Theme::Light,
            color_scheme: None,
            backdrop: Backdrop::Mica,
            accent: Accent::Glint,
            font_size: FontSize::Medium,
            text_weight: TextWeight::default(),
            font: String::new(),
            code_font: String::new(),
            interface_size: InterfaceSize::default(),
            text_rendering: TextRendering::default(),
            row_spacing: RowSpacing::default(),
            max_results: Some(10000),
            editor_path: PathBuf::new(),
            exclusions: default_exclusions(),
            max_history_items: 1000,
            start_folder: StartFolder::Home,
            new_tab_folder: PathBuf::new(),
            show_hidden: false,
            hide_patterns: Vec::new(),
            folders_first: true,
            group_by: GroupBy::None,
            list_columns: vec![ColumnId::Modified, ColumnId::Type, ColumnId::Size],
            gallery_folders: Vec::new(),
            tile_size: TileSize::Medium,
            sort: Sort {
                key: SortKey::Name,
                desc: false,
            },
            find_respect_ignore: false,
            find_max_results: Some(50000),
            find_exclusions: strings(&["node_modules", ".git"]),
            quick_shortcut: Some("Ctrl+Alt+F".to_string()),
            columns: ColumnWidths::default(),
            preview_width: None,
            preview_place: PreviewPlace::default(),
            preview_height: None,
            dual_split: None,
            growth_days: 7,
            color_labels: false,
            labels: default_labels(),
            sidebar_folded: Vec::new(),
            sidebar_hidden: Vec::new(),
            sidebar_order: Vec::new(),
            quick_renames: strings(&[
                "{now:yyyyMMdd}_{name}",
                "{now:yyyyMMdd_HHmm}_{name}",
                "{name}_{now:yyyyMMdd}",
            ]),
            quick_folders: strings(&["{now:yyyy-MM-dd}", "{now:yyyyMMdd_HHmm}"]),
            custom_commands: Vec::new(),
            text_search: TextSearchSettings {
                show_line_numbers: true,
                save_search_history: true,
            },
            preview: PreviewSettings {
                show_preview_pane: true,
                list_thumbnails: true,
                windows_previewers: true,
            },
            strip: StripSettings {
                details_open: false,
                labels_open: false,
            },
            folder: FolderSettings {
                per_folder_views: true,
                show_readme: true,
                readme_open: false,
                show_folder_header: false,
            },
            grid: GridSettings {
                folder_pictures: true,
                names: true,
            },
            quick_look: QuickLookSettings {
                plays: true,
                actual_size: true,
            },
            startup: StartupSettings {
                restore_tabs: true,
                keep_in_tray: false,
                start_with_windows: false,
                focus_new_tab: true,
            },
            sidebar: SidebarSettings {
                folder_tree: true,
                tree_follows: false,
                sidebar_tiles: true,
                horizontal_tabs: false,
                windows_tab_icons: false,
                shown: true,
            },
            transfers: TransferSettings { fast: true },
            file_ops: FileOpSettings {
                copy_queue: false,
                verify_copies: true,
                confirm_delete: false,
            },
            cleanup: CleanupSettings::default(),
            compare: CompareSettings {
                subfolders: false,
                contents: false,
            },
            app: AppSettings {
                auto_update: true,
                haptics: true,
                folder_animations: false,
                escape_minimizes: false,
                folder_peek: false,
                follow_xyplorer: false,
            },
        }
    }
}

/// Whether a setting isn't at its default any more.
fn is_chosen<T: Default + PartialEq>(value: &T) -> bool {
    *value != T::default()
}

/// Writes a setting that the file says nothing of while it is at its default.
///
/// # Errors
///
/// When `out` can't take the field.
fn write_chosen<S, T>(out: &mut S, name: &'static str, value: &T) -> Result<(), S::Error>
where
    S: serde::ser::SerializeStruct,
    T: Serialize + Default + PartialEq,
{
    if is_chosen(value) {
        out.serialize_field(name, value)
    } else {
        out.skip_field(name)
    }
}

impl Serialize for Settings {
    #[expect(
        clippy::too_many_lines,
        reason = "a plain list, in the order the settings are saved in"
    )]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct as _;
        let chosen = [
            is_chosen(&self.text_weight),
            is_chosen(&self.font),
            is_chosen(&self.code_font),
            is_chosen(&self.interface_size),
            is_chosen(&self.cleanup),
            is_chosen(&self.preview_place),
            is_chosen(&self.preview_height),
            is_chosen(&self.sidebar_hidden),
            is_chosen(&self.sidebar_order),
            is_chosen(&self.custom_commands),
            !self.transfers.fast,
            !self.grid.folder_pictures,
            !self.grid.names,
            !self.quick_look.plays,
            !self.quick_look.actual_size,
            !self.hide_patterns.is_empty(),
            self.sidebar.horizontal_tabs,
            self.sidebar.windows_tab_icons,
            self.color_scheme.is_some(),
            !self.new_tab_folder.as_os_str().is_empty(),
            is_chosen(&self.row_spacing),
            is_chosen(&self.text_rendering),
            self.app.folder_animations,
            self.app.escape_minimizes,
            self.app.folder_peek,
            !self.startup.focus_new_tab,
            !self.sidebar.shown,
            self.folder.show_folder_header,
            self.color_labels,
        ];
        let fields = 52 + chosen.iter().filter(|chosen| **chosen).count();
        let mut out = serializer.serialize_struct("Settings", fields)?;
        out.serialize_field("theme", &self.theme)?;
        out.serialize_field("backdrop", &self.backdrop)?;
        out.serialize_field("accent", &self.accent)?;
        out.serialize_field("fontSize", &self.font_size)?;
        write_chosen(&mut out, "textWeight", &self.text_weight)?;
        write_chosen(&mut out, "font", &self.font)?;
        write_chosen(&mut out, "codeFont", &self.code_font)?;
        write_chosen(&mut out, "interfaceSize", &self.interface_size)?;
        out.serialize_field("showLineNumbers", &self.text_search.show_line_numbers)?;
        out.serialize_field("maxResults", &self.max_results)?;
        out.serialize_field("editorPath", &PathOut(&self.editor_path))?;
        out.serialize_field("exclusions", &self.exclusions)?;
        out.serialize_field("saveSearchHistory", &self.text_search.save_search_history)?;
        out.serialize_field("maxHistoryItems", &self.max_history_items)?;
        out.serialize_field("startFolder", &self.start_folder)?;
        out.serialize_field("restoreTabs", &self.startup.restore_tabs)?;
        out.serialize_field("showHidden", &self.show_hidden)?;
        out.serialize_field("foldersFirst", &self.folders_first)?;
        out.serialize_field("groupBy", &self.group_by)?;
        out.serialize_field("showPreviewPane", &self.preview.show_preview_pane)?;
        out.serialize_field("folderTree", &self.sidebar.folder_tree)?;
        out.serialize_field("treeFollows", &self.sidebar.tree_follows)?;
        out.serialize_field("perFolderViews", &self.folder.per_folder_views)?;
        out.serialize_field("listColumns", &self.list_columns)?;
        out.serialize_field("galleryFolders", &PathsOut(&self.gallery_folders))?;
        out.serialize_field("copyQueue", &self.file_ops.copy_queue)?;
        if !self.transfers.fast {
            out.serialize_field("fastMoves", &self.transfers.fast)?;
        }
        out.serialize_field("verifyCopies", &self.file_ops.verify_copies)?;
        out.serialize_field("listThumbnails", &self.preview.list_thumbnails)?;
        out.serialize_field("tileSize", &self.tile_size)?;
        if !self.grid.folder_pictures {
            out.serialize_field("folderPictures", &self.grid.folder_pictures)?;
        }
        if !self.grid.names {
            out.serialize_field("tileNames", &self.grid.names)?;
        }
        if !self.quick_look.plays {
            out.serialize_field("quickLookPlays", &self.quick_look.plays)?;
        }
        if !self.quick_look.actual_size {
            out.serialize_field("quickLookActualSize", &self.quick_look.actual_size)?;
        }
        out.serialize_field("confirmDelete", &self.file_ops.confirm_delete)?;
        write_chosen(&mut out, "cleanup", &self.cleanup)?;
        out.serialize_field("sort", &self.sort)?;
        out.serialize_field("findRespectIgnore", &self.find_respect_ignore)?;
        out.serialize_field("findMaxResults", &self.find_max_results)?;
        out.serialize_field("findExclusions", &self.find_exclusions)?;
        out.serialize_field("quickShortcut", &self.quick_shortcut)?;
        out.serialize_field("keepInTray", &self.startup.keep_in_tray)?;
        out.serialize_field("startWithWindows", &self.startup.start_with_windows)?;
        out.serialize_field("compareSubfolders", &self.compare.subfolders)?;
        out.serialize_field("compareContents", &self.compare.contents)?;
        out.serialize_field("columns", &self.columns)?;
        out.serialize_field("previewWidth", &self.preview_width)?;
        write_chosen(&mut out, "previewPlace", &self.preview_place)?;
        write_chosen(&mut out, "previewHeight", &self.preview_height)?;
        out.serialize_field("dualSplit", &self.dual_split)?;
        out.serialize_field("growthDays", &self.growth_days)?;
        out.serialize_field("showReadme", &self.folder.show_readme)?;
        out.serialize_field("readmeOpen", &self.folder.readme_open)?;
        out.serialize_field("autoUpdate", &self.app.auto_update)?;
        out.serialize_field("haptics", &self.app.haptics)?;
        out.serialize_field("labels", &self.labels)?;
        out.serialize_field("followXyplorer", &self.app.follow_xyplorer)?;
        out.serialize_field("sidebarTiles", &self.sidebar.sidebar_tiles)?;
        out.serialize_field("sidebarFolded", &self.sidebar_folded)?;
        write_chosen(&mut out, "sidebarHidden", &self.sidebar_hidden)?;
        write_chosen(&mut out, "sidebarOrder", &self.sidebar_order)?;
        out.serialize_field("quickRenames", &self.quick_renames)?;
        out.serialize_field("quickFolders", &self.quick_folders)?;
        out.serialize_field("windowsPreviewers", &self.preview.windows_previewers)?;
        out.serialize_field("previewDetailsOpen", &self.strip.details_open)?;
        out.serialize_field("previewLabelsOpen", &self.strip.labels_open)?;
        write_chosen(&mut out, "customCommands", &self.custom_commands)?;
        if !self.hide_patterns.is_empty() {
            out.serialize_field("hidePatterns", &self.hide_patterns)?;
        }
        if self.sidebar.horizontal_tabs {
            out.serialize_field("horizontalTabs", &self.sidebar.horizontal_tabs)?;
        }
        if self.sidebar.windows_tab_icons {
            out.serialize_field("windowsTabIcons", &self.sidebar.windows_tab_icons)?;
        }
        if let Some(scheme) = &self.color_scheme {
            out.serialize_field("colorScheme", scheme)?;
        }
        if !self.new_tab_folder.as_os_str().is_empty() {
            out.serialize_field("newTabFolder", &PathOut(&self.new_tab_folder))?;
        }
        write_chosen(&mut out, "rowSpacing", &self.row_spacing)?;
        write_chosen(&mut out, "textRendering", &self.text_rendering)?;
        if self.app.folder_animations {
            out.serialize_field("folderAnimations", &self.app.folder_animations)?;
        }
        if self.app.escape_minimizes {
            out.serialize_field("escapeMinimizes", &self.app.escape_minimizes)?;
        }
        if self.app.folder_peek {
            out.serialize_field("folderPeek", &self.app.folder_peek)?;
        }
        if !self.startup.focus_new_tab {
            out.serialize_field("focusNewTab", &self.startup.focus_new_tab)?;
        }
        if !self.sidebar.shown {
            out.serialize_field("showSidebar", &self.sidebar.shown)?;
        }
        if self.folder.show_folder_header {
            out.serialize_field("showFolderHeader", &self.folder.show_folder_header)?;
        }
        if self.color_labels {
            out.serialize_field("colorLabels", &self.color_labels)?;
        }
        out.end()
    }
}

lenient_deserialize!(ColumnWidths {
    "date" => date,
    "type" => r#type,
    "size" => size,
    "taken" => taken,
    "dimensions" => dimensions,
    "duration" => duration,
    "artist" => artist,
    "album" => album,
    "label" => label,
    "tags" => tags,
    "comment" => comment,
    "files" => files,
});
lenient_deserialize!(CleanupSettings {
    "lastKind" => last_kind,
    "keep" => keep,
    "confirmBeforeRecycle" => confirm_before_recycle,
    "bigAtLeast" => big_at_least,
    "prefetch" => prefetch,
});
lenient_deserialize!(Settings {
    "theme" => theme,
    "backdrop" => backdrop,
    "accent" => accent,
    "fontSize" => font_size,
    "textWeight" => text_weight,
    "font" => font,
    "codeFont" => code_font,
    "interfaceSize" => interface_size,
    "showLineNumbers" => text_search.show_line_numbers,
    "maxResults" => max_results,
    "editorPath" => editor_path with path_json::deserialize,
    "exclusions" => exclusions,
    "saveSearchHistory" => text_search.save_search_history,
    "maxHistoryItems" => max_history_items,
    "startFolder" => start_folder,
    "restoreTabs" => startup.restore_tabs,
    "showHidden" => show_hidden,
    "foldersFirst" => folders_first,
    "groupBy" => group_by,
    "showPreviewPane" => preview.show_preview_pane,
    "folderTree" => sidebar.folder_tree,
    "treeFollows" => sidebar.tree_follows,
    "perFolderViews" => folder.per_folder_views,
    "listColumns" => list_columns,
    "galleryFolders" => gallery_folders with read_paths,
    "copyQueue" => file_ops.copy_queue,
    "fastMoves" => transfers.fast,
    "verifyCopies" => file_ops.verify_copies,
    "listThumbnails" => preview.list_thumbnails,
    "tileSize" => tile_size,
    "folderPictures" => grid.folder_pictures,
    "tileNames" => grid.names,
    "quickLookPlays" => quick_look.plays,
    "quickLookActualSize" => quick_look.actual_size,
    "confirmDelete" => file_ops.confirm_delete,
    "cleanup" => cleanup,
    "sort" => sort,
    "findRespectIgnore" => find_respect_ignore,
    "findMaxResults" => find_max_results,
    "findExclusions" => find_exclusions,
    "quickShortcut" => quick_shortcut,
    "keepInTray" => startup.keep_in_tray,
    "startWithWindows" => startup.start_with_windows,
    "compareSubfolders" => compare.subfolders,
    "compareContents" => compare.contents,
    "columns" => columns,
    "previewWidth" => preview_width,
    "previewPlace" => preview_place,
    "previewHeight" => preview_height,
    "dualSplit" => dual_split,
    "growthDays" => growth_days,
    "showReadme" => folder.show_readme,
    "readmeOpen" => folder.readme_open,
    "autoUpdate" => app.auto_update,
    "haptics" => app.haptics,
    "labels" => labels,
    "followXyplorer" => app.follow_xyplorer,
    "sidebarTiles" => sidebar.sidebar_tiles,
    "sidebarFolded" => sidebar_folded,
    "sidebarHidden" => sidebar_hidden,
    "sidebarOrder" => sidebar_order,
    "quickRenames" => quick_renames,
    "quickFolders" => quick_folders,
    "windowsPreviewers" => preview.windows_previewers,
    "previewDetailsOpen" => strip.details_open,
    "previewLabelsOpen" => strip.labels_open,
    "customCommands" => custom_commands with read_commands,
    "hidePatterns" => hide_patterns,
    "horizontalTabs" => sidebar.horizontal_tabs,
    "windowsTabIcons" => sidebar.windows_tab_icons,
    "colorScheme" => color_scheme,
    "newTabFolder" => new_tab_folder with path_json::deserialize,
    "rowSpacing" => row_spacing,
    "textRendering" => text_rendering,
    "folderAnimations" => app.folder_animations,
    "escapeMinimizes" => app.escape_minimizes,
    "folderPeek" => app.folder_peek,
    "focusNewTab" => startup.focus_new_tab,
    "showSidebar" => sidebar.shown,
    "showFolderHeader" => folder.show_folder_header,
    "colorLabels" => color_labels,
});
