//! The "Layout" tab: each display of a layout drawn to scale with its grid.
//!
//! * Drag across empty cells to pick a zone, then choose the apps that go there. Zones may
//!   overlap: ⌥/Alt + drag (or "Draw a new zone") draws one over the others.
//! * Drag a rule by its body to move it (also onto another display), or by an edge or a
//!   corner to resize it. The change is applied when the mouse is released. The selected
//!   rule is drawn on top and is grabbed first; clicking again where rules overlap selects
//!   the next one below.
//! * The dynamic zone can be resized by its edges; it is moved with "Mark as dynamic zone",
//!   because it often fills a whole display and its body must stay free for new zones.
//! * Each display has a title bar: drag it to put the display where it is on the desk
//!   (stored in the layout's `arrangement`), and click its "Primary" button to make it the
//!   layout's primary display (focus mode brings windows to it).

use std::time::{Duration, Instant};

use eframe::egui;
use venecita_core::config::{Layout, Placement};
use venecita_core::display::{resolve_displays, unused_displays};
use venecita_core::grid::{GridSize, Zone};

use super::desk;
use super::displays;
use super::rule_color;
use super::theme::{self, Icons, Kind};
use crate::icons::IconKind;
use crate::intl::I18n;
use crate::settings::model::{zone_from_drag, zone_moved, zone_resized, Edges, SettingsModel};

/// Aspect ratio used for a display that isn't connected right now.
const FALLBACK_SIZE: (f64, f64) = (1600.0, 1000.0);
/// Share of the page's height the displays take; the rest is for the selected zone.
const DISPLAYS_SHARE: f32 = 0.45;
/// Limits of a drawn display's height, in points.
const DISPLAY_HEIGHT: std::ops::RangeInclusive<f32> = 110.0..=420.0;
/// How close to an edge, in points, the pointer must be (inside or outside the zone) to
/// resize instead of move.
const EDGE_GRAB: f32 = 6.0;
/// Height of a display's title bar (its name, grid and primary star), in points.
const TITLE_BAR: f32 = 20.0;
/// Space left between displays drawn side by side, in points.
const DISPLAY_GAP: f32 = 8.0;
/// How close, in points on screen, a dragged display's edge snaps to another one's.
const DISPLAY_SNAP: f32 = 14.0;

/// Something on a display that can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Rule(usize),
    Dynamic,
}

/// A rule or the dynamic zone being moved or resized with the mouse.
#[derive(Debug, Clone)]
struct ItemDrag {
    target: Target,
    start: Placement,
    /// Cell of the zone the pointer held, relative to its top-left cell (moves).
    grab: (u8, u8),
    /// Edges held (resizes); none for a move.
    edges: Edges,
    /// Where the item would go if released now.
    preview: Placement,
}

/// A display being moved on the desk by its title bar.
#[derive(Debug, Clone)]
struct DisplayDrag {
    /// Index in the layout's `displays`.
    index: usize,
    /// The desk when the drag started (points).
    rects: Vec<venecita_core::Rect>,
    /// Their bounds and the scale, kept for the whole drag so the drawing doesn't shift.
    bounds: venecita_core::Rect,
    scale: f64,
    /// How far the pointer moved, in screen points.
    moved: egui::Vec2,
    /// Where the display would go if released now (points).
    preview: venecita_core::Rect,
}

/// Where a display was drawn, so a drag can continue onto another display.
#[derive(Debug, Clone)]
struct Canvas {
    id: String,
    rect: egui::Rect,
    grid: GridSize,
}

impl Canvas {
    fn cell_size(&self) -> egui::Vec2 {
        egui::vec2(
            self.rect.width() / f32::from(self.grid.cols.max(1)),
            self.rect.height() / f32::from(self.grid.rows.max(1)),
        )
    }

    /// The cell under `pos`, clamped to the grid.
    fn cell_at(&self, pos: egui::Pos2) -> (u8, u8) {
        let cell = self.cell_size();
        let col = ((pos.x - self.rect.min.x) / cell.x)
            .floor()
            .clamp(0.0, f32::from(self.grid.cols - 1));
        let row = ((pos.y - self.rect.min.y) / cell.y)
            .floor()
            .clamp(0.0, f32::from(self.grid.rows - 1));
        (col as u8, row as u8)
    }

    /// The on-screen rectangle of a zone.
    fn zone_rect(&self, z: Zone) -> egui::Rect {
        let cell = self.cell_size();
        egui::Rect::from_min_size(
            self.rect.min + egui::vec2(f32::from(z.col) * cell.x, f32::from(z.row) * cell.y),
            egui::vec2(f32::from(z.w) * cell.x, f32::from(z.h) * cell.y),
        )
        .shrink(1.5)
    }
}

/// The edges of `rect` near `pos`: within `EDGE_GRAB` outside the zone, or inside it
/// (empty if `pos` is inside, away from the edges, or too far outside).
fn edges_near(rect: egui::Rect, pos: egui::Pos2) -> Edges {
    if !rect.expand(EDGE_GRAB).contains(pos) {
        return Edges::default();
    }
    // Inside, small zones keep a grabbable body in the middle.
    let ix = EDGE_GRAB.min(rect.width() / 4.0);
    let iy = EDGE_GRAB.min(rect.height() / 4.0);
    let near = |p: f32, edge: f32, inward: f32, inner: f32| {
        let d = (p - edge) * inward; // > 0 inside the zone
        d <= inner && d >= -EDGE_GRAB
    };
    Edges {
        left: near(pos.x, rect.min.x, 1.0, ix),
        right: near(pos.x, rect.max.x, -1.0, ix),
        top: near(pos.y, rect.min.y, 1.0, iy),
        bottom: near(pos.y, rect.max.y, -1.0, iy),
    }
}

/// Which rule a press at `pos` grabs. `zones` are the rules in drawing order (the last one
/// on top) and `selected` is drawn above all of them. Edges win over bodies, so a zone's
/// edge stays grabbable where it lies over another zone; among equals the one on top wins.
fn pick(
    zones: &[(usize, egui::Rect)],
    selected: Option<usize>,
    pos: egui::Pos2,
) -> Option<(usize, Edges)> {
    let top_first: Vec<&(usize, egui::Rect)> = zones
        .iter()
        .filter(|(i, _)| Some(*i) == selected)
        .chain(zones.iter().rev().filter(|(i, _)| Some(*i) != selected))
        .collect();
    top_first
        .iter()
        .map(|(i, r)| (*i, edges_near(*r, pos)))
        .find(|(_, e)| e.any())
        .or_else(|| {
            top_first
                .iter()
                .find(|(_, r)| r.contains(pos))
                .map(|(i, _)| (*i, Edges::default()))
        })
}

/// The rule a click selects among the ones under it (`under`, top first): the next one
/// after the selected rule, so clicking again goes down through overlapping zones.
fn next_under(under: &[usize], selected: Option<usize>) -> Option<usize> {
    let at = selected.and_then(|s| under.iter().position(|&i| i == s));
    match at {
        Some(p) => under.get((p + 1) % under.len()).copied(),
        None => under.first().copied(),
    }
}

fn resize_cursor(edges: Edges) -> egui::CursorIcon {
    use egui::CursorIcon::*;
    match (edges.left || edges.right, edges.top || edges.bottom) {
        (true, false) => ResizeHorizontal,
        (false, true) => ResizeVertical,
        _ if (edges.left && edges.top) || (edges.right && edges.bottom) => ResizeNwSe,
        _ => ResizeNeSw,
    }
}

#[derive(Default)]
pub(super) struct State {
    profile: usize,
    layout: usize,
    selection: Option<Placement>,
    /// Display id and cell where the current drag started.
    drag_from: Option<(String, (u8, u8))>,
    /// The rule being edited, if the selection came from one.
    editing_rule: Option<usize>,
    /// Comma-separated app ids for the selection.
    apps: String,
    /// App id being typed to add to the selection.
    new_app: String,
    /// The editor already switched to the layout in use (once, when it opened).
    opened_in_use: bool,
    /// What the last "copy rules to…" did.
    notice: Option<String>,
    running: Vec<(String, String)>,
    running_refreshed: Option<Instant>,
    error: Option<String>,
    /// A rule or the dynamic zone being dragged.
    item_drag: Option<ItemDrag>,
    /// A display being moved on the desk.
    display_drag: Option<DisplayDrag>,
    /// "Draw a new zone": the next drag draws a zone even over existing ones.
    draw_new: bool,
    /// Displays drawn in the previous frame (a drag can end on any of them).
    canvases: Vec<Canvas>,
    /// Displays drawn in this frame.
    canvases_next: Vec<Canvas>,
}

pub(super) fn show(
    ui: &mut egui::Ui,
    model: &mut SettingsModel,
    i18n: &I18n,
    state: &mut State,
    displays: &displays::State,
    icons: &mut Icons,
) {
    theme::page_title(ui, i18n.get("layout-editor-title"));
    let config = model.config().clone();
    if config.profiles.is_empty() {
        ui.label(egui::RichText::new(i18n.get("no-profiles")).color(theme::subtle(ui)));
        return;
    }

    // The layout Venecita uses with the displays connected now (as automatic detection
    // would choose it). The editor opens on it, and says when another one is edited.
    let in_use = layout_in_use(&config, displays.connected());
    if !state.opened_in_use && !displays.connected().is_empty() {
        state.opened_in_use = true;
        if let Some(r) = in_use {
            state.profile = r.profile;
            state.layout = r.layout;
        }
    }
    refresh_running(state);

    // --- Profile / layout pickers ---
    let before = (state.profile, state.layout);
    state.profile = state.profile.min(config.profiles.len() - 1);
    let mut copy_rules_to = None;
    theme::card(ui, None, |ui| {
        ui.horizontal(|ui| {
            ui.label(i18n.get("select-profile"));
            egui::ComboBox::from_id_salt("profile")
                .selected_text(&config.profiles[state.profile].name)
                .show_ui(ui, |ui| {
                    for (i, p) in config.profiles.iter().enumerate() {
                        ui.selectable_value(&mut state.profile, i, &p.name);
                    }
                });
            let layouts = &config.profiles[state.profile].layouts;
            if layouts.is_empty() {
                return;
            }
            state.layout = state.layout.min(layouts.len() - 1);
            ui.add_space(12.0);
            ui.label(i18n.get("select-layout"));
            egui::ComboBox::from_id_salt("layout")
                .selected_text(&layouts[state.layout].name)
                .show_ui(ui, |ui| {
                    for (i, l) in layouts.iter().enumerate() {
                        ui.selectable_value(&mut state.layout, i, &l.name);
                    }
                });
            if in_use.is_some_and(|r| (r.profile, r.layout) == (state.profile, state.layout)) {
                ui.add_space(8.0);
                ui.colored_label(
                    egui::Color32::from_rgb(52, 199, 89),
                    format!("● {}", i18n.get("layout-in-use")),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Copy this layout's rules into another one (e.g. lid open → lid closed).
                ui.menu_button(i18n.get("copy-rules-to"), |ui| {
                    for (pi, profile) in config.profiles.iter().enumerate() {
                        for (li, layout) in profile.layouts.iter().enumerate() {
                            if (pi, li) == (state.profile, state.layout) {
                                continue;
                            }
                            let label = format!("{} – {}", profile.name, layout.name);
                            if ui.button(label).clicked() {
                                copy_rules_to = Some((pi, li));
                                ui.close_menu();
                            }
                        }
                    }
                });
            });
        });
        // Rules only apply in the layout in use: say so when editing another one.
        match in_use {
            Some(r) if (r.profile, r.layout) != (state.profile, state.layout) => {
                let name = format!(
                    "{} – {}",
                    config.profiles[r.profile].name,
                    config.profiles[r.profile].layouts[r.layout].name
                );
                let mut args = fluent::FluentArgs::new();
                args.set("layout", name);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        i18n.get_args("layout-not-in-use", &args),
                    );
                    if theme::button(ui, Kind::Secondary, None, i18n.get("go-to-in-use")).clicked()
                    {
                        state.profile = r.profile;
                        state.layout = r.layout;
                    }
                });
            }
            None if !displays.connected().is_empty() => {
                ui.colored_label(ui.visuals().warn_fg_color, i18n.get("no-layout-fits"));
                let missing = missing_displays(
                    &config,
                    displays.connected(),
                    config.profiles[state.profile]
                        .layouts
                        .get(state.layout)
                        .map(|l| l.displays.as_slice())
                        .unwrap_or_default(),
                );
                if !missing.is_empty() {
                    let mut args = fluent::FluentArgs::new();
                    args.set("displays", missing.join(", "));
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        i18n.get_args("layout-missing-displays", &args),
                    );
                }
            }
            _ => {}
        }
        // Connected displays this layout leaves out: their windows only get the dynamic
        // zone. Offer to add them (creating a definition when none matches).
        if let Some(edited) = config.profiles[state.profile].layouts.get(state.layout) {
            let connected = displays.connected();
            let resolved = resolve_displays(&config.displays, connected);
            for info in unused_displays(&resolved, &edited.displays, connected) {
                let mut args = fluent::FluentArgs::new();
                args.set("display", info.name.clone());
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        i18n.get_args("display-not-in-layout", &args),
                    );
                    if theme::button(ui, Kind::Secondary, None, i18n.get("add-to-layout")).clicked()
                    {
                        state.notice = Some(
                            match model.add_connected_display_to_layout(
                                state.profile,
                                state.layout,
                                info,
                                connected,
                            ) {
                                Ok(id) => {
                                    let mut args = fluent::FluentArgs::new();
                                    args.set("display", id);
                                    i18n.get_args("display-added-to-layout", &args)
                                }
                                Err(e) => e,
                            },
                        );
                    }
                });
            }
        }
    });
    if let Some(target) = copy_rules_to {
        let target_name = config.profiles[target.0].layouts[target.1].name.clone();
        state.notice = Some(
            match model.copy_rules_to((state.profile, state.layout), target) {
                Ok(copied) => {
                    let mut args = fluent::FluentArgs::new();
                    args.set("added", copied.added);
                    args.set("updated", copied.updated);
                    args.set("skipped", copied.skipped);
                    args.set("layout", target_name);
                    let mut text = i18n.get_args("rules-copied", &args);
                    if copied.skipped > 0 {
                        text.push(' ');
                        text.push_str(&i18n.get_args("rules-skipped", &args));
                    }
                    if copied.dynamic_zone {
                        text.push(' ');
                        text.push_str(&i18n.get("dynamic-zone-copied"));
                    }
                    text
                }
                Err(e) => e,
            },
        );
    }
    if let Some(notice) = state.notice.clone() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(egui::Color32::from_rgb(52, 199, 89), notice);
            if ui.small_button("×").clicked() {
                state.notice = None;
            }
        });
    }

    if (state.profile, state.layout) != before {
        clear_selection(state);
    }
    let Some(layout) = config.profiles[state.profile]
        .layouts
        .get(state.layout)
        .cloned()
    else {
        ui.label(egui::RichText::new(i18n.get("no-layouts")).color(theme::subtle(ui)));
        return;
    };
    if state.editing_rule.is_some_and(|i| i >= layout.rules.len()) {
        clear_selection(state);
    }

    // --- The displays, to scale and where they are on the desk ---
    let resolved = resolve_displays(&config.displays, displays.connected());
    let frame_of = |id: &str| {
        resolved
            .iter()
            .find(|r| r.def_id == id)
            .and_then(|r| displays.connected().iter().find(|d| d.handle == r.handle))
            .map(|d| d.frame)
    };
    let sizes: Vec<(f64, f64)> = layout
        .displays
        .iter()
        .map(|id| frame_of(id).map_or(FALLBACK_SIZE, |f| (f.w, f.h)))
        .collect();
    let system: Vec<Option<(f64, f64)>> = layout
        .displays
        .iter()
        .map(|id| frame_of(id).map(|f| (f.x, f.y)))
        .collect();
    let rects = desk::arrange(&layout.displays, &sizes, &layout.arrangement, &system);
    if state
        .display_drag
        .as_ref()
        .is_some_and(|d| d.rects.len() != rects.len())
    {
        state.display_drag = None;
    }
    // The displays get a share of the window's height, so the whole page fits in it.
    let max_display_height = ((ui.available_height() - 40.0) * DISPLAYS_SHARE)
        .clamp(*DISPLAY_HEIGHT.start(), *DISPLAY_HEIGHT.end());
    let mut commit = None;
    let mut arrangement = None;
    let mut primary = None;
    theme::card(ui, None, |ui| {
        // First run: Venecita waits (paused) until the first zone has its apps.
        if !config.has_rules() {
            ui.colored_label(ui.visuals().warn_fg_color, i18n.get("setup-pending"));
        }
        ui.add(
            egui::Label::new(
                egui::RichText::new(i18n.get("drag-hint"))
                    .small()
                    .color(theme::subtle(ui)),
            )
            .wrap(),
        );
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (kind, label) = if state.draw_new {
                    (Kind::Primary, i18n.get("draw-new-zone-active"))
                } else {
                    (Kind::Secondary, i18n.get("draw-new-zone"))
                };
                if theme::button(ui, kind, None, label)
                    .on_hover_text(i18n.get("draw-new-zone-hint"))
                    .clicked()
                {
                    state.draw_new = !state.draw_new;
                }
                if !layout.arrangement.is_empty()
                    && theme::button(ui, Kind::Secondary, None, i18n.get("reset-arrangement"))
                        .on_hover_text(i18n.get("reset-arrangement-hint"))
                        .clicked()
                {
                    arrangement = Some(Default::default());
                }
            });
        });
        if state.draw_new && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.draw_new = false;
        }
        state.canvases = std::mem::take(&mut state.canvases_next);

        // Scale the desk to the card; while a display is dragged, keep the drawing still.
        let (bounds, scale) = match &state.display_drag {
            Some(d) => (d.bounds, d.scale),
            None => {
                let bounds = desk::bounds(&rects);
                let tallest = sizes.iter().map(|s| s.1).fold(1.0, f64::max);
                // Displays on top of each other get a little more height.
                let max_h = f64::from(max_display_height) * (bounds.h / tallest).clamp(1.0, 1.6);
                let scale = (f64::from(ui.available_width()) / bounds.w.max(1.0))
                    .min(max_h / bounds.h.max(1.0));
                (bounds, scale)
            }
        };
        let (area, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), (bounds.h * scale) as f32),
            egui::Sense::hover(),
        );
        let to_screen = |r: &venecita_core::Rect| {
            egui::Rect::from_min_size(
                area.min
                    + egui::vec2(
                        ((r.x - bounds.x) * scale) as f32,
                        ((r.y - bounds.y) * scale) as f32,
                    ),
                egui::vec2((r.w * scale) as f32, (r.h * scale) as f32),
            )
            .shrink(DISPLAY_GAP / 2.0)
        };
        let shown: Vec<venecita_core::Rect> = match &state.display_drag {
            Some(d) => {
                let mut r = d.rects.clone();
                r[d.index] = d.preview;
                r
            }
            None => rects.clone(),
        };
        // The dragged display is drawn last, over the others.
        let dragged = state.display_drag.as_ref().map(|d| d.index);
        let mut order: Vec<usize> = (0..layout.displays.len()).collect();
        order.sort_by_key(|i| Some(*i) == dragged);
        for i in order {
            let id = &layout.displays[i];
            let grid = config.grid_for(id);
            let screen = to_screen(&shown[i]);
            let is_primary = layout.primary.as_deref() == Some(id.as_str());
            let bar = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), TITLE_BAR));
            // The "Primary" button, at the right end of the title bar.
            let button_text = i18n.get("primary-display");
            let text_width = ui
                .painter()
                .layout_no_wrap(
                    button_text.clone(),
                    egui::FontId::proportional(10.5),
                    egui::Color32::WHITE,
                )
                .size()
                .x;
            let button = egui::Rect::from_min_max(
                egui::pos2(bar.max.x - text_width - 16.0, bar.min.y + 3.0),
                egui::pos2(bar.max.x - 3.0, bar.max.y - 3.0),
            );
            let bar_response =
                ui.interact(bar, ui.id().with(("display-bar", id)), egui::Sense::drag());
            let button_response = ui.interact(
                button,
                ui.id().with(("display-primary", id)),
                egui::Sense::click(),
            );
            title_bar(
                ui,
                bar,
                button,
                &format!("{id}  ·  {}×{}", grid.cols, grid.rows),
                &button_text,
                is_primary,
                button_response.hovered(),
            );
            let hint = if is_primary {
                i18n.get("primary-display-on")
            } else {
                i18n.get("primary-display-off")
            };
            if button_response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(hint)
                .clicked()
            {
                primary = Some((!is_primary).then(|| id.clone()));
            }

            // Moving the display by its title bar.
            if bar_response.hovered() && state.display_drag.is_none() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if bar_response.drag_started() {
                state.display_drag = Some(DisplayDrag {
                    index: i,
                    rects: rects.clone(),
                    bounds,
                    scale,
                    moved: egui::Vec2::ZERO,
                    preview: rects[i],
                });
            }
            let mut overlapping = false;
            if let Some(drag) = state.display_drag.as_mut().filter(|d| d.index == i) {
                let others: Vec<venecita_core::Rect> = drag
                    .rects
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, r)| *r)
                    .collect();
                if bar_response.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    drag.moved += bar_response.drag_delta();
                    let start = drag.rects[i];
                    let moved = venecita_core::Rect::new(
                        start.x + f64::from(drag.moved.x) / drag.scale,
                        start.y + f64::from(drag.moved.y) / drag.scale,
                        start.w,
                        start.h,
                    );
                    drag.preview = desk::snap(moved, &others, f64::from(DISPLAY_SNAP) / drag.scale);
                }
                overlapping = desk::overlaps_any(&drag.preview, &others);
                if bar_response.drag_stopped() {
                    // Displays can't cover each other: such a drop is undone.
                    if !overlapping && drag.preview != drag.rects[i] {
                        let mut placed = drag.rects.clone();
                        placed[i] = drag.preview;
                        arrangement = Some(desk::offsets(&layout.displays, &placed));
                    }
                    state.display_drag = None;
                }
            }

            let canvas_rect = egui::Rect::from_min_max(
                egui::pos2(screen.min.x, bar.max.y + 2.0),
                egui::pos2(screen.max.x, screen.max.y.max(bar.max.y + 12.0)),
            );
            let canvas = Canvas {
                id: id.clone(),
                // Replaced by the real rectangle once allocated.
                rect: egui::Rect::NOTHING,
                grid,
            };
            let label = i18n.get("dynamic-zone");
            if let Some(c) = display_canvas(ui, state, &layout, canvas, canvas_rect, &label, icons)
            {
                commit = Some(c);
            }
            if overlapping {
                ui.painter().rect_stroke(
                    screen,
                    4.0,
                    egui::Stroke::new(2.0_f32, ui.visuals().error_fg_color),
                );
            }
        }
    });
    if let Some(arrangement) = arrangement {
        if let Err(e) = model.set_display_arrangement(state.profile, state.layout, &arrangement) {
            state.notice = Some(e);
        }
    }
    if let Some(primary) = primary {
        if let Err(e) = model.set_primary_display(state.profile, state.layout, primary.as_deref()) {
            state.notice = Some(e);
        }
    }

    // A drag that ended: apply it to the configuration.
    if let Some((target, placement)) = commit {
        let (p, l) = (state.profile, state.layout);
        state.error = match target {
            Target::Rule(i) => {
                let apps = layout.rules[i].apps.clone();
                let result = model.set_rule(p, l, i, &apps, &placement);
                if result.is_ok() {
                    select_rule(state, i, placement, &apps);
                }
                result.err()
            }
            Target::Dynamic => {
                state.selection = Some(placement.clone());
                state.editing_rule = None;
                model.set_dynamic_zone(p, l, Some(&placement)).err()
            }
        };
    }

    // --- The selection and the rules, in the space that is left ---
    // Only this part scrolls, and only if the window is too small for it.
    egui::ScrollArea::vertical()
        .id_salt("zone")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            match state.selection.clone() {
                Some(selection) => {
                    selection_card(ui, model, i18n, state, &layout, &selection, icons)
                }
                None => {
                    theme::card(ui, Some(&i18n.get("zone-title")), |ui| {
                        ui.label(
                            egui::RichText::new(i18n.get("no-selection")).color(theme::subtle(ui)),
                        );
                    });
                }
            }
            rules_list(ui, i18n, state, &layout, icons);
        });
}

/// The selected zone: its apps, right below them the actions, then the apps to add.
fn selection_card(
    ui: &mut egui::Ui,
    model: &mut SettingsModel,
    i18n: &I18n,
    state: &mut State,
    layout: &Layout,
    selection: &Placement,
    icons: &mut Icons,
) {
    let caption = format!(
        "{} · {} · col {} · {} {} · {}×{}",
        i18n.get("zone-title"),
        selection.display,
        selection.col,
        i18n.get("grid-rows").to_lowercase(),
        selection.row,
        selection.w,
        selection.h
    );
    theme::card(ui, Some(&caption), |ui| {
        apps_panel(ui, model, i18n, state, layout, selection, icons);
        if let Some(e) = &state.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    });
}

/// The apps of the selected zone (removable chips), the actions, a field to add an app
/// and the running apps to pick from.
#[allow(clippy::too_many_arguments)]
fn apps_panel(
    ui: &mut egui::Ui,
    model: &mut SettingsModel,
    i18n: &I18n,
    state: &mut State,
    layout: &Layout,
    selection: &Placement,
    icons: &mut Icons,
) {
    // Say plainly whether "Apply" creates a rule or changes one.
    let mode = match state.editing_rule {
        Some(r) => {
            let names = layout
                .rules
                .get(r)
                .map(|rule| display_names(state, &rule.apps))
                .unwrap_or_default();
            let mut args = fluent::FluentArgs::new();
            args.set("apps", names.join(", "));
            i18n.get_args("editing-rule", &args)
        }
        None => i18n.get("creating-rule"),
    };
    ui.add(egui::Label::new(egui::RichText::new(mode).small().color(theme::subtle(ui))).wrap());
    ui.label(egui::RichText::new(i18n.get("zone-apps")).strong());

    let mut apps = parse_apps(&state.apps);
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let mut remove = None;
        for (i, app) in apps.iter().enumerate() {
            let name = app_name(state, app);
            if theme::app_chip(ui, icons, app, &name, true).1 {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            apps.remove(i);
            changed = true;
        }
    });
    if changed {
        state.apps = apps.join(", ");
        changed = false;
    }

    // The actions, right below the zone's apps; the row wraps in a narrow window.
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        actions(ui, model, i18n, state, layout, selection, icons);
    });
    theme::divider(ui);

    ui.horizontal(|ui| {
        let field = (ui.available_width() - 110.0).max(120.0);
        let edit = ui.add(
            egui::TextEdit::singleline(&mut state.new_app)
                .hint_text(i18n.get("type-app"))
                .desired_width(field),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if theme::button(ui, Kind::Secondary, None, i18n.get("add")).clicked() || enter {
            let app = state.new_app.trim().to_string();
            if !app.is_empty() && !apps.contains(&app) {
                apps.push(app);
                changed = true;
            }
            state.new_app.clear();
        }
    });

    refresh_running(state);
    if !state.running.is_empty() {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(i18n.get("running-apps"))
                .small()
                .color(theme::subtle(ui)),
        );
        ui.horizontal_wrapped(|ui| {
            for (id, name) in state.running.clone() {
                if apps.contains(&id) {
                    continue;
                }
                let label = if name.is_empty() { id.clone() } else { name };
                if theme::app_chip(ui, icons, &id, &label, false)
                    .0
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    apps.push(id);
                    changed = true;
                }
            }
        });
    }
    if changed {
        state.apps = apps.join(", ");
    }
}

/// The action buttons, in a row.
fn actions(
    ui: &mut egui::Ui,
    model: &mut SettingsModel,
    i18n: &I18n,
    state: &mut State,
    layout: &Layout,
    selection: &Placement,
    icons: &mut Icons,
) {
    let (p, l) = (state.profile, state.layout);
    let apps = parse_apps(&state.apps);
    let button = |ui: &mut egui::Ui, kind, icon: Option<&egui::TextureHandle>, text: String| {
        theme::button(ui, kind, icon, text)
    };
    let arrange = icons.tile(ui.ctx(), IconKind::Arrange);
    if button(ui, Kind::Primary, Some(&arrange), i18n.get("apply-rule")).clicked() {
        let result = match state.editing_rule {
            Some(r) => model.set_rule(p, l, r, &apps, selection),
            None => model
                .add_rule(p, l, &apps, selection)
                .map(|r| state.editing_rule = Some(r)),
        };
        state.error = result.err();
    }
    if state.editing_rule.is_some()
        && button(ui, Kind::Secondary, None, i18n.get("new-rule")).clicked()
    {
        start_new_rule(state);
    }
    let display = icons.tile(ui.ctx(), IconKind::Display);
    if button(
        ui,
        Kind::Secondary,
        Some(&display),
        i18n.get("mark-dynamic"),
    )
    .clicked()
    {
        state.error = model.set_dynamic_zone(p, l, Some(selection)).err();
    }
    if layout.dynamic_zone.is_some()
        && button(ui, Kind::Secondary, None, i18n.get("clear-dynamic")).clicked()
    {
        state.error = model.set_dynamic_zone(p, l, None).err();
    }
    if let Some(r) = state.editing_rule {
        ui.add_space(12.0);
        if button(ui, Kind::Danger, None, i18n.get("delete")).clicked() {
            state.error = model.delete_rule(p, l, r).err();
            clear_selection(state);
        }
    }
}

/// The names of a rule's apps without repeats: `["com.microsoft.VSCode", "code.exe",
/// "code"]` is just "Code" (its aliases for other systems read the same).
fn display_names(state: &State, apps: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for app in apps {
        let name = app_name(state, app);
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    names
}

/// The layout automatic detection picks for the connected displays.
fn layout_in_use(
    config: &venecita_core::Config,
    connected: &[venecita_core::display::DisplayInfo],
) -> Option<venecita_core::profile::LayoutRef> {
    let resolved = resolve_displays(&config.displays, connected);
    let ids: std::collections::HashSet<&str> = resolved.iter().map(|r| r.def_id.as_str()).collect();
    venecita_core::profile::select_layout(&config.profiles, &ids, None, None)
}

/// The display ids of a layout that no connected display resolves to: the reason the
/// layout doesn't fit.
fn missing_displays(
    config: &venecita_core::Config,
    connected: &[venecita_core::display::DisplayInfo],
    layout_displays: &[String],
) -> Vec<String> {
    let resolved = resolve_displays(&config.displays, connected);
    layout_displays
        .iter()
        .filter(|id| !resolved.iter().any(|r| &r.def_id == *id))
        .cloned()
        .collect()
}

/// Whether one of the apps named by a rule has a window open now.
fn rule_app_open(state: &State, apps: &[String]) -> bool {
    state.running.iter().any(|(id, name)| {
        let app = venecita_core::rules::AppIdentity::new(id.clone(), name.clone());
        venecita_core::rules::any_app_matches(apps, &app)
    })
}

/// A readable name for an app id: the running app's name if known.
fn app_name(state: &State, app: &str) -> String {
    state
        .running
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(app))
        .map(|(_, name)| name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| short_app(app))
}

/// Draws one display with its grid, rules, dynamic zone and selection, and handles the
/// clicks and drags on it. Returns a move or resize to apply when a drag ends here.
/// A display's title bar: its name and grid, and the "Primary" button (filled when the
/// display is the layout's primary one).
fn title_bar(
    ui: &egui::Ui,
    bar: egui::Rect,
    button: egui::Rect,
    text: &str,
    button_text: &str,
    primary: bool,
    button_hovered: bool,
) {
    let visuals = ui.visuals();
    let painter = ui.painter_at(bar);
    let accent = visuals.selection.bg_fill;
    let fill = if primary {
        accent.gamma_multiply(0.45)
    } else {
        visuals.widgets.inactive.weak_bg_fill
    };
    painter.rect_filled(bar, 4.0, fill);
    painter.text(
        egui::pos2(bar.min.x + 6.0, bar.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(11.0),
        visuals.text_color(),
    );
    let (button_fill, stroke, text_color) = if primary {
        (accent, egui::Stroke::NONE, egui::Color32::WHITE)
    } else if button_hovered {
        (
            visuals.widgets.hovered.weak_bg_fill,
            egui::Stroke::new(1.0_f32, accent),
            visuals.text_color(),
        )
    } else {
        (
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(1.0_f32, visuals.weak_text_color()),
            visuals.weak_text_color(),
        )
    };
    painter.rect(button, 7.0, button_fill, stroke);
    painter.text(
        button.center(),
        egui::Align2::CENTER_CENTER,
        button_text,
        egui::FontId::proportional(10.5),
        text_color,
    );
}

fn display_canvas(
    ui: &mut egui::Ui,
    state: &mut State,
    layout: &Layout,
    canvas: Canvas,
    rect: egui::Rect,
    dynamic_label: &str,
    icons: &mut Icons,
) -> Option<(Target, Placement)> {
    let response = ui.interact(
        rect,
        ui.id().with(("display-canvas", &canvas.id)),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    let canvas = Canvas {
        rect: response.rect,
        ..canvas
    };
    let id = canvas.id.as_str();
    let grid = canvas.grid;
    let rect = canvas.rect;
    let cell = canvas.cell_size();

    // Where each item is drawn: the drag preview replaces the dragged item.
    let dragging = state.item_drag.as_ref().map(|d| d.target);
    let preview = state.item_drag.as_ref().map(|d| d.preview.clone());
    let placement_of = |target: Target, saved: &Placement| -> Placement {
        match (dragging, &preview) {
            (Some(t), Some(p)) if t == target => p.clone(),
            _ => saved.clone(),
        }
    };

    let visuals = ui.visuals();
    painter.rect_filled(rect, 4.0, visuals.extreme_bg_color);
    let line = egui::Stroke::new(1.0_f32, visuals.weak_text_color().gamma_multiply(0.35));
    for c in 1..grid.cols {
        let x = rect.min.x + f32::from(c) * cell.x;
        painter.line_segment([egui::pos2(x, rect.min.y), egui::pos2(x, rect.max.y)], line);
    }
    for r in 1..grid.rows {
        let y = rect.min.y + f32::from(r) * cell.y;
        painter.line_segment([egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)], line);
    }
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0_f32, visuals.weak_text_color()),
    );

    let dynamic = layout
        .dynamic_zone
        .as_ref()
        .map(|d| placement_of(Target::Dynamic, d))
        .filter(|d| d.display == id);
    if let Some(dz) = &dynamic {
        // Diagonal hatching, so the dynamic zone reads differently from rules.
        let r = canvas.zone_rect(dz.zone());
        let color = visuals.text_color().gamma_multiply(0.6);
        let hatch = painter.with_clip_rect(r);
        let step = 10.0;
        let mut x = r.min.x - r.height();
        while x < r.max.x {
            hatch.line_segment(
                [egui::pos2(x, r.max.y), egui::pos2(x + r.height(), r.min.y)],
                egui::Stroke::new(1.0_f32, color.gamma_multiply(0.35)),
            );
            x += step;
        }
        let width: f32 = if dragging == Some(Target::Dynamic) {
            2.5
        } else {
            1.5
        };
        painter.rect_stroke(r, 3.0, egui::Stroke::new(width, color));
        // A label on a solid background, readable over the hatching.
        let galley = painter.layout_no_wrap(
            dynamic_label.to_string(),
            egui::FontId::proportional(12.0),
            visuals.text_color(),
        );
        let label = egui::Align2::CENTER_CENTER.anchor_size(r.center(), galley.size());
        painter.rect_filled(label.expand(3.0), 3.0, visuals.extreme_bg_color);
        painter.galley(label.min, galley, visuals.text_color());
    }

    let rules: Vec<(usize, Placement)> = layout
        .rules
        .iter()
        .enumerate()
        .map(|(i, r)| (i, placement_of(Target::Rule(i), &r.zone)))
        .filter(|(_, z)| z.display == id)
        .collect();
    // The selected (or dragged) rule is drawn last, on top of the ones it overlaps.
    let selected = match dragging {
        Some(Target::Rule(i)) => Some(i),
        _ => state.editing_rule,
    };
    let mut drawn: Vec<&(usize, Placement)> = rules.iter().collect();
    drawn.sort_by_key(|(i, _)| Some(*i) == selected);
    for (i, zone) in drawn {
        let r = canvas.zone_rect(zone.zone());
        let color = rule_color(*i);
        let dragged = dragging == Some(Target::Rule(*i));
        painter.rect_filled(
            r,
            3.0,
            color.gamma_multiply(if dragged { 0.8 } else { 0.55 }),
        );
        painter.rect_stroke(
            r,
            3.0,
            egui::Stroke::new(if dragged { 2.5_f32 } else { 1.0_f32 }, color),
        );
        let first = layout.rules[*i].apps.first().cloned().unwrap_or_default();
        let label = short_app(&first);
        // The app's icon above its name, when the zone is big enough for both.
        let icon = (r.height() > 52.0 && r.width() > 44.0)
            .then(|| icons.app(ui.ctx(), &first))
            .flatten();
        match icon {
            Some(tex) => {
                let side = (r.height() * 0.4).min(r.width() * 0.5).min(40.0);
                let icon_rect = egui::Rect::from_center_size(
                    r.center() - egui::vec2(0.0, 9.0),
                    egui::vec2(side, side),
                );
                painter.image(
                    tex.id(),
                    icon_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                painter.text(
                    egui::pos2(r.center().x, icon_rect.bottom() + 9.0),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(12.0),
                    egui::Color32::WHITE,
                );
            }
            None => {
                painter.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(12.0),
                    egui::Color32::WHITE,
                );
            }
        }
    }

    if state.item_drag.is_none() {
        if let Some(sel) = state.selection.as_ref().filter(|s| s.display == id) {
            painter.rect_stroke(
                canvas.zone_rect(sel.zone()),
                3.0,
                egui::Stroke::new(2.5_f32, visuals.selection.stroke.color),
            );
        }
    }

    // What is under the pointer: a rule (see `pick`), else the dynamic zone's edges.
    let rects: Vec<(usize, egui::Rect)> = rules
        .iter()
        .map(|(i, z)| (*i, canvas.zone_rect(z.zone())))
        .collect();
    let hit = |pos: egui::Pos2| -> Option<(Target, Placement, Edges)> {
        if let Some((i, edges)) = pick(&rects, selected, pos) {
            let zone = rules.iter().find(|(j, _)| *j == i)?.1.clone();
            return Some((Target::Rule(i), zone, edges));
        }
        let dz = dynamic.as_ref()?;
        let edges = edges_near(canvas.zone_rect(dz.zone()), pos);
        edges.any().then(|| (Target::Dynamic, dz.clone(), edges))
    };
    // ⌥/Alt or "Draw a new zone": drawing goes over the zones already there.
    let draw_new = state.draw_new || ui.input(|i| i.modifiers.alt);

    // Cursor feedback.
    if draw_new && state.item_drag.is_none() && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    } else if state.item_drag.is_none() && response.hovered() {
        if let Some((_, _, edges)) = response.hover_pos().and_then(hit) {
            ui.ctx().set_cursor_icon(if edges.any() {
                resize_cursor(edges)
            } else {
                egui::CursorIcon::Grab
            });
        }
    }

    let mut commit = None;
    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            match if draw_new { None } else { hit(pos) } {
                Some((target, zone, edges)) => {
                    match target {
                        Target::Rule(i) => {
                            select_rule(state, i, zone.clone(), &layout.rules[i].apps);
                        }
                        Target::Dynamic => {
                            state.editing_rule = None;
                            state.apps.clear();
                            state.selection = Some(zone.clone());
                        }
                    }
                    let (col, row) = canvas.cell_at(pos);
                    let z = zone.zone();
                    state.item_drag = Some(ItemDrag {
                        target,
                        grab: (col.saturating_sub(z.col), row.saturating_sub(z.row)),
                        edges,
                        start: zone.clone(),
                        preview: zone,
                    });
                }
                // Drawing on free cells always starts a new rule, even if a rule was
                // selected before (otherwise "Apply" would move that rule instead).
                None => {
                    start_new_rule(state);
                    state.drag_from = Some((id.to_string(), canvas.cell_at(pos)));
                }
            }
        }
    }
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(drag) = state.item_drag.as_mut() {
                ui.ctx().set_cursor_icon(if drag.edges.any() {
                    resize_cursor(drag.edges)
                } else {
                    egui::CursorIcon::Grabbing
                });
                drag.preview = drag_preview(drag, pos, &canvas, &state.canvases);
            } else if let Some((from_id, from)) = &state.drag_from {
                if from_id == id {
                    state.selection = Some(Placement::new(
                        id,
                        zone_from_drag(*from, canvas.cell_at(pos)),
                    ));
                }
            }
        }
    }
    if response.drag_stopped() {
        if state.drag_from.is_some() {
            state.draw_new = false;
        }
        state.drag_from = None;
        if let Some(drag) = state.item_drag.take() {
            if drag.preview != drag.start {
                commit = Some((drag.target, drag.preview));
            }
        }
    }
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let (col, row) = canvas.cell_at(pos);
            let inside = |z: Zone| {
                (z.col..z.col + z.w).contains(&col) && (z.row..z.row + z.h).contains(&row)
            };
            // Rules under the click, top first by index; clicking again selects the next one
            // down, so every overlapping rule can be reached.
            let under: Vec<usize> = rules
                .iter()
                .rev()
                .filter(|(_, z)| inside(z.zone()))
                .map(|(i, _)| *i)
                .collect();
            let chosen = if draw_new {
                None
            } else {
                next_under(&under, state.editing_rule)
            };
            match chosen.and_then(|i| rules.iter().find(|(j, _)| *j == i)) {
                Some((i, z)) => select_rule(state, *i, z.clone(), &layout.rules[*i].apps),
                None => {
                    state.draw_new = false;
                    start_new_rule(state);
                    state.selection = Some(Placement::new(id, Zone::new(col, row, 1, 1)));
                }
            }
        }
    }

    state.canvases_next.push(canvas);
    commit
}

/// Where a dragged item would go with the pointer at `pos`. Moves can land on any display
/// drawn in the last frame (keeping the zone's proportion if its grid differs); resizes
/// stay on the item's own display.
fn drag_preview(drag: &ItemDrag, pos: egui::Pos2, own: &Canvas, all: &[Canvas]) -> Placement {
    let start = drag.start.zone();
    if drag.edges.any() {
        let zone = zone_resized(start, drag.edges, own.cell_at(pos));
        return Placement::new(&drag.start.display, zone);
    }
    let target = all.iter().find(|c| c.rect.contains(pos)).unwrap_or(own);
    let from_grid = all
        .iter()
        .find(|c| c.id == drag.start.display)
        .map_or(own.grid, |c| c.grid);
    let (zone, grab) = if target.id == drag.start.display {
        (start, drag.grab)
    } else {
        let z = start.rescaled(from_grid, target.grid);
        (z, (drag.grab.0.min(z.w - 1), drag.grab.1.min(z.h - 1)))
    };
    let moved = zone_moved(zone, grab, target.cell_at(pos), target.grid);
    Placement::new(&target.id, moved)
}

/// The rules of the layout as a clickable list (also handy when rules overlap).
fn rules_list(
    ui: &mut egui::Ui,
    i18n: &I18n,
    state: &mut State,
    layout: &Layout,
    icons: &mut Icons,
) {
    if layout.rules.is_empty() {
        return;
    }
    theme::card(ui, Some(&i18n.get("rules-title")), |ui| {
        for (i, rule) in layout.rules.iter().enumerate() {
            if i > 0 {
                theme::divider(ui);
            }
            let selected = state.editing_rule == Some(i);
            let row = ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(4.0, 34.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 2.0, rule_color(i));
                // One icon: the first alias the system knows.
                if let Some(tex) = rule.apps.iter().find_map(|app| icons.app(ui.ctx(), app)) {
                    ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::Vec2::splat(26.0)));
                }
                // Name on top (cut with "…" if needed), its zone underneath.
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if rule_app_open(state, &rule.apps) {
                            ui.colored_label(egui::Color32::from_rgb(52, 199, 89), "●")
                                .on_hover_text(i18n.get("rule-app-open"));
                        }
                        let text = egui::RichText::new(display_names(state, &rule.apps).join(", "));
                        let text = if selected { text.strong() } else { text };
                        ui.add(egui::Label::new(text).truncate());
                    });
                    let z = &rule.zone;
                    let zone = format!(
                        "{} · col {} · {} {} · {}×{}",
                        z.display,
                        z.col,
                        i18n.get("grid-rows").to_lowercase(),
                        z.row,
                        z.w,
                        z.h
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(zone).small().color(theme::subtle(ui)),
                        )
                        .truncate(),
                    );
                });
            });
            let response = row.response.interact(egui::Sense::click());
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                select_rule(state, i, rule.zone.clone(), &rule.apps);
            }
        }
    });
}

/// Forgets the selected rule so that "Apply" creates a new one.
fn start_new_rule(state: &mut State) {
    state.editing_rule = None;
    state.apps.clear();
    state.new_app.clear();
    state.error = None;
}

fn select_rule(state: &mut State, index: usize, zone: Placement, apps: &[String]) {
    state.editing_rule = Some(index);
    state.selection = Some(zone);
    state.apps = apps.join(", ");
    state.error = None;
}

fn clear_selection(state: &mut State) {
    state.selection = None;
    state.editing_rule = None;
    state.drag_from = None;
    state.item_drag = None;
    state.display_drag = None;
    state.apps.clear();
    state.error = None;
}

/// `com.microsoft.VSCode` → `VSCode`; `firefox.exe` → `firefox`.
fn short_app(app: &str) -> String {
    let app = app.strip_suffix(".exe").unwrap_or(app);
    app.rsplit('.').next().unwrap_or(app).to_string()
}

fn parse_apps(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// The applications running now, as (app id, name), refreshed every few seconds.
fn refresh_running(state: &mut State) {
    if state
        .running_refreshed
        .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
    {
        return;
    }
    state.running_refreshed = Some(Instant::now());
    state.running = crate::system::running_apps();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_a_new_rule_forgets_the_selected_one() {
        let mut state = State::default();
        select_rule(
            &mut state,
            2,
            Placement::new("lg43", Zone::new(0, 0, 4, 4)),
            &["com.microsoft.VSCode".to_string()],
        );
        assert_eq!(state.editing_rule, Some(2));
        start_new_rule(&mut state);
        assert_eq!(state.editing_rule, None);
        assert!(state.apps.is_empty(), "the new rule starts without apps");
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn edges_are_grabbable_on_both_sides() {
        let r = rect(100.0, 100.0, 200.0, 100.0);
        assert!(edges_near(r, egui::pos2(95.0, 150.0)).left, "just outside");
        assert!(edges_near(r, egui::pos2(105.0, 150.0)).left, "just inside");
        assert!(
            !edges_near(r, egui::pos2(90.0, 150.0)).any(),
            "too far outside"
        );
        assert!(!edges_near(r, egui::pos2(200.0, 150.0)).any(), "the body");
        let corner = edges_near(r, egui::pos2(302.0, 203.0));
        assert!(corner.right && corner.bottom);
    }

    #[test]
    fn the_selected_rule_is_grabbed_first() {
        // Two rules with the same zone: the one behind (0) is reachable once selected.
        let zones = [
            (0, rect(0.0, 0.0, 100.0, 100.0)),
            (1, rect(0.0, 0.0, 100.0, 100.0)),
        ];
        let body = egui::pos2(50.0, 50.0);
        let edge = egui::pos2(99.0, 50.0);
        assert_eq!(
            pick(&zones, None, body).map(|p| p.0),
            Some(1),
            "top one by default"
        );
        assert_eq!(pick(&zones, Some(0), body).map(|p| p.0), Some(0));
        let (i, edges) = pick(&zones, Some(0), edge).unwrap();
        assert_eq!(i, 0);
        assert!(edges.right, "and it can be resized");
    }

    #[test]
    fn an_edge_wins_over_the_body_of_another_zone() {
        // A small zone on top of a big one: the big one's right edge, inside the small one.
        let zones = [
            (0, rect(0.0, 0.0, 100.0, 100.0)),
            (1, rect(80.0, 20.0, 60.0, 60.0)),
        ];
        let (i, edges) = pick(&zones, None, egui::pos2(101.0, 50.0)).unwrap();
        assert_eq!(i, 0);
        assert!(edges.right);
        assert_eq!(
            pick(&zones, None, egui::pos2(120.0, 50.0)).map(|p| p.0),
            Some(1)
        );
    }

    #[test]
    fn clicking_again_goes_down_through_overlapping_rules() {
        let under = [2, 1, 0];
        assert_eq!(next_under(&under, None), Some(2));
        assert_eq!(next_under(&under, Some(2)), Some(1));
        assert_eq!(next_under(&under, Some(1)), Some(0));
        assert_eq!(next_under(&under, Some(0)), Some(2), "and around");
        assert_eq!(next_under(&under, Some(7)), Some(2), "a rule elsewhere");
        assert_eq!(next_under(&[], Some(1)), None);
    }

    #[test]
    fn short_names() {
        assert_eq!(short_app("com.microsoft.VSCode"), "VSCode");
        assert_eq!(short_app("firefox.exe"), "firefox");
        assert_eq!(short_app("code"), "code");
    }

    #[test]
    fn apps_split_on_commas_and_lines() {
        assert_eq!(
            parse_apps(" a, b\n c ,, "),
            vec!["a".to_string(), "b".into(), "c".into()]
        );
    }
}
