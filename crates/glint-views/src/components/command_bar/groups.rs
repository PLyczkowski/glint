//! The bar's groups of buttons, and the menu and the drawer that open from it.

use super::facts::Fold;
use super::menus::{self, keyed, keyed_with};
use super::{
    CommandBar, CommandBarEvent, Width, Word, anchor_probe, arrow, divider, fade, menu_word, tool, width_probe, word,
};
use crate::components::basket_drawer::BasketDrawer;
use crate::components::menus::MenuEvent;
use crate::kit::prelude::*;
use crate::theme::{self, Tokens};
use crate::{actions, i18n, t};
use glint_model::format::plural;
use glint_model::store::ViewMode;
use gpui_kit::{Anchor, Stateful, anchored, deferred};

impl CommandBar {
    /// The open menu, outside the island: it must not be cut at its edge.
    pub(super) fn menu_popup(&self) -> Option<impl IntoElement + use<>> {
        self.menu.as_ref().map(|(_, open)| open.layer())
    }

    /// The basket's drawer, when open: it opens downward from its pill in the top bar.
    pub(super) fn drawer_popup(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        self.drawer.read(cx).is_open().then(|| {
            let rtl = i18n::is_rtl();
            let at = match self.anchors.borrow().get("basket").copied() {
                Some(bounds) => point(
                    if rtl { bounds.right() } else { bounds.left() },
                    bounds.bottom() + px(6.),
                ),
                None => point(px(8.), px(52.)),
            };
            let anchor = if rtl { Anchor::TopRight } else { Anchor::TopLeft };
            deferred(
                anchored()
                    .position(at)
                    .anchor(anchor)
                    .snap_to_window_with_margin(px(4.))
                    .child(self.drawer.clone()),
            )
            .with_priority(base::POPUP_PRIORITY)
        })
    }

    /// A button that opens a menu, with the probe that tells the menu where it is.
    fn anchored(&self, name: &'static str, button: impl IntoElement) -> Div {
        div()
            .relative()
            .flex_none()
            .child(button)
            .child(anchor_probe(&self.anchors, name))
    }

    /// The start group in the Recycle Bin: Restore, Delete for good and Empty.
    fn bin_group(&self, group: Stateful<Div>, labels: bool, t: &Tokens, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = &self.facts;
        // Long tooltips are made before the chain, as rustfmt leaves a chain unformatted when a string in it is too
        // long for the line.
        let restore_tip = t!("Restore: the selection back into the folder each was deleted from");
        let empty_tip =
            t!("Empty the Recycle Bin: everything in it, on every drive, deleted for good (Windows asks first)");
        let delete_name = keyed("Delete for good ({0})", &[&actions::Delete]);
        group
            .child(
                word(
                    cx,
                    t,
                    Word {
                        id: "restore",
                        icon: IconName::RotateCcw,
                        label: t!("Restore"),
                        shown: labels,
                        tip: restore_tip,
                        pressed: None,
                    },
                )
                .disabled(f.selected == 0)
                .on_click(cx.listener(|this, _, _, cx| this.restore(cx))),
            )
            .child(
                word(
                    cx,
                    t,
                    Word {
                        id: "delete-for-good",
                        icon: IconName::Trash,
                        label: t!("Delete for good"),
                        shown: labels,
                        tip: delete_name.clone(),
                        pressed: None,
                    },
                )
                .accessibility_label(delete_name)
                .disabled(f.selected == 0)
                .on_click(cx.listener(|this, _, window, cx| this.dispatch(Box::new(actions::Delete), window, cx))),
            )
            .child(divider(t))
            .child(
                word(
                    cx,
                    t,
                    Word {
                        id: "empty-bin",
                        icon: IconName::Trash,
                        label: t!("Empty the Recycle Bin"),
                        shown: labels,
                        tip: empty_tip,
                        pressed: None,
                    },
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(CommandBarEvent::Menu(MenuEvent::EmptyRecycleBin)))),
            )
            .child(width_probe(&self.measured, Width::Left, cx.entity_id()))
    }

    /// New folder and the New menu, where something can be made.
    fn new_buttons(&self, labels: bool, t: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let f = &self.facts;
        // New: only where something can be made (not This PC, not a search's results); a read-only place keeps
        // it greyed, and the island's note says why.
        let mut new = Vec::new();
        if f.can_make() {
            new.push(
                word(
                    cx,
                    t,
                    Word {
                        id: "new-folder",
                        icon: IconName::FolderPlus,
                        label: t!("New folder"),
                        shown: labels,
                        tip: keyed("New folder ({0})", &[&actions::NewFolder]),
                        pressed: None,
                    },
                )
                .disabled(f.access.read_only)
                .on_click(cx.listener(|this, _, window, cx| this.dispatch(Box::new(actions::NewFolder), window, cx)))
                .into_any_element(),
            );
            new.push(
                self.anchored(
                    "new",
                    arrow(
                        cx,
                        t,
                        "new-menu",
                        t!(
                            "New: a folder, a text document, or a kind of file your apps make (a Word document, a zip…)"
                        ),
                    )
                    .disabled(f.access.read_only)
                    // Tucked against New folder.
                    .ms(-1.)
                    .on_click(cx.listener(|this, _, window, cx| this.show_new(window, cx))),
                )
                .into_any_element(),
            );
        }
        new
    }

    /// The tools menu; where the tools would be, why the rest is greyed out, and Extract all for an archive.
    fn tools_buttons(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let f = &self.facts;
        let labels = fold < Fold::Words;
        let mut tools = Vec::new();
        // In an archive, or a folder Windows keeps closed, where the tools would be (they're for folders on disk
        // you may read): why the rest is greyed out.
        if f.access.read_only {
            tools.push(self.read_only_note(labels, t, cx).into_any_element());
            if let Some(archive) = f.whole_archive.clone() {
                tools.push(
                    word(
                        cx,
                        t,
                        Word {
                            id: "extract-all",
                            icon: IconName::ArchiveRestore,
                            label: t!("Extract all"),
                            shown: labels,
                            tip: t!("Extract all: everything into a folder next to the archive"),
                            pressed: None,
                        },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let archive = archive.clone();
                        this.explorer.update(cx, |e, cx| e.extract_here(&archive, cx).detach());
                    }))
                    .into_any_element(),
                );
            }
        } else {
            tools.push(
                self.anchored(
                    "tools",
                    menu_word(
                        cx,
                        t,
                        "tools",
                        IconName::Wrench,
                        t!("Tools"),
                        fold < Fold::Pictures,
                        t!("Tools: Command palette, Disk usage, Folder sizes, File X-Ray, recent changes"),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.show_tools(window, cx))),
                )
                .into_any_element(),
            );
        }
        tools
    }

    /// The group at the start edge: New, the edits, the tools. Each cluster is there only when something in it
    /// can act here; the dividers go between the clusters that are.
    pub(super) fn left_group(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = &self.facts;
        let labels = fold < Fold::Words;
        let group = row_start()
            .id("command-bar-start")
            .relative()
            .flex_none()
            .gap(space(0.5));
        if f.access.bin {
            return self.bin_group(group, labels, t, cx);
        }
        let mut clusters: Vec<Vec<AnyElement>> = Vec::new();
        let new = self.new_buttons(labels, t, cx);
        clusters.push(new);
        clusters.push(self.edit_buttons(fold, t, cx));
        let tools = self.tools_buttons(fold, t, cx);
        clusters.push(tools);
        let mut group = group;
        let mut first = true;
        for cluster in clusters.into_iter().filter(|cluster| !cluster.is_empty()) {
            if !first {
                group = group.child(divider(t));
            }
            first = false;
            group = group.children(cluster);
        }
        group.child(width_probe(&self.measured, Width::Left, cx.entity_id()))
    }

    /// The "…" button, with what the bar folded out of the edits in its menu.
    fn more_button(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        if fold < Fold::More || menus::edits_menu(&self.facts, fold).is_empty() {
            return None;
        }
        let button = tool(cx, t, "edits", IconName::Ellipsis, menus::edits_name(fold), None)
            .on_click(cx.listener(|this, _, window, cx| this.show_edits(window, cx)));
        Some(self.anchored("edits", button).into_any_element())
    }

    /// Compare: only while there is a pair to compare.
    fn compare_button(&self, t: &Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pair = self.facts.pair.clone()?;
        let tip = keyed_with(
            "Compare “{a}” and “{b}” ({0})",
            &[&actions::CompareFiles],
            &[("a", pair.left_name.as_str()), ("b", pair.right_name.as_str())],
        );
        let button = word(
            cx,
            t,
            Word {
                id: "compare",
                icon: IconName::GitCompareArrows,
                label: t!("Compare"),
                shown: true,
                tip: tip.clone(),
                pressed: None,
            },
        )
        .accessibility_label(tip)
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(CommandBarEvent::Menu(MenuEvent::Compare {
                left: pair.left.clone(),
                right: pair.right.clone(),
            }));
        }));
        Some(button.into_any_element())
    }

    /// The basket's pill (when non-empty), and Compare (when two comparable files are selected).
    /// Paste lives in the folder background context menu; selection edit buttons (Cut, Copy, Rename, Delete,
    /// Copy/Move to other pane) and Go to copied path are omitted so the bar stays steady.
    fn edit_buttons(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let f = &self.facts;
        let more = self.more_button(fold, t, cx);
        if fold >= Fold::Edits {
            return more.into_iter().collect();
        }
        let worded = fold < Fold::More;
        let mut parts: Vec<AnyElement> = Vec::new();
        parts.extend(self.basket_button(fold, t, cx));
        if worded && f.selected > 0 {
            parts.extend(self.compare_button(t, cx));
        }
        parts.extend(more);
        parts
    }

    /// The basket's pill, while it holds anything: "Basket 3", which opens what can be done with it. With nothing in
    /// the basket there is no pill, and nothing of the basket is drawn, timed or watched.
    fn basket_button(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.basket == 0 {
            return None;
        }
        let count = glint_model::format::format_count(self.basket);
        // How big it is, once every item has been looked at.
        let words = match self.drawer.read(cx).size_words() {
            Some(size) => t!("Basket {n} · {size}", n = count, size = size),
            None => t!("Basket {n}", n = count),
        };
        let tip = keyed_with(
            "Basket: {n} gathered from any folder: open its drawer ({0}), or right-click for its menu",
            &[&actions::ToggleBasket],
            &[("n", &plural(self.basket, "item"))],
        );
        let open = self.drawer.read(cx).is_open();
        Some(fade(
            "basket-in",
            0,
            self.anchored(
                "basket",
                menu_word(cx, t, "basket", IconName::Package, words, fold < Fold::Pictures, tip)
                    .toggled(open)
                    .on_click(cx.listener(|this, _, window, cx| {
                        // The press that closed the drawer is this click's own: it does not open it again.
                        if this.drawer.update(cx, BasketDrawer::take_just_dismissed) {
                            return;
                        }
                        this.toggle_basket(window, cx);
                    })),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| this.show_basket(window, cx)),
            ),
            cx,
        ))
    }

    /// "Read-only archive" or "No access": why the rest is greyed out.
    fn read_only_note(&self, labels: bool, t: &Tokens, _cx: &mut Context<Self>) -> impl IntoElement {
        let closed = self.facts.access.closed;
        let (icon_name, words, tip) = if closed {
            (
                IconName::FolderLock,
                t!("No access"),
                t!(
                    "Windows keeps this folder closed to your account: nothing in it can be opened or changed here. Get access from the folder itself, or its right-click menu."
                ),
            )
        } else {
            (
                IconName::PencilOff,
                t!("Read-only archive"),
                t!(
                    "Glint opens archives read-only. Copy (Ctrl+C), copy to the other pane or drag items to get them out; to change what's in the archive, copy it out first."
                ),
            )
        };
        let name = words.clone();
        let description = tip.clone();
        row()
            .id("read-only-note")
            .test_support()
            .role(Role::Group)
            .aria_label(name)
            .aria_description(description)
            .flex_none()
            .h(space(7.))
            .gap(space(1.))
            .px(space(2.))
            .rounded(theme::size::RADIUS)
            .bg(t.warning.opacity(0.1))
            .text_color(t.warning)
            .text_size(theme::size::XS)
            .font_weight(FontWeight::MEDIUM)
            .tooltip(move |window, cx| tooltip(tip.clone(), window, cx))
            .child(icon(icon_name).small())
            .when(labels, |note| note.child(div().whitespace_nowrap().child(words)))
    }

    /// List, grid and columns (tile sizes live in the View dropdown menu).
    fn view_switch(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let f = &self.facts;
        // While the tab shows its disk usage map, neither is pressed and each goes back to the files.
        let mapped = f.shows.mapped && !f.shows.find;
        let views = [
            (
                ViewMode::List,
                "view-list",
                IconName::List,
                keyed("List ({0})", &[&actions::ListView]),
            ),
            (
                ViewMode::Grid,
                "view-grid",
                IconName::LayoutGrid,
                keyed("Grid, with thumbnails ({0})", &[&actions::GridView]),
            ),
            (
                ViewMode::Columns,
                "view-columns",
                IconName::Columns3,
                keyed(
                    "Columns: the folder above, this one, and what's in the focused one ({0})",
                    &[&actions::ColumnsView],
                ),
            ),
        ];
        row()
            .id("command-bar-views")
            .test_support()
            .role(Role::Group)
            .aria_label(t!("View"))
            .flex_none()
            .p(space(0.5))
            .rounded(theme::size::RADIUS)
            .bg(t.foreground.opacity(0.05))
            .children(views.into_iter().map(|(view, id, glyph, name)| {
                let chosen = !mapped && f.view == view;
                tool(cx, t, id, glyph, name, Some(chosen))
                    .small()
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_view(view, cx)))
            }))
    }

    /// The View menu's button. The menu holds every switch, tile sizes, and the views once they fold in.
    fn view_menu(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let name = if fold >= Fold::Views {
            t!("View: list or grid, hidden items, preview pane, dual pane, compare panes")
        } else {
            t!("View: hidden items, preview pane, dual pane, compare panes")
        };
        self.anchored(
            "view",
            menu_word(
                cx,
                t,
                "view-menu",
                IconName::SlidersHorizontal,
                t!("View"),
                fold < Fold::Pictures,
                name.clone(),
            )
            .accessibility_label(name)
            .on_click(cx.listener(|this, _, window, cx| this.show_view(window, cx))),
        )
    }

    /// The view section at the end edge of the top bar: the View dropdown menu followed by the view mode switcher.
    pub(super) fn top_right_group(&self, fold: Fold, t: &Tokens, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = &self.facts;
        let mut group = row_start().id("command-bar-end").relative().flex_none().gap(space(1.));
        group = group.child(self.view_menu(fold, t, cx));
        if fold < Fold::Views && f.can_view() {
            group = group.child(self.view_switch(t, cx));
        }
        group.child(width_probe(&self.measured, Width::Right, cx.entity_id()))
    }
}
