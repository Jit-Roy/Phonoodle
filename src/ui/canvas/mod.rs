mod geometry;
mod menus;
mod navigation;
mod node_controls;
mod nodes;
mod overlays;
mod wire_picker;
mod wires;

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Ui, Vec2};

pub use self::geometry::{screen_to_world, world_to_screen};
use self::menus::handle_box_select_and_context_menu;
use self::navigation::{handle_canvas_navigation, handle_pointer_press_selection};
use self::nodes::{NodePassCtx, draw_and_interact_node};
use self::overlays::{show_canvas_minimap, show_floating_canvas_actions, show_floating_canvas_bar};
use self::wire_picker::show_wire_drop_picker;
use self::wires::{draw_wires, handle_pending_wire_and_palette_drop};

use crate::ui::icons::{UiIcon, ui_icon_image};
use crate::ui::state::{PaletteDragPayload, PortSide, WorkflowTabState};
use crate::ui::theme::BG_CANVAS;

pub struct CanvasViewConfig {
    pub clipboard_has_data: bool,
    pub minimap_collapsed: bool,
    pub hand_pan_mode: bool,
    pub terminal_overlay_height: f32,
}

pub struct CanvasAction {
    pub copy_requested: bool,
    pub paste_requested: bool,
    pub save_requested: bool,
    pub refresh_requested: bool,
    pub toggle_engine_requested: bool,
    pub toggle_minimap_requested: bool,
    pub set_hand_mode: Option<bool>,
    pub minimap_rect: Rect,
    pub canvas_rect: Rect,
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
            canvas_rect: Rect::NOTHING,
        }
    }
}

/// Renders the infinite pan/zoom node patchbay canvas, floating top-right action bar,
/// floating bottom-left minimap, floating bottom-right tool/zoom bar, and node/wire interactions.
pub fn show_patchbay_canvas(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    active_drag: &mut Option<PaletteDragPayload>,
    config: CanvasViewConfig,
) -> CanvasAction {
    let mut action = CanvasAction::default();
    let rect = ui.available_rect_before_wrap();
    action.canvas_rect = rect;
    tab.canvas_rect_size = rect.size();
    let canvas_resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    let overlay_inset = if config.terminal_overlay_height > 0.5 {
        config
            .terminal_overlay_height
            .clamp(120.0, rect.height().clamp(120.0, 560.0))
            .min((rect.height() - 100.0).max(0.0))
    } else {
        0.0
    };
    let hud_rect = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.max.y - overlay_inset));
    let term_overlay_rect = if overlay_inset > 0.5 {
        Rect::from_min_max(Pos2::new(rect.left(), hud_rect.bottom()), rect.right_bottom())
    } else {
        Rect::NOTHING
    };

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
                term_overlay_rect.contains(p)
                    || prev_minimap_rect.contains(p)
                    || prev_zoom_bar_rect.contains(p)
                    || prev_picker_rect.contains(p)
            });

    painter.rect_filled(rect, 0.0, BG_CANVAS);
    if tab.project.nodes.is_empty() && !picker_open && rect.width() >= 220.0 && rect.height() >= 120.0 {
        paint_empty_canvas_hint(ui, &painter, rect);
    }
    handle_canvas_navigation(
        ui,
        rect,
        &canvas_resp,
        tab,
        pointer_in_overlay,
        config.hand_pan_mode,
    );

    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    let interactive_pointer = pointer_pos.filter(|p| !term_overlay_rect.contains(*p));
    handle_pointer_press_selection(
        ui,
        rect,
        interactive_pointer,
        tab,
        pointer_in_overlay,
        config.hand_pan_mode,
    );
    draw_wires(
        &painter,
        rect,
        interactive_pointer,
        tab,
        &canvas_resp,
        config.hand_pan_mode,
    );

    let node_ids: Vec<u64> = tab.project.nodes.keys().copied().collect();
    let mut drop_port_hit: Option<(u64, PortSide, usize)> = None;
    let mut pass_ctx = NodePassCtx {
        hand_pan_mode: config.hand_pan_mode || picker_open,
        clipboard_has_data: config.clipboard_has_data,
        action: &mut action,
    };
    for nid in &node_ids {
        if let Some(hit) = draw_and_interact_node(
            ui,
            &painter,
            rect,
            tab,
            *nid,
            interactive_pointer,
            &mut pass_ctx,
        ) {
            drop_port_hit = Some(hit);
        }
    }

    if active_drag.is_some()
        && ui.input(|i| i.pointer.primary_released())
        && pointer_pos.is_some_and(|p| term_overlay_rect.contains(p))
    {
        *active_drag = None;
    }
    handle_pending_wire_and_palette_drop(
        ui,
        &painter,
        rect,
        interactive_pointer,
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
        config.clipboard_has_data,
        &mut action.copy_requested,
        &mut action.paste_requested,
    );
    show_floating_canvas_actions(ui, rect, tab, &mut action);
    show_canvas_minimap(
        ui,
        hud_rect,
        rect,
        tab,
        config.minimap_collapsed,
        &mut action,
    );
    let zoom_bar_rect =
        show_floating_canvas_bar(ui, hud_rect, tab, config.hand_pan_mode, &mut action);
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

fn paint_empty_canvas_hint(ui: &mut Ui, painter: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let icon_center = Pos2::new(c.x, c.y - 28.0);
    painter.circle_filled(
        icon_center,
        18.0,
        Color32::from_rgba_unmultiplied(0xAC, 0xA6, 0x9E, 18),
    );
    let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(20.0));
    ui_icon_image(UiIcon::CanvasEmptyNodes, 20.0)
        .tint(Color32::from_rgba_unmultiplied(0xAC, 0xA6, 0x9E, 165))
        .paint_at(ui, icon_rect);

    let title_pos = Pos2::new(c.x, c.y + 4.0);
    let title_r = painter.text(
        title_pos,
        Align2::CENTER_CENTER,
        "Add nodes to start",
        FontId::proportional(14.5),
        Color32::from_rgb(0x8D, 0x87, 0x7F),
    );
    painter.text(
        Pos2::new(c.x, c.y + 26.0),
        Align2::CENTER_CENTER,
        "Drag from the sidebar, double-click an item, or right-click here",
        FontId::proportional(11.5),
        Color32::from_rgb(0x63, 0x5E, 0x58),
    );
    let hint_resp = ui.interact(
        title_r,
        ui.make_persistent_id("empty_canvas_hint_title"),
        Sense::empty(),
    );
    hint_resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, false, "Add nodes to start")
    });
}
