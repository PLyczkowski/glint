//! The command bar: New, Cut, Copy, Paste, Rename, Delete, the view buttons, Tools...
//!
//! An island in the middle of the dock under the files. It keeps no copy of what the explorer holds: [`Facts`]
//! (`facts.rs`) is worked out when the explorer, the settings or the disk usage map change, so a draw scans nothing.
//! Buttons act through the workspace's actions, through explorer methods, or, for what the window owns, through a
//! [`CommandBarEvent`]. As its place narrows buttons move into menus, and then words go (see [`Fold`]).
//! Make one per window, subscribe to its events, place it over the dock, and tell it the room each side keeps with
//! [`CommandBar::set_side_room`]. docs/architecture/ui.md says how the widths are measured.

mod facts;
mod groups;
mod menus;
pub mod paste;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_paste;

pub use facts::{Facts, Fold, Folding, Pair};
pub use menus::{Pick, keyed, keyed_with, keys_of};

use crate::actions;
use crate::components::basket_drawer::{BasketDrawer, BasketDrawerEvent};
use crate::components::disk_usage;
use crate::components::menus::{
    MenuEvent, MenuViewEvent, Node, OpenMenu, Opens, Run, Task as MenuTask, quick, visible_items,
};
use crate::dialogs::action_run::CoreError;
use crate::explorer::{self, Explorer};
use crate::kit::prelude::*;
use crate::platform::dragdrop::{Answer, Under};
use crate::theme::{self, Tokens};
use crate::{i18n, state, t};
use glint_model::format::now_ms;
use glint_model::grid::{TileSize, zoom_tiles};
use glint_model::location::Location;
use glint_model::num::saturating_u32;
use glint_model::paths::into_text;
use glint_model::store::ViewMode;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::hash::{Hash, Hasher};
use std::pin::Pin;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Padding at both ends, leading divider, and minimum drag gap between left tools and right view controls, in rems.
const TOP_PAD: f32 = 1.75;
/// A press that closed a menu is the press of the button that opened it if it comes this soon after.
const SAME_PRESS: Duration = Duration::from_millis(300);

/// What the window should do for the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandBarEvent {
    /// A menu row chose something a dialog or another part does: hand it to the window's `MenuEvent` handler
    /// (`Workspace::menu_command`), which already knows every one the bar sends: the Tools menu's dialogs
    /// (`XRay`, `Timeline`, `History`, `Cleanup`, `Share`,
    /// `Defender`), the New menu's kinds (`NewTextDocument`,
    /// `NewOfKind`), `Compare`, `EmptyRecycleBin` and `InstallTool` (a project needs a tool Glint can fetch).
    Menu(MenuEvent),
    /// Folder sizes: measure every folder here (`stop` false), or stop measuring (`stop` true, when the bar said
    /// it was running). The window tells the bar when it starts and ends with
    /// [`CommandBar::set_folder_sizes_running`].
    FolderSizes {
        /// Stop what is running.
        stop: bool,
    },
}

type Fut<T> = Pin<Box<dyn Future<Output = Result<T, CoreError>> + Send>>;

/// What the bar reads and starts that isn't the explorer: glint-core in the app, fakes in tests.
#[derive(Clone)]
pub struct Sources {
    /// Opens a terminal window in a folder.
    pub terminal: Rc<dyn Fn(Location) -> Fut<()>>,
}

impl Sources {
    /// glint-core.
    #[must_use]
    pub fn core() -> Sources {
        Sources {
            terminal: Rc::new(|folder| {
                Box::pin(async move {
                    glint_core::shell::open_terminal(folder.to_path_buf())
                        .await
                        .map_err(CoreError::failed)
                })
            }),
        }
    }

    /// No terminal opens (tests).
    #[cfg(test)]
    #[must_use]
    pub fn empty() -> Sources {
        Sources {
            terminal: Rc::new(|_| Box::pin(async { Ok(()) })),
        }
    }
}

/// What the bar's canvases saw the last time it was painted.
#[derive(Default)]
struct Measured {
    bar: Cell<f32>,
    left: Cell<f32>,
    right: Cell<f32>,
}

/// The top title-bar command bar for the active tab (tools on the start edge, View dropdown and view modes on the end).
pub struct CommandBar {
    explorer: Entity<Explorer>,
    sources: Sources,
    focus: FocusHandle,
    facts: Facts,
    /// The explorer, the settings or the map changed since `facts` was made.
    dirty: bool,
    folding: Folding,
    measured: Rc<Measured>,
    /// Where the buttons that open menus were painted, by name.
    anchors: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>,
    /// Folder sizes are being measured (the window says so).
    sizing: bool,
    /// The menu on screen, and which button opened it.
    menu: Option<(&'static str, OpenMenu)>,
    /// How many items the basket holds: its pill is in the bar only while this is more than none.
    basket: usize,
    /// The basket's drawer, opened under its pill.
    drawer: Entity<BasketDrawer>,
    /// What had the keyboard before the drawer took it.
    drawer_focus: Option<FocusHandle>,
    /// The button whose menu a press closed last, and when.
    dismissed: Option<(&'static str, Instant)>,
    /// Optional centered view placed in the middle of the top bar (between open drag spacers).
    center: Option<AnyView>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<CommandBarEvent> for CommandBar {}

impl CommandBar {
    /// The top title-bar command bar for the explorer's active tab, opening terminals through glint-core.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_sources(window, cx, Sources::core())
    }

    /// The same, reading from `sources` (tests give fakes).
    pub fn with_sources(window: &mut Window, cx: &mut Context<Self>, sources: Sources) -> Self {
        let explorer = explorer::explorer(cx);
        let mut subscriptions = vec![
            // Anything the explorer changes may change a button: the facts are made again on the next draw.
            cx.observe(&explorer, |this: &mut Self, _, cx| {
                this.dirty = true;
                cx.notify();
            }),
            // Show hidden items, the preview pane and the tile size are settings.
            cx.observe_global::<state::UiState>(|this: &mut Self, cx| {
                this.dirty = true;
                cx.notify();
            }),
        ];
        // The map's state (a tab shows it or not) lives in disk_usage.
        let usage = disk_usage::shared(cx);
        subscriptions.push(cx.observe(&usage, |this: &mut Self, _, cx| {
            this.dirty = true;
            cx.notify();
        }));
        let drawer = cx.new(BasketDrawer::new);
        subscriptions.push(cx.observe(&drawer, |_, _, cx| cx.notify()));
        subscriptions.push(cx.subscribe_in(&drawer, window, Self::on_drawer_event));
        CommandBar {
            explorer,
            sources,
            focus: cx.focus_handle(),
            facts: Facts::none(),
            dirty: true,
            folding: Folding::default(),
            measured: Rc::new(Measured::default()),
            anchors: Rc::new(RefCell::new(HashMap::new())),
            sizing: false,
            menu: None,
            basket: 0,
            drawer,
            drawer_focus: None,
            dismissed: None,
            center: None,
            _subscriptions: subscriptions,
        }
    }

    /// Places `view` in the horizontal center of the top bar between two open drag spacers.
    pub fn set_center(&mut self, view: AnyView, cx: &mut Context<Self>) {
        self.center = Some(view);
        cx.notify();
    }

    /// What the bar's buttons depend on, as of the last draw (tests).
    #[cfg(test)]
    #[must_use]
    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// How far the bar is folded now.
    #[cfg(test)]
    #[must_use]
    pub fn fold(&self) -> Fold {
        self.folding.fold()
    }

    /// Whether a menu of the bar is open.
    #[cfg(test)]
    #[must_use]
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    /// The menu on screen, for tests and screen-reader checks.
    #[cfg(test)]
    #[must_use]
    pub fn menu_view(&self) -> Option<&Entity<crate::components::menus::MenuView>> {
        self.menu.as_ref().map(|(_, open)| open.view())
    }

    /// What the last paint measured, in pixels: the width of the bar and of its content. Zeros until drawn once.
    #[cfg(test)]
    #[must_use]
    pub fn widths(&self, rem: f32) -> (f32, f32) {
        let m = &self.measured;
        let content = if m.left.get() > 0. && m.right.get() > 0. {
            m.left.get() + m.right.get() + rem * TOP_PAD
        } else {
            0.
        };
        (m.bar.get(), content)
    }

    /// Folder sizes are being measured (or stopped): the Tools menu says Stop while they are.
    pub fn set_folder_sizes_running(&mut self, running: bool, cx: &mut Context<Self>) {
        if self.sizing != running {
            self.sizing = running;
            cx.notify();
        }
    }

    /// Makes the facts again.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.dirty = false;
        let facts = {
            let explorer = self.explorer.read(cx);
            let mapped = explorer
                .active_tab()
                .is_some_and(|tab| tab.find.is_none() && disk_usage::shows(cx, tab.id));
            Facts::read(explorer, mapped, state::settings(cx))
        };
        self.basket = self.explorer.read(cx).basket().len();
        let here = facts.folder.in_folder && !facts.shows.find && !facts.access.read_only;
        self.drawer.update(cx, |drawer, cx| drawer.set_here(here, cx));
        self.facts = facts;
    }

    /// What the bar needs at `fold`: its groups are laid out and not drawn, so a frame with other buttons or words
    /// is drawn at the fold that fits them, and none is drawn only to find it.
    fn need(&self, fold: Fold, t: &Tokens, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let all = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        let groups = [self.left_group(fold, t, cx), self.top_right_group(fold, t, cx)];
        let wide = groups.map(|group| group.into_any_element().layout_as_root(all, window, cx).width);
        // Padding at both ends, leading divider, and a minimum open gap between left tools and right views.
        let own = window.rem_size() * (TOP_PAD + 0.5);
        let center = if self.center.is_some() {
            f32::from(crate::components::quick_search::INLINE_WIDTH) + 32.
        } else {
            0.
        };
        f32::from(wide[0] + wide[1] + own) + center
    }

    /// What the measurements depend on: the buttons there are and their words, the text size, the display's scale and the
    /// language. When it changes the bar measures again.
    fn signature(&self, window: &Window, cx: &App) -> u64 {
        let f = &self.facts;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (
            f.panes.dual,
            f.pair.is_some(),
            f.access.read_only,
            f.access.closed,
            f.access.bin,
            f.whole_archive.is_some(),
            self.sizing,
            i18n::language(),
            saturating_u32(f32::from(window.rem_size()) * 10.),
            saturating_u32(window.scale_factor() * 100.),
        )
            .hash(&mut hasher);
        // What else comes and goes with the place.
        (
            f.folder.in_folder,
            f.shows.find,
            f.folder.has_folders,
            f.folder.can_flat || f.shows.flat,
            f.view == ViewMode::Grid && !f.shows.mapped,
            f.shows.mapped,
            f.panes.dual && f.panes.other,
            f.can_view(),
        )
            .hash(&mut hasher);
        (self.basket, self.drawer.read(cx).size_words(), self.center.is_some()).hash(&mut hasher);
        hasher.finish()
    }

    /// Runs a workspace action as its key would. A button doesn't take the keyboard when pressed, so with
    /// nothing focused the action would start at the window's root and miss the workspace's handlers: the bar
    /// takes the keyboard first then.
    pub fn dispatch(&self, action: Box<dyn Action>, window: &mut Window, cx: &mut App) {
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        window.dispatch_action(action, cx);
    }

    /// List, grid or columns for the active tab: a map it showed goes first.
    fn choose_view(&self, view: ViewMode, cx: &mut App) {
        let explorer = self.explorer.clone();
        let tab = explorer.read(cx).active_tab_id();
        disk_usage::set(cx, tab, false);
        explorer.update(cx, |e, cx| e.set_view(view, None, cx));
    }

    /// A tile size for the active tab, shown as a grid.
    fn choose_tiles(&self, size: TileSize, cx: &mut App) {
        self.explorer.update(cx, |e, cx| e.set_tile_size(size, None, cx));
        self.choose_view(ViewMode::Grid, cx);
    }

    /// Highlight the differences between the two panes, or stop (the explorer computes the comparison).
    fn toggle_compare_panes(&self, cx: &mut App) {
        self.explorer.update(cx, Explorer::toggle_compare_panes);
    }

    /// Restore from the Recycle Bin: the selection goes back where each item was deleted from.
    fn restore(&self, cx: &mut App) {
        let entries = facts::selected_entries(self.explorer.read(cx));
        self.explorer
            .update(cx, |_, cx| Explorer::restore_recycled(&entries, cx).detach());
    }

    /// Does what a row of the bar's own menus asked.
    fn pick(&mut self, pick: &Pick, window: &mut Window, cx: &mut Context<Self>) {
        let action = |action: Box<dyn Action>, this: &Self, window: &mut Window, cx: &mut Context<Self>| {
            this.dispatch(action, window, cx);
        };
        match *pick {
            Pick::Hidden => action(Box::new(actions::ToggleHidden), self, window, cx),
            Pick::Preview => action(Box::new(actions::TogglePreview), self, window, cx),
            Pick::Flat => action(Box::new(actions::FlatView), self, window, cx),
            Pick::Dual => action(Box::new(actions::DualPane), self, window, cx),
            Pick::ComparePanes => self.toggle_compare_panes(cx),
            Pick::View(view) => self.choose_view(view, cx),
            Pick::Tiles(size) => self.choose_tiles(size, cx),
            Pick::Larger => {
                let size = zoom_tiles(self.facts.tile_size.as_str(), 1);
                self.choose_tiles(size, cx);
            }
            Pick::Smaller => {
                let size = zoom_tiles(self.facts.tile_size.as_str(), -1);
                self.choose_tiles(size, cx);
            }
            Pick::Palette => action(Box::new(actions::CommandPalette), self, window, cx),
            Pick::DiskUsage => action(Box::new(actions::DiskUsage), self, window, cx),
            Pick::FolderSizes => {
                let stop = self.sizing;
                cx.emit(CommandBarEvent::FolderSizes { stop });
            }
        }
    }

    /// A terminal window in the folder shown ("Open in Terminal"), telling the person if it can't.
    fn open_terminal(&self, folder: Location, window: &mut Window, cx: &mut Context<Self>) {
        let opening = (self.sources.terminal)(folder);
        crate::notices::report(t!("Couldn't open a terminal"), opening, window, cx);
    }

    /// Shows `nodes` over the button `by`, taking the keyboard.
    fn open_menu(
        &mut self,
        by: &'static str,
        nodes: Vec<Node>,
        label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pressed = cx.background_executor().now();
        self.open_menu_at(by, nodes, label, pressed, window, cx);
    }

    /// [`Self::open_menu`] for a press at `pressed`: the moment the person pressed, not the moment the menu can open
    /// (the basket prunes first), so that a slow one doesn't turn the same press into a new one.
    fn open_menu_at(
        &mut self,
        by: &'static str,
        nodes: Vec<Node>,
        label: SharedString,
        pressed: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The press that closed this button's menu is this click's own: it closes the menu, not opens it again.
        if self
            .dismissed
            .take()
            .is_some_and(|(button, at)| button == by && pressed.saturating_duration_since(at) < SAME_PRESS)
        {
            return;
        }
        let nodes = visible_items(nodes);
        if nodes.is_empty() {
            return;
        }
        self.close_menu(cx);
        let anchor = self.anchors.borrow().get(by).copied();
        let rtl = i18n::is_rtl();
        let end_side = by == "view";
        let opens = if end_side { Opens::DownToStart } else { Opens::Down };
        let at = match anchor {
            Some(bounds) => {
                let x = match (end_side, rtl) {
                    (false, false) | (true, true) => bounds.left(),
                    (false, true) | (true, false) => bounds.right(),
                };
                point(x, bounds.bottom() + px(6.))
            }
            None => point(px(8.), px(52.)),
        };
        let open = OpenMenu::open(nodes, label, at, opens, window, cx, Self::on_menu_view);
        self.menu = Some((by, open));
        cx.notify();
    }

    /// Closes the menu without choosing anything.
    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn on_menu_view(&mut self, event: MenuViewEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((by, _)) = self.menu.take() else { return };
        cx.notify();
        match event {
            MenuViewEvent::Chose(run) => self.run_chosen(run, window, cx),
            MenuViewEvent::Dismissed => {
                // A press on the button that opened it closed the menu: that button's click is the same press.
                let on_its_button = self
                    .anchors
                    .borrow()
                    .get(by)
                    .is_some_and(|bounds| bounds.contains(&window.mouse_position()));
                self.dismissed = on_its_button.then(|| (by, cx.background_executor().now()));
            }
        }
    }

    /// Does what a chosen row says.
    fn run_chosen(&mut self, run: Run, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pick) = run.picked::<Pick>() {
            return self.pick(pick, window, cx);
        }
        match run {
            Run::Command(command) => self.dispatch(command.action(), window, cx),
            Run::Do(MenuTask::OpenTerminal(folder)) => self.open_terminal(folder, window, cx),
            Run::Ask(event) => cx.emit(CommandBarEvent::Menu(event)),
            Run::Do(_) | Run::Pick(_) | Run::Nothing => {}
        }
    }

    fn show_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kinds = self.explorer.update(cx, Explorer::new_kinds);
        let folder = self
            .explorer
            .read(cx)
            .active_tab()
            // Quick folders are kept as text.
            .map(|tab| tab.location.text().into_owned())
            .unwrap_or_default();
        let quick = quick::folder_rows(&state::settings(cx).quick_folders, &folder, now_ms());
        self.open_menu("new", menus::new_menu(&kinds, quick), t!("New"), window, cx);
    }

    fn show_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = facts::selected_entries(self.explorer.read(cx));
        let nodes = menus::tools_menu(&self.facts, &selected, self.folding.fold(), self.sizing);
        self.open_menu("tools", nodes, t!("Tools"), window, cx);
    }

    /// Opens the basket's drawer over its pill, or closes it (Alt+B, the pill). With nothing in the basket it says
    /// so instead.
    pub fn toggle_basket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.drawer.read(cx).is_open() {
            self.drawer.update(cx, |drawer, cx| drawer.close(window, cx));
            return;
        }
        if self.explorer.read(cx).basket().is_empty() {
            window.push_notification(
                Notification::info(t!("Ctrl+Shift+B puts the selection in it, from any folder."))
                    .title(t!("The basket is empty")),
                cx,
            );
            return;
        }
        self.close_menu(cx);
        self.drawer_focus = window.focused(cx);
        self.drawer.update(cx, |drawer, cx| drawer.open(window, cx));
        cx.notify();
    }

    /// The drawer closed, or chose a job.
    fn on_drawer_event(
        &mut self,
        _: &Entity<BasketDrawer>,
        event: &BasketDrawerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BasketDrawerEvent::Menu(menu) => cx.emit(CommandBarEvent::Menu(menu.clone())),
            BasketDrawerEvent::Closed => {
                if let Some(focus) = self.drawer_focus.take() {
                    focus.focus(window, cx);
                }
                cx.notify();
            }
            BasketDrawerEvent::Dismissed => {
                self.drawer_focus = None;
                cx.notify();
            }
        }
    }

    /// The basket's menu: what can be done with what it holds, and what it holds. What was moved or deleted since
    /// it was filled is dropped first, so the menu says what is true.
    fn show_basket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pressed = cx.background_executor().now();
        let pruning = self.explorer.update(cx, Explorer::prune_basket);
        cx.spawn_in(window, async move |this, cx| {
            pruning.await;
            this.update_in(cx, |this, window, cx| {
                let items = this.explorer.read(cx).basket().to_vec();
                let nodes = menus::basket_menu(&items, &this.facts);
                this.open_menu_at("basket", nodes, t!("Basket"), pressed, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn show_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let nodes = menus::view_menu(&self.facts, self.folding.fold());
        self.open_menu("view", nodes, t!("View"), window, cx);
    }

    fn show_edits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fold = self.folding.fold();
        let nodes = menus::edits_menu(&self.facts, fold);
        self.open_menu("edits", nodes, menus::edits_name(fold), window, cx);
    }
}

/// A ghost button in the bar's colors: muted until hovered, tinted with the accent while it is pressed.
fn ghost(cx: &App, t: &Tokens, id: impl Into<ElementId>, pressed: bool, labelled: bool) -> Button {
    let clear = hsla(0., 0., 0., 0.);
    Button::new(id).custom(
        ButtonCustomVariant::new(cx)
            .color(if pressed { t.primary.opacity(0.15) } else { clear })
            .foreground(if pressed {
                t.primary
            } else if labelled {
                t.foreground
            } else {
                t.muted_foreground
            })
            .hover(if pressed { t.primary.opacity(0.2) } else { t.accent })
            .active(if pressed { t.primary.opacity(0.25) } else { t.accent }),
    )
}

/// An icon button: its tooltip is its name. `pressed` makes it a toggle.
fn tool(cx: &App, t: &Tokens, id: &'static str, icon: IconName, name: SharedString, pressed: Option<bool>) -> Button {
    let button = ghost(cx, t, id, pressed == Some(true), false)
        .icon(icon)
        .accessibility_label(name.clone())
        .tooltip(name);
    match pressed {
        Some(on) => button.toggled(on),
        None => button,
    }
}

/// What a [`word`] button shows and does.
struct Word {
    id: &'static str,
    icon: IconName,
    label: SharedString,
    /// The word is drawn (the bar has the room); it stays the button's accessible name either way.
    shown: bool,
    tip: SharedString,
    /// `Some` for a toggle, whether it is on.
    pressed: Option<bool>,
}

/// A button with a word beside its icon; the word goes when the bar folds, and stays its accessible name.
fn word(cx: &App, t: &Tokens, spec: Word) -> Button {
    let Word {
        id,
        icon,
        label,
        shown,
        tip,
        pressed,
    } = spec;
    let button = ghost(cx, t, id, pressed == Some(true), true)
        .icon(icon)
        .accessibility_label(label.clone())
        .tooltip(tip);
    let button = if shown { button.label(label) } else { button };
    match pressed {
        Some(on) => button.toggled(on),
        None => button,
    }
}

/// A button that opens a menu. With its word it is a [`word`] with the kit's arrow at its end. Folded to its
/// picture, the kit would size it as a square and cut the arrow off: the picture and a small arrow are its
/// content instead, and the button is as wide as the two.
fn menu_word(
    cx: &App,
    t: &Tokens,
    id: &'static str,
    picture: IconName,
    label: SharedString,
    shown: bool,
    tip: SharedString,
) -> Button {
    if shown {
        return word(
            cx,
            t,
            Word {
                id,
                icon: picture,
                label,
                shown: true,
                tip,
                pressed: None,
            },
        )
        .dropdown_caret(true);
    }
    ghost(cx, t, id, false, true)
        .accessibility_label(label)
        .tooltip(tip)
        .child(
            row_start()
                .items_center()
                .gap(space(0.5))
                .child(icon(picture).size_4())
                .child(icon(IconName::ChevronDown).size_3().opacity(0.6)),
        )
}

/// The little arrow beside a button that opens a menu.
fn arrow(cx: &App, t: &Tokens, id: &'static str, name: SharedString) -> Button {
    ghost(cx, t, id, false, false)
        .icon(IconName::ChevronDown)
        .xsmall()
        .accessibility_label(name.clone())
        .tooltip(name)
}

/// `el` fading in over a short moment when it first arrives (a button that comes with the selection or the place);
/// it stays as it is while it is there, and is plain with reduce motion. `key` makes a fresh fade when it changes.
fn fade(name: &'static str, key: usize, el: Div, cx: &App) -> AnyElement {
    if cx.reduce_motion() {
        return el.into_any_element();
    }
    el.with_animation(
        (name, key),
        Animation::new(theme::motion::FAST).with_easing(theme::motion::glide),
        Styled::opacity,
    )
    .into_any_element()
}

fn divider(t: &Tokens) -> Div {
    div().mx(space(1.)).h(space(5.)).w(px(1.)).flex_none().bg(t.border)
}

/// Where a button that opens a menu is, for the menu to open under it. The probe needs its insets: without them it is
/// laid out after the button, just below it.
fn anchor_probe(anchors: &Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>, name: &'static str) -> impl IntoElement {
    let anchors = anchors.clone();
    canvas(
        move |bounds, _, _| {
            anchors.borrow_mut().insert(name, bounds);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Records the width of a group (or of the whole bar) while painting, and asks for another frame after this
/// one when it changed. Not `cx.notify` here: GPUI drops a redraw asked for during a draw.
fn width_probe(cell: &Rc<Measured>, which: Width, id: EntityId) -> impl IntoElement {
    let measured = cell.clone();
    canvas(
        move |bounds, window, _| {
            let width = f32::from(bounds.size.width);
            let seen = match which {
                Width::Bar => &measured.bar,
                Width::Left => &measured.left,
                Width::Right => &measured.right,
            };
            if (seen.replace(width) - width).abs() > 0.5 {
                window.on_next_frame(move |_, cx| cx.notify(id));
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Width {
    Bar,
    Left,
    Right,
}

impl Render for CommandBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _span = crate::perf::span("command bar");
        if self.dirty {
            self.refresh(cx);
        }
        let t = theme::tokens(cx).clone();
        let bar_w = self.measured.bar.get();
        let signature = self.signature(window, cx);
        let mut folding = std::mem::take(&mut self.folding);
        let fold = folding.settle(signature, bar_w, |fold| self.need(fold, &t, window, cx));
        self.folding = folding;

        let left = self.left_group(fold, &t, cx);
        let right = self.top_right_group(fold, &t, cx);
        let id = cx.entity_id();
        let menu = self.menu_popup();
        let drawer = self.drawer_popup(cx);

        let left_cluster = row_start()
            .id("top-bar-tools")
            .occlude()
            .flex_none()
            .items_center()
            .child(divider(&t))
            .child(left)
            // Files dragged onto the top tools section go into the basket (nothing moves or copies).
            .on_drag_move(cx.listener(|_, event: &DragMoveEvent<ExternalPaths>, _, cx| {
                if event.bounds.contains(&event.event.position) {
                    crate::drops::answer(
                        cx,
                        Answer::Accept(Under {
                            name: String::new(),
                            copy: t!("Add to the basket").to_string(),
                            moves: t!("Add to the basket").to_string(),
                            always_move: false,
                        }),
                    );
                }
            }))
            .on_drop(cx.listener(|this, drop: &ExternalPaths, _, cx| {
                // The basket holds its items as text.
                let paths = drop.paths().iter().map(into_text).collect();
                this.explorer.update(cx, |e, cx| e.add_to_basket(paths, cx));
            }));

        let right_cluster = row_start()
            .id("top-bar-view")
            .occlude()
            .flex_none()
            .items_center()
            .child(right);

        let center = self.center.clone();
        row_start()
            .id("top-command-bar")
            .role(Role::Toolbar)
            .aria_label(t!("Commands"))
            .test_support()
            .key_context("CommandBar")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .items_center()
            .px(space(1.))
            .when(bar_w <= 0., Styled::invisible)
            .child(left_cluster)
            .when_some(center, |bar, view| {
                bar.child(
                    div()
                        .id("top-bar-center")
                        .occlude()
                        .flex_shrink(1.)
                        .min_w_0()
                        .ms(2.)
                        .flex()
                        .items_center()
                        .child(view),
                )
            })
            // Open drag spacer between left tools + Find field and right view controls.
            .child(div().flex_1().min_w(space(2.)))
            .child(right_cluster)
            .child(width_probe(&self.measured, Width::Bar, id))
            .children(menu)
            .children(drawer)
    }
}
