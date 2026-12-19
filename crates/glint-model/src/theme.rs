//! Named color schemes (built-in and user-supplied JSON files) that customize Glint's palette.
//!
//! Built-in schemes ship inside the binary (such as `filepilot`, matching `FilePilot`'s Eridanus dark slate theme).
//! Users can add their own themes—or override a built-in one—by placing `<id>.json` files in Glint's `themes/`
//! folder under its app data directory. Every color field is optional and falls back to the base Light or Dark
//! palette, so a theme only needs to list the roles it wants to change.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// A named color scheme: base dark/light mode, whether Glint's aurora top glow is shown, and optional hex color
/// overrides for each token role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeDefinition {
    /// Stable identifier stored in `Settings::color_scheme` (e.g. `"filepilot"`).
    #[serde(default)]
    pub id: String,
    /// Human-readable label shown in Settings → Appearance.
    #[serde(default)]
    pub name: String,
    /// Whether the scheme is built on Glint's dark base palette (`true`) or light base palette (`false`).
    #[serde(default = "default_true")]
    pub dark: bool,
    /// Whether to draw Glint's top aurora color wash behind the chrome (`false` for flat crisp themes).
    #[serde(default)]
    pub aurora: bool,
    /// Optional hex color overrides (`#rgb`, `#rrggbb`, or `#rrggbbaa`).
    #[serde(default)]
    pub colors: ThemeColors,
}

const fn default_true() -> bool {
    true
}

/// Optional hex color overrides for Glint's theme tokens (`#rgb`, `#rrggbb`, or `#rrggbbaa`).
/// Any field left `None` keeps the base light or dark token value.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeColors {
    /// Main opaque content background.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Primary text and icons.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreground: Option<String>,
    /// Window chrome (sidebar rail and top bar).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chrome: Option<String>,
    /// File sheet surface over the chrome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Address bar and glass card fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glass: Option<String>,
    /// Active tab and current sidebar place fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    /// Elevated panel fill (preview frame, README card).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// Floating menus, tooltips and dialogs fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub popover: Option<String>,
    /// Text on floating menus and tooltips.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub popover_foreground: Option<String>,
    /// Primary accent color (active buttons, links, drive bars).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<String>,
    /// Text and icons drawn on `primary`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_foreground: Option<String>,
    /// Quiet fill for tracks, bars and badges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<String>,
    /// Secondary text (captions, sizes, hints).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted_foreground: Option<String>,
    /// Hover highlight fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// Pressed / held-down fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<String>,
    /// Selected row or tile fill in the active pane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
    /// Selected row or tile fill under the pointer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_hover: Option<String>,
    /// Selected row or tile fill in an inactive pane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_inactive: Option<String>,
    /// Hairline seam round floating surfaces and the sheet edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
    /// Loading sweep start color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glint_from: Option<String>,
    /// Loading sweep end color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glint_to: Option<String>,
    /// Errors and destructive actions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destructive: Option<String>,
    /// Text on `destructive`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destructive_foreground: Option<String>,
    /// Dividers and borders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<String>,
    /// Text field outline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    /// Keyboard focus and selection ring.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring: Option<String>,
    /// Recessed text field fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Focused text field fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_focus: Option<String>,
    /// Positive / healthy status color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success: Option<String>,
    /// Warning / attention status color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    /// Folder icon color in lists, grids, tabs and the tree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Syntax highlight: keywords.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tk_keyword: Option<String>,
    /// Syntax highlight: strings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tk_string: Option<String>,
    /// Syntax highlight: numbers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tk_number: Option<String>,
    /// Syntax highlight: functions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tk_function: Option<String>,
    /// Syntax highlight: markup tags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tk_tag: Option<String>,
    /// Syntax highlight: markup attributes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tk_attr: Option<String>,
}

/// Parses `#rgb`, `#rrggbb`, or `#rrggbbaa` (leading `#` optional) into `[r, g, b, a]` bytes.
#[must_use]
pub fn parse_hex_rgba(text: &str) -> Option<[u8; 4]> {
    let trimmed = text.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let nibble = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let pair = |hi: u8, lo: u8| Some((nibble(hi)? << 4) | nibble(lo)?);
    match hex.as_bytes() {
        [r, g, b] => Some([pair(*r, *r)?, pair(*g, *g)?, pair(*b, *b)?, 255]),
        [r1, r2, g1, g2, b1, b2] => Some([pair(*r1, *r2)?, pair(*g1, *g2)?, pair(*b1, *b2)?, 255]),
        [r1, r2, g1, g2, b1, b2, a1, a2] => Some([pair(*r1, *r2)?, pair(*g1, *g2)?, pair(*b1, *b2)?, pair(*a1, *a2)?]),
        _ => None,
    }
}

/// Built-in color schemes shipped with Glint.
#[must_use]
pub fn built_in_themes() -> Vec<ThemeDefinition> {
    vec![filepilot_theme()]
}

/// `FilePilot`'s Eridanus color scheme: cool slate dark grays (`#37383c` sheet, `#3d3e42` sidebar/popovers,
/// `#55565a` active tab, `#515257` hairlines), crisp cyan-blue accents (`#0079a6` / `#1295c9`), steel-teal
/// selection fills (`#1e566d`), Windows buttery-yellow folders (`#ffe699`), and no aurora wash.
#[must_use]
pub fn filepilot_theme() -> ThemeDefinition {
    let s = |v: &str| Some(v.to_string());
    ThemeDefinition {
        id: "filepilot".to_string(),
        name: "FilePilot".to_string(),
        dark: true,
        aurora: false,
        colors: ThemeColors {
            background: s("#37383c"),
            foreground: s("#e7e8eb"),
            chrome: s("#3d3e42"),
            sheet: s("#37383c"),
            glass: s("#44454a"),
            current: s("#55565a"),
            card: s("#3d3e42"),
            popover: s("#3d3e42"),
            popover_foreground: s("#e7e8eb"),
            primary: s("#1295c9"),
            primary_foreground: s("#ffffff"),
            muted: s("#44454a"),
            muted_foreground: s("#acacb0"),
            accent: s("#ffffff12"),
            pressed: s("#ffffff1c"),
            selected: s("#1e566d"),
            selected_hover: s("#256883"),
            selected_inactive: s("#2a4350"),
            stroke: s("#515257"),
            glint_from: s("#1295c9"),
            glint_to: s("#0079a6"),
            destructive: s("#e05555"),
            destructive_foreground: s("#ffffff"),
            border: s("#515257"),
            input: s("#585a60"),
            ring: s("#0079a6"),
            field: s("#323337"),
            field_focus: s("#2c2d31"),
            success: s("#34d399"),
            warning: s("#fbbf24"),
            folder: s("#ffe699"),
            ..ThemeColors::default()
        },
    }
}

/// Parses a user theme JSON file. `fallback_id` (usually the file stem) is used when the JSON omits `id`.
///
/// # Errors
///
/// Returns a plain-text description if the JSON cannot be parsed or produces an empty identifier.
pub fn parse_theme_json(fallback_id: &str, text: &str) -> Result<ThemeDefinition, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut def: ThemeDefinition = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let id = if def.id.trim().is_empty() {
        fallback_id.trim().to_lowercase()
    } else {
        def.id.trim().to_lowercase()
    };
    if id.is_empty() {
        return Err("theme has no id".to_string());
    }
    if def.name.trim().is_empty() {
        def.name.clone_from(&id);
    } else {
        def.name = def.name.trim().to_string();
    }
    def.id = id;
    Ok(def)
}

/// Reads every valid `*.json` theme file in `dir`, ignoring unreadable or malformed files.
#[must_use]
pub fn load_custom_themes(dir: &Path) -> Vec<ThemeDefinition> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_json = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        if !is_json {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(def) = parse_theme_json(&stem, &text)
        {
            found.push(def);
        }
    }
    found.sort_by_key(|a| a.name.to_lowercase());
    found
}

/// All available color schemes: built-in themes plus any valid user JSON themes in `custom_dir`.
/// A custom file with the same `id` as a built-in overrides it in place.
#[must_use]
pub fn all_themes(custom_dir: Option<&Path>) -> Vec<ThemeDefinition> {
    let mut themes = built_in_themes();
    if let Some(dir) = custom_dir {
        for custom in load_custom_themes(dir) {
            if let Some(slot) = themes.iter_mut().find(|t| t.id == custom.id) {
                *slot = custom;
            } else {
                themes.push(custom);
            }
        }
    }
    themes
}

/// Finds a color scheme by `id` (case-insensitive) among built-in and custom themes.
#[must_use]
pub fn find_theme(id: &str, custom_dir: Option<&Path>) -> Option<ThemeDefinition> {
    let wanted = id.trim().to_lowercase();
    all_themes(custom_dir).into_iter().find(|t| t.id == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parser_handles_short_full_and_alpha() {
        assert_eq!(parse_hex_rgba("#37383c"), Some([0x37, 0x38, 0x3c, 0xff]));
        assert_eq!(parse_hex_rgba("0079a6"), Some([0x00, 0x79, 0xa6, 0xff]));
        assert_eq!(parse_hex_rgba("#ffffff12"), Some([0xff, 0xff, 0xff, 0x12]));
        assert_eq!(parse_hex_rgba("#abc"), Some([0xaa, 0xbb, 0xcc, 0xff]));
        assert_eq!(parse_hex_rgba("nope"), None);
    }

    #[test]
    fn filepilot_theme_has_valid_hex_colors() {
        let fp = filepilot_theme();
        assert_eq!(fp.id, "filepilot");
        assert!(fp.dark);
        assert!(!fp.aurora);
        for color in [
            &fp.colors.background,
            &fp.colors.foreground,
            &fp.colors.chrome,
            &fp.colors.sheet,
            &fp.colors.glass,
            &fp.colors.current,
            &fp.colors.card,
            &fp.colors.popover,
            &fp.colors.primary,
            &fp.colors.selected,
            &fp.colors.stroke,
            &fp.colors.border,
            &fp.colors.ring,
            &fp.colors.folder,
        ] {
            let text = color.as_deref().expect("color set");
            assert!(parse_hex_rgba(text).is_some(), "invalid hex {text}");
        }
    }

    #[test]
    fn custom_theme_json_parses_and_overrides_builtin() {
        let json = r##"{"name":"My Slate","colors":{"background":"#202225","primary":"#33aaff"}}"##;
        let parsed = parse_theme_json("my-slate", json).expect("valid json");
        assert_eq!(parsed.id, "my-slate");
        assert_eq!(parsed.name, "My Slate");
        assert!(parsed.dark);
        assert!(!parsed.aurora);
        assert_eq!(parsed.colors.background.as_deref(), Some("#202225"));

        let dir = std::env::temp_dir().join(format!("glint-theme-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("filepilot.json"),
            r##"{"name":"FilePilot Custom","colors":{"background":"#111214"}}"##,
        )
        .unwrap();
        std::fs::write(
            dir.join("nord.json"),
            r##"{"name":"Nord","colors":{"background":"#2e3440"}}"##,
        )
        .unwrap();
        let all = all_themes(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].name, "FilePilot Custom");
        assert_eq!(all[0].colors.background.as_deref(), Some("#111214"));
        assert_eq!(all[1].id, "nord");
    }
}
