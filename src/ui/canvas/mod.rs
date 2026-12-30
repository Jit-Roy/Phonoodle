mod geometry;
mod menus;
mod navigation;
mod node_controls;
mod nodes;
mod overlays;
mod wire_picker;
mod wires;

use egui::{Rect, Sense, Ui};

pub use self::geometry::{screen_to_world, world_to_screen};
use self::menus::handle_box_select_and_context_menu;
use self::navigation::{handle_canvas_navigation, handle_pointer_press_selection};
use self::nodes::{NodePassCtx, draw_and_interact_node};
use self::overlays::{show_canvas_minimap, show_floating_canvas_actions, show_floating_canvas_bar};
use self::wire_picker::show_wire_drop_picker;
use self::wires::{draw_wires, handle_pending_wire_and_palette_drop};

use crate::ui::state::{PaletteDragPayload, PortSide, WorkflowTabState};
use crate::ui::theme::BG_CANVAS;

pub struct CanvasAction {
    pub copy_requested: bool,
    pub paste_requested: bool,
    pub save_requested: bool,
    pub refresh_requested: bool,
    pub toggle_engine_requested: bool,
    pub toggle_minimap_requested: bool,
    pub set_hand_mode: Option<bool>,
    pub minimap_rect: Rect,
}

impl Default for CanvasAction {
    fn default() -> Self {
        Self {
            copy_requested: false,
            paste_requested: false,
            save_requested: false,
            refresh_requested: false,
            toggle_engine_requested: false,
            toggle_minimap_requested: false,
            set_hand_mode: None,
            minimap_rect: Rect::NOTHING,
        }
    }
}

/// Renders the infinite pan/zoom node patchbay canvas, floating top-right action bar,
/// floating bottom-left minimap, floating bottom-right tool/zoom bar, and node/wire interactions.
pub fn show_patchbay_canvas(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    active_drag: &mut Option<PaletteDragPayload>,
    clipboard_has_data: bool,
    minimap_collapsed: bool,
    hand_pan_mode: bool,
) -> CanvasAction {
    let mut action = CanvasAction::default();
    let rect = ui.available_rect_before_wrap();
    tab.canvas_rect_size = rect.size();
    let canvas_resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    let prev_minimap_rect = ui.ctx().data(|d| {
        d.get_temp::<Rect>(ui.make_persistent_id("canvas_minimap_last_rect"))
            .unwrap_or(Rect::NOTHING)
    });
    let prev_zoom_bar_rect = ui.ctx().data(|d| {
        d.get_temp::<Rect>(ui.make_persistent_id("canvas_zoom_bar_last_rect"))
            .unwrap_or(Rect::NOTHING)
    });
    let prev_picker_rect = ui.ctx().data(|d| {
        d.get_temp::<Rect>(ui.make_persistent_id("canvas_wire_picker_last_rect"))
            .unwrap_or(Rect::NOTHING)
    });
    let picker_open = tab.wire_drop_picker.is_some();
    let pointer_in_overlay = picker_open
        || ui
            .input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()))
            .is_some_and(|p| {
                prev_minimap_rect.contains(p)
                    || prev_zoom_bar_rect.contains(p)
                    || prev_picker_rect.contains(p)
            });

    painter.rect_filled(rect, 0.0, BG_CANVAS);
    handle_canvas_navigation(ui, rect, &canvas_resp, tab, pointer_in_overlay, hand_pan_mode);

    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    handle_pointer_press_selection(
        ui,
        rect,
        pointer_pos,
        tab,
        pointer_in_overlay,
        hand_pan_mode,
    );
    draw_wires(&painter, rect, pointer_pos, tab, &canvas_resp, hand_pan_mode);

    let node_ids: Vec<u64> = tab.project.nodes.keys().copied().collect();
    let mut drop_port_hit: Option<(u64, PortSide, usize)> = None;
    let mut pass_ctx = NodePassCtx {
        hand_pan_mode: hand_pan_mode || picker_open,
        clipboard_has_data,
        action: &mut action,
    };
    for nid in &node_ids {
        if let Some(hit) =
            draw_and_interact_node(ui, &painter, rect, tab, *nid, pointer_pos, &mut pass_ctx)
        {
            drop_port_hit = Some(hit);
        }
    }

    handle_pending_wire_and_palette_drop(
        ui,
        &painter,
        rect,
        pointer_pos,
        tab,
        active_drag,
        drop_port_hit,
    );
    handle_box_select_and_context_menu(
        ui,
        &painter,
        rect,
        &canvas_resp,
        tab,
        clipboard_has_data,
        &mut action.copy_requested,
        &mut action.paste_requested,
    );
    show_floating_canvas_actions(ui, rect, tab, &mut action);
    show_canvas_minimap(ui, rect, tab, minimap_collapsed, &mut action);
    let zoom_bar_rect = show_floating_canvas_bar(ui, rect, tab, hand_pan_mode, &mut action);
    let picker_rect = show_wire_drop_picker(ui, rect, tab);
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            ui.make_persistent_id("canvas_minimap_last_rect"),
            action.minimap_rect,
        );
        d.insert_temp(
            ui.make_persistent_id("canvas_zoom_bar_last_rect"),
            zoom_bar_rect,
        );
        d.insert_temp(
            ui.make_persistent_id("canvas_wire_picker_last_rect"),
            picker_rect,
        );
    });
    action
}
