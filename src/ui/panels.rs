use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, TextEdit, Ui, Vec2,
};
use crate::engine::LogLevel;
use crate::core::{
    DataFlow, NodeCategory, NodeType, UiStateCache, all_node_specs,
};

use crate::ui::icons::{UiIcon, node_icon_image, ui_icon_image};
use crate::ui::state::{DeviceFilter, PaletteDragPayload, WorkflowTabState};
use crate::ui::theme::{
    ACCENT_AMBER, BG_ACTIVITY_BAR, BG_CHROME, BG_HOVER, BG_PRESSED, BG_STATUS_BAR, BG_SURFACE,
    BG_SURFACE_CARD, BG_TERMINAL_BODY, BG_WINDOW, BORDER_HOVER, BORDER_STRONG, BORDER_SUBTLE,
    ButtonStyle, CLOSE_BTN_HOVER_BG, CLOSE_BTN_HOVER_FG, MENU_BG, MENU_BORDER, MenuItem,
    STATUS_GREEN, STATUS_RED, STATUS_YELLOW, TEXT_INPUT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
    studio_button, studio_truncated_label,
};

#[derive(Default)]
pub struct PanelAction {
    pub add_to_canvas: Option<PaletteDragPayload>,
    pub drag_started: Option<PaletteDragPayload>,
    pub refresh_requested: bool,
    pub disconnect: Option<(u64, usize, u64, usize)>,
    pub close_palette: bool,
    pub close_terminal: bool,
    pub open_engine_devices: bool,
}

/// Renders the far-left VS Code Activity Bar (`Nodes`, `Devices`, `Apps` + bottom gear).
pub fn show_activity_bar(ui: &mut Ui, ui_state: &mut UiStateCache) -> PanelAction {
    let mut action = PanelAction::default();
    let bar_rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(bar_rect, 0.0, BG_ACTIVITY_BAR);
    ui.painter().line_segment(
        [
            Pos2::new(bar_rect.right(), bar_rect.top()),
            Pos2::new(bar_rect.right(), bar_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_STRONG),
    );

    let items = [
        (0usize, UiIcon::ActivityNodes, "Nodes", "Nodes Palette"),
        (1usize, UiIcon::ActivityDevices, "Devices", "Audio Devices Palette"),
        (2usize, UiIcon::ActivityApps, "Apps", "Running Applications Palette"),
    ];

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(6.0);
        let tile_w = bar_rect.width();
        for (idx, icon, label, tip) in items {
            let selected = ui_state.palette_visible && ui_state.palette_tab == idx;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(tile_w, 52.0), Sense::click());
            let hovered = resp.hovered();
            if hovered && !selected {
                ui.painter().rect_filled(
                    rect.shrink2(Vec2::new(4.0, 2.0)),
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 8),
                );
            }
            if selected {
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left() + 1.0, rect.top() + 8.0),
                        Pos2::new(rect.left() + 1.0, rect.bottom() - 8.0),
                    ],
                    Stroke::new(2.0, ACCENT_AMBER),
                );
            }

            let tint = if selected {
                ACCENT_AMBER
            } else if hovered {
                TEXT_PRIMARY
            } else {
                Color32::from_rgb(0x9A, 0x94, 0x8D)
            };
            let icon_rect = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.top() + 19.0),
                Vec2::splat(20.0),
            );
            ui_icon_image(icon, 20.0).tint(tint).paint_at(ui, icon_rect);

            ui.painter().text(
                Pos2::new(rect.center().x, rect.top() + 39.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.0),
                tint,
            );

            let resp = resp
                .on_hover_text(tip)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(move || {
                egui::WidgetInfo::selected(egui::Role::Tab, true, selected, label)
            });
            if resp.clicked() {
                if ui_state.palette_visible && ui_state.palette_tab == idx {
                    ui_state.palette_visible = false;
                } else {
                    ui_state.palette_tab = idx;
                    ui_state.palette_visible = true;
                }
            }
        }

        let gear_h = 44.0;
        let spacer_h = (ui.available_height() - gear_h - 6.0).max(0.0);
        if spacer_h > 0.0 {
            ui.add_space(spacer_h);
        }
        let (gear_rect, gear_resp) =
            ui.allocate_exact_size(Vec2::new(tile_w, gear_h), Sense::click());
        let gear_hov = gear_resp.hovered();
        let gear_tint = if gear_hov {
            TEXT_PRIMARY
        } else {
            Color32::from_rgb(0x9A, 0x94, 0x8D)
        };
        if gear_hov {
            ui.painter().rect_filled(
                gear_rect.shrink2(Vec2::new(6.0, 4.0)),
                CornerRadius::same(6),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 8),
            );
        }
        let gear_icon_rect = Rect::from_center_size(gear_rect.center(), Vec2::splat(20.0));
        ui_icon_image(UiIcon::ActivitySettings, 20.0)
            .tint(gear_tint)
            .paint_at(ui, gear_icon_rect);
        let gear_resp = gear_resp
            .on_hover_text("Engine & Devices")
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        gear_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Engine & Devices Settings")
        });
        if gear_resp.clicked() {
            action.open_engine_devices = true;
        }
    });

    action
}

/// Renders the left collapsible sidebar matching the active Activity Bar item (`Nodes`, `Devices`, `Apps`).
pub fn show_palette_panel(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    ui_state: &mut UiStateCache,
    active_drag: &mut Option<PaletteDragPayload>,
) -> PanelAction {
    let mut action = PanelAction::default();
    let header_title = match ui_state.palette_tab {
        1 => "Devices",
        2 => "Apps",
        _ => "Nodes",
    };
    Frame::NONE.fill(BG_WINDOW).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::NONE
                .inner_margin(Margin {
                    left: 12,
                    right: 8,
                    top: 8,
                    bottom: 6,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(header_title)
                                .strong()
                                .color(Color32::from_rgb(0xED, 0xE9, 0xE3))
                                .size(13.0),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let close_resp = studio_button(
                                ui,
                                ButtonStyle {
                                    idle_bg: Color32::TRANSPARENT,
                                    hover_bg: CLOSE_BTN_HOVER_BG,
                                    pressed_bg: CLOSE_BTN_HOVER_BG,
                                    idle_border: Color32::TRANSPARENT,
                                    hover_border: Color32::TRANSPARENT,
                                    idle_fg: TEXT_MUTED,
                                    hover_fg: CLOSE_BTN_HOVER_FG,
                                    padding: Vec2::ZERO,
                                    min_size: Vec2::splat(24.0),
                                    corner: 4,
                                    enabled: true,
                                },
                                RichText::new("×").size(14.0),
                            )
                            .on_hover_text("Close Node Palette Sidebar");
                            close_resp.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    "Close Node Palette Sidebar",
                                )
                            });
                            if close_resp.clicked() {
                                action.close_palette = true;
                            }
                        });
                    });
                });

            Frame::NONE
                .inner_margin(Margin {
                    left: 8,
                    right: 8,
                    top: 2,
                    bottom: 4,
                })
                .show(ui, |ui| match ui_state.palette_tab {
                    0 => show_palette_search_filter_row(
                        ui,
                        &mut tab.node_filter_text,
                        "Search Nodes...",
                        &mut tab.node_category_filter,
                        None,
                        "Filter Category",
                        &[
                            (None, "All"),
                            (Some(NodeCategory::Source), "Source Node"),
                            (Some(NodeCategory::Processing), "Processing Node"),
                            (Some(NodeCategory::Output), "Output Nodes"),
                        ],
                    ),
                    1 => show_palette_search_filter_row(
                        ui,
                        &mut tab.device_filter_text,
                        "Search Devices...",
                        &mut tab.device_filter,
                        None,
                        "Filter Devices",
                        &[
                            (None, "All"),
                            (Some(DeviceFilter::Input), "Input Devices"),
                            (Some(DeviceFilter::Output), "Output Devices"),
                            (Some(DeviceFilter::Physical), "Physical Devices"),
                            (Some(DeviceFilter::Virtual), "Virtual Devices"),
                        ],
                    ),
                    _ => show_palette_search_filter_row(
                        ui,
                        &mut tab.app_filter_text,
                        "Search Apps / PID...",
                        &mut tab.apps_audio_only,
                        false,
                        "Filter Apps",
                        &[(false, "All"), (true, "Audio Processes Only")],
                    ),
                });

            let avail_for_scroll = (ui.available_height() - 8.0).max(40.0);
            ui.scope(|ui| {
                let w = &mut ui.visuals_mut().widgets;
                w.inactive.bg_fill = Color32::from_rgb(0x33, 0x2F, 0x2B);
                w.hovered.bg_fill = Color32::from_rgb(0x4E, 0x48, 0x42);
                w.active.bg_fill = Color32::from_rgb(0x5E, 0x57, 0x50);
                Frame::NONE
                    .inner_margin(Margin {
                        left: 8,
                        right: 8,
                        top: 2,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("palette_scroll")
                            .max_height(avail_for_scroll)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                match ui_state.palette_tab {
                                    0 => show_nodes_tab(ui, tab, &mut action, active_drag),
                                    1 => show_devices_tab(ui, tab, &mut action, active_drag),
                                    _ => show_apps_tab(ui, tab, &mut action, active_drag),
                                }
                                ui.add_space(4.0);
                            });
                    });
            });
        });
    });
    action
}

fn show_search_box_row(
    ui: &mut Ui,
    query: &mut String,
    hint: &str,
    target_w: f32,
) {
    let w = target_w.max(80.0);
    Frame::NONE
        .fill(Color32::from_rgb(0x16, 0x15, 0x14))
        .stroke(Stroke::new(1.0, BORDER_STRONG))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new((w - 22.0).max(60.0), 18.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add(ui_icon_image(UiIcon::Search, 13.0));
                    ui.add(
                        TextEdit::singleline(query)
                            .hint_text(hint)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .align(egui::Align2::LEFT_CENTER)
                            .font(egui::FontId::proportional(11.5))
                            .text_color(TEXT_INPUT)
                            .desired_width(ui.available_width()),
                    );
                },
            );
        });
}

fn show_palette_search_filter_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    query: &mut String,
    hint: &str,
    current: &mut T,
    default_val: T,
    tooltip_prefix: &str,
    options: &[(T, &str)],
) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 26.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let active = *current != default_val;
            let current_label = options
                .iter()
                .find(|(opt, _)| *opt == *current)
                .map_or("All", |(_, lbl)| *lbl);
            let tip = format!("{tooltip_prefix}: {current_label}");
            let filter_resp = studio_button(
                ui,
                ButtonStyle {
                    idle_bg: Color32::from_rgb(0x1C, 0x1B, 0x19),
                    hover_bg: BG_HOVER,
                    pressed_bg: BG_PRESSED,
                    idle_border: if active { ACCENT_AMBER } else { BORDER_STRONG },
                    hover_border: BORDER_HOVER,
                    idle_fg: TEXT_SECONDARY,
                    hover_fg: TEXT_PRIMARY,
                    padding: Vec2::ZERO,
                    min_size: Vec2::splat(24.0),
                    corner: 6,
                    enabled: true,
                },
                ui_icon_image(UiIcon::FilterFunnel, 13.0),
            )
            .on_hover_text(tip);

            egui::Popup::from_toggle_button_response(&filter_resp)
                .kind(egui::PopupKind::Menu)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .gap(4.0)
                .width(196.0)
                .frame(
                    Frame::NONE
                        .fill(MENU_BG)
                        .stroke(Stroke::new(1.0, MENU_BORDER))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(5)),
                )
                .show(|ui| {
                    ui.set_width(186.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for &(opt, label) in options {
                        if MenuItem::new(label)
                            .checked(*current == opt)
                            .ui(ui)
                            .clicked()
                        {
                            *current = opt;
                            ui.close();
                        }
                    }
                });

            let search_w = ui.available_width();
            show_search_box_row(ui, query, hint, search_w);
        },
    );
}

fn show_nodes_tab(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    action: &mut PanelAction,
    active_drag: &mut Option<PaletteDragPayload>,
) {
    ui.spacing_mut().item_spacing.y = 3.0;

    let specs = all_node_specs();
    let needle = tab.node_filter_text.trim().to_ascii_lowercase();
    let sections = [
        ("SOURCE NODES", NodeCategory::Source),
        ("PROCESSING NODES", NodeCategory::Processing),
        ("OUTPUT NODES", NodeCategory::Output),
    ];
    let mut rendered_any = false;
    for (idx, (heading, cat)) in sections.iter().enumerate() {
        if let Some(only) = tab.node_category_filter
            && only != *cat
        {
            continue;
        }
        let matching: Vec<_> = specs
            .iter()
            .filter(|s| {
                s.category == *cat
                    && (needle.is_empty()
                        || s.title.to_ascii_lowercase().contains(&needle)
                        || s.description.to_ascii_lowercase().contains(&needle))
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        rendered_any = true;
        ui.add_space(if idx == 0 { 4.0 } else { 10.0 });
        ui.label(RichText::new(*heading).size(10.5).strong().color(TEXT_MUTED));
        ui.add_space(3.0);
        for spec in matching {
            let payload = PaletteDragPayload {
                node_type: spec.node_type,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            };
            render_palette_item(
                ui,
                Some(spec.node_type),
                spec.title,
                Some(spec.description),
                None,
                payload,
                action,
                active_drag,
            );
        }
    }
    if !rendered_any {
        ui.add_space(8.0);
        ui.label(RichText::new("No matching nodes").color(TEXT_MUTED));
    }
}

fn show_devices_tab(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    action: &mut PanelAction,
    active_drag: &mut Option<PaletteDragPayload>,
) {
    ui.spacing_mut().item_spacing.y = 3.0;
    if tab.cached_devices.is_empty() {
        ui.label(RichText::new("No Windows audio devices detected").color(TEXT_MUTED));
        return;
    }
    let needle = tab.device_filter_text.trim().to_ascii_lowercase();
    let mut rendered_any = false;
    for dev in &tab.cached_devices {
        let matches_cat = match tab.device_filter {
            None => true,
            Some(DeviceFilter::Input) => dev.flow == DataFlow::Capture,
            Some(DeviceFilter::Output) => dev.flow == DataFlow::Render,
            Some(DeviceFilter::Physical) => !dev.is_virtual,
            Some(DeviceFilter::Virtual) => dev.is_virtual,
        };
        if !matches_cat {
            continue;
        }
        let node_type = match (dev.flow, dev.is_virtual) {
            (DataFlow::Capture, true) => NodeType::VirtualInput,
            (DataFlow::Capture, false) => NodeType::MicInput,
            (DataFlow::Render, true) => NodeType::VirtualOutput,
            (DataFlow::Render, false) => NodeType::SpeakerOutput,
        };
        let flow_tag = if dev.flow == DataFlow::Capture { "IN" } else { "OUT" };
        let virt_tag = if dev.is_virtual { " [VIRTUAL]" } else { "" };
        let def_tag = if dev.is_default { " *" } else { "" };
        let label = format!("[{flow_tag}]{virt_tag}{def_tag} {}", dev.name);
        if !needle.is_empty() && !label.to_ascii_lowercase().contains(&needle) {
            continue;
        }
        rendered_any = true;
        let tip = format!("{label}\nID: {}\nRate: {} Hz | {}ch", dev.id, dev.sample_rate, dev.channels);
        let payload = PaletteDragPayload {
            node_type,
            device_id: Some(dev.id.clone()),
            device_name: Some(dev.name.clone()),
            pid: None,
            process_name: None,
        };
        render_palette_item(
            ui,
            Some(node_type),
            &label,
            Some(&tip),
            dev.is_default.then_some(STATUS_GREEN),
            payload,
            action,
            active_drag,
        );
    }
    if !rendered_any {
        ui.add_space(8.0);
        ui.label(RichText::new("No matching devices").color(TEXT_MUTED));
    }
}

fn show_apps_tab(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    action: &mut PanelAction,
    active_drag: &mut Option<PaletteDragPayload>,
) {
    ui.spacing_mut().item_spacing.y = 3.0;

    let needle = tab.app_filter_text.trim().to_ascii_lowercase();
    let audio_only = tab.apps_audio_only;

    let mut list: Vec<_> = tab
        .cached_processes
        .iter()
        .filter(|p| !audio_only || p.has_audio_session)
        .collect();
    list.sort_by(|a, b| {
        (!a.has_audio_session)
            .cmp(&!b.has_audio_session)
            .then_with(|| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()))
    });

    for proc in list {
        let mut label = format!("{} (PID {})", proc.exe_name, proc.pid);
        if !proc.window_title.is_empty() {
            label.push_str(&format!(" — {}", proc.window_title));
        }
        if !needle.is_empty() && !label.to_ascii_lowercase().contains(&needle) {
            continue;
        }
        let badge = if proc.has_audio_session {
            let pct = (proc.session_peak * 100.0).round().clamp(0.0, 100.0) as u32;
            if pct > 0 {
                format!("[AUDIO {pct}%] ")
            } else {
                "[AUDIO] ".to_owned()
            }
        } else {
            String::new()
        };
        let full_label = format!("{badge}{label}");
        let payload = PaletteDragPayload {
            node_type: NodeType::AppCapture,
            device_id: None,
            device_name: None,
            pid: Some(proc.pid),
            process_name: Some(proc.exe_name.clone()),
        };
        let tip = if proc.exe_path.is_empty() {
            full_label.clone()
        } else {
            format!("{full_label}\n{}", proc.exe_path)
        };
        let icon_choice = if proc.has_audio_session {
            Some(NodeType::AppCapture)
        } else {
            None
        };
        render_palette_item(
            ui,
            icon_choice,
            &full_label,
            Some(&tip),
            None,
            payload,
            action,
            active_drag,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_palette_item(
    ui: &mut Ui,
    icon_type: Option<NodeType>,
    title: &str,
    hint: Option<&str>,
    status_dot: Option<Color32>,
    payload: PaletteDragPayload,
    action: &mut PanelAction,
    active_drag: &mut Option<PaletteDragPayload>,
) {
    let desired = Vec2::new(ui.available_width().max(120.0), 40.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let hovered = resp.hovered();
    let bg = if hovered {
        Color32::from_rgb(0x21, 0x1F, 0x1D)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), bg);

    let mut title_truncated = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(8.0, 2.0))), |ui| {
        ui.horizontal_centered(|ui| {
            if let Some(nt) = icon_type {
                ui.add(node_icon_image(nt, 18.0));
            } else {
                // Match Python `app_session_icon(False, 16)`: rounded app window outline
                let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                let w_rect = icon_r.shrink(2.2);
                let col = Color32::from_rgb(0x6E, 0x68, 0x61);
                ui.painter().rect_stroke(
                    w_rect,
                    CornerRadius::same(2),
                    Stroke::new(1.3, col),
                    egui::StrokeKind::Inside,
                );
                let bar_y = w_rect.top() + w_rect.height() * 0.28;
                ui.painter().line_segment(
                    [Pos2::new(w_rect.left(), bar_y), Pos2::new(w_rect.right(), bar_y)],
                    Stroke::new(1.3, col),
                );
            }
            let max_w = ui.available_width().max(12.0);
            let col = if hovered { TEXT_PRIMARY } else { TEXT_INPUT };
            let (galley, elided) = crate::ui::theme::layout_elided_line(
                ui,
                title,
                egui::FontId::proportional(12.0),
                col,
                max_w,
            );
            title_truncated = elided;
            let sz = Vec2::new(galley.size().x.min(max_w), galley.size().y.max(14.0));
            let (lbl_r, lbl_resp) = ui.allocate_exact_size(sz, Sense::hover());
            let pos = Pos2::new(lbl_r.left(), lbl_r.center().y - galley.size().y * 0.5);
            ui.painter()
                .with_clip_rect(lbl_r.intersect(ui.clip_rect()))
                .galley(pos, galley, col);
            let title_owned = title.to_owned();
            lbl_resp.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::Label, true, &title_owned)
            });
            let _ = status_dot;
        });
    });

    let resp = if let Some(h) = hint {
        resp.on_hover_text(h)
    } else if title_truncated {
        resp.on_hover_text(title)
    } else {
        resp
    };
    if resp.double_clicked() {
        action.add_to_canvas = Some(payload.clone());
    }
    if resp.drag_started() {
        *active_drag = Some(payload.clone());
        action.drag_started = Some(payload);
    }
}

/// Renders the full-width bottom collapsible Meters / Connections / Engine & Devices / Logs dock.
pub fn show_terminal_panel(
    ui: &mut Ui,
    tab: &WorkflowTabState,
    ui_state: &mut UiStateCache,
) -> PanelAction {
    let mut action = PanelAction::default();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let header_w = ui.available_width();
        let (header_rect, _) = ui.allocate_exact_size(Vec2::new(header_w, 32.0), Sense::hover());
        ui.painter().rect_filled(header_rect, 0.0, BG_CHROME);
        // Top border separating Terminal from Canvas and Left Palette (painted AFTER BG_CHROME fill)
        ui.painter().line_segment(
            [
                Pos2::new(header_rect.left(), header_rect.top() + 0.5),
                Pos2::new(header_rect.right(), header_rect.top() + 0.5),
            ],
            Stroke::new(1.0, BORDER_STRONG),
        );
        ui.painter().line_segment(
            [
                Pos2::new(header_rect.left(), header_rect.bottom()),
                Pos2::new(header_rect.right(), header_rect.bottom()),
            ],
            Stroke::new(1.0, BORDER_SUBTLE),
        );

        let right_reserve = 34.0;
        let tabs_w = (header_w - right_reserve).max(160.0);
        let titles = [
            "Meters",
            "Active Connections",
            "Engine & Devices",
            "Logs",
        ];
        let tab_w = tabs_w / titles.len() as f32;
        for (idx, name) in titles.iter().enumerate() {
            let selected = ui_state.terminal_tab == idx;
            let cell = Rect::from_min_size(
                Pos2::new(header_rect.left() + idx as f32 * tab_w, header_rect.top()),
                Vec2::new(tab_w, 32.0),
            );
            let resp = ui
                .interact(cell, ui.make_persistent_id(("term_tab", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hovered = resp.hovered();
            let fg = if selected {
                TEXT_PRIMARY
            } else if hovered {
                TEXT_INPUT
            } else {
                TEXT_MUTED
            };
            if hovered && !selected {
                ui.painter().rect_filled(
                    cell,
                    0.0,
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 8),
                );
            }
            let mut rt = RichText::new(*name).size(12.0).color(fg);
            if selected {
                rt = rt.strong();
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(cell), |ui| {
                ui.centered_and_justified(|ui| {
                    ui.add(egui::Label::new(rt).selectable(false));
                });
            });
            if selected {
                ui.painter().line_segment(
                    [
                        Pos2::new(cell.left(), header_rect.bottom()),
                        Pos2::new(cell.right(), header_rect.bottom()),
                    ],
                    Stroke::new(2.0, ACCENT_AMBER),
                );
            }
            if resp.clicked() {
                ui_state.terminal_tab = idx;
            }
        }

        let close_rect = Rect::from_min_size(
            Pos2::new(header_rect.right() - 28.0, header_rect.top() + 5.0),
            Vec2::splat(22.0),
        );
        let close_resp = ui
            .interact(close_rect, ui.make_persistent_id("term_close"), Sense::click())
            .on_hover_text("Close Terminal (Ctrl+`)");
        if close_resp.hovered() {
            ui.painter()
                .rect_filled(close_rect, CornerRadius::same(4), CLOSE_BTN_HOVER_BG);
        }
        ui.painter().text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(14.0),
            if close_resp.hovered() {
                CLOSE_BTN_HOVER_FG
            } else {
                TEXT_MUTED
            },
        );
        if close_resp.clicked() {
            action.close_terminal = true;
        }

        Frame::NONE
            .fill(BG_TERMINAL_BODY)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.scope(|ui| {
                    let v = &mut ui.style_mut().visuals;
                    v.widgets.inactive.bg_fill = Color32::from_rgb(0x33, 0x2F, 0x2B);
                    v.widgets.hovered.bg_fill = Color32::from_rgb(0x4E, 0x48, 0x42);
                    v.widgets.active.bg_fill = Color32::from_rgb(0x5E, 0x57, 0x50);
                    ScrollArea::vertical()
                        .id_salt("terminal_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match ui_state.terminal_tab {
                            0 => show_meters_tab(ui, tab),
                            1 => show_connections_tab(ui, tab, &mut action),
                            2 => show_devices_stats_tab(ui, tab),
                            _ => show_logs_tab(ui, tab),
                        });
                });
            });
    });
    action
}

fn show_meters_tab(ui: &mut Ui, tab: &WorkflowTabState) {
    let total_w = ui.available_width().max(400.0);
    let col_w = total_w / 4.0;
    let bar_w = (col_w - 56.0).clamp(40.0, 420.0);

    // Header row stretching full panel width matching QHeaderView.ResizeMode.Stretch
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 26.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
            Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_SUBTLE),
    );
    for (i, title) in ["Node", "Left Peak", "Right Peak", "XRUNs"].iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(hdr_rect.left() + i as f32 * col_w + 8.0, hdr_rect.top()),
            Vec2::new((col_w - 12.0).max(40.0), 26.0),
        );
        paint_cell_label(ui, cell, title, 11.5, TEXT_SECONDARY);
    }

    if tab.project.nodes.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("No nodes in workflow").color(TEXT_MUTED));
        return;
    }

    for node in tab.project.nodes.values() {
        let meter = tab.meters.get(&node.id);
        let l = meter.map_or(0.0, |m| m.peak_left).clamp(0.0, 1.0);
        let r = meter.map_or(0.0, |m| m.peak_right).clamp(0.0, 1.0);
        let xruns = meter.map_or(0, |m| m.xruns);

        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 28.0), Sense::hover());
        ui.painter().line_segment(
            [
                Pos2::new(row_rect.left(), row_rect.bottom()),
                Pos2::new(row_rect.right(), row_rect.bottom()),
            ],
            Stroke::new(1.0, BG_SURFACE),
        );

        let name_cell = Rect::from_min_size(
            Pos2::new(row_rect.left() + 8.0, row_rect.top()),
            Vec2::new((col_w - 12.0).max(40.0), 28.0),
        );
        let name = format!("#{} {}", node.id, node.display_title());
        paint_cell_label(ui, name_cell, &name, 12.0, TEXT_INPUT);

        for (col_idx, level) in [(1usize, l), (2usize, r)] {
            let x0 = row_rect.left() + col_idx as f32 * col_w + 8.0;
            paint_stretched_peak_bar(ui, x0, row_rect.center().y, bar_w, level);
        }

        let xr_cell = Rect::from_min_size(
            Pos2::new(row_rect.left() + 3.0 * col_w + 8.0, row_rect.top()),
            Vec2::new((col_w - 12.0).max(40.0), 28.0),
        );
        let xr_col = if xruns > 0 { STATUS_RED } else { TEXT_SECONDARY };
        paint_cell_label(ui, xr_cell, &xruns.to_string(), 12.0, xr_col);
    }
}

fn paint_cell_label(ui: &mut Ui, cell: Rect, text: &str, font_sz: f32, color: Color32) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(cell), |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            studio_truncated_label(
                ui,
                text,
                egui::FontId::proportional(font_sz),
                color,
                Some(text),
                false,
            );
        });
    });
}

fn paint_stretched_peak_bar(ui: &Ui, x0: f32, cy: f32, bar_w: f32, level: f32) {
    let rect = Rect::from_min_size(Pos2::new(x0, cy - 3.0), Vec2::new(bar_w, 6.0));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), BG_SURFACE_CARD);
    let pct = (level * 100.0).round() as u32;
    if pct > 0 {
        let fill_w = (rect.width() * level).max(4.0);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        let color = if pct >= 86 {
            STATUS_RED
        } else if pct >= 65 {
            STATUS_YELLOW
        } else {
            STATUS_GREEN
        };
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(3), color);
    }
    ui.painter().text(
        Pos2::new(rect.right() + 10.0, cy),
        egui::Align2::LEFT_CENTER,
        format!("{pct}%"),
        egui::FontId::proportional(11.5),
        Color32::from_rgb(0xC8, 0xC2, 0xBA),
    );
}

fn show_connections_tab(ui: &mut Ui, tab: &WorkflowTabState, action: &mut PanelAction) {
    let total_w = ui.available_width().max(400.0);
    let col_w = (total_w - 112.0) / 4.0;
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 26.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
            Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_SUBTLE),
    );
    for (i, title) in ["Source Node", "Out Port", "Dest Node", "In Port"].iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(hdr_rect.left() + i as f32 * col_w + 8.0, hdr_rect.top()),
            Vec2::new((col_w - 12.0).max(40.0), 26.0),
        );
        paint_cell_label(ui, cell, title, 11.5, TEXT_SECONDARY);
    }

    if tab.project.connections.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("No active wires connected").color(TEXT_MUTED));
        return;
    }

    for conn in &tab.project.connections {
        let src = tab.project.nodes.get(&conn.src_node).map_or_else(
            || conn.src_node.to_string(),
            |n| format!("#{} {}", conn.src_node, n.display_title()),
        );
        let dst = tab.project.nodes.get(&conn.dst_node).map_or_else(
            || conn.dst_node.to_string(),
            |n| format!("#{} {}", conn.dst_node, n.display_title()),
        );

        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 32.0), Sense::hover());
        ui.painter().line_segment(
            [
                Pos2::new(row_rect.left(), row_rect.bottom()),
                Pos2::new(row_rect.right(), row_rect.bottom()),
            ],
            Stroke::new(1.0, BG_SURFACE),
        );
        let out_port = (conn.src_port + 1).to_string();
        let in_port = (conn.dst_port + 1).to_string();
        for (i, txt) in [
            src.as_str(),
            out_port.as_str(),
            dst.as_str(),
            in_port.as_str(),
        ]
        .iter()
        .enumerate()
        {
            let cell = Rect::from_min_size(
                Pos2::new(row_rect.left() + i as f32 * col_w + 8.0, row_rect.top()),
                Vec2::new((col_w - 12.0).max(40.0), 32.0),
            );
            let fg = if i == 0 || i == 2 { TEXT_INPUT } else { TEXT_SECONDARY };
            paint_cell_label(ui, cell, txt, 12.0, fg);
        }
        let btn_rect = Rect::from_center_size(
            Pos2::new(row_rect.right() - 56.0, row_rect.center().y),
            Vec2::new(92.0, 22.0),
        );
        let clicked = ui
            .scope_builder(egui::UiBuilder::new().max_rect(btn_rect), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                studio_button(
                    ui,
                    ButtonStyle {
                        idle_bg: BG_SURFACE_CARD,
                        hover_bg: BG_HOVER,
                        pressed_bg: BG_PRESSED,
                        idle_border: BORDER_STRONG,
                        hover_border: BORDER_HOVER,
                        idle_fg: TEXT_INPUT,
                        hover_fg: TEXT_PRIMARY,
                        padding: Vec2::new(10.0, 2.0),
                        min_size: Vec2::new(88.0, 22.0),
                        corner: 5,
                        enabled: true,
                    },
                    RichText::new("Disconnect").size(11.5),
                )
                .clicked()
            })
            .inner;
        if clicked {
            action.disconnect = Some((conn.src_node, conn.src_port, conn.dst_node, conn.dst_port));
        }
    }
}

fn show_devices_stats_tab(ui: &mut Ui, tab: &WorkflowTabState) {
    let total_w = ui.available_width().max(400.0);
    let col_w = total_w / 4.0;
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 26.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
            Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_SUBTLE),
    );
    for (i, title) in ["Device Name", "Direction", "Rate", "Kind"].iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(hdr_rect.left() + i as f32 * col_w + 8.0, hdr_rect.top()),
            Vec2::new((col_w - 12.0).max(40.0), 26.0),
        );
        paint_cell_label(ui, cell, title, 11.5, TEXT_SECONDARY);
    }

    for dev in &tab.cached_devices {
        let dir = if dev.flow == DataFlow::Capture {
            "Capture"
        } else {
            "Render"
        };
        let kind = if dev.is_virtual { "Virtual" } else { "Physical" };
        let rate = format!("{} Hz / {}ch", dev.sample_rate, dev.channels);
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 26.0), Sense::hover());
        ui.painter().line_segment(
            [
                Pos2::new(row_rect.left(), row_rect.bottom()),
                Pos2::new(row_rect.right(), row_rect.bottom()),
            ],
            Stroke::new(1.0, BG_SURFACE),
        );
        for (i, txt) in [dev.name.as_str(), dir, rate.as_str(), kind].iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(row_rect.left() + i as f32 * col_w + 8.0, row_rect.top()),
                Vec2::new((col_w - 12.0).max(40.0), 26.0),
            );
            let fg = if i == 0 { TEXT_INPUT } else { TEXT_SECONDARY };
            paint_cell_label(ui, cell, txt, 12.0, fg);
        }
    }
}

fn show_logs_tab(ui: &mut Ui, tab: &WorkflowTabState) {
    if tab.logs.is_empty() {
        ui.label(RichText::new("No engine logs yet").color(TEXT_MUTED));
        return;
    }
    let start = tab.logs.len().saturating_sub(400);
    for entry in &tab.logs[start..] {
        let (lvl, color) = match entry.level {
            LogLevel::Info => ("INFO", TEXT_INPUT),
            LogLevel::Warn => ("WARN", STATUS_YELLOW),
            LogLevel::Error => ("ERROR", STATUS_RED),
        };
        let line = if entry.node_id > 0 {
            format!("[{lvl}] (Node {}) {}", entry.node_id, entry.message)
        } else {
            format!("[{lvl}] {}", entry.message)
        };
        ui.label(RichText::new(line).monospace().size(11.5).color(color));
    }
}

/// Renders the bottom compact status strip matching Python `BottomToggleStrip`.
pub fn show_status_bar(
    ui: &mut Ui,
    tab: &WorkflowTabState,
    bg_running_tabs: usize,
    ui_state: &mut UiStateCache,
    transient_status: Option<&str>,
) {
    Frame::NONE
        .fill(BG_STATUS_BAR)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(msg) = transient_status {
                    ui.label(RichText::new(msg).size(11.0).color(TEXT_SECONDARY));
                } else {
                    let st = &tab.stats;
                    let state_word = if st.running { "Running" } else { "Stopped" };
                    let bg_suffix = if bg_running_tabs > 0 {
                        let s = if bg_running_tabs == 1 { "" } else { "s" };
                        format!("  •  {bg_running_tabs} bg tab{s} running")
                    } else {
                        String::new()
                    };
                    let status_text = format!(
                        "Engine {state_word}  •  {} Hz  •  {} nodes  •  Blocks: {}{bg_suffix}",
                        st.sample_rate.max(48_000),
                        tab.project.nodes.len(),
                        st.processed_blocks
                    );
                    ui.label(RichText::new(status_text).size(11.0).color(TEXT_MUTED));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if studio_button(
                        ui,
                        ButtonStyle {
                            idle_bg: Color32::TRANSPARENT,
                            hover_bg: BG_SURFACE_CARD,
                            pressed_bg: BG_HOVER,
                            idle_border: Color32::TRANSPARENT,
                            hover_border: Color32::TRANSPARENT,
                            idle_fg: if ui_state.terminal_visible {
                                TEXT_SECONDARY
                            } else {
                                TEXT_MUTED
                            },
                            hover_fg: TEXT_PRIMARY,
                            padding: Vec2::new(8.0, 2.0),
                            min_size: Vec2::new(0.0, 20.0),
                            corner: 4,
                            enabled: true,
                        },
                        (ui_icon_image(UiIcon::Terminal, 13.0), RichText::new("Terminal").size(11.0)),
                    )
                    .on_hover_text("Open / Close Meters, Status & Logs Terminal (Ctrl+`)")
                    .clicked()
                    {
                        ui_state.terminal_visible = !ui_state.terminal_visible;
                    }
                });
            });
        });
}
