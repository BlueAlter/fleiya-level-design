//! Shared workspace layout and container adapters powered by `craft-ui-panels` and `craft-ui-widgets`.
//!
//! Provides a unified set of primitives for:
//! - Resizable two-pane workspaces via [`split_workspace`] (`SplitArea::pair`)
//! - Side and detail panels via [`workspace_panel`] (`sections::Panel`)
//! - Content tab strips via [`workspace_tab_strip`] (`tabs::TabStrip` + `Tab`)
//! - Framed groups and collapsible sections via [`workspace_group_box`], [`workspace_section_fixed`], and [`workspace_section_collapsible`]
//! - Aligned form fields via [`workspace_form_group`] and [`workspace_field`]
//! - Reorderable / selectable lists via [`workspace_list`] (`list::List` + `ListRow`)

use std::borrow::Cow;
use std::hash::Hash;

use craft_behavior::{Axis, DisplayOrder, EditEvent, ItemSource, Selection, SelectionChange};
use craft_ui_contract::contract::{
    Bind, BodyCx, CollectionEvent, LabelScheme, Props as _, ReorderRule, SelectMode,
    ShowCollection as _, ShowContainer as _, SizeLimits,
};
use craft_ui_contract::primitives::ContentPainterCx;
use craft_ui_contract::runtime::env::{in_room, Label};
use craft_ui_panels::docking::tree::FrameRules;
use craft_ui_panels::docking::{SplitArea, SplitFramesCx};
use craft_ui_panels::sections::{GroupBox, Panel, Section};
use craft_ui_widgets::form::{Field, FieldGroup};
use craft_ui_widgets::list::{List, ListRow, ThumbSize};
use craft_ui_widgets::tabs::{PanelTabLook, Tab, TabKind, TabStrip};
use egui::{vec2, Rect, Ui};

/// Pane keys inside a [`split_workspace`] two-column layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkspacePane {
    /// Resizable left sidebar pane.
    Left,
    /// Primary content pane taking remaining width.
    Main,
}

/// Configuration for a [`split_workspace`] horizontal two-pane split.
#[derive(Clone, Copy, Debug)]
pub struct SplitWorkspaceConfig {
    /// Initial width of the left pane in pixels before user resizing.
    pub default_left_width: f32,
    /// Minimum allowed width of the left pane in pixels.
    pub left_min_width: f32,
    /// Maximum allowed width of the left pane in pixels.
    pub left_max_width: f32,
    /// Minimum allowed width of the main content pane in pixels.
    pub main_min_width: f32,
}

impl Default for SplitWorkspaceConfig {
    fn default() -> Self {
        Self {
            default_left_width: 260.0,
            left_min_width: 200.0,
            left_max_width: 480.0,
            main_min_width: 320.0,
        }
    }
}

/// Result of rendering [`split_workspace`], reporting the computed rects of both panes.
#[derive(Clone, Copy, Debug)]
pub struct SplitWorkspaceRects {
    /// Screen-space rect assigned to the left pane.
    pub left_rect: Rect,
    /// Screen-space rect assigned to the main content pane.
    pub main_rect: Rect,
}

impl Default for SplitWorkspaceRects {
    fn default() -> Self {
        Self {
            left_rect: Rect::NOTHING,
            main_rect: Rect::NOTHING,
        }
    }
}

/// Renders a resizable two-pane workspace using `craft_ui_panels::docking::SplitArea::pair`.
///
/// The left pane width share is persisted in egui context memory keyed by `id_salt`
/// and updated cleanly on divider drags or keyboard adjustments.
pub fn split_workspace(
    ui: &mut Ui,
    id_salt: &str,
    config: SplitWorkspaceConfig,
    mut render_pane: impl FnMut(&mut Ui, WorkspacePane, Rect),
) -> SplitWorkspaceRects {
    let total_w = ui.available_width().max(1.0);
    let share_id = ui.scope_id().with(("craft_split_share", id_salt));
    let mut share = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(share_id))
        .unwrap_or_else(|| (config.default_left_width / total_w).clamp(0.12, 0.55));

    let limits = |pane: &WorkspacePane| match pane {
        WorkspacePane::Left => SizeLimits::new(
            vec2(config.left_min_width, 0.0),
            vec2(config.left_max_width, 100_000.0),
        ),
        WorkspacePane::Main => {
            SizeLimits::new(vec2(config.main_min_width, 0.0), vec2(100_000.0, 100_000.0))
        }
    };
    let rules = FrameRules::new(&limits);

    let mut rects = SplitWorkspaceRects::default();

    let shown = SplitArea::pair(
        id_salt.to_owned(),
        Axis::X,
        (WorkspacePane::Left, WorkspacePane::Main),
        share,
        rules,
    )
    .id_salt(id_salt)
    .show(ui, |ui, body| {
        for (pane, rect) in body.group_frames::<WorkspacePane>() {
            match pane {
                WorkspacePane::Left => rects.left_rect = rect,
                WorkspacePane::Main => rects.main_rect = rect,
            }
            in_room(ui, rect, |ui| {
                render_pane(ui, pane, rect);
            });
        }
    });

    if let Some(next_share) = shown.output.share().landed() {
        share = next_share.clamp(0.05, 0.90);
    }
    ui.ctx().data_mut(|d| d.insert_temp(share_id, share));

    rects
}

/// Boxed UI slot callback used for `craft-ui` panel footers and section controls.
pub type WorkspaceSlotFn<'a> = Box<dyn FnMut(&mut Ui, &mut BodyCx<'_>) + 'a>;

/// Boxed custom thumbnail painter used by [`WorkspaceListItem`].
pub type WorkspaceThumbFn<'a> = Box<dyn FnOnce(&ContentPainterCx, Rect) + 'a>;

/// Renders a `craft_ui_panels::sections::Panel` with optional title header and pinned footer.
pub fn workspace_panel<'a>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    titled: bool,
    framed: bool,
    footer: Option<WorkspaceSlotFn<'a>>,
    mut body: impl FnMut(&mut Ui, &mut BodyCx<'_>),
) {
    let mut panel = Panel::new(title.to_owned()).id_salt(id_salt);
    if titled {
        panel = panel.titled();
    }
    if framed {
        panel = panel.framed();
    }
    if let Some(mut footer_fn) = footer {
        panel = panel.footer(move |ui, cx| footer_fn(ui, cx));
    }
    panel.show(ui, |ui, cx| {
        body(ui, cx);
    });
}

struct TabLabels<'a, S: AsRef<str>>(&'a [S]);

impl<S: AsRef<str>> DisplayOrder<usize> for TabLabels<'_, S> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0.len()).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|label| Cow::Borrowed(label.as_ref()))
    }
}

impl<S: AsRef<str>> ItemSource<usize> for TabLabels<'_, S> {}

/// Renders a horizontal workspace tab bar using `craft_ui_widgets::tabs::TabStrip`.
///
/// Updates `*active_tab` when the user picks or navigates to a tab. Returns the
/// bounding rectangle of the tab strip.
pub fn workspace_tab_strip<S: AsRef<str>>(
    ui: &mut Ui,
    id_salt: &str,
    labels: &[S],
    active_tab: &mut usize,
) -> Rect {
    let source = TabLabels(labels);
    let current = (*active_tab).min(labels.len().saturating_sub(1));

    let out = TabStrip::new("Workspace tabs")
        .id_salt(id_salt)
        .kind(TabKind::Panel)
        .panel_look(PanelTabLook::Block)
        .shown(current)
        .show_items(ui, &source, &mut |key, _| {
            let label = labels
                .get(*key)
                .map(|s| s.as_ref().to_owned())
                .unwrap_or_default();
            Tab::new(label)
        });

    for event in &out.response.events {
        if let CollectionEvent::Selection {
            change: SelectionChange::Set(keys),
            ..
        } = event
        {
            if let Some(&key) = keys.last() {
                if key < labels.len() {
                    *active_tab = key;
                }
            }
        }
    }

    out.response.response.rect
}

/// Renders a framed card group using `craft_ui_panels::sections::GroupBox`.
pub fn workspace_group_box(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    mut body: impl FnMut(&mut Ui, &mut BodyCx<'_>),
) {
    GroupBox::new(title.to_owned(), None)
        .id_salt(id_salt)
        .show(ui, |ui, cx| {
            body(ui, cx);
        });
}

/// Renders a non-collapsible section header with optional trailing controls using `sections::Section`.
pub fn workspace_section_fixed<'a>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    controls: Option<WorkspaceSlotFn<'a>>,
    mut body: impl FnMut(&mut Ui, &mut BodyCx<'_>),
) {
    let mut section = Section::fixed(title.to_owned()).id_salt(id_salt);
    if let Some(mut ctrl) = controls {
        section = section.controls(move |ui, cx| ctrl(ui, cx));
    }
    section.show(ui, |ui, cx| {
        body(ui, cx);
    });
}

/// Renders a collapsible section with optional trailing header controls using `sections::Section`.
pub fn workspace_section_collapsible<'a>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    open: &mut bool,
    controls: Option<WorkspaceSlotFn<'a>>,
    mut body: impl FnMut(&mut Ui, &mut BodyCx<'_>),
) {
    let mut next_open = *open;
    let mut section = Section::new(title.to_owned())
        .id_salt(id_salt)
        .open(Bind::bound(&mut next_open));
    if let Some(mut ctrl) = controls {
        section = section.controls(move |ui, cx| ctrl(ui, cx));
    }
    section.show(ui, |ui, cx| {
        body(ui, cx);
    });
    *open = next_open;
}

/// Renders a form container whose [`workspace_field`] labels align cleanly in one column.
pub fn workspace_form_group(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    mut body: impl FnMut(&mut Ui),
) {
    FieldGroup::new(title.to_owned())
        .id_salt(id_salt)
        .labels(LabelScheme::Inspector)
        .show(ui, |ui, _| {
            body(ui);
        });
}

/// Renders one aligned label + control field inside a [`workspace_form_group`].
pub fn workspace_field(ui: &mut Ui, id_salt: &str, label: &str, mut control: impl FnMut(&mut Ui)) {
    Field::new(label.to_owned())
        .id_salt(id_salt)
        .show(ui, |ui, _| {
            control(ui);
        });
}

/// Descriptor for one item in [`workspace_list`].
pub struct WorkspaceListItem<'a, K> {
    /// Stable key identifying the item.
    pub key: K,
    /// Primary label displayed in the row.
    pub title: String,
    /// Optional detail subtitle or trailing count.
    pub trailing: Option<String>,
    /// Optional thumbnail painter for swatches or tile previews.
    pub thumb: Option<WorkspaceThumbFn<'a>>,
}

struct WorkspaceListOrder<K> {
    keys: Vec<K>,
    titles: Vec<String>,
}

impl<K: Clone + Eq + Hash> DisplayOrder<K> for WorkspaceListOrder<K> {
    fn len(&self) -> usize {
        self.keys.len()
    }

    fn key(&self, at: usize) -> K {
        self.keys[at].clone()
    }

    fn index_of(&self, key: &K) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.titles.get(at).map(|t| Cow::Borrowed(t.as_str()))
    }
}

impl<K: Clone + Eq + Hash> ItemSource<K> for WorkspaceListOrder<K> {}

/// Events emitted by [`workspace_list`].
#[derive(Clone, Debug)]
pub struct WorkspaceListEvents<K> {
    /// Newly selected key if selection changed this frame.
    pub selected: Option<K>,
    /// Completed drag-reorder `(from_key, to_index)` if the user dropped a row.
    pub reordered: Option<(K, usize)>,
    /// Context menu request `(key, screen_pos)` from kebab button or right-click.
    pub context_menu: Option<(K, egui::Pos2)>,
}

/// Renders a selectable, drag-reorderable list with optional thumbnails and kebab row menus
/// using `craft_ui_widgets::list::List` and `ListRow`.
pub fn workspace_list<'a, K>(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    empty_text: &str,
    items: Vec<WorkspaceListItem<'a, K>>,
    selected_key: Option<&K>,
    allow_reorder: bool,
) -> WorkspaceListEvents<K>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
{
    let source = WorkspaceListOrder {
        keys: items.iter().map(|i| i.key.clone()).collect(),
        titles: items.iter().map(|i| i.title.clone()).collect(),
    };
    let mut current_sel = selected_key
        .cloned()
        .map_or_else(Selection::default, Selection::single);
    let mut item_slots: Vec<Option<WorkspaceListItem<'a, K>>> =
        items.into_iter().map(Some).collect();

    let mut list = List::<K>::new(label.to_owned())
        .id_salt(id_salt)
        .header(false)
        .empty(empty_text.to_owned())
        .select(SelectMode::Single)
        .row_menu()
        .selection(Bind::bound(&mut current_sel));

    if allow_reorder {
        list = list.reorder(ReorderRule::new());
    }

    let out = list.show_items(ui, &source, &mut |key, icx| {
        let pos = source.index_of(key);
        let item_opt = pos.and_then(|idx| item_slots.get_mut(idx).and_then(Option::take));
        if let Some(item) = item_opt {
            let mut row = ListRow::new(Label::from(item.title)).state(icx.row.clone());
            if let Some(trailing) = item.trailing {
                row = row.trailing(trailing);
            }
            if let Some(paint) = item.thumb {
                row = row.thumb(ThumbSize::Small, paint);
            }
            row
        } else {
            ListRow::new("").state(icx.row.clone())
        }
    });

    let mut events = WorkspaceListEvents {
        selected: None,
        reordered: None,
        context_menu: None,
    };

    for ev in &out.events {
        match ev {
            CollectionEvent::Selection {
                change: SelectionChange::Set(keys),
                ..
            } => {
                if let Some(k) = keys.last() {
                    events.selected = Some(k.clone());
                }
            }
            CollectionEvent::Reorder(
                EditEvent::Commit { after: mv, .. } | EditEvent::Set { after: mv, .. },
            ) => {
                events.reordered = Some((mv.key.clone(), mv.to));
            }
            CollectionEvent::ContextMenu(req) => {
                events.context_menu = Some((req.key.clone(), req.at));
            }
            _ => {}
        }
    }

    events
}

/// Moves the element at `from` so its final index in `items` becomes `to`.
///
/// Matches `craft-ui` [`ReorderMove::to`](craft_ui_contract::contract::ReorderMove::to),
/// which counts positions after the moved element is removed.
/// Returns `false` if indices are out of range or `from == to`.
pub fn move_reordered_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= items.len() || to >= items.len() || from == to {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}
