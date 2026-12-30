use std::collections::HashSet;

use egui::{Color32, Key, Pos2, Rect, Stroke, Ui};

use super::geometry::world_to_screen;
use super::nodes::begin_node_rename;
use crate::core::{NodeCategory, all_node_specs};
use crate::ui::state::{PaletteDragPayload, WorkflowTabState, estimate_node_size_with_devices};
use crate::ui::theme::{ACCENT_AMBER, MenuItem, studio_menu_separator};

pub(super) fn show_selected_nodes_menu(
    ui: &mut Ui,
    tab: &mut WorkflowTabState,
    clipboard_has_data: bool,
    copy_requested: &mut bool,
    paste_requested: &mut bool,
) {
    if tab.selected_nodes.len() == 1
        && let Some(&nid) = tab.selected_nodes.iter().next()
        && MenuItem::new("Rename")
            .gutter(false)
            .shortcut("F2")
            .ui(ui)
            .clicked()
    {
        begin_node_rename(tab, nid);
        ui.close();
    }
    if MenuItem::new("Copy")
        .gutter(false)
        .shortcut("Ctrl+C")
        .ui(ui)
        .clicked()
    {
        *copy_requested = true;
        ui.close();
    }
    if MenuItem::new("Paste")
        .gutter(false)
        .shortcut("Ctrl+V")
        .enabled(clipboard_has_data)
        .ui(ui)
        .clicked()
    {
        *paste_requested = true;
        ui.close();
    }
    if MenuItem::new("Resize to Fit").gutter(false).ui(ui).clicked() {
        tab.resize_selected_to_fit();
        ui.close();
    }
    studio_menu_separator(ui);
    if MenuItem::new("Delete")
        .gutter(false)
        .shortcut("Del")
        .ui(ui)
        .clicked()
    {
        tab.delete_selected();
        ui.close();
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_box_select_and_context_menu(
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
        ui.set_width(172.0);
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
            show_selected_nodes_menu(
                ui,
                tab,
                clipboard_has_data,
                copy_requested,
                paste_requested,
            );
            return;
        }

        if clipboard_has_data {
            if MenuItem::new("Paste")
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
            let sub_w = match cat {
                NodeCategory::Source => 168.0,
                NodeCategory::Processing => 126.0,
                NodeCategory::Output => 148.0,
            };
            egui::containers::menu::SubMenu::new().show(ui, &resp, |ui| {
                ui.set_width(sub_w);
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

    if !ui.ctx().text_edit_focused() && tab.wire_drop_picker.is_none() {
        if ui.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
            tab.delete_selected();
        } else if tab.selected_nodes.len() == 1
            && ui.input(|i| i.key_pressed(Key::F2))
            && let Some(&nid) = tab.selected_nodes.iter().next()
        {
            begin_node_rename(tab, nid);
        }
    }
}
