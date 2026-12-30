use egui::{
    Align, Color32, CornerRadius, Frame, Key, Margin, Order, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::core::{NodeCategory, NodeSpec, NodeType, all_node_specs};
use crate::ui::icons::{UiIcon, node_icon_image, ui_icon_image};
use crate::ui::state::{PortSide, WireDropPickerState, WorkflowTabState};
use crate::ui::theme::{
    BG_HOVER, BG_PRESSED, BG_SURFACE, BG_SURFACE_HEADER, BG_WIDGET, BORDER_STRONG, BORDER_SUBTLE,
    NODE_DEFAULT_WIDTH, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, layout_elided_line,
    node_accent_color,
};

fn wire_picker_category_label(cat: NodeCategory) -> &'static str {
    match cat {
        NodeCategory::Source => "Source",
        NodeCategory::Processing => "Processing",
        NodeCategory::Output => "Output",
    }
}

fn wire_picker_filtered_specs(picker: &WireDropPickerState) -> Vec<NodeSpec> {
    let needle = picker.query.trim().to_ascii_lowercase();
    let mut list: Vec<NodeSpec> = all_node_specs()
        .iter()
        .copied()
        .filter(|spec| {
            if picker.enforce_port_compat {
                let compat = match picker.pending.side {
                    PortSide::Output => !spec.input_ports.is_empty(),
                    PortSide::Input => !spec.output_ports.is_empty(),
                };
                if !compat {
                    return false;
                }
            }
            if picker.category.is_some_and(|cat| spec.category != cat) {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            let cat_name = wire_picker_category_label(spec.category).to_ascii_lowercase();
            spec.title.to_ascii_lowercase().contains(&needle)
                || spec.description.to_ascii_lowercase().contains(&needle)
                || cat_name.contains(&needle)
        })
        .collect();
    if !needle.is_empty() {
        list.sort_by_key(|spec| {
            let title_lc = spec.title.to_ascii_lowercase();
            if title_lc.starts_with(&needle) {
                0u8
            } else if title_lc.contains(&needle) {
                1u8
            } else {
                2u8
            }
        });
    }
    list
}

fn wire_picker_rect(
    canvas_rect: Rect,
    dialog_pos: Option<Pos2>,
    anchor_screen: Pos2,
    side: PortSide,
) -> Rect {
    let w = 560.0_f32.min((canvas_rect.width() - 24.0).max(280.0));
    let h = 400.0_f32.min((canvas_rect.height() - 24.0).max(240.0));
    let min_x = canvas_rect.left() + 12.0;
    let max_x = (canvas_rect.right() - w - 12.0).max(min_x);
    let min_y = canvas_rect.top() + 12.0;
    let max_y = (canvas_rect.bottom() - h - 12.0).max(min_y);
    let raw = dialog_pos.unwrap_or_else(|| match side {
        PortSide::Output => Pos2::new(anchor_screen.x + 12.0, anchor_screen.y - 24.0),
        PortSide::Input => Pos2::new(anchor_screen.x - w - 12.0, anchor_screen.y - 24.0),
    });
    let x = raw.x.clamp(min_x, max_x);
    let y = raw.y.clamp(min_y, max_y);
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

fn show_wire_picker_search_bar(
    ui: &mut Ui,
    picker: &mut WireDropPickerState,
    close_clicked: &mut bool,
) -> bool {
    let mut enter_pressed = false;
    let row_h = 32.0;
    let close_sz = 24.0;
    let gap = 10.0;
    let (_, full_rect) = ui.allocate_space(Vec2::new(ui.available_width(), row_h));
    let close_rect = Rect::from_center_size(
        Pos2::new(full_rect.right() + 4.0 - close_sz * 0.5, full_rect.center().y),
        Vec2::splat(close_sz),
    );
    let bar_rect = Rect::from_min_max(
        full_rect.min,
        Pos2::new(
            (close_rect.left() - gap).max(full_rect.left() + 120.0),
            full_rect.bottom(),
        ),
    );

    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(7), BG_WIDGET);
    ui.painter().rect_stroke(
        bar_rect,
        CornerRadius::same(7),
        Stroke::new(1.0, BORDER_STRONG),
        egui::StrokeKind::Inside,
    );

    let inner = bar_rect.shrink2(Vec2::new(10.0, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
            let edit_resp = ui.add(
                TextEdit::singleline(&mut picker.query)
                    .id_salt("wire_drop_picker_search")
                    .hint_text("Add a node")
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .align(egui::Align2::LEFT_CENTER)
                    .text_color(TEXT_PRIMARY)
                    .font(egui::FontId::proportional(13.0))
                    .desired_width(inner.width()),
            );
            if picker.needs_focus {
                edit_resp.request_focus();
                picker.needs_focus = false;
            }
            if edit_resp.changed() {
                picker.selected_idx = 0;
            }
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                enter_pressed = true;
            }
        });
    });

    let close_btn = ui.interact(
        close_rect,
        ui.make_persistent_id("wire_picker_close_btn"),
        Sense::click(),
    );
    if close_btn.hovered() {
        ui.painter().rect_filled(
            close_rect,
            CornerRadius::same(6),
            Color32::from_rgb(0x2D, 0x29, 0x26),
        );
    }
    let icon_rect = Rect::from_center_size(close_rect.center(), Vec2::splat(12.5));
    ui_icon_image(UiIcon::CloseTab, 12.5).paint_at(ui, icon_rect);
    let close_btn = close_btn
        .on_hover_text("Close (Esc)")
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    close_btn.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, "Close node picker")
    });
    if close_btn.clicked() {
        *close_clicked = true;
    }
    enter_pressed
}

fn show_wire_picker_sidebar(ui: &mut Ui, picker: &mut WireDropPickerState) {
    let entries = [
        ("All", None),
        ("Source Nodes", Some(NodeCategory::Source)),
        ("Processing", Some(NodeCategory::Processing)),
        ("Output Nodes", Some(NodeCategory::Output)),
    ];
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let w = ui.available_width();
        for (label, cat) in entries {
            let active = picker.category == cat;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
            if active || resp.hovered() {
                let fill = if active { BG_HOVER } else { Color32::from_rgb(0x23, 0x21, 0x1E) };
                ui.painter().rect_filled(r, CornerRadius::same(6), fill);
            }
            let text_col = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
            let (galley, _) = layout_elided_line(
                ui,
                label,
                egui::FontId::proportional(12.0),
                text_col,
                (r.width() - 16.0).max(40.0),
            );
            ui.painter().galley(
                Pos2::new(r.left() + 10.0, r.center().y - galley.size().y * 0.5),
                galley,
                text_col,
            );
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(move || {
                egui::WidgetInfo::selected(egui::Role::Button, true, active, label)
            });
            if resp.clicked() {
                picker.category = cat;
                picker.selected_idx = 0;
            }
        }
    });
}

fn show_wire_picker_node_row(
    ui: &mut Ui,
    spec: NodeSpec,
    is_selected: bool,
) -> egui::Response {
    let w = ui.available_width().max(120.0);
    let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::click());
    let hovered = resp.hovered();
    if is_selected || hovered {
        let fill = if hovered { BG_PRESSED } else { BG_HOVER };
        ui.painter().rect_filled(row_rect, CornerRadius::same(6), fill);
    }

    let accent = node_accent_color(spec.node_type);
    let icon_center = Pos2::new(row_rect.left() + 20.0, row_rect.center().y);
    let badge_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34);
    ui.painter().circle_filled(icon_center, 12.0, badge_col);
    let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(14.0));
    node_icon_image(spec.node_type, 14.0).paint_at(ui, icon_rect);

    let tag_text = wire_picker_category_label(spec.category);
    let tag_galley = ui.painter().layout_no_wrap(
        tag_text.to_owned(),
        egui::FontId::proportional(10.5),
        TEXT_SECONDARY,
    );
    let tag_w = tag_galley.size().x + 14.0;
    let tag_rect = Rect::from_min_size(
        Pos2::new(row_rect.right() - tag_w - 8.0, row_rect.top() + 6.0),
        Vec2::new(tag_w, 18.0),
    );
    ui.painter()
        .rect_filled(tag_rect, CornerRadius::same(4), BG_SURFACE_HEADER);
    ui.painter().rect_stroke(
        tag_rect,
        CornerRadius::same(4),
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        Pos2::new(
            tag_rect.left() + 7.0,
            tag_rect.center().y - tag_galley.size().y * 0.5,
        ),
        tag_galley,
        TEXT_SECONDARY,
    );

    let text_left = row_rect.left() + 40.0;
    let title_max_w = (tag_rect.left() - text_left - 8.0).max(60.0);
    let title_col = if is_selected || hovered {
        Color32::WHITE
    } else {
        TEXT_PRIMARY
    };
    let (title_galley, _) = layout_elided_line(
        ui,
        spec.title,
        egui::FontId::proportional(12.5),
        title_col,
        title_max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 5.0),
        title_galley,
        title_col,
    );

    let sub_text = format!("{tag_text} | {}", spec.description);
    let sub_max_w = (row_rect.right() - text_left - 10.0).max(60.0);
    let (sub_galley, _) = layout_elided_line(
        ui,
        &sub_text,
        egui::FontId::proportional(10.5),
        TEXT_MUTED,
        sub_max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 23.0),
        sub_galley,
        TEXT_MUTED,
    );

    let title_owned = spec.title.to_owned();
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &title_owned));
    resp
}

pub(super) fn show_wire_drop_picker(
    ui: &mut Ui,
    canvas_rect: Rect,
    tab: &mut WorkflowTabState,
) -> Rect {
    let Some(mut picker) = tab.wire_drop_picker.take() else {
        return Rect::NOTHING;
    };
    let specs = wire_picker_filtered_specs(&picker);
    if specs.is_empty() {
        picker.selected_idx = 0;
    } else {
        picker.selected_idx = picker.selected_idx.min(specs.len() - 1);
    }

    if ui.input(|i| i.key_pressed(Key::Escape)) {
        return Rect::NOTHING;
    }
    if !specs.is_empty() {
        if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
            picker.selected_idx = (picker.selected_idx + 1) % specs.len();
        } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
            picker.selected_idx = (picker.selected_idx + specs.len() - 1) % specs.len();
        }
    }

    let first_open = picker.dialog_pos.is_none();
    let box_rect = wire_picker_rect(
        canvas_rect,
        picker.dialog_pos,
        picker.screen_pos,
        picker.pending.side,
    );
    picker.dialog_pos = Some(box_rect.min);
    if first_open && box_rect.contains(picker.screen_pos) {
        picker.screen_pos.x = match picker.pending.side {
            PortSide::Output => box_rect.left(),
            PortSide::Input => box_rect.right(),
        };
        picker.screen_pos.y = picker
            .screen_pos
            .y
            .clamp(box_rect.top() + 18.0, box_rect.bottom() - 18.0);
        picker.world_pos =
            super::geometry::screen_to_world(canvas_rect, &tab.view, picker.screen_pos);
    }
    let mut chosen: Option<NodeType> = None;
    let mut close_clicked = false;
    let mut enter_pressed = false;
    let mut drag_delta = Vec2::ZERO;

    let area_resp = egui::Area::new(ui.make_persistent_id("canvas_wire_drop_picker"))
        .fixed_pos(box_rect.min)
        .fade_in(false)
        .order(Order::Foreground)
        .show(ui.ctx(), |ui| {
            ui.set_min_size(box_rect.size());
            ui.set_max_size(box_rect.size());
            let drag_resp = ui.interact(
                box_rect,
                ui.make_persistent_id("wire_picker_drag_bg"),
                Sense::drag(),
            );
            if drag_resp.dragged() {
                drag_delta = drag_resp.drag_delta();
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if drag_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER_STRONG))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(box_rect.width() - 20.0);
                    enter_pressed = show_wire_picker_search_bar(ui, &mut picker, &mut close_clicked);
                    ui.add_space(6.0);
                    let div_y = ui.cursor().top();
                    ui.painter().line_segment(
                        [
                            Pos2::new(box_rect.left() + 1.0, div_y),
                            Pos2::new(box_rect.right() - 1.0, div_y),
                        ],
                        Stroke::new(1.0, BORDER_SUBTLE),
                    );
                    ui.add_space(6.0);

                    let body_h = (box_rect.bottom() - ui.cursor().top() - 10.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(box_rect.width() - 20.0, body_h),
                        egui::Layout::left_to_right(Align::Min),
                        |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(112.0, body_h),
                                egui::Layout::top_down(Align::Min),
                                |ui| {
                                    show_wire_picker_sidebar(ui, &mut picker);
                                },
                            );
                            let sep_x = ui.cursor().left() + 2.0;
                            ui.painter().line_segment(
                                [
                                    Pos2::new(sep_x, ui.cursor().top()),
                                    Pos2::new(sep_x, ui.cursor().top() + body_h),
                                ],
                                Stroke::new(1.0, BORDER_SUBTLE),
                            );
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.set_min_height(body_h);
                                ui.scope(|ui| {
                                    let w = &mut ui.visuals_mut().widgets;
                                    w.inactive.fg_stroke.color = Color32::WHITE;
                                    w.hovered.fg_stroke.color = Color32::WHITE;
                                    w.active.fg_stroke.color = Color32::WHITE;
                                    // Inherit VS Code-style hover overlay scrollbar from theme
                                    // (floating: true, floating_allocated_width: 0.0, dormant opacity 0)
                                    // so switching categories never changes row widths or leaves a bar.
                                    ScrollArea::vertical()
                                        .id_salt("wire_drop_picker_list")
                                        .max_height(body_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            Frame::NONE
                                                .inner_margin(Margin {
                                                    left: 0,
                                                    right: 10,
                                                    top: 0,
                                                    bottom: 0,
                                                })
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    if specs.is_empty() {
                                                        ui.add_space(28.0);
                                                        ui.centered_and_justified(|ui| {
                                                            ui.label(
                                                                RichText::new("No matching compatible nodes")
                                                                    .size(12.0)
                                                                    .color(TEXT_MUTED),
                                                            );
                                                        });
                                                    } else {
                                                        for (idx, spec) in specs.iter().enumerate() {
                                                            if show_wire_picker_node_row(
                                                                ui,
                                                                *spec,
                                                                idx == picker.selected_idx,
                                                            )
                                                            .clicked()
                                                            {
                                                                chosen = Some(spec.node_type);
                                                            }
                                                        }
                                                    }
                                                });
                                        });
                                });
                            });
                        },
                    );
                });
        });

    let actual_rect = area_resp.response.rect;
    let _ = actual_rect;
    if drag_delta != Vec2::ZERO {
        let moved = wire_picker_rect(
            canvas_rect,
            Some(box_rect.min + drag_delta),
            picker.screen_pos,
            picker.pending.side,
        );
        let shift = moved.min - box_rect.min;
        picker.dialog_pos = Some(moved.min);
        picker.screen_pos += shift;
        picker.world_pos = super::geometry::screen_to_world(canvas_rect, &tab.view, picker.screen_pos);
    }
    if enter_pressed && let Some(spec) = specs.get(picker.selected_idx) {
        chosen = Some(spec.node_type);
    }

    if let Some(node_type) = chosen {
        let spawn_pos = match picker.pending.side {
            PortSide::Output => Pos2::new(picker.world_pos.x, picker.world_pos.y - 36.0),
            PortSide::Input => {
                Pos2::new(picker.world_pos.x - NODE_DEFAULT_WIDTH, picker.world_pos.y - 36.0)
            }
        };
        if let Err(err) = tab.spawn_and_connect_from_wire(picker.pending, node_type, spawn_pos) {
            tab.status_notice = Some(err);
        }
        return Rect::NOTHING;
    }

    if !close_clicked {
        tab.wire_drop_picker = Some(picker);
    }
    area_resp.response.rect
}
