//! "Rename tab…": gives a tab a custom label while keeping its folder's real path in the tooltip and address bar.
//! Leaving the box empty (or typing the folder's own name) clears the custom label.

use super::default_name_of;
use crate::explorer::{Explorer, TabId};
use crate::kit::prelude::*;
use crate::{t, theme};

/// Opens a dialog asking what tab `id` should be called.
pub(super) fn ask_name(window: &mut Window, cx: &mut App, explorer: Entity<Explorer>, id: TabId) {
    let (own, path, given) = {
        let e = explorer.read(cx);
        let tab = e.tab(id);
        let own = default_name_of(e, tab);
        let path = tab.map(|t| t.location.text().into_owned()).unwrap_or_default();
        let given = tab.and_then(|t| t.custom_name.clone());
        (own, path, given)
    };
    let view = cx.new(|cx| TabName::new(explorer, id, own, path, given, window, cx));
    let input = view.read(cx).input.clone();
    crate::dialogs::show(window, cx, t!("Rename tab"), px(420.), view);
    window.focus(&input.focus_handle(cx), cx);
}

/// The box that asks for the tab's custom label.
struct TabName {
    explorer: Entity<Explorer>,
    id: TabId,
    /// What the tab is called without a custom label.
    own: String,
    /// The folder's path, shown above the input.
    path: String,
    input: Entity<InputState>,
    _subscription: Subscription,
}

impl TabName {
    fn new(
        explorer: Entity<Explorer>,
        id: TabId,
        own: String,
        path: String,
        given: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shown = given.unwrap_or_else(|| own.clone());
        let placeholder = own.clone();
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder(placeholder);
            state.set_value(shown, window, cx);
            state.select_all(window, cx);
            state
        });
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.accept(window, cx);
            }
        });
        TabName {
            explorer,
            id,
            own,
            path,
            input,
            _subscription: subscription,
        }
    }

    /// Saves the custom name and closes the dialog. Typing the folder's own name (or leaving it blank) resets it.
    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = glint_model::store::clean_tab_name(&self.input.read(cx).value());
        let name = if typed == self.own { String::new() } else { typed };
        let id = self.id;
        let explorer = self.explorer.clone();
        window.close_dialog(cx);
        explorer.update(cx, |e, cx| e.rename_tab(id, &name, cx));
    }
}

impl Render for TabName {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tokens(cx).clone();
        col()
            .id("tab-name")
            .role(Role::Group)
            .aria_label(t!("Rename tab"))
            .test_support()
            .gap(space(3.))
            .text_size(theme::size::SM)
            .text_start()
            .pt(space(1.))
            .when(!self.path.is_empty(), |c| {
                c.child(
                    div()
                        .id("tab-name-path")
                        .text_size(theme::size::XS)
                        .text_color(t.muted_foreground)
                        .truncate()
                        .child(crate::kit::ltr_unit(self.path.clone())),
                )
            })
            .child(Input::new(&self.input).aria_label(t!("Tab name")))
            .child(
                div()
                    .text_size(theme::size::XS)
                    .text_color(t.muted_foreground)
                    .child(t!("Leave it empty to use the folder's own name.")),
            )
            .child(
                row_start()
                    .justify_end()
                    .gap(space(2.))
                    .child(
                        Button::new("tab-name-cancel")
                            .ghost()
                            .label(t!("Cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("tab-name-ok")
                            .primary()
                            .label(t!("Rename"))
                            .on_click(cx.listener(|this, _, window, cx| this.accept(window, cx))),
                    ),
            )
    }
}
