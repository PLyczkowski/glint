use super::*;

fn close(a: Hsla, b: Hsla) -> bool {
    (a.h - b.h).abs() < 1e-3 && (a.s - b.s).abs() < 1e-3 && (a.l - b.l).abs() < 1e-3 && (a.a - b.a).abs() < 1e-3
}

#[test]
fn the_palette_keeps_its_accent_and_solid_surfaces() {
    let (light, dark) = (Tokens::light(), Tokens::dark());
    // Both Light and Dark use Slate's cyan-blue accent with solid, flat surfaces (no aurora wash or gradients).
    assert!(close(light.primary, hex(0x0000_79a6)));
    assert!(close(dark.primary, hex(0x0012_95c9)));
    assert!(close(light.glint_from, light.glint_to));
    assert!(close(dark.glint_from, dark.glint_to));
    assert!(!light.aurora && !dark.aurora);
    assert!(close(light.background, hex(0x00ff_ffff)));
    assert!(light.chrome.l < light.background.l);
    assert!(dark.dark && !light.dark);
    assert!(light.folder.is_some() && dark.folder.is_some());
}

#[test]
fn the_sheet_is_solid_in_both_themes() {
    let (light, dark) = (Tokens::light(), Tokens::dark());
    assert!(close(dark.sheet, dark.background));
    assert!(close(light.sheet, light.background));
    assert!((dark.sheet.a - 1.0).abs() < 1e-3);
    assert!((light.sheet.a - 1.0).abs() < 1e-3);
}

/// WCAG's contrast ratio of two opaque colors.
fn contrast(a: Hsla, b: Hsla) -> f32 {
    fn luminance(color: Hsla) -> f32 {
        let rgb = gpui_kit::Rgba::from(color);
        let channel = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b)
    }
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn text_reads_on_every_depth() {
    for t in [Tokens::light(), Tokens::dark()] {
        for surface in [t.background, t.chrome, t.card, t.popover] {
            // Body text passes WCAG AAA (7:1); quiet text passes WCAG AA (4.5:1) on every surface.
            assert!(
                contrast(t.foreground, surface) >= 7.0,
                "{} on {surface:?}",
                contrast(t.foreground, surface)
            );
            assert!(
                contrast(t.muted_foreground, surface) >= 4.5,
                "{} on {:?}",
                contrast(t.muted_foreground, surface),
                surface
            );
        }
        // The accent passes WCAG AA UI contrast (3:1) against the background and under its own foreground.
        assert!(
            contrast(t.primary, t.background) >= 3.0,
            "{}",
            contrast(t.primary, t.background)
        );
        assert!(
            contrast(t.primary_foreground, t.primary) >= 3.0,
            "{}",
            contrast(t.primary_foreground, t.primary)
        );
    }
}

#[test]
fn text_reads_on_a_match_and_the_one_gone_to_stands_out() {
    for t in [Tokens::light(), Tokens::dark()] {
        let (others, found) = (t.card.blend(match_tone(&t)), found_tone(&t));
        assert_eq!(found.a, 1., "nothing shows through it");
        for ground in [others, found] {
            let reads = contrast(t.foreground, ground);
            assert!(reads >= 4.5, "{reads} on {ground:?}, dark: {}", t.dark);
        }
        assert!(contrast(others, found) >= 1.3, "dark: {}", t.dark);
    }
}

#[test]
fn text_in_a_tone_reads_on_a_surface_that_isnt_tinted() {
    for t in [Tokens::light(), Tokens::dark()] {
        for tone in [Tone::Amber, Tone::Emerald, Tone::Sky, Tone::Violet, Tone::Red] {
            for surface in [t.background, t.card, t.popover] {
                let reads = contrast(tone.bar_text(t.dark), surface);
                assert!(reads >= 4.5, "{tone:?}: {reads} on {surface:?}");
            }
        }
    }
}

#[test]
fn windows_accent_replaces_pink_with_its_shade_for_the_mode() {
    let accent = WindowsAccent {
        accent: [0, 120, 212],
        light: [[40, 140, 220], [60, 160, 235], [100, 190, 245]],
        dark: [[0, 100, 180], [0, 80, 150], [0, 60, 120]],
    };
    // Light mode: the darker first shade; dark mode: the lighter second one.
    assert!(close(
        Tokens::new(false, Some(&accent)).primary,
        from_rgb([0, 100, 180])
    ));
    assert!(close(
        Tokens::new(true, Some(&accent)).primary,
        from_rgb([60, 160, 235])
    ));
    assert!(close(
        Tokens::new(false, Some(&accent)).ring,
        Tokens::new(false, Some(&accent)).primary
    ));
    // Without one, Slate's cyan-blue accent stays.
    assert!(close(Tokens::new(false, None).primary, hex(0x0000_79a6)));
    // Text on a dark blue is white, on a light yellow it is near-black.
    assert!(close(text_on([0, 100, 180]), hsl(0., 0., 100.)));
    assert!(close(text_on([255, 230, 100]), hsl(0., 0., 7.)));
}

#[test]
fn every_tailwind_color_is_found_by_its_own_name_and_no_other() {
    for &color in Tailwind::ALL {
        assert_eq!(Tailwind::named(color.name()), Some(color));
        assert_eq!(tailwind(color.name()), Some(color.hsla()));
    }
    let mut names: Vec<&str> = Tailwind::ALL.iter().map(|color| color.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Tailwind::ALL.len(), "each name is one color's");
    assert!(close(Tailwind::Sky500.hsla(), from_rgb([0x0e, 0xa5, 0xe9])));
    assert_eq!(tailwind("sky-550"), None);
}

#[test]
fn rgb_channels_convert_to_the_color_they_name() {
    assert!(close(from_rgb([255, 255, 255]), hsl(0., 0., 100.)));
    assert!(close(from_rgb([0, 0, 0]), hsl(0., 0., 0.)));
    let red = from_rgb([255, 0, 0]);
    assert!(red.h.abs() < 1e-3 && (red.s - 1.).abs() < 1e-3 && (red.l - 0.5).abs() < 1e-3);
}

#[test]
fn windows_reports_an_accent_color_with_ordered_shades() {
    // Needs WinRT, which every Windows 10+ PC has; skipped where it can't answer (a service session).
    let Ok(accent) = read_windows_accent() else { return };
    let sum = |c: [u8; 3]| c.iter().map(|&v| u32::from(v)).sum::<u32>();
    assert!(
        sum(accent.light[2]) >= sum(accent.accent) && sum(accent.dark[2]) <= sum(accent.accent),
        "{accent:?}"
    );
}

#[gpui_kit::test]
fn the_stored_looks_decide_what_applying_shows(cx: &mut gpui_kit::TestAppContext) {
    let _guard = crate::testing::lock();
    cx.update(|cx| {
        gpui_kit::init(cx);
        let dark = Looks {
            theme: ThemeSetting::Dark,
            backdrop: Backdrop::Solid,
            ..Looks::from(&Settings::default())
        };
        assert!(set_looks(cx, dark.clone()), "the first looks");
        assert!(!set_looks(cx, dark.clone()), "the same looks again");
        apply(cx);
        assert!(tokens(cx).dark);
        // Windows switching between light and dark is followed by the System theme only.
        let applied = times_applied(cx);
        on_appearance_changed(cx);
        assert_eq!(times_applied(cx), applied);
        assert!(set_looks(
            cx,
            Looks {
                theme: ThemeSetting::System,
                ..dark
            }
        ));
        on_appearance_changed(cx);
        assert_eq!(times_applied(cx), applied + 1);
    });
}

#[gpui_kit::test]
fn dark_theme_applies_slate_palette_and_disables_aurora(cx: &mut gpui_kit::TestAppContext) {
    let _guard = crate::testing::lock();
    cx.update(|cx| {
        gpui_kit::init(cx);
        let dark = Looks {
            theme: ThemeSetting::Dark,
            backdrop: Backdrop::Solid,
            ..Looks::from(&Settings::default())
        };
        set_looks(cx, dark);
        apply(cx);
        let t = tokens(cx);
        assert!(t.dark);
        assert!(!t.aurora, "Dark uses flat Slate chrome without aurora wash");
        assert!(t.folder.is_some(), "Dark sets warm-yellow folder icons");
        assert_eq!(
            kind_tone(glint_model::file_types::folder_kind(), cx).color,
            folder_tone(cx),
            "folder rows and tiles follow the theme's folder tone"
        );
    });
}

/// The headless platform has a stand-in for fonts, every one of which is there and the same. So this starts the real one,
/// once in this binary, with no window.
#[test]
fn text_is_written_in_the_families_and_the_weight_chosen() {
    use gpui_kit::{Font, FontWeight, font};
    let _guard = crate::testing::lock();
    let ran = std::rc::Rc::new(std::cell::Cell::new(false));
    let over = ran.clone();
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        let show = |font: &str, code_font: &str, text_weight, cx: &mut App| {
            let looks = Looks {
                font: font.to_owned().into(),
                code_font: code_font.to_owned().into(),
                text_weight,
                backdrop: Backdrop::Solid,
                ..Looks::from(&Settings::default())
            };
            set_looks(cx, looks);
            apply(cx);
            text_look(cx)
        };
        let regular = show("", "", TextWeight::Regular, cx);
        let own = own_families(cx);
        assert_eq!((ui_font(cx), mono_font(cx)), (own.text.clone(), own.code.clone()));
        assert_ne!(show("Arial", "Courier New", TextWeight::Regular, cx), regular);
        assert_eq!((ui_font(cx), mono_font(cx)), ("Arial".into(), "Courier New".into()));
        show("No font of this name", "", TextWeight::Regular, cx);
        assert_eq!(ui_font(cx), own.text, "one that isn't installed");

        // Every font is as much heavier as was chosen, whatever it is asked for as, and at most bold.
        let of = |weight, cx: &App| {
            let arial = Font {
                weight,
                ..font("Arial")
            };
            cx.text_system().resolve_font(&arial)
        };
        let (plain, bold) = (of(FontWeight::NORMAL, cx), of(FontWeight::BOLD, cx));
        assert_ne!(plain, bold);
        let heavier = show("", "", TextWeight::Bold, cx);
        assert_ne!(heavier, regular, "what was measured is measured again");
        assert_eq!([of(FontWeight::NORMAL, cx), of(FontWeight::BOLD, cx)], [bold; 2]);
        show("", "", TextWeight::Regular, cx);
        assert_eq!(of(FontWeight::NORMAL, cx), plain);
        over.set(true);
        cx.quit();
    });
    assert!(ran.get(), "the platform ran it");
}
