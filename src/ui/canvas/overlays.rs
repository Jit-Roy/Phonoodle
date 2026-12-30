use egui::epaint::CubicBezierShape;
use egui::{Align, Color32, CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use super::CanvasAction;
use super::geometry::{port_world_pos, screen_to_world};
use crate::ui::icons::{UiIcon, ui_icon_image};
use crate::ui::state::{PortSide, WorkflowTabState, estimate_node_size_with_devices};
use crate::ui::theme::{
    ACCENT_AMBER, BG_HOVER, BG_PRESSED, BG_SURFACE_CARD, BORDER_HOVER, BORDER_STRONG, BORDER_SUBTLE,
    ButtonStyle, MENU_BG, MENU_BORDER, STOP_BTN_BG, STOP_BTN_BORDER, STOP_BTN_HOVER_BG,
    STOP_BTN_HOVER_BORDER, TEXT_INPUT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WIRE_ACTIVE_COLOR,
    WIRE_IDLE_COLOR, node_accent_color, studio_button,
};

pub(super) fn show_floating_canvas_actions(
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

pub(super) fn show_canvas_minimap(
    ui: &mut Ui,
    anchor_rect: Rect,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
    collapsed: bool,
    action: &mut CanvasAction,
) {
    if anchor_rect.width() < 360.0 || anchor_rect.height() < 180.0 {
        action.minimap_rect = Rect::NOTHING;
        return;
    }

    const EXPANDED_H: f32 = 148.0;
    const COLLAPSED_H: f32 = 38.0;

    let box_h = if collapsed { COLLAPSED_H } else { EXPANDED_H };
    let top_left = Pos2::new(anchor_rect.left() + 10.0, anchor_rect.bottom() - 10.0 - box_h);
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
                    Margin {
                        left: 10,
                        right: 4,
                        top: 6,
                        bottom: 6,
                    }
                } else {
                    Margin::same(10)
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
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
        Vec2::new(98.0, 26.0),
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
            ui.spacing_mut().item_spacing.x = 0.0;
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
    let world_bounds = minimap_world_bounds(tab);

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

fn minimap_world_bounds(tab: &WorkflowTabState) -> Rect {
    if tab.project.nodes.is_empty() {
        return Rect::from_center_size(Pos2::ZERO, Vec2::new(2600.0, 1450.0));
    }
    let mut bounds = Rect::NOTHING;
    for (id, node) in &tab.project.nodes {
        let (w, h) = estimate_node_size_with_devices(
            node,
            tab.collapsed_nodes.contains(id),
            &tab.cached_devices,
        );
        let nrect = Rect::from_min_size(Pos2::new(node.x, node.y), Vec2::new(w, h));
        bounds = bounds.union(nrect);
    }
    let cur = bounds.size();
    let min_span = Vec2::new(1800.0, 1000.0);
    let pad = Vec2::new(
        ((min_span.x - cur.x).max(0.0) * 0.5) + cur.x.max(400.0) * 0.35,
        ((min_span.y - cur.y).max(0.0) * 0.5) + cur.y.max(250.0) * 0.35,
    );
    bounds.expand2(pad)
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

pub(super) fn show_floating_canvas_bar(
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
                                ui.set_width(126.0);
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
