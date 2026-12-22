//! The list's header: a button per column that sorts by it, the edges that resize the columns, and the menu on a
//! right-click.

use super::{ColumnTween, FileList, FileListEvent, Frame, Reorder, Resize, Source, TabView, Track, layout};
use crate::components::menus::{Entry, MenuViewEvent, Node, OpenMenu, Opens, visible_items};
use crate::explorer;
use crate::kit::prelude::*;
use crate::theme::{self, Tokens};
use crate::{i18n, state, t};
use glint_model::columns::{COLUMN_ORDER, ColumnId, DESCENDING};
use glint_model::entries::{Sort, SortKey};
use glint_model::groups::{GROUP_BYS, GroupBy};
use glint_model::num::nearest_f32;
use glint_model::store::Column;
use std::time::{Duration, Instant};

/// A press on the header that closed its menu is the same press as the click that would open it again.
const SAME_PRESS: Duration = Duration::from_millis(300);

/// The strip along a column's start edge that takes the drag (`w-2`), and how far it sits outside the column
/// (`-start-2.5`), in spacing units.
const EDGE_WIDTH: f32 = 2.;
const EDGE_OUTSET: f32 = 2.5;

/// Horizontal pointer movement before pressing a column header becomes a reorder drag (pixels).
const REORDER_THRESHOLD: f32 = 5.;

/// Duration of a column's horizontal slide animation into its new slot.
const TWEEN_DURATION: Duration = Duration::from_millis(160);

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1. - t.clamp(0., 1.);
    1. - inv * inv * inv
}

/// Logical start offset and width of each visible reorderable column, starting from 0.
fn slot_positions(visible: &[(ColumnId, f32)], gap: f32) -> Vec<(ColumnId, f32, f32)> {
    let mut x = 0.;
    visible
        .iter()
        .map(|&(id, width)| {
            let entry = (id, x, width);
            x += width + gap;
            entry
        })
        .collect()
}

/// Total logical span of the visible reorderable columns including gaps.
fn visible_span(visible: &[(ColumnId, f32)], gap: f32) -> f32 {
    if visible.is_empty() {
        return 0.;
    }
    let widths: f32 = visible.iter().map(|&(_, w)| w).sum();
    widths + gap * nearest_f32(visible.len().saturating_sub(1))
}

/// Screen-space horizontal offset for the actively dragged column relative to its current layout slot.
fn drag_screen_dx(reorder: &Reorder, rtl: bool) -> Option<f32> {
    let &(_, cur_l, drag_w) = slot_positions(&reorder.visible, reorder.gap)
        .iter()
        .find(|&&(id, _, _)| id == reorder.id)?;
    let logical_delta = if rtl {
        reorder.from_x - reorder.now_x
    } else {
        reorder.now_x - reorder.from_x
    };
    let max_x = (visible_span(&reorder.visible, reorder.gap) - drag_w).max(0.);
    let desired = (reorder.start_logical_x + logical_delta).clamp(0., max_x);
    let logical_dx = desired - cur_l;
    Some(if rtl { -logical_dx } else { logical_dx })
}

/// Finds the slot index minimizing the distance between `drag_center` and the dragged column's center at that slot.
/// Hysteresis-free and exact for columns of unequal widths.
fn target_slot(visible: &[(ColumnId, f32)], drag_id: ColumnId, desired_logical_x: f32, gap: f32) -> Option<usize> {
    let (_, drag_w) = *visible.iter().find(|&&(id, _)| id == drag_id)?;
    let others: Vec<(ColumnId, f32)> = visible.iter().copied().filter(|&(id, _)| id != drag_id).collect();
    let drag_center = desired_logical_x + drag_w * 0.5;
    let mut best = (0usize, f32::INFINITY);
    let mut before = 0.;
    for slot in 0..=others.len() {
        let candidate_center = before + drag_w * 0.5;
        let dist = (drag_center - candidate_center).abs();
        if dist < best.1 {
            best = (slot, dist);
        }
        if let Some(&(_, w)) = others.get(slot) {
            before += w + gap;
        }
    }
    Some(best.0)
}

/// Writes `new_visible` back into the exact positions previously occupied by those column ids in `order`,
/// keeping hidden columns right where they belong.
fn apply_visible_order(order: &mut [ColumnId], new_visible: &[ColumnId]) {
    let mut next = new_visible.iter().copied();
    for slot in order.iter_mut() {
        if new_visible.contains(slot)
            && let Some(id) = next.next()
        {
            *slot = id;
        }
    }
}

fn current_tween_dx(tween: &ColumnTween, now: Instant, reduce_motion: bool) -> Option<f32> {
    if reduce_motion {
        return None;
    }
    let elapsed = now.saturating_duration_since(tween.started);
    if elapsed >= TWEEN_DURATION {
        return None;
    }
    let progress = ease_out_cubic(elapsed.as_secs_f32() / TWEEN_DURATION.as_secs_f32());
    let dx = tween.from_dx * (1. - progress);
    (dx.abs() > 0.25).then_some(dx)
}

impl FileList {
    /// The header row: the Name button, where each item is (in a list of items from many folders), and a
    /// button for each column, in the widths the rows use.
    pub(super) fn header_row(&self, frame: &Frame, view: &TabView, t: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let sort = view.sort;
        let held = self.resizing.as_ref().map(|resize| resize.after);
        let mut cells: Vec<AnyElement> = Vec::new();
        // The column that ends where the next one starts.
        let mut before = None;
        for track in &frame.tracks {
            match *track {
                Track::Name => cells.push(
                    Self::sort_cell(SortKey::Name, &t!("Name"), sort, None, None, None, false, t, cx)
                        .flex_1()
                        .min_w_0()
                        .test_support()
                        .into_any_element(),
                ),
                Track::Where => {
                    let label = if view.source.recycled() {
                        t!("Deleted from")
                    } else {
                        t!("Folder")
                    };
                    cells.push(
                        super::cells::where_track(
                            div()
                                .id("file-list-where")
                                .role(Role::ColumnHeader)
                                .aria_label(label.clone()),
                        )
                        .truncate()
                        .child(label)
                        .test_support()
                        .into_any_element(),
                    );
                }
                Track::Column { id, width } => {
                    let def = id.def();
                    // The Recycle Bin's date is when each was deleted; the Gallery's, when each was taken.
                    let label = if id == ColumnId::Modified && view.source.recycled() {
                        t!("Date deleted")
                    } else if id == ColumnId::Modified && view.source == Source::Gallery {
                        t!("Date")
                    } else {
                        i18n::translate(def.label)
                    };
                    let dx = frame.col_dx.iter().find(|(col, _)| *col == id).map(|&(_, d)| d);
                    let dragged = frame.dragging_col == Some(id);
                    let edge = Self::column_edge(id, before, held == Some(def.width), &label, t, cx);
                    cells.push(
                        Self::sort_cell(def.sort, &label, sort, Some(id), Some(width), dx, dragged, t, cx)
                            .when(def.end, Styled::justify_end)
                            .child(edge)
                            .test_support()
                            .into_any_element(),
                    );
                    before = Some(def.width);
                }
            }
        }
        let rtl = i18n::is_rtl();
        row_start()
            .id("file-list-header")
            .role(Role::Row)
            .aria_label(t!("Columns"))
            .aria_description(t!("Right-click for the columns to show and what to sort by"))
            .test_support()
            .h(rems(2.))
            .flex_none()
            .gap(space(3.))
            .pl(if rtl { px(24.) } else { px(12.) })
            .pr(if rtl { px(12.) } else { px(24.) })
            .border_b_1()
            .border_color(t.border)
            .text_size(theme::size::XS)
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.muted_foreground)
            .children(cells)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.open_header_menu(event.position, window, cx);
                }),
            )
            .into_any_element()
    }

    /// A header cell: a button that sorts by `key`, with the arrow when it is the sort, and drag-to-reorder
    /// when `column` is set.
    #[expect(clippy::too_many_arguments, reason = "each is one thing the cell shows or does")]
    fn sort_cell(
        key: SortKey,
        label: &SharedString,
        sort: Sort,
        column: Option<ColumnId>,
        width: Option<Pixels>,
        dx: Option<f32>,
        dragged: bool,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let active = sort.key == key;
        let arrow = if sort.desc {
            IconName::ChevronDown
        } else {
            IconName::ChevronUp
        };
        let mut cell = row_start()
            .id(SharedString::from(format!("file-list-sort-{key:?}")))
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_description(t!("Sort by {name}", name = label.to_lowercase()))
            .relative()
            .h_full()
            .gap(space(1.))
            .when(dragged, |this| {
                this.cursor_grabbing()
                    .bg(t.popover)
                    .rounded(theme::size::RADIUS_SM)
                    .border_1()
                    .border_color(t.primary.opacity(0.6))
                    .text_color(t.foreground)
            })
            .when(!dragged, |this| {
                this.cursor_pointer().hover(|style| style.text_color(t.foreground))
            })
            .when(active, |this| this.text_color(t.foreground))
            .when(!dragged, |this| {
                let tip = t!("Sort by {name}", name = label.to_lowercase());
                this.tooltip(move |window, cx| tooltip(tip.clone(), window, cx))
            })
            .when_some(dx, |this, dx| this.paint_offset(px(dx), px(0.)))
            .child(div().min_w_0().truncate().child(isolate(label.clone())))
            .when(active, |this| this.child(icon(arrow).size(rems(0.875)).flex_none()));
        if let Some(width) = width {
            cell = cell.w(width).flex_none();
        }
        if let Some(id) = column {
            cell = cell.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.start_reorder(id, event.position.x, window, cx);
                }),
            );
        } else {
            cell = cell.on_click(cx.listener(move |this, _, _, cx| this.sort_by(key, cx)));
        }
        cell
    }

    /// The edge between a column and the one `before` it, or the name: dragged, it gives one the room of the other, and
    /// the rest stay where they are. A double-click gives both columns their usual widths back. It is lit under the
    /// pointer and while it is `held`, when the pointer may be elsewhere.
    fn column_edge(
        id: ColumnId,
        before: Option<Column>,
        held: bool,
        label: &SharedString,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let after = id.def().width;
        let lit = t.primary.opacity(0.4);
        let edge = div()
            .id(SharedString::from(format!("file-list-edge-{}", id.as_str())))
            .role(Role::Splitter)
            .aria_orientation(Orientation::Vertical)
            .aria_label(t!("{name} column width", name = label))
            .aria_description(t!("double-click: as it was"))
            .tooltip(|window, cx| tooltip(t!("double-click: as it was"), window, cx))
            .absolute()
            .top_0()
            .h_full()
            .w(space(EDGE_WIDTH))
            .cursor_col_resize()
            .when(held, |edge| edge.bg(lit))
            .hover(|style| style.bg(lit));
        let edge = if i18n::is_rtl() {
            edge.right(space(-EDGE_OUTSET))
        } else {
            edge.left(space(-EDGE_OUTSET))
        };
        edge.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                // Not a click on the button it sits on: that would sort.
                cx.stop_propagation();
                if event.click_count >= 2 {
                    state::update(cx, |settings| {
                        for column in before.into_iter().chain([after]) {
                            layout::set_saved_width(&mut settings.columns, column, None);
                        }
                    });
                    return;
                }
                this.start_resize(before, after, event.position.x, window, cx);
            }),
        )
        .test_support()
    }

    /// A press on the edge: the drag starts from the widths now of the columns `before` and `after` it.
    fn start_resize(
        &mut self,
        before: Option<Column>,
        after: Column,
        x: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = |column| f32::from(self.column_width(column, window, cx));
        self.resizing = Some(Resize {
            before,
            after,
            from: x,
            start: (before.map(width), width(after)),
            now: None,
        });
        cx.notify();
    }

    /// A column's width now: being dragged, else as dragged before, else the usual one.
    pub(super) fn column_width(&self, name: Column, window: &Window, cx: &App) -> Pixels {
        if let Some(resize) = &self.resizing
            && let Some((before, after)) = resize.now
        {
            if resize.after == name {
                return px(after);
            }
            if let Some(before) = before.filter(|_| resize.before == Some(name)) {
                return px(before);
            }
        }
        match layout::saved_width(&state::settings(cx).columns, name) {
            Some(width) => px(nearest_f32(width)),
            None => rems(layout::default_rems(name)).to_pixels(window.rem_size()),
        }
    }

    /// The pointer moved while an edge is held: the edge follows it, the columns beside it kept between the limits.
    pub(super) fn drag_resize(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(resize) = self.resizing.as_mut() else { return };
        // Dragged towards the start edge (left in English) the column widens, away from it the column narrows.
        let travelled = if i18n::is_rtl() {
            x - resize.from
        } else {
            resize.from - x
        };
        let (before, after) = resize.start;
        resize.now = Some(layout::drag_line(before, after, f32::from(travelled)));
        cx.notify();
    }

    /// The edge is let go: the widths are kept, with the other settings.
    pub(super) fn end_resize(&mut self, cx: &mut Context<Self>) {
        let Some(resize) = self.resizing.take() else { return };
        if let Some((before, after)) = resize.now {
            state::update(cx, |settings| {
                if let Some(column) = resize.before {
                    layout::set_saved_width(&mut settings.columns, column, before.map(f64::from));
                }
                layout::set_saved_width(&mut settings.columns, resize.after, Some(f64::from(after)));
            });
        }
        cx.notify();
    }

    /// A press on a column title: remember where it started so a short click sorts and a sideways drag reorders.
    fn start_reorder(&mut self, id: ColumnId, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.read_tab(cx) else { return };
        let visible: Vec<(ColumnId, f32)> = self
            .tracks(&view, window, cx)
            .into_iter()
            .filter_map(|track| match track {
                Track::Column { id, width } => Some((id, f32::from(width))),
                Track::Name | Track::Where => None,
            })
            .collect();
        let gap = f32::from(space(3.).to_pixels(window.rem_size()));
        let Some(&(_, start_logical_x, _)) = slot_positions(&visible, gap).iter().find(|&&(col, _, _)| col == id)
        else {
            return;
        };
        let fixed = view.find.is_some() || view.source.recycled();
        let px_x = f32::from(x);
        self.reordering = Some(Reorder {
            id,
            from_x: px_x,
            now_x: px_x,
            start_logical_x,
            dragging: false,
            fixed,
            initial: view.columns.clone(),
            order: view.columns,
            visible,
            gap,
        });
        cx.notify();
    }

    /// The pointer moved while a column title is held: reorder slots live and start slide tweens for swapped neighbors.
    pub(super) fn drag_reorder(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(reorder) = self.reordering.as_mut() else {
            return;
        };
        let px_x = f32::from(x);
        reorder.now_x = px_x;
        if reorder.fixed || reorder.visible.len() <= 1 {
            return;
        }
        if !reorder.dragging {
            if (px_x - reorder.from_x).abs() < REORDER_THRESHOLD {
                return;
            }
            reorder.dragging = true;
            // Clear any stale settle tween on the column being grabbed again.
            self.column_tweens.remove(&reorder.id);
        }
        let rtl = i18n::is_rtl();
        let logical_delta = if rtl {
            reorder.from_x - px_x
        } else {
            px_x - reorder.from_x
        };
        let Some(&(_, drag_w)) = reorder.visible.iter().find(|&&(id, _)| id == reorder.id) else {
            return;
        };
        let max_x = (visible_span(&reorder.visible, reorder.gap) - drag_w).max(0.);
        let desired_logical_x = (reorder.start_logical_x + logical_delta).clamp(0., max_x);
        let Some(target) = target_slot(&reorder.visible, reorder.id, desired_logical_x, reorder.gap) else {
            return;
        };
        let current_idx = reorder.visible.iter().position(|&(id, _)| id == reorder.id);
        if current_idx != Some(target) {
            let now = cx.background_executor().now();
            let reduce_motion = cx.reduce_motion();
            let old_positions = slot_positions(&reorder.visible, reorder.gap);
            let drag_entry = reorder.visible.remove(current_idx.unwrap_or(0));
            reorder.visible.insert(target, drag_entry);
            let new_visible_ids: Vec<ColumnId> = reorder.visible.iter().map(|&(id, _)| id).collect();
            apply_visible_order(&mut reorder.order, &new_visible_ids);
            if !reduce_motion {
                let new_positions = slot_positions(&reorder.visible, reorder.gap);
                for &(col, old_l, _) in &old_positions {
                    if col == reorder.id {
                        continue;
                    }
                    let Some(&(_, new_l, _)) = new_positions.iter().find(|&&(id, _, _)| id == col) else {
                        continue;
                    };
                    if (old_l - new_l).abs() <= 0.5 {
                        continue;
                    }
                    let cur_dx = self
                        .column_tweens
                        .get(&col)
                        .and_then(|tween| current_tween_dx(tween, now, reduce_motion))
                        .unwrap_or(0.);
                    let old_screen = if rtl { -old_l } else { old_l };
                    let new_screen = if rtl { -new_l } else { new_l };
                    self.column_tweens.insert(
                        col,
                        ColumnTween {
                            from_dx: (old_screen + cur_dx) - new_screen,
                            started: now,
                        },
                    );
                }
            }
        }
        cx.notify();
    }

    /// The column title is released: click sorts if not dragged; drag settles smoothly and saves the new order.
    pub(super) fn end_reorder(&mut self, cx: &mut Context<Self>) {
        let Some(reorder) = self.reordering.take() else { return };
        if !reorder.dragging {
            self.sort_by(reorder.id.def().sort, cx);
            return;
        }
        let rtl = i18n::is_rtl();
        let reduce_motion = cx.reduce_motion();
        if !reduce_motion
            && let Some(dx) = drag_screen_dx(&reorder, rtl)
            && dx.abs() > 0.5
        {
            self.column_tweens.insert(
                reorder.id,
                ColumnTween {
                    from_dx: dx,
                    started: cx.background_executor().now(),
                },
            );
        }
        if reorder.order != reorder.initial {
            cx.emit(FileListEvent::SetColumns { columns: reorder.order });
        }
        cx.notify();
    }

    /// Current horizontal offsets for all tweening columns and the actively dragged column.
    /// Returns `(offsets, needs_animation_frame)`.
    pub(super) fn column_offsets(&mut self, cx: &App) -> (Vec<(ColumnId, f32)>, bool) {
        let reduce_motion = cx.reduce_motion();
        if reduce_motion {
            self.column_tweens.clear();
        }
        let now = cx.background_executor().now();
        let mut offsets = Vec::new();
        self.column_tweens.retain(|&col, tween| {
            if let Some(dx) = current_tween_dx(tween, now, reduce_motion) {
                offsets.push((col, dx));
                true
            } else {
                false
            }
        });
        let animating = !self.column_tweens.is_empty();
        if let Some(reorder) = self.reordering.as_ref().filter(|r| r.dragging)
            && let Some(dx) = drag_screen_dx(reorder, i18n::is_rtl())
        {
            offsets.retain(|&(col, _)| col != reorder.id);
            if dx.abs() > 0.25 {
                offsets.push((reorder.id, dx));
            }
        }
        (offsets, animating)
    }

    /// A click on a header button: the first click sorts by it (the biggest, longest or newest first where that is what
    /// is wanted), the next turns the order round.
    pub(super) fn sort_by(&mut self, key: SortKey, cx: &mut Context<Self>) {
        let pane = self.pane;
        let Some(current) = self.explorer.read(cx).pane_tab(pane).map(|tab| tab.sort) else {
            return;
        };
        let next = Sort {
            key,
            desc: if current.key == key {
                !current.desc
            } else {
                DESCENDING.contains(&key)
            },
        };
        self.explorer.update(cx, |explorer, cx| {
            // Sorting acts on the pane the keyboard is in: a click on this header makes it that pane.
            explorer.focus_pane(pane, cx);
            explorer.set_sort(next, cx);
        });
    }

    /// What the header's menu is made of, taken now so the menu can be built later.
    fn header_menu_data(view: &TabView, color_labels: bool) -> HeaderMenu {
        HeaderMenu {
            columns: view.columns.clone(),
            sort: view.sort,
            group: view.group,
            // A search's or the Recycle Bin's columns are fixed; so is Group by in the grid.
            fixed: view.find.is_some() || view.source.recycled(),
            color_labels,
            like_others: view.own_view.then(|| {
                // "Like other folders again" names the kind of folder the others are.
                let kind = view.kind;
                if kind == glint_model::columns::FolderKind::General {
                    t!("Like other folders again")
                } else {
                    t!("Like other {kind} folders again", kind = kind.def().label)
                }
            }),
        }
    }

    /// A right-click on the header: its menu opens at the pointer, taking the keyboard.
    pub(super) fn open_header_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The press that closed this menu is this click's own: it closes the menu, not opens it again.
        if self
            .header_dismissed
            .take()
            .is_some_and(|when| when.elapsed() < SAME_PRESS)
        {
            return;
        }
        let Some(view) = self.read_tab(cx) else { return };
        self.close_header_menu(cx);
        let data = Self::header_menu_data(&view, state::settings(cx).color_labels);
        let nodes = visible_items(data.nodes());
        let menu = OpenMenu::open(nodes, t!("Columns"), at, Opens::Down, window, cx, Self::on_header_menu);
        self.header_menu = Some(HeaderOpen { menu, data });
        cx.notify();
    }

    /// Closes the header's menu without choosing anything.
    pub(super) fn close_header_menu(&mut self, cx: &mut Context<Self>) {
        if self.header_menu.take().is_some() {
            cx.notify();
        }
    }

    fn on_header_menu(&mut self, event: MenuViewEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.header_menu.take() else { return };
        cx.notify();
        match event {
            MenuViewEvent::Chose(run) => {
                if let Some(&pick) = run.picked::<HeaderPick>() {
                    self.header_pick(pick, &open.data, cx);
                }
            }
            MenuViewEvent::Dismissed => {
                // A press on the header closed the menu: that press's right-click is not to open it again.
                let area = self.area.get();
                let at = window.mouse_position();
                let height = rems(2.).to_pixels(window.rem_size());
                let on_header =
                    at.x >= area.left() && at.x <= area.right() && at.y < area.top() && at.y >= area.top() - height;
                if on_header {
                    self.header_dismissed = Some(Instant::now());
                }
            }
        }
    }

    /// Does what a chosen row of the header's menu says.
    fn header_pick(&mut self, pick: HeaderPick, data: &HeaderMenu, cx: &mut Context<Self>) {
        match pick {
            HeaderPick::Column(id) => {
                let next = if data.columns.contains(&id) {
                    data.columns.iter().copied().filter(|&c| c != id).collect()
                } else {
                    data.with_column(id)
                };
                cx.emit(FileListEvent::SetColumns { columns: next });
            }
            HeaderPick::LikeOthers => cx.emit(FileListEvent::ResetFolderView),
            HeaderPick::Group(by) => explorer::set_group(by, cx),
            HeaderPick::Sort { key, column } => {
                if data.sort.key != key {
                    self.sort_by(key, cx);
                }
                // Sorted by a column that isn't shown: it shows.
                if let Some(id) = column.filter(|id| !data.fixed && !data.columns.contains(id)) {
                    cx.emit(FileListEvent::SetColumns {
                        columns: data.with_column(id),
                    });
                }
            }
        }
    }

    /// The header's menu, drawn in a layer over the window at the pointer, outside the list's flow.
    pub(super) fn header_menu_layer(&self) -> Option<AnyElement> {
        let open = self.header_menu.as_ref()?;
        Some(open.menu.layer().into_any_element())
    }

    /// The header's menu, for tests.
    #[cfg(test)]
    pub(super) fn header_menu_view(&self) -> Option<&Entity<crate::components::menus::MenuView>> {
        self.header_menu.as_ref().map(|open| open.menu.view())
    }
}

/// The header's menu on screen.
pub(super) struct HeaderOpen {
    menu: OpenMenu,
    data: HeaderMenu,
}

/// What a row of the header's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderPick {
    /// Shows or hides a column.
    Column(ColumnId),
    /// "Like other folders again".
    LikeOthers,
    Group(GroupBy),
    /// Sorts by `key`; `column` is the column that sort is of, shown if it wasn't.
    Sort {
        key: SortKey,
        column: Option<ColumnId>,
    },
}

/// The header's right-click menu: the columns to show, Group by, Sort by.
#[derive(Clone)]
struct HeaderMenu {
    columns: Vec<ColumnId>,
    sort: Sort,
    group: GroupBy,
    fixed: bool,
    color_labels: bool,
    like_others: Option<SharedString>,
}

impl HeaderMenu {
    /// The columns shown with `id` added: keeps their usual order when they are in it, or appends when reordered.
    fn with_column(&self, id: ColumnId) -> Vec<ColumnId> {
        if self.columns.contains(&id) {
            return self.columns.clone();
        }
        let as_text: Vec<&str> = self.columns.iter().map(|c| c.as_str()).collect();
        if glint_model::columns::in_order(&as_text) == self.columns {
            let mut all = as_text;
            all.push(id.as_str());
            glint_model::columns::in_order(&all)
        } else {
            let mut next = self.columns.clone();
            next.push(id);
            next
        }
    }

    /// The rows, each carrying what choosing it does.
    fn nodes(&self) -> Vec<Node> {
        let mut nodes = Vec::new();
        let row =
            |nodes: &mut Vec<Node>, label: SharedString, icon: IconName, check: Option<bool>, pick: HeaderPick| {
                let mut entry = Entry::pick(label, icon, pick);
                entry.check = check;
                nodes.push(Node::Item(entry));
            };
        let shown = |id: ColumnId| self.columns.contains(&id);
        if !self.fixed {
            nodes.push(Node::Heading(t!("Columns")));
            for id in COLUMN_ORDER {
                if !self.color_labels && id == ColumnId::Label {
                    continue;
                }
                row(
                    &mut nodes,
                    i18n::translate(id.def().label),
                    IconName::Check,
                    Some(shown(id)),
                    HeaderPick::Column(id),
                );
            }
        }
        if let Some(label) = &self.like_others {
            row(
                &mut nodes,
                label.clone(),
                IconName::RotateCcw,
                None,
                HeaderPick::LikeOthers,
            );
        }
        // Sort by and Group by are submenus: the columns are what a right-click on the header is for.
        let mut grouping = Vec::new();
        for option in GROUP_BYS {
            if !self.color_labels && option.by == GroupBy::Label {
                continue;
            }
            row(
                &mut grouping,
                i18n::translate(option.label),
                IconName::Check,
                Some(self.group == option.by),
                HeaderPick::Group(option.by),
            );
        }
        let mut sorting = Vec::new();
        let mut keys: Vec<(SortKey, SharedString, Option<ColumnId>)> = vec![(SortKey::Name, t!("Name"), None)];
        keys.extend(
            COLUMN_ORDER
                .iter()
                .filter(|&&id| (self.color_labels || id != ColumnId::Label) && (!self.fixed || shown(id)))
                .map(|&id| (id.def().sort, i18n::translate(id.def().label), Some(id))),
        );
        for (key, label, column) in keys {
            row(
                &mut sorting,
                label,
                IconName::Check,
                Some(self.sort.key == key),
                HeaderPick::Sort { key, column },
            );
        }
        let submenu = |label: SharedString, icon: IconName, items: Vec<Node>| Node::Menu {
            label,
            icon: Some(icon),
            disabled: false,
            items,
        };
        nodes.push(submenu(t!("Sort by"), IconName::ArrowUpDown, sorting));
        nodes.push(submenu(t!("Group by"), IconName::Layers, grouping));
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_menu_lists_label_tags_and_comment_and_group_by_lists_label() {
        let menu = HeaderMenu {
            columns: vec![ColumnId::Modified],
            sort: Sort {
                key: SortKey::Name,
                desc: false,
            },
            group: GroupBy::None,
            fixed: false,
            color_labels: true,
            like_others: None,
        };
        let nodes = menu.nodes();
        let top: Vec<String> = nodes
            .iter()
            .filter_map(|node| match node {
                Node::Item(entry) => Some(entry.label.to_string()),
                _ => None,
            })
            .collect();
        for column in ["Label", "Tags", "Comment"] {
            assert!(top.iter().any(|label| label == column), "{column} in {top:?}");
        }
        let group_by: Vec<String> = nodes
            .iter()
            .find_map(|node| match node {
                Node::Menu { label, items, .. } if label.as_ref() == "Group by" => Some(items),
                _ => None,
            })
            .map(|items| {
                items
                    .iter()
                    .filter_map(|node| match node {
                        Node::Item(entry) => Some(entry.label.to_string()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert!(group_by.iter().any(|label| label == "Label"), "{group_by:?}");
    }

    #[test]
    fn target_slot_handles_equal_and_unequal_widths_without_hysteresis() {
        // Equal widths: [A(100), B(100), C(100)], gap 12.
        let eq = [
            (ColumnId::Modified, 100.),
            (ColumnId::Type, 100.),
            (ColumnId::Size, 100.),
        ];
        assert_eq!(target_slot(&eq, ColumnId::Modified, 0., 12.), Some(0));
        assert_eq!(target_slot(&eq, ColumnId::Modified, 55., 12.), Some(0));
        assert_eq!(target_slot(&eq, ColumnId::Modified, 57., 12.), Some(1));
        assert_eq!(target_slot(&eq, ColumnId::Modified, 170., 12.), Some(2));

        // Unequal widths: [A(60), B(200)], gap 12. Candidate centers are 30 and 242 -> midpoint 136.
        let uneq = [(ColumnId::Size, 60.), (ColumnId::Modified, 200.)];
        assert_eq!(target_slot(&uneq, ColumnId::Size, 105., 12.), Some(0)); // center 135
        assert_eq!(target_slot(&uneq, ColumnId::Size, 107., 12.), Some(1)); // center 137
    }

    #[test]
    fn apply_visible_order_preserves_hidden_columns() {
        let mut order = vec![ColumnId::Modified, ColumnId::Taken, ColumnId::Type, ColumnId::Size];
        apply_visible_order(&mut order, &[ColumnId::Size, ColumnId::Modified, ColumnId::Type]);
        assert_eq!(
            order,
            vec![ColumnId::Size, ColumnId::Taken, ColumnId::Modified, ColumnId::Type]
        );
    }

    #[test]
    fn with_column_preserves_custom_order_and_inserts_into_default_order() {
        let custom = HeaderMenu {
            columns: vec![ColumnId::Size, ColumnId::Modified, ColumnId::Type],
            sort: Sort {
                key: SortKey::Name,
                desc: false,
            },
            group: GroupBy::None,
            fixed: false,
            color_labels: false,
            like_others: None,
        };
        assert_eq!(
            custom.with_column(ColumnId::Taken),
            vec![ColumnId::Size, ColumnId::Modified, ColumnId::Type, ColumnId::Taken]
        );

        let default_order = HeaderMenu {
            columns: vec![ColumnId::Modified, ColumnId::Type, ColumnId::Size],
            ..custom
        };
        assert_eq!(
            default_order.with_column(ColumnId::Taken),
            vec![ColumnId::Modified, ColumnId::Taken, ColumnId::Type, ColumnId::Size]
        );
    }
}
