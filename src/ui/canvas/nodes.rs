use egui::{Align, Color32, CornerRadius, Key, Pos2, Rect, Sense, Stroke, TextEdit, Ui, Vec2};

use super::CanvasAction;
use super::geometry::{port_world_pos, world_to_screen};
use super::menus::show_selected_nodes_menu;
use super::navigation::set_hand_cursor;
use super::node_controls::draw_node_body_controls;
use crate::core::{NodeModel, NodeType};
use crate::ui::icons::node_icon_image;
use crate::ui::state::{
    NodeRenameState, NodeResizeDrag, PendingWire, PortSide, ResizeCorner, WorkflowTabState,
    estimate_node_size_with_devices, node_min_width,
};
use crate::ui::theme::{
    ACCENT_AMBER, BG_SURFACE, BG_SURFACE_HEADER, BG_WINDOW, BORDER_SUBTLE, NODE_BORDER,
    NODE_DEFAULT_WIDTH, NODE_HEADER_HEIGHT, PORT_INPUT_COLOR, PORT_OUTPUT_COLOR, PORT_RADIUS,
    STATUS_GREEN, STATUS_RED, STATUS_YELLOW, TEXT_PRIMARY, TEXT_SECONDARY, node_accent_color,
    studio_truncated_label,
};

pub(super) struct NodePassCtx<'a> {
    pub(super) hand_pan_mode: bool,
    pub(super) clipboard_has_data: bool,
    pub(super) action: &'a mut CanvasAction,
}

pub(super) fn draw_and_interact_node(
    ui: &mut Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    node_id: u64,
    pointer_pos: Option<Pos2>,
    pass: &mut NodePassCtx<'_>,
) -> Option<(u64, PortSide, usize)> {
    let hand_pan_mode = pass.hand_pan_mode;
    let node_snapshot = tab.project.nodes.get(&node_id).cloned()?;
    let collapsed = tab.collapsed_nodes.contains(&node_id);
    let (w_world, h_world) =
        estimate_node_size_with_devices(&node_snapshot, collapsed, &tab.cached_devices);
    let tl = world_to_screen(
        canvas_rect,
        &tab.view,
        Pos2::new(node_snapshot.x, node_snapshot.y),
    );
    let br = world_to_screen(
        canvas_rect,
        &tab.view,
        Pos2::new(node_snapshot.x + w_world, node_snapshot.y + h_world),
    );
    let node_rect = Rect::from_min_max(tl, br);
    if !canvas_rect.intersects(node_rect.expand(40.0)) {
        return None;
    }

    let z = tab.view.zoom;
    let selected = tab.selected_nodes.contains(&node_id);
    let corner_f = (9.0 * z).clamp(3.5, 12.5);
    let corner_r = corner_f.round() as u8;

    // Smooth 3-layer outer amber halo around the full node card when selected
    if selected {
        for (expand, alpha, pen_w) in [(4.0, 28u8, 4.5), (2.2, 58u8, 3.0), (0.8, 120u8, 1.8)] {
            let halo_corner = ((corner_f + expand * z).round()).clamp(4.0, 20.0) as u8;
            painter.rect_stroke(
                node_rect.expand(expand * z),
                CornerRadius::same(halo_corner),
                Stroke::new(
                    (pen_w * z.sqrt()).max(1.2),
                    Color32::from_rgba_unmultiplied(0xE8, 0x92, 0x2D, alpha),
                ),
                egui::StrokeKind::Middle,
            );
        }
    }

    let border_col = if selected {
        ACCENT_AMBER
    } else if !node_snapshot.device_available {
        STATUS_RED
    } else {
        NODE_BORDER
    };
    painter.rect_filled(node_rect, CornerRadius::same(corner_r), BG_SURFACE);

    let header_h = NODE_HEADER_HEIGHT * z;
    let header_rect = Rect::from_min_max(
        node_rect.min,
        Pos2::new(node_rect.max.x, (node_rect.min.y + header_h).min(node_rect.max.y)),
    );
    painter.rect_filled(
        header_rect,
        CornerRadius {
            nw: corner_r,
            ne: corner_r,
            sw: 0,
            se: 0,
        },
        BG_SURFACE_HEADER,
    );
    painter.line_segment(
        [
            Pos2::new(node_rect.left() + 1.0, header_rect.bottom()),
            Pos2::new(node_rect.right() - 1.0, header_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_SUBTLE),
    );
    // Paint card border AFTER header fill so top/corner selection border covers the full rectangle
    painter.rect_stroke(
        node_rect,
        CornerRadius::same(corner_r),
        Stroke::new(if selected { 1.8 } else { 1.0 }, border_col),
        egui::StrokeKind::Inside,
    );

    let is_renaming = tab
        .renaming_node
        .as_ref()
        .is_some_and(|r| r.node_id == node_id);
    if !hand_pan_mode && !is_renaming {
        let card_resp = ui.interact(
            node_rect,
            ui.make_persistent_id(("node_card_bg", node_id)),
            Sense::click_and_drag(),
        );
        let hdr_id = ui.make_persistent_id(("node_hdr", node_id));
        let hdr_resp = ui.interact(header_rect, hdr_id, Sense::click_and_drag());
        handle_node_card_interaction(ui, tab, node_id, header_rect, &hdr_resp, &card_resp);
        attach_node_context_menu(&hdr_resp, tab, pass.clipboard_has_data, pass.action);
        attach_node_context_menu(&card_resp, tab, pass.clipboard_has_data, pass.action);
    }

    draw_node_header_contents(ui, painter, header_rect, tab, &node_snapshot, selected);

    if !collapsed && !hand_pan_mode {
        handle_node_resize(ui, painter, node_rect, tab, &node_snapshot);
    }
    let drop_hit = draw_node_ports(
        ui,
        painter,
        canvas_rect,
        tab,
        &node_snapshot,
        pointer_pos,
        hand_pan_mode,
    );
    if !collapsed {
        draw_node_body_controls(ui, canvas_rect, node_rect, header_h, tab, &node_snapshot);
    }
    if hand_pan_mode {
        let pan_cover = ui.interact(
            node_rect,
            ui.make_persistent_id(("node_hand_pan_cover", node_id)),
            Sense::click_and_drag(),
        );
        if pan_cover.dragged_by(egui::PointerButton::Primary)
            || pan_cover.dragged_by(egui::PointerButton::Middle)
        {
            let delta = ui.input(|i| i.pointer.delta());
            if delta != Vec2::ZERO {
                tab.view.center -= delta / tab.view.zoom;
            }
        }
        if pan_cover.hovered() && !egui::Popup::is_any_open(ui.ctx()) {
            let down = ui.input(|i| i.pointer.primary_down() || i.pointer.middle_down());
            set_hand_cursor(ui, down);
        }
        return None;
    }
    drop_hit
}

fn handle_node_card_interaction(
    ui: &Ui,
    tab: &mut WorkflowTabState,
    node_id: u64,
    header_rect: Rect,
    hdr_resp: &egui::Response,
    card_resp: &egui::Response,
) {
    if hdr_resp.clicked()
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        && p.x <= header_rect.left() + 25.0 * tab.view.zoom
    {
        if !tab.collapsed_nodes.remove(&node_id) {
            tab.collapsed_nodes.insert(node_id);
        }
        return;
    }

    if hdr_resp.clicked() || card_resp.clicked() {
        let multi_mod = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command);
        if !multi_mod {
            tab.selected_nodes.clear();
            tab.selected_conns.clear();
        }
        if multi_mod && tab.selected_nodes.contains(&node_id) {
            tab.selected_nodes.remove(&node_id);
        } else {
            tab.selected_nodes.insert(node_id);
        }
    }
    if hdr_resp.drag_started() || card_resp.drag_started() {
        if !tab.selected_nodes.contains(&node_id) {
            tab.selected_nodes.clear();
            tab.selected_conns.clear();
            tab.selected_nodes.insert(node_id);
        }
        tab.drag_before = Some(tab.project.clone());
    }
    let delta_screen = if hdr_resp.dragged() {
        hdr_resp.drag_delta()
    } else if card_resp.dragged() {
        card_resp.drag_delta()
    } else {
        Vec2::ZERO
    };
    if delta_screen != Vec2::ZERO {
        let delta = delta_screen / tab.view.zoom;
        let ids: Vec<u64> = tab.selected_nodes.iter().copied().collect();
        for id in ids {
            if let Some(n) = tab.project.nodes.get_mut(&id) {
                n.x += delta.x;
                n.y += delta.y;
            }
        }
    }
    if (hdr_resp.drag_stopped() || card_resp.drag_stopped())
        && let Some(before) = tab.drag_before.take()
        && before != tab.project
    {
        tab.commit_edit("Move Nodes", before);
    }
}

fn attach_node_context_menu(
    resp: &egui::Response,
    tab: &mut WorkflowTabState,
    clipboard_has_data: bool,
    action: &mut CanvasAction,
) {
    resp.context_menu(|ui| {
        ui.set_width(148.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        show_selected_nodes_menu(
            ui,
            tab,
            clipboard_has_data,
            &mut action.copy_requested,
            &mut action.paste_requested,
        );
    });
}

pub(super) fn begin_node_rename(tab: &mut WorkflowTabState, node_id: u64) {
    if let Some(node) = tab.project.nodes.get(&node_id) {
        tab.renaming_node = Some(NodeRenameState {
            node_id,
            buf: node.display_title().to_owned(),
            needs_focus: true,
        });
    }
}

fn draw_node_header_contents(
    ui: &mut Ui,
    painter: &egui::Painter,
    header_rect: Rect,
    tab: &mut WorkflowTabState,
    node: &NodeModel,
    selected: bool,
) {
    let accent = node_accent_color(node.node_type);
    let z = tab.view.zoom;
    let badge_center = Pos2::new(header_rect.left() + 18.0 * z, header_rect.center().y);
    let badge_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38);
    painter.circle_filled(badge_center, 9.5 * z, badge_col);

    let icon_rect = Rect::from_center_size(badge_center, Vec2::splat((12.0 * z).clamp(8.0, 18.0)));
    node_icon_image(node.node_type, 12.0).paint_at(ui, icon_rect);

    let title_rect = Rect::from_min_max(
        Pos2::new(header_rect.left() + 33.0 * z, header_rect.top() + 2.0),
        Pos2::new(header_rect.right() - 24.0 * z, header_rect.bottom() - 2.0),
    );
    if tab
        .renaming_node
        .as_ref()
        .is_some_and(|r| r.node_id == node.id)
    {
        let mut commit_name: Option<String> = None;
        let mut cancel_rename = false;
        let font_sz = (10.5 * z).clamp(9.0, 15.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
            if let Some(rename) = tab.renaming_node.as_mut() {
                let edit = TextEdit::singleline(&mut rename.buf)
                    .id_salt(("node_rename_edit", node.id))
                    .font(egui::FontId::proportional(font_sz))
                    .text_color(TEXT_PRIMARY)
                    .desired_width(title_rect.width().max(60.0));
                let mut out = ui
                    .allocate_ui_with_layout(
                        title_rect.size(),
                        egui::Layout::left_to_right(Align::Center),
                        |ui| edit.show(ui),
                    )
                    .inner;
                let resp = &out.response;
                if rename.needs_focus {
                    resp.request_focus();
                    let end = rename.buf.chars().count();
                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(end),
                    )));
                    out.state.store(ui.ctx(), resp.id);
                    rename.needs_focus = false;
                }
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    cancel_rename = true;
                } else if resp.lost_focus() {
                    commit_name = Some(rename.buf.clone());
                }
            }
        });
        if cancel_rename {
            tab.renaming_node = None;
        } else if let Some(new_name) = commit_name {
            tab.renaming_node = None;
            tab.rename_node(node.id, &new_name);
        }
    } else {
        let title_text = format!("#{} {}", node.id, node.display_title());
        let title_col = if selected {
            TEXT_PRIMARY
        } else {
            Color32::from_rgb(0xEA, 0xE6, 0xE0)
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
            ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
                studio_truncated_label(
                    ui,
                    &title_text,
                    egui::FontId::proportional((10.5 * z).clamp(8.0, 15.0)),
                    title_col,
                    Some(&title_text),
                    false,
                );
            });
        });
    }

    let status_col = if node.muted || !node.device_available {
        STATUS_RED
    } else if node.node_type == NodeType::AppCapture
        && !node.process_name.trim().is_empty()
        && node.pid == 0
    {
        STATUS_YELLOW
    } else {
        STATUS_GREEN
    };
    let dot_pos = Pos2::new(header_rect.right() - 13.0 * z, header_rect.center().y);
    painter.circle_filled(
        dot_pos,
        (5.0 * z).clamp(3.0, 7.0),
        Color32::from_rgba_unmultiplied(status_col.r(), status_col.g(), status_col.b(), 55),
    );
    painter.circle_filled(dot_pos, (2.6 * z).clamp(2.0, 4.0), status_col);
}

fn draw_node_ports(
    ui: &mut Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    node: &NodeModel,
    pointer_pos: Option<Pos2>,
    hand_pan_mode: bool,
) -> Option<(u64, PortSide, usize)> {
    let spec = node.node_type.spec();
    let multi = spec.input_ports.len() > 1 || spec.output_ports.len() > 1;
    let z = tab.view.zoom;
    let pr = (PORT_RADIUS * z).clamp(2.8, 7.0);
    let font = egui::FontId::proportional((9.5 * z).clamp(7.0, 12.0));
    let mut hovered_port = None;

    for (idx, label) in spec.input_ports.iter().enumerate() {
        let Some(pw) = port_world_pos(
            &tab.project,
            &tab.collapsed_nodes,
            &tab.cached_devices,
            node.id,
            PortSide::Input,
            idx,
        ) else {
            continue;
        };
        let ps = world_to_screen(canvas_rect, &tab.view, pw);
        let hit = Rect::from_center_size(ps, Vec2::splat(pr * 3.4));
        let is_hover = !hand_pan_mode && pointer_pos.is_some_and(|p| hit.contains(p));
        let resp = if hand_pan_mode {
            None
        } else {
            Some(ui.interact(hit, ui.make_persistent_id(("port_in", node.id, idx)), Sense::drag()))
        };

        let r = if is_hover { pr + 1.0 } else { pr };
        painter.circle_filled(ps, r, if is_hover { ACCENT_AMBER } else { PORT_INPUT_COLOR });
        painter.circle_stroke(ps, r, Stroke::new(1.5, BG_WINDOW));
        if multi {
            painter.text(
                Pos2::new(ps.x + pr + 6.0, ps.y),
                egui::Align2::LEFT_CENTER,
                *label,
                font.clone(),
                TEXT_SECONDARY,
            );
        }
        if resp.as_ref().is_some_and(egui::Response::drag_started) {
            let existing = tab
                .project
                .connections
                .iter()
                .find(|c| c.dst_node == node.id && c.dst_port == idx)
                .copied();
            if let Some(prev) = existing {
                tab.pending_wire = Some(PendingWire {
                    node_id: prev.src_node,
                    side: PortSide::Output,
                    port_idx: prev.src_port,
                    detaching_conn: Some(prev),
                });
            } else {
                tab.pending_wire = Some(PendingWire {
                    node_id: node.id,
                    side: PortSide::Input,
                    port_idx: idx,
                    detaching_conn: None,
                });
            }
        }
        if is_hover {
            hovered_port = Some((node.id, PortSide::Input, idx));
        }
    }

    for (idx, label) in spec.output_ports.iter().enumerate() {
        let Some(pw) = port_world_pos(
            &tab.project,
            &tab.collapsed_nodes,
            &tab.cached_devices,
            node.id,
            PortSide::Output,
            idx,
        ) else {
            continue;
        };
        let ps = world_to_screen(canvas_rect, &tab.view, pw);
        let hit = Rect::from_center_size(ps, Vec2::splat(pr * 3.4));
        let is_hover = !hand_pan_mode && pointer_pos.is_some_and(|p| hit.contains(p));
        let resp = if hand_pan_mode {
            None
        } else {
            Some(ui.interact(hit, ui.make_persistent_id(("port_out", node.id, idx)), Sense::drag()))
        };

        let r = if is_hover { pr + 1.0 } else { pr };
        painter.circle_filled(ps, r, if is_hover { ACCENT_AMBER } else { PORT_OUTPUT_COLOR });
        painter.circle_stroke(ps, r, Stroke::new(1.5, BG_WINDOW));
        if multi {
            painter.text(
                Pos2::new(ps.x - pr - 6.0, ps.y),
                egui::Align2::RIGHT_CENTER,
                *label,
                font.clone(),
                TEXT_SECONDARY,
            );
        }
        if resp.as_ref().is_some_and(egui::Response::drag_started) {
            tab.pending_wire = Some(PendingWire {
                node_id: node.id,
                side: PortSide::Output,
                port_idx: idx,
                detaching_conn: None,
            });
        }
        if is_hover {
            hovered_port = Some((node.id, PortSide::Output, idx));
        }
    }
    hovered_port
}

fn handle_node_resize(
    ui: &Ui,
    painter: &egui::Painter,
    node_rect: Rect,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
) {
    let corner_pad_out = 4.0;
    let corner_pad_in = 12.0;
    let edge_half_x = (node_rect.width() * 0.5 - corner_pad_in).max(6.0);
    let edge_half_y = (node_rect.height() * 0.5 - corner_pad_in).max(6.0);
    let zones = [
        (
            ResizeCorner::Nw,
            Rect::from_min_max(
                Pos2::new(node_rect.left() - corner_pad_out, node_rect.top() - corner_pad_out),
                Pos2::new(node_rect.left() + corner_pad_in, node_rect.top() + corner_pad_in),
            ),
            egui::CursorIcon::ResizeNwSe,
        ),
        (
            ResizeCorner::Ne,
            Rect::from_min_max(
                Pos2::new(node_rect.right() - corner_pad_in, node_rect.top() - corner_pad_out),
                Pos2::new(node_rect.right() + corner_pad_out, node_rect.top() + corner_pad_in),
            ),
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            ResizeCorner::Sw,
            Rect::from_min_max(
                Pos2::new(node_rect.left() - corner_pad_out, node_rect.bottom() - corner_pad_in),
                Pos2::new(node_rect.left() + corner_pad_in, node_rect.bottom() + corner_pad_out),
            ),
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            ResizeCorner::Se,
            Rect::from_min_max(
                Pos2::new(node_rect.right() - 15.0, node_rect.bottom() - 15.0),
                Pos2::new(node_rect.right() + corner_pad_out, node_rect.bottom() + corner_pad_out),
            ),
            egui::CursorIcon::ResizeNwSe,
        ),
        (
            ResizeCorner::N,
            Rect::from_min_max(
                Pos2::new(node_rect.center().x - edge_half_x, node_rect.top() - 4.0),
                Pos2::new(node_rect.center().x + edge_half_x, node_rect.top() + 5.0),
            ),
            egui::CursorIcon::ResizeVertical,
        ),
        (
            ResizeCorner::S,
            Rect::from_min_max(
                Pos2::new(node_rect.center().x - edge_half_x, node_rect.bottom() - 5.0),
                Pos2::new(node_rect.center().x + edge_half_x, node_rect.bottom() + 4.0),
            ),
            egui::CursorIcon::ResizeVertical,
        ),
        (
            ResizeCorner::W,
            Rect::from_min_max(
                Pos2::new(node_rect.left() - 4.0, node_rect.center().y - edge_half_y),
                Pos2::new(node_rect.left() + 5.0, node_rect.center().y + edge_half_y),
            ),
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            ResizeCorner::E,
            Rect::from_min_max(
                Pos2::new(node_rect.right() - 5.0, node_rect.center().y - edge_half_y),
                Pos2::new(node_rect.right() + 4.0, node_rect.center().y + edge_half_y),
            ),
            egui::CursorIcon::ResizeHorizontal,
        ),
    ];

    let min_w = node_min_width(snapshot.node_type);
    let mut base_check = snapshot.clone();
    base_check.width = None;
    base_check.height = None;
    let (_, base_min_h) = estimate_node_size_with_devices(&base_check, false, &tab.cached_devices);

    for (corner, rect_zone, cursor_icon) in zones {
        let resp = ui.interact(
            rect_zone,
            ui.make_persistent_id(("node_resize", snapshot.id, corner)),
            Sense::drag(),
        );
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(cursor_icon);
            let grip = Stroke::new(1.5, Color32::from_rgb(0x9E, 0x97, 0x8E));
            match corner {
                ResizeCorner::Se => {
                    let g_se = Stroke::new(1.2, Color32::from_rgb(0x8E, 0x87, 0x7E));
                    for offset in [4.5, 7.5, 10.5] {
                        painter.line_segment(
                            [
                                Pos2::new(node_rect.right() - offset, node_rect.bottom() - 3.5),
                                Pos2::new(node_rect.right() - 3.5, node_rect.bottom() - offset),
                            ],
                            g_se,
                        );
                    }
                }
                ResizeCorner::N => {
                    let y = node_rect.top();
                    painter.line_segment(
                        [Pos2::new(node_rect.center().x - 16.0, y), Pos2::new(node_rect.center().x + 16.0, y)],
                        grip,
                    );
                }
                ResizeCorner::S => {
                    let y = node_rect.bottom();
                    painter.line_segment(
                        [Pos2::new(node_rect.center().x - 16.0, y), Pos2::new(node_rect.center().x + 16.0, y)],
                        grip,
                    );
                }
                ResizeCorner::W => {
                    let x = node_rect.left();
                    painter.line_segment(
                        [Pos2::new(x, node_rect.center().y - 14.0), Pos2::new(x, node_rect.center().y + 14.0)],
                        grip,
                    );
                }
                ResizeCorner::E => {
                    let x = node_rect.right();
                    painter.line_segment(
                        [Pos2::new(x, node_rect.center().y - 14.0), Pos2::new(x, node_rect.center().y + 14.0)],
                        grip,
                    );
                }
                ResizeCorner::Nw | ResizeCorner::Ne | ResizeCorner::Sw => {}
            }
        }
        if resp.drag_started() {
            tab.drag_before = Some(tab.project.clone());
            tab.resizing_node = Some(NodeResizeDrag {
                node_id: snapshot.id,
                corner,
            });
        }
        if resp.dragged()
            && let Some(r) = tab.resizing_node
            && r.node_id == snapshot.id
            && r.corner == corner
        {
            let delta = resp.drag_delta() / tab.view.zoom;
            if let Some(n) = tab.project.nodes.get_mut(&snapshot.id) {
                let cur_w = n.width.unwrap_or(NODE_DEFAULT_WIDTH).max(min_w);
                let cur_h = n.height.unwrap_or(base_min_h).max(base_min_h);
                match corner {
                    ResizeCorner::Se => {
                        n.width = Some((cur_w + delta.x).max(min_w));
                        n.height = Some((cur_h + delta.y).max(base_min_h));
                    }
                    ResizeCorner::Sw => {
                        let new_w = (cur_w - delta.x).max(min_w);
                        let dx = cur_w - new_w;
                        n.x += dx;
                        n.width = Some(new_w);
                        n.height = Some((cur_h + delta.y).max(base_min_h));
                    }
                    ResizeCorner::Ne => {
                        n.width = Some((cur_w + delta.x).max(min_w));
                        let new_h = (cur_h - delta.y).max(base_min_h);
                        let dy = cur_h - new_h;
                        n.y += dy;
                        n.height = Some(new_h);
                    }
                    ResizeCorner::Nw => {
                        let new_w = (cur_w - delta.x).max(min_w);
                        let new_h = (cur_h - delta.y).max(base_min_h);
                        n.x += cur_w - new_w;
                        n.y += cur_h - new_h;
                        n.width = Some(new_w);
                        n.height = Some(new_h);
                    }
                    ResizeCorner::N => {
                        let new_h = (cur_h - delta.y).max(base_min_h);
                        n.y += cur_h - new_h;
                        n.height = Some(new_h);
                    }
                    ResizeCorner::S => {
                        n.height = Some((cur_h + delta.y).max(base_min_h));
                    }
                    ResizeCorner::W => {
                        let new_w = (cur_w - delta.x).max(min_w);
                        n.x += cur_w - new_w;
                        n.width = Some(new_w);
                    }
                    ResizeCorner::E => {
                        n.width = Some((cur_w + delta.x).max(min_w));
                    }
                }
            }
        }
        if resp.drag_stopped() {
            tab.resizing_node = None;
            if let Some(before) = tab.drag_before.take()
                && before != tab.project
            {
                tab.commit_edit("Resize Node", before);
            }
        }
    }
}
