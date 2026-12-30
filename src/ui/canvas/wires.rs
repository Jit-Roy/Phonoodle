use std::collections::HashSet;

use egui::{Color32, CornerRadius, Order, Pos2, Rect, Stroke, Ui, Vec2};

use super::geometry::{
    cubic_wire_shape, node_at_screen_pos, point_near_bezier, port_world_pos, screen_to_world,
    world_to_screen,
};
use crate::core::ConnectionModel;
use crate::ui::state::{
    PaletteDragPayload, PendingWire, PortSide, WireDropPickerState, WorkflowTabState,
};
use crate::ui::theme::{
    ACCENT_AMBER, BG_SURFACE_CARD, BORDER_STRONG, TEXT_PRIMARY, WIRE_ACTIVE_COLOR, WIRE_IDLE_COLOR,
};

pub(super) fn draw_wires(
    painter: &egui::Painter,
    rect: Rect,
    pointer_pos: Option<Pos2>,
    tab: &mut WorkflowTabState,
    canvas_resp: &egui::Response,
    hand_pan_mode: bool,
) {
    let detaching = tab.pending_wire.and_then(|p| p.detaching_conn);
    let mut clicked_conn: Option<ConnectionModel> = None;
    for conn in &tab.project.connections {
        if detaching == Some(*conn) {
            continue;
        }
        let Some(p0_w) = port_world_pos(
            &tab.project,
            &tab.collapsed_nodes,
            &tab.cached_devices,
            conn.src_node,
            PortSide::Output,
            conn.src_port,
        ) else {
            continue;
        };
        let Some(p3_w) = port_world_pos(
            &tab.project,
            &tab.collapsed_nodes,
            &tab.cached_devices,
            conn.dst_node,
            PortSide::Input,
            conn.dst_port,
        ) else {
            continue;
        };
        let p0 = world_to_screen(rect, &tab.view, p0_w);
        let p3 = world_to_screen(rect, &tab.view, p3_w);
        let z = tab.view.zoom;
        let hovered = !hand_pan_mode && pointer_pos.is_some_and(|p| point_near_bezier(p, p0, p3, z));
        let selected = tab.selected_conns.contains(conn);
        let meter_active = tab
            .meters
            .get(&conn.src_node)
            .is_some_and(|m| m.rms_left > 0.003 || m.rms_right > 0.003);
        let color = if selected {
            ACCENT_AMBER
        } else if hovered || meter_active {
            WIRE_ACTIVE_COLOR
        } else {
            WIRE_IDLE_COLOR
        };
        if meter_active && !selected {
            let glow = Color32::from_rgba_unmultiplied(
                WIRE_ACTIVE_COLOR.r(),
                WIRE_ACTIVE_COLOR.g(),
                WIRE_ACTIVE_COLOR.b(),
                70,
            );
            painter.add(cubic_wire_shape(p0, p3, z, Stroke::new(4.8, glow)));
        }
        let width = if selected || hovered {
            3.0
        } else if meter_active {
            2.3
        } else {
            2.0
        };
        painter.add(cubic_wire_shape(p0, p3, z, Stroke::new(width, color)));

        if hovered && canvas_resp.clicked() {
            clicked_conn = Some(*conn);
        }
    }

    if let Some(conn) = clicked_conn {
        tab.selected_nodes.clear();
        tab.selected_conns.clear();
        tab.selected_conns.insert(conn);
    }
}

fn pick_drop_port_on_node(
    canvas_rect: Rect,
    tab: &WorkflowTabState,
    cursor: Pos2,
    pending: PendingWire,
) -> Option<(u64, PortSide, usize)> {
    let target_id = node_at_screen_pos(canvas_rect, tab, cursor)?;
    if target_id == pending.node_id {
        return None;
    }
    let node = tab.project.nodes.get(&target_id)?;
    let spec = node.node_type.spec();
    match pending.side {
        PortSide::Output => {
            if spec.input_ports.is_empty() {
                return None;
            }
            let occupied: HashSet<usize> = tab
                .project
                .connections
                .iter()
                .filter(|c| c.dst_node == target_id && Some(*c) != pending.detaching_conn.as_ref())
                .map(|c| c.dst_port)
                .collect();
            let chosen = (0..spec.input_ports.len())
                .find(|idx| !occupied.contains(idx))
                .unwrap_or(0);
            Some((target_id, PortSide::Input, chosen))
        }
        PortSide::Input => {
            if spec.output_ports.is_empty() {
                return None;
            }
            Some((target_id, PortSide::Output, 0))
        }
    }
}

fn draw_pending_wire_preview(
    painter: &egui::Painter,
    canvas_rect: Rect,
    tab: &WorkflowTabState,
    pending: PendingWire,
    target_screen: Pos2,
) {
    if let Some(anchor_w) = port_world_pos(
        &tab.project,
        &tab.collapsed_nodes,
        &tab.cached_devices,
        pending.node_id,
        pending.side,
        pending.port_idx,
    ) {
        let anchor = world_to_screen(canvas_rect, &tab.view, anchor_w);
        let (p0, p3) = if pending.side == PortSide::Output {
            (anchor, target_screen)
        } else {
            (target_screen, anchor)
        };
        painter.add(cubic_wire_shape(
            p0,
            p3,
            tab.view.zoom,
            Stroke::new(2.5, ACCENT_AMBER),
        ));
    }
}

pub(super) fn handle_pending_wire_and_palette_drop(
    ui: &Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    pointer_pos: Option<Pos2>,
    tab: &mut WorkflowTabState,
    active_drag: &mut Option<PaletteDragPayload>,
    hovered_port: Option<(u64, PortSide, usize)>,
) {
    if let Some(picker) = tab.wire_drop_picker.as_ref() {
        draw_pending_wire_preview(painter, canvas_rect, tab, picker.pending, picker.screen_pos);
    }

    if let Some(pending) = tab.pending_wire {
        if let Some(cursor) = pointer_pos {
            draw_pending_wire_preview(painter, canvas_rect, tab, pending, cursor);
        }

        if ui.input(|i| i.pointer.primary_released()) {
            tab.pending_wire = None;
            let resolved_target = hovered_port.or_else(|| {
                pointer_pos.and_then(|pos| pick_drop_port_on_node(canvas_rect, tab, pos, pending))
            });
            if let Some((target_id, target_side, target_port)) = resolved_target {
                if target_side != pending.side {
                    let (src_id, src_port, dst_id, dst_port) = if pending.side == PortSide::Output {
                        (pending.node_id, pending.port_idx, target_id, target_port)
                    } else {
                        (target_id, target_port, pending.node_id, pending.port_idx)
                    };
                    if let Err(err) = tab.connect_or_replace_wire(
                        src_id,
                        src_port,
                        dst_id,
                        dst_port,
                        pending.detaching_conn,
                    ) {
                        tab.status_notice = Some(err);
                    }
                }
            } else if let Some(prev) = pending.detaching_conn {
                let before = tab.project.clone();
                if tab.project.remove_connection(prev) {
                    tab.commit_edit("Disconnect Wire", before);
                }
            } else if let Some(pos) = pointer_pos.filter(|p| canvas_rect.contains(*p)) {
                tab.wire_drop_picker = Some(WireDropPickerState {
                    pending,
                    screen_pos: pos,
                    world_pos: screen_to_world(canvas_rect, &tab.view, pos),
                    dialog_pos: None,
                    query: String::new(),
                    category: None,
                    enforce_port_compat: true,
                    selected_idx: 0,
                    needs_focus: true,
                });
            }
        }
    }

    if let Some(payload) = active_drag.clone() {
        if let Some(pos) = pointer_pos {
            let overlay = ui.ctx().layer_painter(egui::LayerId::new(
                Order::Tooltip,
                ui.make_persistent_id("palette_drag_preview"),
            ));
            let badge = Rect::from_center_size(pos + Vec2::new(70.0, 14.0), Vec2::new(190.0, 34.0));
            overlay.rect_filled(badge, CornerRadius::same(7), BG_SURFACE_CARD);
            overlay.rect_stroke(
                badge,
                CornerRadius::same(7),
                Stroke::new(1.5, BORDER_STRONG),
                egui::StrokeKind::Inside,
            );
            overlay.text(
                badge.center(),
                egui::Align2::CENTER_CENTER,
                payload.node_type.spec().title,
                egui::FontId::proportional(11.5),
                TEXT_PRIMARY,
            );
        }
        if ui.input(|i| i.pointer.primary_released()) {
            *active_drag = None;
            if let Some(pos) = pointer_pos
                && canvas_rect.contains(pos)
            {
                let wp = screen_to_world(canvas_rect, &tab.view, pos);
                tab.add_node_at(payload, Pos2::new(wp.x - 130.0, wp.y - 24.0));
            }
        }
    }
}
