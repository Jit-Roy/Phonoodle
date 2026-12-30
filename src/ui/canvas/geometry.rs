use std::collections::HashSet;

use egui::epaint::CubicBezierShape;
use egui::{Color32, Pos2, Rect, Stroke};

use crate::core::{ConnectionModel, DeviceInfo, ProjectModel};
use crate::ui::state::{PortSide, ViewState, WorkflowTabState, estimate_node_size_with_devices};
use crate::ui::theme::{NODE_HEADER_HEIGHT, NODE_PORT_ROW_HEIGHT};

#[must_use]
pub fn world_to_screen(rect: Rect, view: &ViewState, world: Pos2) -> Pos2 {
    let offset = (world.to_vec2() - view.center) * view.zoom;
    rect.center() + offset
}

#[must_use]
pub fn screen_to_world(rect: Rect, view: &ViewState, screen: Pos2) -> Pos2 {
    let offset = (screen - rect.center()) / view.zoom;
    (view.center + offset).to_pos2()
}

pub(super) fn port_world_pos(
    project: &ProjectModel,
    collapsed_nodes: &HashSet<u64>,
    devices: &[DeviceInfo],
    node_id: u64,
    side: PortSide,
    port_idx: usize,
) -> Option<Pos2> {
    let node = project.nodes.get(&node_id)?;
    let collapsed = collapsed_nodes.contains(&node_id);
    let (w, _h) = estimate_node_size_with_devices(node, collapsed, devices);
    let spec = node.node_type.spec();
    let multi = spec.input_ports.len() > 1 || spec.output_ports.len() > 1;
    let y0 = if multi {
        NODE_HEADER_HEIGHT + 10.0
    } else {
        NODE_HEADER_HEIGHT + 14.0
    };
    let y = node.y + y0 + (port_idx as f32 * NODE_PORT_ROW_HEIGHT);
    let x = match side {
        PortSide::Input => node.x,
        PortSide::Output => node.x + w,
    };
    Some(Pos2::new(x, y))
}

pub(super) fn cubic_wire_shape(p0: Pos2, p3: Pos2, zoom: f32, stroke: Stroke) -> CubicBezierShape {
    let dx = (p3.x - p0.x).abs() * 0.48;
    let tangent = dx.max(42.0 * zoom);
    let p1 = Pos2::new(p0.x + tangent, p0.y);
    let p2 = Pos2::new(p3.x - tangent, p3.y);
    CubicBezierShape::from_points_stroke([p0, p1, p2, p3], false, Color32::TRANSPARENT, stroke)
}

pub(super) fn point_near_bezier(p: Pos2, p0: Pos2, p3: Pos2, zoom: f32) -> bool {
    let tangent = ((p3.x - p0.x).abs() * 0.48).max(42.0 * zoom);
    let p1 = Pos2::new(p0.x + tangent, p0.y);
    let p2 = Pos2::new(p3.x - tangent, p3.y);
    for i in 0..=16 {
        let t = i as f32 / 16.0;
        let u = 1.0 - t;
        let bx = u * u * u * p0.x
            + 3.0 * u * u * t * p1.x
            + 3.0 * u * t * t * p2.x
            + t * t * t * p3.x;
        let by = u * u * u * p0.y
            + 3.0 * u * u * t * p1.y
            + 3.0 * u * t * t * p2.y
            + t * t * t * p3.y;
        if p.distance(Pos2::new(bx, by)) <= 7.0 {
            return true;
        }
    }
    false
}

pub(super) fn node_at_screen_pos(rect: Rect, tab: &WorkflowTabState, pos: Pos2) -> Option<u64> {
    tab.project.nodes.iter().rev().find_map(|(&id, n)| {
        let (w, h) = estimate_node_size_with_devices(
            n,
            tab.collapsed_nodes.contains(&id),
            &tab.cached_devices,
        );
        let nr = Rect::from_min_max(
            world_to_screen(rect, &tab.view, Pos2::new(n.x, n.y)),
            world_to_screen(rect, &tab.view, Pos2::new(n.x + w, n.y + h)),
        );
        nr.contains(pos).then_some(id)
    })
}

pub(super) fn wire_at_screen_pos(
    rect: Rect,
    tab: &WorkflowTabState,
    pos: Pos2,
) -> Option<ConnectionModel> {
    tab.project.connections.iter().copied().find(|conn| {
        let Some(p0_w) = port_world_pos(
            &tab.project,
            &tab.collapsed_nodes,
            &tab.cached_devices,
            conn.src_node,
            PortSide::Output,
            conn.src_port,
        ) else {
            return false;
        };
        let Some(p3_w) = port_world_pos(
            &tab.project,
            &tab.collapsed_nodes,
            &tab.cached_devices,
            conn.dst_node,
            PortSide::Input,
            conn.dst_port,
        ) else {
            return false;
        };
        let p0 = world_to_screen(rect, &tab.view, p0_w);
        let p3 = world_to_screen(rect, &tab.view, p3_w);
        point_near_bezier(pos, p0, p3, tab.view.zoom)
    })
}
