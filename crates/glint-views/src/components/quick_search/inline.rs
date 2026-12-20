//! Inline top-bar Find field backed by [`QuickSearch`]: a 360 px search box in the middle of the window's title bar
//! that searches every drive as you type and drops its live results panel directly below it.

use super::{
    CopyPath, Dismiss, NextResult, OpenResult, PreviousResult, QuickSearch, QuickSearchEvent, ShowInGlint, TakeFilters,
    bind_keys,
};
use crate::kit::prelude::*;
use crate::{core_bridge, t, theme};
use std::rc::Rc;

/// Width of the experimental Find field in the middle of the top bar.
pub const INLINE_WIDTH: Pixels = px(360.);
/// Width of the floating results dropdown anchored under the Find field.
const DROPDOWN_WIDTH: Pixels = px(580.);
/// Maximum height of the scrollable results list inside the dropdown.
const MAX_LIST_HEIGHT: f32 = 340.;
/// Height of one result row in pixels (matches `space(12.)` at 16 px rem).
const ROW_HEIGHT: f32 = 48.;

impl QuickSearch {
    /// An inline top-bar Find field backed by glint-core, or `None` when no core runtime is registered (e.g. headless
    /// workspace tests).
    #[must_use]
    pub fn try_new_inline(window: &mut Window, cx: &mut Context<Self>) -> Option<Self> {
        let app = cx.try_global::<core_bridge::Core>()?.app.clone();
        let source: Rc<dyn super::Source> = Rc::new(super::CoreSource::new(app));
        Some(Self::with_source_inline(source, window, cx))
    }

    /// An inline top-bar Find field backed by `source`.
    pub fn with_source_inline(source: Rc<dyn super::Source>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Find across every drive…")));
        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.inline_open = true;
                    this.query_changed(cx);
                }
                InputEvent::Focus => {
                    this.open_inline(window, cx);
                }
                InputEvent::Blur => {
                    if this.inline_open {
                        this.inline_open = false;
                        cx.notify();
                    }
                }
                _ => {}
            }),
        );
        subscriptions.push(cx.observe_global::<crate::persistence::Persistence>(|this, cx| {
            if this.inline_open {
                this.refresh_recent(cx);
            }
        }));
        let mut view = Self {
            source,
            input,
            query: String::new(),
            plain: None,
            over_dialog: false,
            found: Vec::new(),
            recent: Vec::new(),
            roots: Vec::new(),
            outcome: super::Outcome::Unsaid,
            progress: super::Progress::default(),
            active: 0,
            copied: false,
            serial: 0,
            search: None,
            copied_timer: None,
            scroll: UniformListScrollHandle::new(),
            drag: None,
            was_active: false,
            inline: true,
            inline_open: false,
            _subscriptions: subscriptions,
        };
        view.refresh_recent(cx);
        view
    }

    /// Focus gained on the inline field: open the dropdown, refresh frequent folders and drive roots, and re-run an
    /// existing query if needed.
    fn open_inline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inline_open = true;
        self.refresh_recent(cx);
        if !self.query.trim().is_empty() {
            self.input.update(cx, |input, cx| input.select_all(window, cx));
            if self.found.is_empty() && !self.progress.busy {
                self.search_after_a_pause(cx);
            }
        }
        let asked = self.source.drives();
        cx.spawn(async move |this, cx| {
            let drives = asked.await;
            this.update(cx, |this, _| {
                if !drives.is_empty() {
                    this.roots = drives;
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Clears the inline box while keeping focus inside it.
    fn clear_inline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.query_changed(cx);
    }

    /// Closes the inline dropdown and emits [`QuickSearchEvent::Hide`] so the workspace returns focus to files.
    pub(super) fn hide_inline(&mut self, cx: &mut Context<Self>) {
        self.inline_open = false;
        self.search = None;
        self.source.cancel();
        self.progress.busy = false;
        cx.notify();
        cx.emit(QuickSearchEvent::Hide);
    }

    /// Renders the 360 px inline Find field and, while focused, its floating results dropdown.
    pub(super) fn render_inline(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme::tokens(cx).clone();
        let typed = !self.query.trim().is_empty();
        let count = self.shown_entries().len();
        let focused = self.inline_open;

        let clear = typed.then(|| {
            Button::new("top-find-clear")
                .ghost()
                .xsmall()
                .icon(IconName::X)
                .accessibility_label(t!("Clear search"))
                .tooltip(t!("Clear"))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(|this, _, window, cx| this.clear_inline(window, cx)))
        });

        let lead = if self.progress.busy {
            Spinner::new().xsmall().color(t.primary).into_any_element()
        } else {
            icon(IconName::Search)
                .size_4()
                .text_color(t.muted_foreground)
                .into_any_element()
        };

        let input = Input::new(&self.input)
            .appearance(false)
            .small()
            .h_full()
            .aria_label(t!("Find files and folders across every drive"))
            .prefix(lead)
            .suffix(row_start().gap(px(1.)).children(clear));

        let dropdown = focused.then(|| self.inline_dropdown(&t, typed, count, cx));

        div()
            .id("top-bar-find")
            .key_context("QuickSearch")
            .occlude()
            .relative()
            .w(INLINE_WIDTH)
            .max_w_full()
            .h(space(6.5))
            .flex()
            .items_center()
            .rounded(theme::size::RADIUS)
            .border_1()
            .border_color(if focused { t.primary.opacity(0.7) } else { t.stroke })
            .bg(if focused { t.field_focus } else { t.glass })
            .when(!focused, |d| {
                d.hover(|s| s.border_color(t.input))
                    .tooltip(crate::components::tab_strip::menu::tip(t!(
                        "Find across every drive (Ctrl+Alt+F)"
                    )))
            })
            .on_action(cx.listener(|this, _: &NextResult, _, cx| this.move_active(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousResult, _, cx| this.move_active(-1, cx)))
            .on_action(cx.listener(|this, _: &OpenResult, _, cx| this.open_active(false, cx)))
            .on_action(cx.listener(|this, _: &ShowInGlint, _, cx| this.open_active(true, cx)))
            .on_action(cx.listener(|this, _: &CopyPath, window, cx| this.copy_path(window, cx)))
            .on_action(cx.listener(|this, _: &TakeFilters, window, cx| this.take_filters(window, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.hide_inline(cx)))
            .child(div().flex_1().min_w_0().h_full().child(input))
            .children(dropdown)
            .into_any_element()
    }

    /// Floating Quick Search results panel anchored directly beneath the 360 px top-bar Find field.
    fn inline_dropdown(&self, t: &theme::Tokens, typed: bool, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let plain = self.plain_filters(t, cx);
        let list_h = if count > 0 {
            let rows_h = (f32::from(u16::try_from(count).unwrap_or(u16::MAX)) * ROW_HEIGHT).min(MAX_LIST_HEIGHT);
            let heading_h = if !typed && !self.recent.is_empty() { 28. } else { 0. };
            Some(px(rows_h + heading_h + 12.))
        } else {
            None
        };
        let results = self.results(t, typed, count, cx);
        let results_wrap = match list_h {
            Some(h) => div().h(h).w_full().flex().flex_col().child(results),
            None => div().w_full().flex().flex_col().child(results),
        };
        let footer = self.footer(t);
        let rtl = crate::i18n::is_rtl();

        deferred(
            col()
                .id("top-bar-find-dropdown")
                .occlude()
                .absolute()
                .top_full()
                .mt(space(1.))
                .when(rtl, Styled::right_0)
                .when(!rtl, Styled::left_0)
                .w(DROPDOWN_WIDTH)
                .overflow_hidden()
                .rounded(theme::size::RADIUS_LG)
                .border_1()
                .border_color(t.border)
                .bg(t.background)
                .text_color(t.foreground)
                .text_start()
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .children(plain)
                .child(results_wrap)
                .child(footer),
        )
        .with_priority(Z_FLYOUT)
        .into_any_element()
    }
}
