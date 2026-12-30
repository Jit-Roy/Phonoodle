use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use egui::epaint::CubicBezierShape;
use egui::{
    Align, Color32, CornerRadius, Frame, Key, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, Ui, Vec2,
};
use crate::core::{
    ConnectionModel, EQ_BAND_LABELS, NodeCategory, NodeModel, NodeType, ProjectModel,
    all_node_specs, build_device_combo_entries, build_process_combo_entries,
    node_needs_device_selector, node_supports_mute, node_supports_volume,
    virtual_driver_missing_text,
};

use crate::ui::icons::{UiIcon, node_icon_image, ui_icon_image};
use crate::ui::state::{
    NodeResizeDrag, PaletteDragPayload, PendingWire, PortSide, ResizeCorner, ViewState,
    WorkflowTabState, estimate_node_size_with_devices, node_min_width,
};
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_AMBER_HOVER, BG_CANVAS, BG_HOVER, BG_PRESSED, BG_SURFACE, BG_SURFACE_CARD,
    BG_SURFACE_HEADER, BG_WIDGET, BG_WINDOW, BORDER_HOVER, BORDER_STRONG, BORDER_SUBTLE,
    ButtonStyle, LOOP_ON_BG, LOOP_ON_BORDER, LOOP_ON_HOVER_BG, LOOP_ON_TEXT, MENU_BG, MENU_BORDER,
    MenuItem, NODE_BORDER, NODE_DEFAULT_WIDTH, NODE_HEADER_HEIGHT, NODE_PORT_ROW_HEIGHT,
    PORT_INPUT_COLOR, PORT_OUTPUT_COLOR, PORT_RADIUS, STATUS_GREEN, STATUS_RED, STATUS_YELLOW,
    STOP_BTN_BG, STOP_BTN_BORDER, STOP_BTN_HOVER_BG, STOP_BTN_HOVER_BORDER, TEXT_INPUT,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WIDGET_OUTLINE, WIRE_ACTIVE_COLOR, WIRE_IDLE_COLOR,
    node_accent_color, studio_button, studio_checkbox, studio_combo_box, studio_menu_separator,
    studio_slider, studio_truncated_label,
};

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

fn port_world_pos(
    project: &ProjectModel,
    collapsed_nodes: &HashSet<u64>,
    devices: &[crate::core::DeviceInfo],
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

fn cubic_wire_shape(p0: Pos2, p3: Pos2, zoom: f32, stroke: Stroke) -> CubicBezierShape {
    let dx = (p3.x - p0.x).abs() * 0.48;
    let tangent = dx.max(42.0 * zoom);
    let p1 = Pos2::new(p0.x + tangent, p0.y);
    let p2 = Pos2::new(p3.x - tangent, p3.y);
    CubicBezierShape::from_points_stroke([p0, p1, p2, p3], false, Color32::TRANSPARENT, stroke)
}

fn point_near_bezier(p: Pos2, p0: Pos2, p3: Pos2, zoom: f32) -> bool {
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
    let pointer_in_overlay = ui
        .input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()))
        .is_some_and(|p| prev_minimap_rect.contains(p) || prev_zoom_bar_rect.contains(p));

    painter.rect_filled(rect, 0.0, BG_CANVAS);
    handle_canvas_navigation(ui, rect, &canvas_resp, tab, pointer_in_overlay, hand_pan_mode);

    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    handle_secondary_press_selection(ui, rect, pointer_pos, tab, hand_pan_mode);
    draw_wires(&painter, rect, pointer_pos, tab, &canvas_resp, hand_pan_mode);

    let node_ids: Vec<u64> = tab.project.nodes.keys().copied().collect();
    let mut drop_port_hit: Option<(u64, PortSide, usize)> = None;
    for nid in &node_ids {
        if let Some(hit) =
            draw_and_interact_node(ui, &painter, rect, tab, *nid, pointer_pos, hand_pan_mode)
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
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            ui.make_persistent_id("canvas_minimap_last_rect"),
            action.minimap_rect,
        );
        d.insert_temp(
            ui.make_persistent_id("canvas_zoom_bar_last_rect"),
            zoom_bar_rect,
        );
    });
    action
}

fn show_floating_canvas_actions(
    ui: &mut Ui,
    canvas_rect: Rect,
    tab: &WorkflowTabState,
    action: &mut CanvasAction,
) {
    let btn_sz = Vec2::new(30.0, 26.0);
    let gap = 6.0;
    egui::Area::new(ui.make_persistent_id("canvas_floating_actions"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(Pos2::new(canvas_rect.right() - 10.0, canvas_rect.top() + 10.0))
        .order(Order::Foreground)
        .show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.horizontal(|ui| {
                let icon_btn = |ui: &mut Ui, icon: UiIcon, size: f32, tip: &str| {
                    let resp = studio_button(
                        ui,
                        ButtonStyle {
                            idle_bg: Color32::from_rgb(0x18, 0x17, 0x16),
                            hover_bg: BG_HOVER,
                            pressed_bg: BG_PRESSED,
                            idle_border: BORDER_STRONG,
                            hover_border: BORDER_HOVER,
                            idle_fg: TEXT_INPUT,
                            hover_fg: TEXT_PRIMARY,
                            padding: Vec2::ZERO,
                            min_size: btn_sz,
                            corner: 6,
                            enabled: true,
                        },
                        ui_icon_image(icon, size),
                    );
                    let tip_owned = tip.to_owned();
                    let resp = resp.on_hover_text(tip);
                    resp.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, &tip_owned)
                    });
                    resp
                };

                if icon_btn(ui, UiIcon::SaveFile, 14.0, "Save Workflow (Ctrl+S)").clicked() {
                    action.save_requested = true;
                }
                if icon_btn(ui, UiIcon::Refresh, 14.0, "Refresh Devices & Processes (F5)").clicked()
                {
                    action.refresh_requested = true;
                }

                let running = tab.stats.running;
                let (run_icon, run_tip, idle_bg, hov_bg, idle_bdr, hov_bdr) = if running {
                    (
                        UiIcon::StopBtn,
                        "Stop Audio Engine",
                        STOP_BTN_BG,
                        STOP_BTN_HOVER_BG,
                        STOP_BTN_BORDER,
                        STOP_BTN_HOVER_BORDER,
                    )
                } else {
                    (
                        UiIcon::PlayMono,
                        "Start Audio Engine",
                        Color32::from_rgb(0x18, 0x17, 0x16),
                        BG_HOVER,
                        BORDER_STRONG,
                        BORDER_HOVER,
                    )
                };
                let run_resp = studio_button(
                    ui,
                    ButtonStyle {
                        idle_bg,
                        hover_bg: hov_bg,
                        pressed_bg: BG_PRESSED,
                        idle_border: idle_bdr,
                        hover_border: hov_bdr,
                        idle_fg: TEXT_PRIMARY,
                        hover_fg: Color32::WHITE,
                        padding: Vec2::ZERO,
                        min_size: btn_sz,
                        corner: 6,
                        enabled: true,
                    },
                    ui_icon_image(run_icon, 12.0),
                );
                let run_resp = run_resp.on_hover_text(run_tip);
                run_resp.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, run_tip)
                });
                if run_resp.clicked() {
                    action.toggle_engine_requested = true;
                }
            });
        });
}

fn show_canvas_minimap(
    ui: &mut Ui,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    collapsed: bool,
    action: &mut CanvasAction,
) {
    if canvas_rect.width() < 360.0 || canvas_rect.height() < 180.0 {
        action.minimap_rect = Rect::NOTHING;
        return;
    }

    const EXPANDED_H: f32 = 142.0;
    const COLLAPSED_H: f32 = 38.0;

    let box_h = if collapsed { COLLAPSED_H } else { EXPANDED_H };
    let top_left = Pos2::new(canvas_rect.left() + 10.0, canvas_rect.bottom() - 10.0 - box_h);
    let area_resp = egui::Area::new(ui.make_persistent_id("canvas_minimap"))
        .fixed_pos(top_left)
        .fade_in(false)
        .order(Order::Foreground)
        .show(ui.ctx(), |ui| {
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(0x18, 0x17, 0x16, 238))
                .stroke(Stroke::new(1.0, BORDER_STRONG))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(if collapsed {
                    Margin::symmetric(10, 6)
                } else {
                    Margin::symmetric(10, 8)
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    if collapsed {
                        show_minimap_collapsed_bar(ui, action);
                    } else {
                        show_minimap_expanded_panel(ui, canvas_rect, tab, action);
                    }
                });
        });
    action.minimap_rect = area_resp.response.rect;
}

enum MinimapBtnVisual {
    Text(&'static str),
    Icon(UiIcon, f32),
}

fn show_centered_minimap_button(
    ui: &mut Ui,
    id_label: &str,
    tip: &str,
    idle_bg: Color32,
    idle_border: Color32,
    visual: MinimapBtnVisual,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let bg = if pressed {
        BG_PRESSED
    } else if hovered {
        BG_HOVER
    } else {
        idle_bg
    };
    let border = if hovered || pressed {
        BORDER_STRONG
    } else {
        idle_border
    };
    let fg = if hovered || pressed {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    }
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
    }
    match visual {
        MinimapBtnVisual::Text(txt) => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                txt,
                egui::FontId::proportional(14.0),
                fg,
            );
        }
        MinimapBtnVisual::Icon(icon, sz) => {
            let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(sz));
            ui_icon_image(icon, sz).paint_at(ui, icon_rect);
        }
    }
    let lbl_owned = id_label.to_owned();
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip);
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &lbl_owned));
    resp
}

fn show_minimap_collapsed_bar(ui: &mut Ui, action: &mut CanvasAction) {
    ui.allocate_ui_with_layout(
        Vec2::new(104.0, 26.0),
        egui::Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add(ui_icon_image(UiIcon::MinimapGrid, 14.0));
            ui.label(
                RichText::new("Minimap")
                    .strong()
                    .size(12.0)
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if show_centered_minimap_button(
                    ui,
                    "Expand Minimap",
                    "Expand Minimap",
                    Color32::TRANSPARENT,
                    Color32::TRANSPARENT,
                    MinimapBtnVisual::Icon(UiIcon::ChevronDown, 12.0),
                )
                .clicked()
                {
                    action.toggle_minimap_requested = true;
                }
            });
        },
    );
}

fn show_minimap_expanded_panel(
    ui: &mut Ui,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    action: &mut CanvasAction,
) {
    const PLOT_W: f32 = 178.0;
    const PLOT_H: f32 = 94.0;
    const COL_GAP: f32 = 8.0;
    const BTN_COL_W: f32 = 26.0;
    const PANEL_W: f32 = PLOT_W + COL_GAP + BTN_COL_W;

    ui.set_width(PANEL_W);
    ui.allocate_ui_with_layout(
        Vec2::new(PANEL_W, 26.0),
        egui::Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add(ui_icon_image(UiIcon::MinimapGrid, 14.0));
            ui.label(
                RichText::new("Minimap")
                    .strong()
                    .size(12.0)
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if show_centered_minimap_button(
                    ui,
                    "Collapse Minimap",
                    "Collapse Minimap",
                    Color32::TRANSPARENT,
                    Color32::TRANSPARENT,
                    MinimapBtnVisual::Icon(UiIcon::ChevronUp, 12.0),
                )
                .clicked()
                {
                    action.toggle_minimap_requested = true;
                }
            });
        },
    );

    let mut plot_rect = Rect::NOTHING;
    let mut plot_resp: Option<egui::Response> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(COL_GAP, 0.0);
        let (pr, presp) =
            ui.allocate_exact_size(Vec2::new(PLOT_W, PLOT_H), Sense::click_and_drag());
        presp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Canvas Minimap Viewport")
        });
        plot_rect = pr;
        plot_resp = Some(presp);

        ui.allocate_ui_with_layout(
            Vec2::new(BTN_COL_W, PLOT_H),
            egui::Layout::top_down(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if show_centered_minimap_button(
                    ui,
                    "Minimap Zoom In",
                    "Zoom In",
                    BG_SURFACE_CARD,
                    BORDER_SUBTLE,
                    MinimapBtnVisual::Text("+"),
                )
                .clicked()
                {
                    tab.zoom_by(1.15);
                }
                if show_centered_minimap_button(
                    ui,
                    "Minimap Zoom Out",
                    "Zoom Out",
                    BG_SURFACE_CARD,
                    BORDER_SUBTLE,
                    MinimapBtnVisual::Text("−"),
                )
                .clicked()
                {
                    tab.zoom_by(1.0 / 1.15);
                }
                if show_centered_minimap_button(
                    ui,
                    "Minimap Center Origin",
                    "Center Origin (0,0)",
                    BG_SURFACE_CARD,
                    BORDER_SUBTLE,
                    MinimapBtnVisual::Icon(UiIcon::CenterOrigin, 13.0),
                )
                .clicked()
                {
                    tab.center_origin();
                }
            },
        );
    });

    let Some(plot_resp) = plot_resp else {
        return;
    };
    let drag_bounds_id = ui.make_persistent_id("canvas_minimap_drag_bounds");
    let world_bounds = if plot_resp.dragged() {
        ui.ctx()
            .data(|d| d.get_temp::<Rect>(drag_bounds_id))
            .unwrap_or_else(|| minimap_world_bounds(canvas_rect, tab))
    } else {
        let bounds = minimap_world_bounds(canvas_rect, tab);
        if plot_resp.drag_started() {
            ui.ctx().data_mut(|d| d.insert_temp(drag_bounds_id, bounds));
        }
        bounds
    };
    if !plot_resp.dragged() {
        ui.ctx().data_mut(|d| d.remove::<Rect>(drag_bounds_id));
    }

    let inner = plot_rect.shrink(6.0);
    let scale = (inner.width() / world_bounds.width().max(1.0))
        .min(inner.height() / world_bounds.height().max(1.0));
    let map_origin = inner.center() - world_bounds.center().to_vec2() * scale;

    if (plot_resp.clicked() || plot_resp.dragged())
        && let Some(ptr) = plot_resp.interact_pointer_pos()
    {
        let world_pos = ((ptr - map_origin) / scale).to_pos2();
        tab.view.center = world_pos.to_vec2();
    }

    draw_minimap_contents(ui, plot_rect, canvas_rect, tab, map_origin, scale);
}

fn minimap_world_bounds(canvas_rect: Rect, tab: &WorkflowTabState) -> Rect {
    let vp_min = screen_to_world(canvas_rect, &tab.view, canvas_rect.min);
    let vp_max = screen_to_world(canvas_rect, &tab.view, canvas_rect.max);
    let mut bounds = Rect::from_min_max(vp_min, vp_max);
    for (id, node) in &tab.project.nodes {
        let (w, h) = estimate_node_size_with_devices(
            node,
            tab.collapsed_nodes.contains(id),
            &tab.cached_devices,
        );
        let nrect = Rect::from_min_size(Pos2::new(node.x, node.y), Vec2::new(w, h));
        bounds = bounds.union(nrect);
    }
    let min_span = Vec2::new(900.0, 560.0);
    let cur = bounds.size();
    let expand = Vec2::new(
        ((min_span.x - cur.x).max(0.0) * 0.5) + cur.x * 0.08,
        ((min_span.y - cur.y).max(0.0) * 0.5) + cur.y * 0.08,
    );
    bounds.expand2(expand)
}

fn draw_minimap_contents(
    ui: &Ui,
    plot_rect: Rect,
    canvas_rect: Rect,
    tab: &WorkflowTabState,
    map_origin: Pos2,
    scale: f32,
) {
    let painter = ui.painter_at(plot_rect);
    painter.rect(
        plot_rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(0x0E, 0x0D, 0x0C, 225),
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    let to_map = |world: Pos2| -> Pos2 { map_origin + world.to_vec2() * scale };

    for conn in &tab.project.connections {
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
        let m0 = to_map(p0_w);
        let m3 = to_map(p3_w);
        let meter_active = tab
            .meters
            .get(&conn.src_node)
            .is_some_and(|m| m.rms_left > 0.003 || m.rms_right > 0.003);
        let wire_col = if tab.selected_conns.contains(conn) {
            ACCENT_AMBER
        } else if meter_active {
            Color32::from_rgba_unmultiplied(
                WIRE_ACTIVE_COLOR.r(),
                WIRE_ACTIVE_COLOR.g(),
                WIRE_ACTIVE_COLOR.b(),
                185,
            )
        } else {
            Color32::from_rgba_unmultiplied(
                WIRE_IDLE_COLOR.r(),
                WIRE_IDLE_COLOR.g(),
                WIRE_IDLE_COLOR.b(),
                115,
            )
        };
        let tangent = ((m3.x - m0.x).abs() * 0.42).max(6.0);
        let m1 = Pos2::new(m0.x + tangent, m0.y);
        let m2 = Pos2::new(m3.x - tangent, m3.y);
        painter.add(CubicBezierShape::from_points_stroke(
            [m0, m1, m2, m3],
            false,
            Color32::TRANSPARENT,
            Stroke::new(1.0, wire_col),
        ));
    }

    for (id, node) in &tab.project.nodes {
        let (w, h) = estimate_node_size_with_devices(
            node,
            tab.collapsed_nodes.contains(id),
            &tab.cached_devices,
        );
        let m_min = to_map(Pos2::new(node.x, node.y));
        let m_size = Vec2::new((w * scale).max(6.0), (h * scale).max(4.0));
        let nrect = Rect::from_min_size(m_min, m_size);
        let accent = node_accent_color(node.node_type);
        let selected = tab.selected_nodes.contains(id);
        let fill = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if selected { 85 } else { 42 },
        );
        let border = if selected {
            Stroke::new(1.25, ACCENT_AMBER)
        } else {
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 175),
            )
        };
        painter.rect(nrect, CornerRadius::same(2), fill, border, egui::StrokeKind::Inside);
    }

    if tab.project.nodes.is_empty() {
        painter.text(
            Pos2::new(plot_rect.center().x, plot_rect.top() + 12.0),
            egui::Align2::CENTER_CENTER,
            "No nodes",
            egui::FontId::proportional(9.5),
            TEXT_MUTED,
        );
    }

    let vp_min = to_map(screen_to_world(canvas_rect, &tab.view, canvas_rect.min));
    let vp_max = to_map(screen_to_world(canvas_rect, &tab.view, canvas_rect.max));
    let vp_rect = Rect::from_min_max(vp_min, vp_max);
    painter.rect(
        vp_rect,
        CornerRadius::same(2),
        Color32::from_rgba_unmultiplied(ACCENT_AMBER.r(), ACCENT_AMBER.g(), ACCENT_AMBER.b(), 24),
        Stroke::new(
            1.25,
            Color32::from_rgba_unmultiplied(ACCENT_AMBER.r(), ACCENT_AMBER.g(), ACCENT_AMBER.b(), 195),
        ),
        egui::StrokeKind::Inside,
    );
}

fn show_canvas_mode_row(
    ui: &mut Ui,
    icon: UiIcon,
    label: &str,
    shortcut: &str,
    active: bool,
) -> egui::Response {
    let row_h = 32.0;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
    let hovered = resp.hovered();
    let bg = if active {
        Color32::from_rgb(0x36, 0x33, 0x2F)
    } else if hovered {
        Color32::from_rgb(0x2A, 0x27, 0x24)
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(15.0),
    );
    ui_icon_image(icon, 15.0).paint_at(ui, icon_rect);
    let text_col = if active || hovered {
        TEXT_PRIMARY
    } else {
        TEXT_INPUT
    };
    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        text_col,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 12.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        shortcut,
        egui::FontId::proportional(11.0),
        TEXT_SECONDARY,
    );
    let label_owned = label.to_owned();
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &label_owned));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn show_floating_canvas_bar(
    ui: &mut Ui,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    hand_pan_mode: bool,
    action: &mut CanvasAction,
) -> Rect {
    let area_resp = egui::Area::new(ui.make_persistent_id("canvas_floating_bar"))
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(Pos2::new(canvas_rect.right() - 10.0, canvas_rect.bottom() - 10.0))
        .fade_in(false)
        .order(Order::Foreground)
        .show(ui.ctx(), |ui| {
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(0x17, 0x16, 0x15, 235))
                .stroke(Stroke::new(1.0, BORDER_STRONG))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(5, 4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.horizontal(|ui| {
                        let mode_icon = if hand_pan_mode {
                            UiIcon::PanHand
                        } else {
                            UiIcon::SelectPointer
                        };
                        let mode_tip = if hand_pan_mode {
                            "Hand (H) — pan canvas without selecting nodes"
                        } else {
                            "Select (V) — select and move nodes"
                        };
                        let mode_resp = studio_button(
                            ui,
                            ButtonStyle {
                                idle_bg: Color32::from_rgb(0x36, 0x33, 0x2F),
                                hover_bg: Color32::from_rgb(0x43, 0x3F, 0x3A),
                                pressed_bg: BG_PRESSED,
                                idle_border: Color32::TRANSPARENT,
                                hover_border: Color32::TRANSPARENT,
                                idle_fg: TEXT_PRIMARY,
                                hover_fg: Color32::WHITE,
                                padding: Vec2::ZERO,
                                min_size: Vec2::new(26.0, 26.0),
                                corner: 6,
                                enabled: true,
                            },
                            ui_icon_image(mode_icon, 14.0),
                        )
                        .on_hover_text(mode_tip);
                        mode_resp.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                "Canvas Pointer Mode",
                            )
                        });
                        if mode_resp.clicked() {
                            action.set_hand_mode = Some(!hand_pan_mode);
                        }

                        let chev_resp = studio_button(
                            ui,
                            ButtonStyle {
                                idle_bg: Color32::TRANSPARENT,
                                hover_bg: BG_HOVER,
                                pressed_bg: BG_PRESSED,
                                idle_border: Color32::TRANSPARENT,
                                hover_border: Color32::TRANSPARENT,
                                idle_fg: TEXT_SECONDARY,
                                hover_fg: TEXT_PRIMARY,
                                padding: Vec2::ZERO,
                                min_size: Vec2::new(16.0, 26.0),
                                corner: 5,
                                enabled: true,
                            },
                            ui_icon_image(UiIcon::ChevronDown, 10.0),
                        )
                        .on_hover_text("Switch Canvas Tool");
                        chev_resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, "Canvas Mode Menu")
                        });
                        egui::Popup::from_toggle_button_response(&chev_resp)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .gap(8.0)
                            .frame(
                                Frame::NONE
                                    .fill(MENU_BG)
                                    .stroke(Stroke::new(1.0, MENU_BORDER))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(6)),
                            )
                            .show(|ui| {
                                ui.set_width(148.0);
                                ui.spacing_mut().item_spacing.y = 2.0;
                                if show_canvas_mode_row(
                                    ui,
                                    UiIcon::SelectPointer,
                                    "Select",
                                    "V",
                                    !hand_pan_mode,
                                )
                                .clicked()
                                {
                                    action.set_hand_mode = Some(false);
                                    ui.close();
                                }
                                if show_canvas_mode_row(
                                    ui,
                                    UiIcon::PanHand,
                                    "Hand",
                                    "H",
                                    hand_pan_mode,
                                )
                                .clicked()
                                {
                                    action.set_hand_mode = Some(true);
                                    ui.close();
                                }
                            });

                        let (sep_rect, _) =
                            ui.allocate_exact_size(Vec2::new(8.0, 26.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(sep_rect.center().x, sep_rect.top() + 5.0),
                                Pos2::new(sep_rect.center().x, sep_rect.bottom() - 5.0),
                            ],
                            Stroke::new(1.0, BORDER_STRONG),
                        );

                        let fit_resp = studio_button(
                            ui,
                            ButtonStyle {
                                idle_bg: Color32::TRANSPARENT,
                                hover_bg: BG_HOVER,
                                pressed_bg: BG_PRESSED,
                                idle_border: Color32::TRANSPARENT,
                                hover_border: Color32::TRANSPARENT,
                                idle_fg: TEXT_SECONDARY,
                                hover_fg: TEXT_PRIMARY,
                                padding: Vec2::ZERO,
                                min_size: Vec2::new(26.0, 26.0),
                                corner: 5,
                                enabled: true,
                            },
                            ui_icon_image(UiIcon::ZoomFit, 14.0),
                        )
                        .on_hover_text("Fit");
                        fit_resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, "Fit")
                        });
                        if fit_resp.clicked() {
                            tab.zoom_fit();
                        }

                        let float_btn =
                            |ui: &mut Ui, label: &str, min_w: f32, pad_x: f32, tip: &str| {
                                studio_button(
                                    ui,
                                    ButtonStyle {
                                        idle_bg: Color32::TRANSPARENT,
                                        hover_bg: BG_HOVER,
                                        pressed_bg: BG_PRESSED,
                                        idle_border: Color32::TRANSPARENT,
                                        hover_border: Color32::TRANSPARENT,
                                        idle_fg: TEXT_SECONDARY,
                                        hover_fg: TEXT_PRIMARY,
                                        padding: Vec2::new(pad_x, 0.0),
                                        min_size: Vec2::new(min_w, 26.0),
                                        corner: 5,
                                        enabled: true,
                                    },
                                    RichText::new(label).size(11.0),
                                )
                                .on_hover_text(tip)
                            };
                        if float_btn(ui, "−", 26.0, 0.0, "Zoom Out").clicked() {
                            tab.zoom_by(1.0 / 1.15);
                        }
                        let pct = (tab.view.zoom * 100.0).round() as u32;
                        let pct_lbl = format!("{pct}%");
                        if float_btn(ui, &pct_lbl, 46.0, 7.0, "Reset Zoom (100%)").clicked() {
                            tab.reset_zoom();
                        }
                        if float_btn(ui, "+", 26.0, 0.0, "Zoom In").clicked() {
                            tab.zoom_by(1.15);
                        }
                    });
                });
        });
    area_resp.response.rect
}

fn handle_secondary_press_selection(
    ui: &Ui,
    rect: Rect,
    pointer_pos: Option<Pos2>,
    tab: &mut WorkflowTabState,
    hand_pan_mode: bool,
) {
    if hand_pan_mode || egui::Popup::is_any_open(ui.ctx()) {
        return;
    }
    let secondary = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
    let Some(pos) = pointer_pos.filter(|p| secondary && rect.contains(*p)) else {
        return;
    };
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

fn node_at_screen_pos(rect: Rect, tab: &WorkflowTabState, pos: Pos2) -> Option<u64> {
    tab.project
        .nodes
        .iter()
        .rev()
        .find_map(|(&id, n)| {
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

fn wire_at_screen_pos(rect: Rect, tab: &WorkflowTabState, pos: Pos2) -> Option<ConnectionModel> {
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

fn handle_canvas_navigation(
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

fn build_hand_cursor_image(pattern: [&str; 24]) -> egui::CustomCursorImage {
    let mut rgba = vec![0u8; 24 * 24 * 4];
    for (y, row) in pattern.iter().enumerate() {
        for (x, ch) in row.bytes().take(24).enumerate() {
            let idx = (y * 24 + x) * 4;
            match ch {
                b'#' => {
                    rgba[idx] = 0x10;
                    rgba[idx + 1] = 0x10;
                    rgba[idx + 2] = 0x10;
                    rgba[idx + 3] = 0xFF;
                }
                b'W' => {
                    rgba[idx] = 0xFF;
                    rgba[idx + 1] = 0xFF;
                    rgba[idx + 2] = 0xFF;
                    rgba[idx + 3] = 0xFF;
                }
                _ => {}
            }
        }
    }
    egui::CustomCursorImage {
        rgba: Arc::from(rgba),
        size: [24, 24],
        hotspot: [11, 11],
    }
}

fn hand_cursor_image(dragging: bool) -> egui::CustomCursorImage {
    static OPEN_HAND: OnceLock<egui::CustomCursorImage> = OnceLock::new();
    static GRAB_HAND: OnceLock<egui::CustomCursorImage> = OnceLock::new();

    if dragging {
        GRAB_HAND
            .get_or_init(|| {
                build_hand_cursor_image([
                    "........................",
                    "........................",
                    "........................",
                    "........................",
                    "......###.###.###.......",
                    ".....#WWW#WWW#WWW##.....",
                    "....#WWWW#WWW#WWW#W#....",
                    "....#WWWW#WWW#WWW#WW#...",
                    "...#WW#WWWWWWWWWWWWW#...",
                    "..#WWW#WWWWWWWWWWWWW#...",
                    "..#WWWWWWWWWWWWWWWWW#...",
                    "...#WWWWWWWWWWWWWWWW#...",
                    "...#WWWWWWWWWWWWWWWW#...",
                    "....#WWWWWWWWWWWWWW#....",
                    "....#WWWWWWWWWWWWWW#....",
                    ".....#WWWWWWWWWWWW#.....",
                    ".....#WWWWWWWWWWWW#.....",
                    "......#WWWWWWWWWW#......",
                    "......#WWWWWWWWWW#......",
                    ".......##########.......",
                    "........................",
                    "........................",
                    "........................",
                    "........................",
                ])
            })
            .clone()
    } else {
        OPEN_HAND
            .get_or_init(|| {
                build_hand_cursor_image([
                    "........................",
                    "..........##............",
                    ".........#WW#...........",
                    "......##.#WW#.##........",
                    ".....#WW##WW##WW#.......",
                    ".....#WW##WW##WW#.##....",
                    ".....#WW##WW##WW##WW#...",
                    ".....#WW##WW##WW##WW#...",
                    "..##.#WW##WW##WW##WW#...",
                    ".#WW##WW##WW##WW##WW#...",
                    ".#WWWWWWWWWWWWWWWWWW#...",
                    "..#WWWWWWWWWWWWWWWWW#...",
                    "..#WWWWWWWWWWWWWWWWW#...",
                    "...#WWWWWWWWWWWWWWWW#...",
                    "...#WWWWWWWWWWWWWWWW#...",
                    "....#WWWWWWWWWWWWWW#....",
                    "....#WWWWWWWWWWWWWW#....",
                    ".....#WWWWWWWWWWWW#.....",
                    ".....#WWWWWWWWWWWW#.....",
                    "......#WWWWWWWWWW#......",
                    "......#WWWWWWWWWW#......",
                    ".......##########.......",
                    "........................",
                    "........................",
                ])
            })
            .clone()
    }
}

fn set_hand_cursor(ui: &Ui, dragging: bool) {
    ui.ctx().set_cursor_icon(if dragging {
        egui::CursorIcon::Grabbing
    } else {
        egui::CursorIcon::Grab
    });
    ui.ctx().set_cursor_image(Some(hand_cursor_image(dragging)));
}

fn draw_wires(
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

fn draw_and_interact_node(
    ui: &mut Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    node_id: u64,
    pointer_pos: Option<Pos2>,
    hand_pan_mode: bool,
) -> Option<(u64, PortSide, usize)> {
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
    let accent = node_accent_color(node_snapshot.node_type);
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

    if !hand_pan_mode {
        let card_resp = ui.interact(
            node_rect,
            ui.make_persistent_id(("node_card_bg", node_id)),
            Sense::click_and_drag(),
        );
        let hdr_id = ui.make_persistent_id(("node_hdr", node_id));
        let hdr_resp = ui.interact(header_rect, hdr_id, Sense::click_and_drag());
        handle_node_card_interaction(ui, tab, node_id, header_rect, &hdr_resp, &card_resp);
    }

    draw_node_header_contents(painter, ui, header_rect, tab, &node_snapshot, accent, selected);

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

fn draw_node_header_contents(
    painter: &egui::Painter,
    ui: &mut Ui,
    header_rect: Rect,
    tab: &WorkflowTabState,
    node: &NodeModel,
    accent: Color32,
    selected: bool,
) {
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

fn draw_node_body_controls(
    ui: &mut Ui,
    canvas_rect: Rect,
    node_rect: Rect,
    header_h: f32,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
) {
    let z = tab.view.zoom;
    if z < 0.45 {
        return;
    }
    let spec = snapshot.node_type.spec();
    let port_rows = spec.input_ports.len().max(spec.output_ports.len()).max(1);
    let port_h = if port_rows <= 1 {
        6.0
    } else {
        5.0 + port_rows as f32 * NODE_PORT_ROW_HEIGHT
    };
    let body_top = node_rect.min.y + header_h + port_h * z;
    let pad = (8.5 * z).clamp(4.5, 11.0);
    let body_rect = Rect::from_min_max(
        Pos2::new(node_rect.min.x + pad, body_top),
        Pos2::new(node_rect.max.x - pad, node_rect.max.y - 5.0 * z),
    );
    if !canvas_rect.intersects(body_rect) || body_rect.height() < 14.0 {
        return;
    }

    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .id_salt(("node_body", snapshot.id)),
    );
    body_ui.set_clip_rect(body_rect.intersect(canvas_rect));
    body_ui.spacing_mut().item_spacing = Vec2::new((4.5 * z).clamp(2.5, 10.0), (3.5 * z).clamp(2.0, 8.0));
    body_ui.spacing_mut().button_padding = Vec2::new((5.0 * z).clamp(2.5, 12.0), (2.5 * z).clamp(1.5, 7.0));
    let font_sz = (9.5 * z).clamp(6.5, 24.0);

    let nid = snapshot.id;
    if node_needs_device_selector(snapshot.node_type) {
        render_device_selector(&mut body_ui, tab, snapshot, font_sz, z);
    }
    if snapshot.node_type == NodeType::AppCapture {
        render_process_selector(&mut body_ui, tab, snapshot, font_sz, z);
    }
    if snapshot.node_type == NodeType::AudioPlayer {
        render_player_controls(&mut body_ui, tab, snapshot, font_sz, z);
    }
    if snapshot.node_type == NodeType::FileRecording {
        render_recording_controls(&mut body_ui, tab, snapshot, font_sz, z);
    }
    if node_supports_volume(snapshot.node_type) {
        render_volume_control(&mut body_ui, tab, nid, snapshot.volume, font_sz, z);
    }
    if snapshot.node_type == NodeType::Gain {
        render_gain_control(&mut body_ui, tab, nid, snapshot.gain_db, font_sz, z);
    }
    if snapshot.node_type == NodeType::ChannelMap {
        render_channel_map_controls(&mut body_ui, tab, snapshot, font_sz, z);
    }
    if snapshot.node_type == NodeType::Equalizer {
        render_eq_controls(&mut body_ui, tab, snapshot, font_sz, z);
    }
    if node_supports_mute(snapshot.node_type) {
        render_mute_control(
            &mut body_ui,
            tab,
            nid,
            snapshot.muted,
            snapshot.node_type == NodeType::Mute,
            font_sz,
            z,
        );
    }
}

fn fixed_row_label(ui: &mut Ui, text: &str, w: f32, font_sz: f32, align: Align) {
    ui.allocate_ui_with_layout(Vec2::new(w, (font_sz * 1.6).max(14.0)), egui::Layout::left_to_right(Align::Center), |ui| {
        if align == Align::Max {
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    egui::Label::new(RichText::new(text).size(font_sz).color(TEXT_INPUT))
                        .selectable(false),
                );
            });
        } else {
            ui.add(
                egui::Label::new(RichText::new(text).size(font_sz).color(TEXT_SECONDARY))
                    .selectable(false),
            );
        }
    });
}

fn render_device_selector(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
    font_sz: f32,
    zoom: f32,
) {
    let entries = build_device_combo_entries(snapshot, &tab.cached_devices);
    let sel_idx = entries
        .iter()
        .position(|e| e.device_id == snapshot.device_id);
    let current_label = sel_idx
        .and_then(|i| entries.get(i))
        .map_or_else(|| "<Unassigned>".to_owned(), |e| e.label.clone());
    let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();

    let lbl_w = 40.0 * zoom.clamp(0.65, 1.5);
    let combo_w = (ui.available_width() - lbl_w - 5.0 * zoom).max(48.0);
    let fkey = format!("dev_{}", snapshot.id);
    let mut filter_buf = tab.combo_filters.remove(&fkey).unwrap_or_default();
    let mut chosen_idx = None;
    ui.horizontal(|ui| {
        fixed_row_label(ui, "Device", lbl_w, font_sz, Align::Min);
        chosen_idx = studio_combo_box(
            ui,
            &fkey,
            &current_label,
            &labels,
            sel_idx,
            &mut filter_buf,
            combo_w,
            font_sz,
            zoom,
        );
    });
    tab.combo_filters.insert(fkey, filter_buf);

    if let Some(idx) = chosen_idx
        && let Some(entry) = entries.get(idx)
        && entry.device_id != snapshot.device_id
    {
        let before = tab.project.clone();
        if let Some(node) = tab.project.nodes.get_mut(&snapshot.id) {
            node.device_id = entry.device_id.clone();
            node.device_name = entry.device_name.clone();
            node.device_available = true;
        }
        tab.commit_edit("Change Device", before);
    }
    if !snapshot.device_available && !snapshot.device_id.is_empty() {
        let lbl = if snapshot.device_name.is_empty() {
            &snapshot.device_id
        } else {
            &snapshot.device_name
        };
        let offline_txt = format!("Offline: {lbl}");
        studio_truncated_label(
            ui,
            &offline_txt,
            egui::FontId::proportional(font_sz * 0.9),
            STATUS_YELLOW,
            Some(&offline_txt),
            false,
        );
    } else if let Some(msg) = virtual_driver_missing_text(snapshot.node_type, &tab.cached_devices) {
        ui.label(
            RichText::new("Install VirtualDrivers/Virtual-Audio-Driver")
                .size(font_sz * 0.9)
                .color(Color32::from_rgb(0xFC, 0xBB, 0x00)),
        )
        .on_hover_text(msg);
    }
}

fn render_process_selector(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
    font_sz: f32,
    zoom: f32,
) {
    let entries = build_process_combo_entries(snapshot, &tab.cached_processes);
    let sel_idx = entries
        .iter()
        .position(|e| e.pid == snapshot.pid && !e.exe_name.is_empty())
        .or_else(|| entries.iter().position(|e| e.exe_name == snapshot.process_name && !e.exe_name.is_empty()));
    let current_label = sel_idx
        .and_then(|i| entries.get(i))
        .map_or_else(|| "<Select running process...>".to_owned(), |e| e.label.clone());
    let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();

    let lbl_w = 26.0 * zoom.clamp(0.65, 1.5);
    let combo_w = (ui.available_width() - lbl_w - 5.0 * zoom).max(48.0);
    let fkey = format!("proc_{}", snapshot.id);
    let mut filter_buf = tab.combo_filters.remove(&fkey).unwrap_or_default();
    let mut chosen_idx = None;
    ui.horizontal(|ui| {
        fixed_row_label(ui, "App", lbl_w, font_sz, Align::Min);
        chosen_idx = studio_combo_box(
            ui,
            &fkey,
            &current_label,
            &labels,
            sel_idx,
            &mut filter_buf,
            combo_w,
            font_sz,
            zoom,
        );
    });
    tab.combo_filters.insert(fkey, filter_buf);

    if snapshot.pid > 0 && snapshot.capture_pid > 0 && snapshot.capture_pid != snapshot.pid {
        ui.label(
            RichText::new(format!("Audio child PID {}", snapshot.capture_pid))
                .size(font_sz * 0.88)
                .color(TEXT_SECONDARY),
        );
    }

    if let Some(idx) = chosen_idx
        && let Some(entry) = entries.get(idx)
        && (entry.pid != snapshot.pid || entry.exe_name != snapshot.process_name)
    {
        let before = tab.project.clone();
        let cap_pid = crate::core::resolve_capture_pid_for_process(entry.pid, &tab.cached_processes);
        if let Some(node) = tab.project.nodes.get_mut(&snapshot.id) {
            node.pid = entry.pid;
            node.capture_pid = cap_pid;
            node.process_name = entry.exe_name.clone();
        }
        tab.commit_edit("Change Application", before);
    }
}

fn render_player_controls(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
    font_sz: f32,
    zoom: f32,
) {
    let sc = zoom.clamp(0.65, 1.5);
    let mut new_path: Option<String> = None;
    let has_file = !snapshot.file_path.trim().is_empty();
    let file_name = std::path::Path::new(&snapshot.file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|_| has_file)
        .unwrap_or("Select audio file...");

    let row_w = ui.available_width();
    let lbl_w = 22.0 * sc;
    let browse_sz = Vec2::new(22.0 * sc, 20.0 * sc);
    ui.horizontal(|ui| {
        fixed_row_label(ui, "File", lbl_w, font_sz, Align::Min);
        let box_w = (row_w - lbl_w - browse_sz.x - 10.0 * sc).max(44.0);
        ui.allocate_ui_with_layout(
            Vec2::new(box_w, 19.0 * sc),
            egui::Layout::left_to_right(Align::Center),
            |ui| {
                Frame::NONE
                    .fill(BG_WIDGET)
                    .stroke(Stroke::new(1.0, BORDER_STRONG))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric((5.0 * sc) as i8, (2.5 * sc) as i8))
                    .show(ui, |ui| {
                        ui.set_width((box_w - 12.0 * sc).max(28.0));
                        studio_truncated_label(
                            ui,
                            file_name,
                            egui::FontId::proportional((9.0 * zoom).clamp(6.5, 20.0)),
                            if has_file { TEXT_INPUT } else { crate::ui::theme::TEXT_MUTED },
                            Some(if has_file { snapshot.file_path.as_str() } else { file_name }),
                            has_file,
                        );
                    });
            },
        );
        if studio_button(
            ui,
            ButtonStyle {
                idle_bg: Color32::TRANSPARENT,
                hover_bg: Color32::from_rgb(0x2D, 0x2A, 0x27),
                pressed_bg: BG_PRESSED,
                idle_border: Color32::TRANSPARENT,
                hover_border: Color32::TRANSPARENT,
                idle_fg: TEXT_SECONDARY,
                hover_fg: TEXT_PRIMARY,
                padding: Vec2::splat(2.0 * sc),
                min_size: browse_sz,
                corner: 5,
                enabled: true,
            },
            ui_icon_image(UiIcon::Folder, (12.0 * zoom).clamp(8.0, 20.0)),
        )
        .on_hover_text("Browse audio file (.wav, .mp3, .flac, etc.)")
        .clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Audio Files", &["wav", "mp3", "flac", "ogg", "opus", "aac", "m4a", "aiff"])
                .pick_file()
        {
            new_path = Some(path.to_string_lossy().into_owned());
        }
    });
    if let Some(p) = new_path {
        let before = tab.project.clone();
        tab.engine.player_stop(snapshot.id);
        if let Some(node) = tab.project.nodes.get_mut(&snapshot.id) {
            node.file_path = p;
        }
        tab.commit_edit("Select Audio File", before);
    }

    let status = tab.player_statuses.get(&snapshot.id).cloned().unwrap_or_default();
    let icon_sz = (10.0 * zoom).clamp(7.0, 18.0);
    ui.horizontal(|ui| {
        let play_idle = if status.playing { ACCENT_AMBER_HOVER } else { ACCENT_AMBER };
        let play_hover = if status.playing {
            Color32::from_rgb(0xFF, 0xB1, 0x52)
        } else {
            ACCENT_AMBER_HOVER
        };
        let (btn_icon, btn_lbl, btn_tip) = if status.playing {
            (UiIcon::PlayerPause, "Pause", "Pause audio playback")
        } else {
            (
                UiIcon::PlayerPlay,
                "Play",
                if status.paused {
                    "Resume audio playback"
                } else {
                    "Play audio file"
                },
            )
        };
        if studio_button(
            ui,
            ButtonStyle {
                idle_bg: play_idle,
                hover_bg: play_hover,
                pressed_bg: Color32::from_rgb(0xD9, 0x82, 0x1E),
                idle_border: Color32::TRANSPARENT,
                hover_border: Color32::TRANSPARENT,
                idle_fg: Color32::WHITE,
                hover_fg: Color32::WHITE,
                padding: Vec2::new(9.5 * sc, 3.5 * sc),
                min_size: Vec2::new(60.0 * sc, 20.0 * sc),
                corner: 5,
                enabled: true,
            },
            (ui_icon_image(btn_icon, icon_sz), RichText::new(btn_lbl).strong().size(font_sz)),
        )
        .on_hover_text(btn_tip)
        .clicked()
        {
            let mut path = snapshot.file_path.clone();
            if path.is_empty()
                && let Some(picked) = rfd::FileDialog::new()
                    .add_filter("Audio Files", &["wav", "mp3", "flac", "ogg", "opus", "aac", "m4a", "aiff"])
                    .pick_file()
            {
                path = picked.to_string_lossy().into_owned();
                let before = tab.project.clone();
                if let Some(n) = tab.project.nodes.get_mut(&snapshot.id) {
                    n.file_path = path.clone();
                }
                tab.commit_edit("Select Audio File", before);
            }
            if !path.is_empty() {
                if !status.playing && !tab.engine.is_running() {
                    tab.apply_graph();
                    tab.engine.start();
                    tab.stats = tab.engine.get_stats();
                }
                let _ = tab
                    .engine
                    .player_toggle_play_pause(snapshot.id, &path, snapshot.loop_playback);
                tab.player_statuses = tab.engine.all_player_statuses();
            }
        }

        let (loop_bg, loop_hov, loop_bdr, loop_fg, loop_txt, loop_bold) = if snapshot.loop_playback {
            (LOOP_ON_BG, LOOP_ON_HOVER_BG, LOOP_ON_BORDER, LOOP_ON_TEXT, "Loop: On", true)
        } else {
            (
                BG_HOVER,
                Color32::from_rgb(0x34, 0x30, 0x2C),
                WIDGET_OUTLINE,
                TEXT_SECONDARY,
                "Loop: Off",
                false,
            )
        };
        let mut loop_rt = RichText::new(loop_txt).size(font_sz);
        if loop_bold {
            loop_rt = loop_rt.strong();
        }
        if studio_button(
            ui,
            ButtonStyle {
                idle_bg: loop_bg,
                hover_bg: loop_hov,
                pressed_bg: BG_PRESSED,
                idle_border: loop_bdr,
                hover_border: if snapshot.loop_playback { LOOP_ON_BORDER } else { WIDGET_OUTLINE },
                idle_fg: loop_fg,
                hover_fg: if snapshot.loop_playback { loop_fg } else { TEXT_PRIMARY },
                padding: Vec2::new(8.5 * sc, 3.5 * sc),
                min_size: Vec2::new(60.0 * sc, 21.0 * sc),
                corner: 5,
                enabled: true,
            },
            loop_rt,
        )
        .on_hover_text("Toggle repeating playback loop")
        .clicked()
        {
            let before = tab.project.clone();
            let next_loop = !snapshot.loop_playback;
            if let Some(node) = tab.project.nodes.get_mut(&snapshot.id) {
                node.loop_playback = next_loop;
            }
            tab.engine.player_set_loop(snapshot.id, next_loop);
            tab.commit_edit("Toggle Loop", before);
        }

        let (st_text, st_col) = if let Some(err) = status.last_error.as_deref().filter(|e| !e.is_empty()) {
            let truncated: String = err.chars().take(22).collect();
            let short = if err.chars().count() > 22 {
                format!("Err: {truncated}...")
            } else {
                format!("Err: {err}")
            };
            (short, STATUS_RED)
        } else if status.playing {
            (format!("{:.0}%", status.progress * 100.0), STATUS_GREEN)
        } else if status.paused {
            (format!("Paused {:.0}%", status.progress * 100.0), STATUS_YELLOW)
        } else if status.finished {
            ("Finished".to_owned(), Color32::from_rgb(0x9E, 0x98, 0x90))
        } else {
            ("Ready".to_owned(), Color32::from_rgb(0x9E, 0x98, 0x90))
        };
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let lbl = ui.label(RichText::new(st_text).size((9.0 * zoom).clamp(6.5, 20.0)).color(st_col));
            if let Some(err) = status.last_error.as_deref().filter(|e| !e.is_empty()) {
                lbl.on_hover_text(err);
            }
        });
    });
}

fn render_recording_controls(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
    font_sz: f32,
    zoom: f32,
) {
    let sc = zoom.clamp(0.65, 1.5);
    let mut path_buf = tab
        .recording_path_bufs
        .remove(&snapshot.id)
        .unwrap_or_else(|| snapshot.file_path.clone());
    let mut committed: Option<String> = None;
    let mut keep_editing = false;
    ui.horizontal(|ui| {
        let btn_w = 50.0 * sc;
        let mut te = ui.add(
            TextEdit::singleline(&mut path_buf)
                .hint_text("recording.wav...")
                .font(egui::FontId::proportional(font_sz))
                .desired_width((ui.available_width() - btn_w - 5.0 * sc).max(52.0)),
        );
        keep_editing = te.has_focus();
        if !keep_editing && !snapshot.file_path.trim().is_empty() {
            te = te.on_hover_text(&snapshot.file_path);
        }
        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if (te.lost_focus() || enter) && path_buf != snapshot.file_path {
            committed = Some(path_buf.clone());
        }
        if studio_button(
            ui,
            ButtonStyle {
                idle_bg: Color32::from_rgb(0x2B, 0x28, 0x25),
                hover_bg: Color32::from_rgb(0x36, 0x32, 0x2E),
                pressed_bg: BG_PRESSED,
                idle_border: WIDGET_OUTLINE,
                hover_border: WIDGET_OUTLINE,
                idle_fg: TEXT_INPUT,
                hover_fg: TEXT_PRIMARY,
                padding: Vec2::new(7.0 * sc, 2.5 * sc),
                min_size: Vec2::new(btn_w, 20.0 * sc),
                corner: 5,
                enabled: true,
            },
            RichText::new("Browse").size(font_sz),
        )
        .clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("WAV Files", &["wav"])
                .set_file_name("phonoodle_recording.wav")
                .save_file()
        {
            let chosen = p.to_string_lossy().into_owned();
            path_buf = chosen.clone();
            committed = Some(chosen);
        }
    });
    if let Some(p) = committed {
        let before = tab.project.clone();
        if let Some(node) = tab.project.nodes.get_mut(&snapshot.id) {
            node.file_path = p.trim().to_owned();
        }
        tab.commit_edit("Set Recording Path", before);
    } else if keep_editing {
        tab.recording_path_bufs.insert(snapshot.id, path_buf);
    }
}

fn render_volume_control(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    node_id: u64,
    initial: f32,
    font_sz: f32,
    zoom: f32,
) {
    let sc = zoom.clamp(0.65, 1.5);
    let mut pct = (initial * 100.0).round();
    let lbl_w = 38.0 * sc;
    let val_w = 30.0 * sc;
    let sw = (ui.available_width() - lbl_w - val_w - 12.0 * sc).max(36.0);
    let slider_resp = ui
        .horizontal(|ui| {
            fixed_row_label(ui, "Volume", lbl_w, font_sz, Align::Min);
            let r = studio_slider(ui, &mut pct, 0.0, 200.0, sw, zoom);
            fixed_row_label(ui, &format!("{pct:.0}%"), val_w, font_sz, Align::Max);
            r
        })
        .inner;
    if slider_resp.drag_started() {
        tab.drag_before = Some(tab.project.clone());
    }
    if slider_resp.changed() {
        let before_single = if !slider_resp.dragged() && tab.drag_before.is_none() {
            Some(tab.project.clone())
        } else {
            None
        };
        let vol = (pct / 100.0).clamp(0.0, 2.0);
        if let Some(n) = tab.project.nodes.get_mut(&node_id) {
            n.volume = vol;
        }
        tab.engine.set_float_param(node_id, "volume", vol);
        if let Some(before) = before_single
            && before != tab.project
        {
            tab.commit_edit("Adjust Volume", before);
        }
    }
    if slider_resp.drag_stopped()
        && let Some(before) = tab.drag_before.take()
        && before != tab.project
    {
        tab.commit_edit("Adjust Volume", before);
    }
}

fn render_gain_control(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    node_id: u64,
    initial_db: f32,
    font_sz: f32,
    zoom: f32,
) {
    let sc = zoom.clamp(0.65, 1.5);
    let mut gain = initial_db;
    let lbl_w = 30.0 * sc;
    let val_w = 40.0 * sc;
    let sw = (ui.available_width() - lbl_w - val_w - 12.0 * sc).max(36.0);
    let slider_resp = ui
        .horizontal(|ui| {
            fixed_row_label(ui, "Gain", lbl_w, font_sz, Align::Min);
            let r = studio_slider(ui, &mut gain, -30.0, 30.0, sw, zoom);
            fixed_row_label(ui, &format!("{gain:+.1}dB"), val_w, font_sz, Align::Max);
            r
        })
        .inner;
    if slider_resp.drag_started() {
        tab.drag_before = Some(tab.project.clone());
    }
    if slider_resp.changed() {
        let before_single = if !slider_resp.dragged() && tab.drag_before.is_none() {
            Some(tab.project.clone())
        } else {
            None
        };
        if let Some(n) = tab.project.nodes.get_mut(&node_id) {
            n.gain_db = gain;
        }
        tab.engine.set_float_param(node_id, "gain_db", gain);
        if let Some(before) = before_single
            && before != tab.project
        {
            tab.commit_edit("Adjust Gain", before);
        }
    }
    if slider_resp.drag_stopped()
        && let Some(before) = tab.drag_before.take()
        && before != tab.project
    {
        tab.commit_edit("Adjust Gain", before);
    }
}

fn render_mute_control(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    node_id: u64,
    initial: bool,
    is_mute_node: bool,
    font_sz: f32,
    zoom: f32,
) {
    let mut muted = initial;
    let label = if is_mute_node { "Muted" } else { "Mute" };
    if studio_checkbox(ui, &mut muted, label, font_sz, zoom).changed() {
        let before = tab.project.clone();
        if let Some(n) = tab.project.nodes.get_mut(&node_id) {
            n.muted = muted;
        }
        tab.engine.set_int_param(node_id, "muted", i32::from(muted));
        tab.commit_edit("Toggle Mute", before);
    }
}

fn render_channel_map_controls(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
    font_sz: f32,
    zoom: f32,
) {
    let options = [(0, "0 (Left)"), (1, "1 (Right)")];
    let labels: Vec<String> = options.iter().map(|(_, s)| (*s).to_owned()).collect();
    let lbl_w = 42.0 * zoom.clamp(0.65, 1.5);
    let combo_w = (ui.available_width() - lbl_w - 5.0 * zoom).max(48.0);
    for (ch_idx, label) in [(0, "Left <-"), (1, "Right <-")] {
        let cur = snapshot.channel_map[ch_idx];
        let sel_idx = options.iter().position(|(v, _)| *v == cur);
        let cur_name = sel_idx.map_or("0 (Left)", |i| options[i].1);
        let fkey = format!("chmap_{}_{ch_idx}", snapshot.id);
        let mut filter_buf = tab.combo_filters.remove(&fkey).unwrap_or_default();
        let mut next = None;
        ui.horizontal(|ui| {
            fixed_row_label(ui, label, lbl_w, font_sz, Align::Min);
            if let Some(idx) = studio_combo_box(
                ui,
                &fkey,
                cur_name,
                &labels,
                sel_idx,
                &mut filter_buf,
                combo_w,
                font_sz,
                zoom,
            ) {
                let val = options[idx].0;
                if cur != val {
                    next = Some(val);
                }
            }
        });
        tab.combo_filters.insert(fkey, filter_buf);
        if let Some(val) = next {
            let before = tab.project.clone();
            if let Some(n) = tab.project.nodes.get_mut(&snapshot.id) {
                n.channel_map[ch_idx] = val;
            }
            let key = if ch_idx == 0 {
                "channel_map_l"
            } else {
                "channel_map_r"
            };
            tab.engine.set_int_param(snapshot.id, key, val);
            tab.commit_edit("Change Channel Map", before);
        }
    }
}

fn render_eq_controls(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
    font_sz: f32,
    zoom: f32,
) {
    let sc = zoom.clamp(0.65, 1.5);
    ui.label(
        RichText::new("Band Gains (-12 to +12 dB)")
            .size((9.0 * zoom).clamp(6.5, 20.0))
            .color(Color32::from_rgb(0x99, 0x99, 0x99)),
    );
    let lbl_w = 56.0 * sc;
    let val_w = 42.0 * sc;
    let sw = (ui.available_width() - lbl_w - val_w - 12.0 * sc).max(34.0);
    for (band, label) in EQ_BAND_LABELS.iter().enumerate() {
        ui.horizontal(|ui| {
            fixed_row_label(ui, label, lbl_w, font_sz, Align::Min);
            let mut val = snapshot.eq_gains_db[band];
            let resp = studio_slider(ui, &mut val, -12.0, 12.0, sw, zoom);
            if resp.drag_started() {
                tab.drag_before = Some(tab.project.clone());
            }
            if resp.changed() {
                let before_single = if !resp.dragged() && tab.drag_before.is_none() {
                    Some(tab.project.clone())
                } else {
                    None
                };
                if let Some(n) = tab.project.nodes.get_mut(&snapshot.id) {
                    n.eq_gains_db[band] = val;
                }
                let key = format!("eq_band_{band}");
                tab.engine.set_float_param(snapshot.id, &key, val);
                if let Some(before) = before_single
                    && before != tab.project
                {
                    tab.commit_edit("Adjust EQ", before);
                }
            }
            if resp.drag_stopped()
                && let Some(before) = tab.drag_before.take()
                && before != tab.project
            {
                tab.commit_edit("Adjust EQ", before);
            }
            fixed_row_label(ui, &format!("{val:+.1} dB"), val_w, font_sz, Align::Max);
        });
    }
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

fn handle_pending_wire_and_palette_drop(
    ui: &Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    pointer_pos: Option<Pos2>,
    tab: &mut WorkflowTabState,
    active_drag: &mut Option<PaletteDragPayload>,
    hovered_port: Option<(u64, PortSide, usize)>,
) {
    if let Some(pending) = tab.pending_wire {
        if let (Some(anchor_w), Some(cursor)) = (
            port_world_pos(
                &tab.project,
                &tab.collapsed_nodes,
                &tab.cached_devices,
                pending.node_id,
                pending.side,
                pending.port_idx,
            ),
            pointer_pos,
        ) {
            let anchor = world_to_screen(canvas_rect, &tab.view, anchor_w);
            let (p0, p3) = if pending.side == PortSide::Output {
                (anchor, cursor)
            } else {
                (cursor, anchor)
            };
            painter.add(cubic_wire_shape(
                p0,
                p3,
                tab.view.zoom,
                Stroke::new(2.5, ACCENT_AMBER),
            ));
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

#[allow(clippy::too_many_arguments)]
fn handle_box_select_and_context_menu(
    ui: &mut Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    canvas_resp: &egui::Response,
    tab: &mut WorkflowTabState,
    clipboard_has_data: bool,
    copy_requested: &mut bool,
    paste_requested: &mut bool,
) {
    if let Some(origin) = tab.box_select_origin
        && let Some(cur) = ui.input(|i| i.pointer.interact_pos())
    {
        let box_rect = Rect::from_two_pos(origin, cur);
        painter.rect_filled(
            box_rect,
            0.0,
            Color32::from_rgba_unmultiplied(0xE8, 0x92, 0x2D, 0x24),
        );
        painter.rect_stroke(
            box_rect,
            0.0,
            Stroke::new(1.0, ACCENT_AMBER),
            egui::StrokeKind::Inside,
        );
        if ui.input(|i| i.pointer.primary_released()) {
            tab.box_select_origin = None;
            let mut hit_nodes = HashSet::new();
            for (id, n) in &tab.project.nodes {
                let (w, h) = estimate_node_size_with_devices(
                    n,
                    tab.collapsed_nodes.contains(id),
                    &tab.cached_devices,
                );
                let nrect = Rect::from_min_max(
                    world_to_screen(canvas_rect, &tab.view, Pos2::new(n.x, n.y)),
                    world_to_screen(canvas_rect, &tab.view, Pos2::new(n.x + w, n.y + h)),
                );
                if box_rect.intersects(nrect) {
                    hit_nodes.insert(*id);
                }
            }
            tab.selected_nodes = hit_nodes;
            tab.selected_conns.clear();
        }
    }

    canvas_resp.context_menu(|ui| {
        ui.set_width(220.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let click_world = tab
            .context_click_world
            .unwrap_or_else(|| tab.view.center.to_pos2());

        if !tab.selected_conns.is_empty() && tab.selected_nodes.is_empty() {
            if MenuItem::new("Disconnect Wire")
                .gutter(false)
                .shortcut("Del")
                .ui(ui)
                .clicked()
            {
                tab.delete_selected();
                ui.close();
            }
            return;
        }

        if !tab.selected_nodes.is_empty() {
            if MenuItem::new("Copy Node(s)")
                .gutter(false)
                .shortcut("Ctrl+C")
                .ui(ui)
                .clicked()
            {
                *copy_requested = true;
                ui.close();
            }
            if MenuItem::new("Paste Node(s)")
                .gutter(false)
                .shortcut("Ctrl+V")
                .enabled(clipboard_has_data)
                .ui(ui)
                .clicked()
            {
                *paste_requested = true;
                ui.close();
            }
            studio_menu_separator(ui);
            if MenuItem::new("Resize to Fit").gutter(false).ui(ui).clicked() {
                tab.resize_selected_to_fit();
                ui.close();
            }
            if MenuItem::new("Delete Selected")
                .gutter(false)
                .shortcut("Del")
                .ui(ui)
                .clicked()
            {
                tab.delete_selected();
                ui.close();
            }
            return;
        }

        if clipboard_has_data {
            if MenuItem::new("Paste Node(s)")
                .gutter(false)
                .shortcut("Ctrl+V")
                .ui(ui)
                .clicked()
            {
                *paste_requested = true;
                ui.close();
            }
            studio_menu_separator(ui);
        }

        for (title, cat) in [
            ("Add Source Node", NodeCategory::Source),
            ("Add Processing Node", NodeCategory::Processing),
            ("Add Output Node", NodeCategory::Output),
        ] {
            let resp = MenuItem::new(title).gutter(false).submenu().ui(ui);
            egui::containers::menu::SubMenu::new().show(ui, &resp, |ui| {
                ui.set_width(210.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for spec in all_node_specs().iter().filter(|s| s.category == cat) {
                    if MenuItem::new(spec.title).gutter(false).ui(ui).clicked() {
                        tab.add_node_at(
                            PaletteDragPayload {
                                node_type: spec.node_type,
                                device_id: None,
                                device_name: None,
                                pid: None,
                                process_name: None,
                            },
                            click_world,
                        );
                        ui.close();
                    }
                }
            });
        }
    });

    if !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace))
    {
        tab.delete_selected();
    }
}
