use std::sync::{Arc, OnceLock};

use egui::{Pos2, Rect, Ui, Vec2};

use super::geometry::{node_at_screen_pos, screen_to_world, wire_at_screen_pos};
use crate::ui::state::WorkflowTabState;

pub(super) fn handle_pointer_press_selection(
    ui: &Ui,
    rect: Rect,
    pointer_pos: Option<Pos2>,
    tab: &mut WorkflowTabState,
    pointer_in_overlay: bool,
    hand_pan_mode: bool,
) {
    if hand_pan_mode
        || pointer_in_overlay
        || tab.wire_drop_picker.is_some()
        || egui::Popup::is_any_open(ui.ctx())
    {
        return;
    }
    let (primary, secondary, multi_mod) = ui.input(|i| {
        (
            i.pointer.button_pressed(egui::PointerButton::Primary),
            i.pointer.button_pressed(egui::PointerButton::Secondary),
            i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command,
        )
    });
    if !primary && !secondary {
        return;
    }
    let Some(pos) = pointer_pos.filter(|p| rect.contains(*p)) else {
        return;
    };

    if primary {
        if let Some(hit_nid) = node_at_screen_pos(rect, tab, pos) {
            let preserve_rename = tab.renaming_node.as_ref().is_some_and(|r| r.node_id == hit_nid);
            let is_rec_node = tab
                .project
                .nodes
                .get(&hit_nid)
                .is_some_and(|n| n.node_type == crate::core::NodeType::FileRecording);
            if !preserve_rename && !is_rec_node {
                ui.ctx().memory_mut(|m| {
                    if let Some(focused) = m.focused() {
                        m.surrender_focus(focused);
                    }
                });
            }
            if !preserve_rename {
                tab.renaming_node = None;
            }
            if !multi_mod && !tab.selected_nodes.contains(&hit_nid) {
                tab.selected_nodes.clear();
                tab.selected_conns.clear();
                tab.selected_nodes.insert(hit_nid);
            }
        } else {
            ui.ctx().memory_mut(|m| {
                if let Some(focused) = m.focused() {
                    m.surrender_focus(focused);
                }
            });
            tab.renaming_node = None;
        }
        return;
    }

    tab.context_click_world = Some(screen_to_world(rect, &tab.view, pos));
    if let Some(hit_nid) = node_at_screen_pos(rect, tab, pos) {
        if !tab.selected_nodes.contains(&hit_nid) {
            tab.selected_nodes.clear();
            tab.selected_conns.clear();
            tab.selected_nodes.insert(hit_nid);
        }
        return;
    }
    if let Some(hit_conn) = wire_at_screen_pos(rect, tab, pos) {
        if !tab.selected_conns.contains(&hit_conn) {
            tab.selected_nodes.clear();
            tab.selected_conns.clear();
            tab.selected_conns.insert(hit_conn);
        }
        return;
    }
    tab.selected_nodes.clear();
    tab.selected_conns.clear();
}

pub(super) fn handle_canvas_navigation(
    ui: &Ui,
    rect: Rect,
    canvas_resp: &egui::Response,
    tab: &mut WorkflowTabState,
    pointer_in_overlay: bool,
    hand_pan_mode: bool,
) {
    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    if !pointer_in_overlay
        && !egui::Popup::is_any_open(ui.ctx())
        && hover_pos.is_some_and(|p| rect.contains(p))
    {
        let mut wheel_notches = 0.0f32;
        ui.input(|i| {
            for ev in &i.events {
                if let egui::Event::MouseWheel { unit, delta, .. } = ev {
                    match unit {
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                            if delta.y.abs() > 0.01 {
                                wheel_notches += delta.y.signum();
                            }
                        }
                        egui::MouseWheelUnit::Point => {
                            wheel_notches += delta.y / 60.0;
                        }
                    }
                }
            }
        });
        if wheel_notches.abs() > 0.01 {
            let factor = 1.15f32.powf(wheel_notches.clamp(-3.0, 3.0));
            if let Some(cursor) = hover_pos {
                let before = screen_to_world(rect, &tab.view, cursor);
                tab.zoom_by(factor);
                let after = screen_to_world(rect, &tab.view, cursor);
                tab.view.center += before - after;
            } else {
                tab.zoom_by(factor);
            }
        }
    }

    let middle_down = !pointer_in_overlay && ui.input(|i| i.pointer.middle_down());
    let mod_select = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command);
    let select_mode = !hand_pan_mode || mod_select;
    let dragging_empty = !pointer_in_overlay
        && (canvas_resp.dragged_by(egui::PointerButton::Middle)
            || (canvas_resp.dragged_by(egui::PointerButton::Primary)
                && !select_mode
                && !tab.pan_active));

    if !hand_pan_mode {
        if canvas_resp.drag_started_by(egui::PointerButton::Primary)
            && select_mode
            && !pointer_in_overlay
        {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                tab.box_select_origin = Some(pos);
            }
        } else if middle_down
            || dragging_empty
            || (!pointer_in_overlay
                && !select_mode
                && canvas_resp.dragged_by(egui::PointerButton::Primary)
                && tab.box_select_origin.is_none())
        {
            let delta = ui.input(|i| i.pointer.delta());
            if delta != Vec2::ZERO {
                tab.view.center -= delta / tab.view.zoom;
            }
        }

        if canvas_resp.clicked() && !mod_select && !pointer_in_overlay {
            tab.selected_nodes.clear();
            tab.selected_conns.clear();
        }
        return;
    }

    if middle_down || dragging_empty {
        let delta = ui.input(|i| i.pointer.delta());
        if delta != Vec2::ZERO {
            tab.view.center -= delta / tab.view.zoom;
        }
    }
    if !pointer_in_overlay
        && canvas_resp.hovered()
        && hover_pos.is_some_and(|p| p.x > rect.left() + 2.0 && rect.contains(p))
    {
        let primary_down = ui.input(|i| i.pointer.primary_down() || i.pointer.middle_down());
        if !egui::Popup::is_any_open(ui.ctx()) {
            set_hand_cursor(ui, primary_down);
        }
    }
}

const OPEN_HAND_SVG: egui::ImageSource<'static> =
    egui::include_image!("../../../assets/icons/ui/hand_open_cursor.svg");
const CLOSED_HAND_SVG: egui::ImageSource<'static> =
    egui::include_image!("../../../assets/icons/ui/hand_closed_cursor.svg");

fn rasterize_svg_cursor(
    ctx: &egui::Context,
    source: egui::ImageSource<'static>,
) -> Option<egui::CustomCursorImage> {
    let egui::ImageSource::Bytes { uri, bytes } = source else {
        return None;
    };
    ctx.include_bytes(uri.clone(), bytes);
    let hint = egui::SizeHint::Size {
        width: 20,
        height: 20,
        maintain_aspect_ratio: true,
    };
    if let Ok(egui::load::ImagePoll::Ready { image }) = ctx.try_load_image(uri.as_ref(), hint) {
        let rgba: Vec<u8> = image
            .pixels
            .iter()
            .flat_map(|c| c.to_srgba_unmultiplied())
            .collect();
        return Some(egui::CustomCursorImage {
            rgba: Arc::from(rgba),
            size: [image.size[0] as u16, image.size[1] as u16],
            hotspot: [9, 9],
        });
    }
    None
}

fn hand_cursor_image(ctx: &egui::Context, dragging: bool) -> Option<egui::CustomCursorImage> {
    static OPEN_HAND: OnceLock<egui::CustomCursorImage> = OnceLock::new();
    static GRAB_HAND: OnceLock<egui::CustomCursorImage> = OnceLock::new();

    if dragging {
        if let Some(cached) = GRAB_HAND.get() {
            return Some(cached.clone());
        }
        let img = rasterize_svg_cursor(ctx, CLOSED_HAND_SVG)?;
        Some(GRAB_HAND.get_or_init(|| img).clone())
    } else {
        if let Some(cached) = OPEN_HAND.get() {
            return Some(cached.clone());
        }
        let img = rasterize_svg_cursor(ctx, OPEN_HAND_SVG)?;
        Some(OPEN_HAND.get_or_init(|| img).clone())
    }
}

pub(super) fn set_hand_cursor(ui: &Ui, dragging: bool) {
    ui.ctx().set_cursor_icon(if dragging {
        egui::CursorIcon::Grabbing
    } else {
        egui::CursorIcon::Grab
    });
    ui.ctx()
        .set_cursor_image(hand_cursor_image(ui.ctx(), dragging));
}
