use egui::{
    Align, Color32, CornerRadius, Frame, Image, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, Vec2, ViewportCommand,
    scroll_area::ScrollBarVisibility,
};
use crate::core::UiStateCache;

use crate::ui::icons::{APP_ICON_SVG, UiIcon, ui_icon_image};
use crate::ui::state::WorkflowTabState;
use crate::ui::theme::{
    ACCENT_AMBER, BG_CHROME, BG_HOVER, BG_PRESSED, BG_SURFACE_CARD, BORDER_HOVER, BORDER_STRONG,
    BORDER_SUBTLE, ButtonStyle, CLOSE_BTN_HOVER_BG, CLOSE_BTN_HOVER_FG, MenuItem, RUN_BTN_BG,
    RUN_BTN_BORDER, RUN_BTN_HOVER_BG, RUN_BTN_HOVER_BORDER, RUN_BTN_TEXT, STOP_BTN_BG,
    STOP_BTN_BORDER, STOP_BTN_HOVER_BG, STOP_BTN_HOVER_BORDER, STOP_BTN_TEXT,
    TAB_ACCENT_HEX_COLORS, TEXT_INPUT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WIN_CLOSE_PRESSED,
    WIN_CLOSE_RED, studio_button, studio_menu_separator,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TitlebarCommand {
    None,
    NewTab,
    CloseTab(usize),
    SwitchTab(usize),
    MoveTab(usize, usize),
    RenameTab(usize, String),
    OpenFile,
    SaveFile,
    SaveFileAs,
    ExitApp,
    Undo,
    Redo,
    SelectAll,
    Copy,
    Paste,
    DeleteSelected,
    TogglePalette,
    ToggleTerminal,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    RefreshDevices,
    ToggleEngine,
}

/// Renders the integrated single-row Phonoodle title bar matching Python `ComfyTopBar`:
/// `[Brand 18x18 | File Edit View Engine | | Tabs + | Drag Space | Undo Redo Save Refresh Run | Min Max Close]`.
pub fn show_title_bar(
    ui: &mut Ui,
    tabs: &mut [WorkflowTabState],
    active_tab: usize,
    ui_state: &mut UiStateCache,
    has_clipboard: bool,
) -> TitlebarCommand {
    let mut cmd = TitlebarCommand::None;
    let bar_rect = Rect::from_min_size(ui.max_rect().min, Vec2::new(ui.max_rect().width(), 38.0));
    ui.painter().rect_filled(bar_rect, 0.0, BG_CHROME);
    ui.painter().line_segment(
        [
            Pos2::new(bar_rect.left(), bar_rect.bottom()),
            Pos2::new(bar_rect.right(), bar_rect.bottom()),
        ],
        Stroke::new(1.0, BORDER_SUBTLE),
    );

    let win_ctrl_w = 138.0; // 3 x 46px
    let actions_w = 340.0; // Undo(28) + Redo(28) + Save(76) + Refresh(90) + Run(80) + 5px gaps
    let actions_right = (bar_rect.max.x - win_ctrl_w - 8.0).max(bar_rect.min.x + 260.0);
    let actions_left = (actions_right - actions_w).max(bar_rect.min.x + 220.0);
    let left_cluster_rect = Rect::from_min_max(
        bar_rect.min,
        Pos2::new(actions_left, bar_rect.max.y),
    );

    let mut drag_start_x = left_cluster_rect.min.x + 120.0;
    ui.scope_builder(egui::UiBuilder::new().max_rect(left_cluster_rect), |ui| {
        ui.set_clip_rect(left_cluster_rect);
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal_centered(|ui| {
            ui.add_space(10.0);
            ui.add(Image::new(APP_ICON_SVG).fit_to_exact_size(Vec2::splat(18.0)))
                .on_hover_text("Phonoodle Studio");
            ui.add_space(4.0);

            show_menus(ui, &tabs[active_tab], ui_state, has_clipboard, &mut cmd);

            let (sep_r, _) = ui.allocate_exact_size(Vec2::new(8.0, 20.0), Sense::hover());
            ui.painter().line_segment(
                [
                    Pos2::new(sep_r.center().x, sep_r.top()),
                    Pos2::new(sep_r.center().x, sep_r.bottom()),
                ],
                Stroke::new(1.0, BORDER_SUBTLE),
            );

            show_workflow_tabs(ui, tabs, active_tab, &mut cmd);
            drag_start_x = ui.cursor().left();
        });
    });

    if actions_left > drag_start_x + 4.0 {
        let drag_rect = Rect::from_min_max(
            Pos2::new(drag_start_x, bar_rect.min.y),
            Pos2::new(actions_left, bar_rect.max.y),
        );
        let drag_resp = ui.interact(
            drag_rect,
            ui.make_persistent_id("titlebar_drag_region"),
            Sense::click_and_drag(),
        );
        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() {
            let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
    }

    let right_cluster_rect = Rect::from_min_max(
        Pos2::new(actions_left, bar_rect.min.y),
        Pos2::new(actions_right, bar_rect.max.y),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(right_cluster_rect), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            show_right_actions(ui, &tabs[active_tab], &mut cmd);
        });
    });

    let ctrl_rect = Rect::from_min_max(
        Pos2::new((bar_rect.max.x - win_ctrl_w).max(bar_rect.min.x), bar_rect.min.y),
        bar_rect.max,
    );
    show_electron_window_controls(ui, ctrl_rect, &mut cmd);

    ui.advance_cursor_after_rect(bar_rect);
    cmd
}

fn show_menus(
    ui: &mut Ui,
    tab: &WorkflowTabState,
    ui_state: &UiStateCache,
    has_clipboard: bool,
    cmd: &mut TitlebarCommand,
) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().button_padding = Vec2::new(9.0, 5.0);
        ui.spacing_mut().menu_margin = Margin::same(5);
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.bg_fill = Color32::TRANSPARENT;
        w.inactive.weak_bg_fill = Color32::TRANSPARENT;
        w.inactive.bg_stroke = Stroke::NONE;
        w.hovered.bg_fill = BG_SURFACE_CARD;
        w.hovered.weak_bg_fill = BG_SURFACE_CARD;
        w.hovered.bg_stroke = Stroke::NONE;
        w.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        w.active.bg_fill = BG_HOVER;
        w.active.weak_bg_fill = BG_HOVER;
        w.active.bg_stroke = Stroke::NONE;
        w.open.bg_fill = BG_SURFACE_CARD;
        w.open.weak_bg_fill = BG_SURFACE_CARD;
        w.open.bg_stroke = Stroke::NONE;
        show_menus_inner(ui, tab, ui_state, has_clipboard, cmd);
    });
}

fn show_menus_inner(
    ui: &mut Ui,
    tab: &WorkflowTabState,
    ui_state: &UiStateCache,
    has_clipboard: bool,
    cmd: &mut TitlebarCommand,
) {
    ui.menu_button(RichText::new("File").size(12.0).color(TEXT_SECONDARY), |ui| {
        ui.set_width(268.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if MenuItem::new("New Workflow")
            .icon(UiIcon::NewWorkflow)
            .shortcut("Ctrl+N")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::NewTab;
            ui.close();
        }
        if MenuItem::new("Open Workflow...")
            .icon(UiIcon::Folder)
            .shortcut("Ctrl+O")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::OpenFile;
            ui.close();
        }
        if MenuItem::new("Save Workflow")
            .icon(UiIcon::SaveFile)
            .shortcut("Ctrl+S")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::SaveFile;
            ui.close();
        }
        if MenuItem::new("Save Workflow As...")
            .icon(UiIcon::SaveAs)
            .shortcut("Ctrl+Shift+S")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::SaveFileAs;
            ui.close();
        }
        if MenuItem::new("Close Workflow Tab")
            .icon(UiIcon::CloseTab)
            .shortcut("Ctrl+W")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::CloseTab(usize::MAX);
            ui.close();
        }
    });

    ui.menu_button(RichText::new("Edit").size(12.0).color(TEXT_SECONDARY), |ui| {
        ui.set_width(268.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let undo_lbl = tab
            .undo
            .undo_text()
            .map_or_else(|| "Undo".to_owned(), |t| format!("Undo {t}"));
        if MenuItem::new(&undo_lbl)
            .icon(UiIcon::Undo)
            .shortcut("Ctrl+Z")
            .enabled(tab.undo.can_undo())
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::Undo;
            ui.close();
        }
        let redo_lbl = tab
            .undo
            .redo_text()
            .map_or_else(|| "Redo".to_owned(), |t| format!("Redo {t}"));
        if MenuItem::new(&redo_lbl)
            .icon(UiIcon::Redo)
            .shortcut("Ctrl+Y")
            .enabled(tab.undo.can_redo())
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::Redo;
            ui.close();
        }
        studio_menu_separator(ui);
        if MenuItem::new("Select All Nodes")
            .icon(UiIcon::SelectAll)
            .shortcut("Ctrl+A")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::SelectAll;
            ui.close();
        }
        if MenuItem::new("Copy")
            .shortcut("Ctrl+C")
            .enabled(!tab.selected_nodes.is_empty())
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::Copy;
            ui.close();
        }
        if MenuItem::new("Paste")
            .shortcut("Ctrl+V")
            .enabled(has_clipboard)
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::Paste;
            ui.close();
        }
        if MenuItem::new("Delete Selected")
            .icon(UiIcon::Delete)
            .shortcut("Del")
            .enabled(!tab.selected_nodes.is_empty() || !tab.selected_conns.is_empty())
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::DeleteSelected;
            ui.close();
        }
    });

    ui.menu_button(RichText::new("View").size(12.0).color(TEXT_SECONDARY), |ui| {
        ui.set_width(292.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if MenuItem::new("Meters, Status & Logs Terminal")
            .checked(ui_state.terminal_visible)
            .shortcut("Ctrl+`")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::ToggleTerminal;
            ui.close();
        }
        if MenuItem::new("Node Palette Sidebar")
            .checked(ui_state.palette_visible)
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::TogglePalette;
            ui.close();
        }
        studio_menu_separator(ui);
        if MenuItem::new("Zoom In")
            .icon(UiIcon::ZoomIn)
            .shortcut("Ctrl+=")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::ZoomIn;
            ui.close();
        }
        if MenuItem::new("Zoom Out")
            .icon(UiIcon::ZoomOut)
            .shortcut("Ctrl+-")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::ZoomOut;
            ui.close();
        }
        if MenuItem::new("Reset View")
            .icon(UiIcon::ZoomFit)
            .shortcut("Ctrl+0")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::ZoomFit;
            ui.close();
        }
    });

    ui.menu_button(RichText::new("Engine").size(12.0).color(TEXT_SECONDARY), |ui| {
        ui.set_width(264.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let (eng_icon, run_label) = if tab.stats.running {
            (UiIcon::StopBtn, "Stop Audio Engine")
        } else {
            (UiIcon::PlayBtn, "Start Audio Engine")
        };
        if MenuItem::new(run_label).icon(eng_icon).ui(ui).clicked() {
            *cmd = TitlebarCommand::ToggleEngine;
            ui.close();
        }
        if MenuItem::new("Refresh Devices & Processes")
            .icon(UiIcon::Refresh)
            .shortcut("F5")
            .ui(ui)
            .clicked()
        {
            *cmd = TitlebarCommand::RefreshDevices;
            ui.close();
        }
    });
}

fn workflow_tab_width(ui: &Ui, tab: &WorkflowTabState) -> f32 {
    if tab.renaming {
        return 152.0;
    }
    let title = if tab.dirty {
        format!("{} *", tab.title)
    } else {
        tab.title.clone()
    };
    let text_w = ui
        .painter()
        .layout_no_wrap(title, egui::FontId::proportional(12.0), TEXT_PRIMARY)
        .size()
        .x;
    (28.0 + text_w.ceil() + 14.0 + 16.0 + 12.0).clamp(118.0, 260.0)
}

fn show_workflow_tabs(
    ui: &mut Ui,
    tabs: &mut [WorkflowTabState],
    active_tab: usize,
    cmd: &mut TitlebarCommand,
) {
    let total_tabs_w: f32 = tabs.iter().map(|t| workflow_tab_width(ui, t)).sum::<f32>()
        + (tabs.len().saturating_sub(1) as f32 * 2.0);
    let max_tabs_w = (ui.available_width() - 34.0).max(80.0);
    let box_w = total_tabs_w.min(max_tabs_w).max(1.0);
    let (tabs_rect, _) = ui.allocate_exact_size(Vec2::new(box_w, 38.0), Sense::hover());

    ui.scope_builder(egui::UiBuilder::new().max_rect(tabs_rect), |ui| {
        ui.set_clip_rect(tabs_rect.intersect(ui.clip_rect()));
        ScrollArea::horizontal()
            .id_salt("workflow_tabs_scroll")
            .min_scrolled_height(38.0)
            .max_height(38.0)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.horizontal_centered(|ui| {
                    let mut tab_rects: Vec<(usize, Rect)> = Vec::with_capacity(tabs.len());
                    let mut dragged_idx: Option<(usize, f32)> = None;
                    for (idx, tab) in tabs.iter_mut().enumerate() {
                        let is_active = idx == active_tab;
                        if tab.renaming {
                            let te_frame = Frame::NONE
                                .fill(Color32::from_rgb(0x16, 0x16, 0x16))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(0x32, 0xA6, 0xFF)))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(6, 3));
                            let mut canceled = false;
                            let resp = te_frame.show(ui, |ui| {
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut tab.rename_buf)
                                        .desired_width(136.0)
                                        .frame(Frame::NONE)
                                        .font(egui::FontId::proportional(12.0))
                                        .text_color(TEXT_PRIMARY),
                                );
                                if tab.rename_needs_focus {
                                    te.request_focus();
                                    tab.rename_needs_focus = false;
                                }
                                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                    canceled = true;
                                }
                                te
                            });
                            let te = resp.inner;
                            if canceled {
                                tab.renaming = false;
                            } else if te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                let cleaned: String = tab
                                    .rename_buf
                                    .trim()
                                    .chars()
                                    .filter(|c| *c != '/' && *c != '\\')
                                    .collect();
                                if !cleaned.is_empty() {
                                    *cmd = TitlebarCommand::RenameTab(idx, cleaned);
                                }
                                tab.renaming = false;
                            }
                            continue;
                        }

                        let title = if tab.dirty {
                            format!("{} *", tab.title)
                        } else {
                            tab.title.clone()
                        };

                        let tab_w = workflow_tab_width(ui, tab);
                        let (tab_rect, tab_resp) =
                            ui.allocate_exact_size(Vec2::new(tab_w, 38.0), Sense::click_and_drag());
                        tab_rects.push((idx, tab_rect));

                        let close_rect = Rect::from_center_size(
                            Pos2::new(tab_rect.right() - 18.0, tab_rect.center().y),
                            Vec2::splat(16.0),
                        );
                        let close_resp = ui
                            .interact(close_rect, ui.make_persistent_id(("tab_close", idx)), Sense::click())
                            .on_hover_text("Close Workflow Tab");

                        let tab_hovered = tab_resp.hovered() || close_resp.hovered();
                        if is_active {
                            if tab_hovered {
                                ui.painter()
                                    .rect_filled(tab_rect, 0.0, Color32::from_rgb(0x1B, 0x1A, 0x18));
                            }
                            ui.painter().line_segment(
                                [
                                    Pos2::new(tab_rect.left(), tab_rect.bottom() - 1.0),
                                    Pos2::new(tab_rect.right(), tab_rect.bottom() - 1.0),
                                ],
                                Stroke::new(2.0, ACCENT_AMBER),
                            );
                        } else if tab_hovered {
                            ui.painter()
                                .rect_filled(tab_rect, 0.0, Color32::from_rgb(0x1E, 0x1C, 0x1A));
                        }

                        let dot_center = Pos2::new(tab_rect.left() + 17.0, tab_rect.center().y);
                        if tab.stats.running {
                            ui.painter().circle_filled(
                                dot_center,
                                4.2,
                                Color32::from_rgba_unmultiplied(0x58, 0xB9, 0x8D, 60),
                            );
                            ui.painter()
                                .circle_filled(dot_center, 2.5, Color32::from_rgb(0x58, 0xB9, 0x8D));
                        } else {
                            let base = TAB_ACCENT_HEX_COLORS[idx % TAB_ACCENT_HEX_COLORS.len()];
                            let muted_dot = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 140);
                            ui.painter().circle_filled(dot_center, 2.3, muted_dot);
                        }

                        let label_clip = Rect::from_min_max(
                            Pos2::new(tab_rect.left() + 28.0, tab_rect.top()),
                            Pos2::new(close_rect.left() - 8.0, tab_rect.bottom()),
                        );
                        let text_col = if is_active { TEXT_PRIMARY } else { TEXT_MUTED };
                        let mut job = egui::text::LayoutJob::single_section(
                            title.clone(),
                            egui::TextFormat {
                                font_id: egui::FontId::proportional(12.0),
                                color: text_col,
                                ..Default::default()
                            },
                        );
                        job.wrap.max_width = label_clip.width().max(12.0);
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        let galley = ui.painter().layout_job(job);
                        let text_pos = Pos2::new(
                            label_clip.left(),
                            label_clip.center().y - galley.size().y * 0.5,
                        );
                        ui.painter().with_clip_rect(label_clip).galley(text_pos, galley, text_col);
                        let title_owned = title.clone();
                        let tab_resp = tab_resp
                            .on_hover_text(&title)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        tab_resp.widget_info(move || {
                            egui::WidgetInfo::selected(egui::Role::Tab, true, is_active, &title_owned)
                        });

                        if close_resp.hovered() {
                            ui.painter()
                                .rect_filled(close_rect, CornerRadius::same(4), CLOSE_BTN_HOVER_BG);
                        }
                        ui.painter().text(
                            close_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "×",
                            egui::FontId::proportional(13.0),
                            if close_resp.hovered() {
                                CLOSE_BTN_HOVER_FG
                            } else {
                                TEXT_MUTED
                            },
                        );
                        let close_tip = format!("Close {title}");
                        close_resp.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, &close_tip)
                        });

                        if close_resp.clicked() || tab_resp.middle_clicked() {
                            *cmd = TitlebarCommand::CloseTab(idx);
                        } else if tab_resp.double_clicked() {
                            tab.rename_buf = tab.title.clone();
                            tab.renaming = true;
                            tab.rename_needs_focus = true;
                        } else if tab_resp.clicked() && !is_active {
                            *cmd = TitlebarCommand::SwitchTab(idx);
                        }
                        if tab_resp.dragged()
                            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                        {
                            dragged_idx = Some((idx, pos.x));
                        }
                    }

                    if let Some((from_idx, ptr_x)) = dragged_idx {
                        if from_idx > 0
                            && let Some(&(_, prev_r)) = tab_rects.iter().find(|(i, _)| *i == from_idx - 1)
                            && ptr_x < prev_r.center().x
                        {
                            *cmd = TitlebarCommand::MoveTab(from_idx, from_idx - 1);
                        } else if from_idx + 1 < tabs.len()
                            && let Some(&(_, next_r)) = tab_rects.iter().find(|(i, _)| *i == from_idx + 1)
                            && ptr_x > next_r.center().x
                        {
                            *cmd = TitlebarCommand::MoveTab(from_idx, from_idx + 1);
                        }
                    }
                });
            });
    });

    ui.add_space(2.0);
    let plus_resp = studio_button(
        ui,
        ButtonStyle {
            idle_bg: Color32::TRANSPARENT,
            hover_bg: BG_SURFACE_CARD,
            pressed_bg: BG_HOVER,
            idle_border: Color32::TRANSPARENT,
            hover_border: Color32::TRANSPARENT,
            idle_fg: TEXT_MUTED,
            hover_fg: TEXT_PRIMARY,
            padding: Vec2::ZERO,
            min_size: Vec2::splat(26.0),
            corner: 5,
            enabled: true,
        },
        RichText::new("+").size(15.0),
    )
    .on_hover_text("New Blank Workflow (Ctrl+N)");
    if plus_resp.clicked() {
        *cmd = TitlebarCommand::NewTab;
    }
}

fn show_right_actions(ui: &mut Ui, tab: &WorkflowTabState, cmd: &mut TitlebarCommand) {
    let running = tab.stats.running;
    let (idle_bg, hov_bg, press_bg, idle_bdr, hov_bdr, fg, icon, label) = if running {
        (
            STOP_BTN_BG,
            STOP_BTN_HOVER_BG,
            Color32::from_rgb(0x47, 0x2B, 0x29),
            STOP_BTN_BORDER,
            STOP_BTN_HOVER_BORDER,
            STOP_BTN_TEXT,
            UiIcon::StopBtn,
            "Stop",
        )
    } else {
        (
            RUN_BTN_BG,
            RUN_BTN_HOVER_BG,
            Color32::from_rgb(0x28, 0x45, 0x33),
            RUN_BTN_BORDER,
            RUN_BTN_HOVER_BORDER,
            RUN_BTN_TEXT,
            UiIcon::PlayBtn,
            "Run",
        )
    };
    if studio_button(
        ui,
        ButtonStyle {
            idle_bg,
            hover_bg: hov_bg,
            pressed_bg: press_bg,
            idle_border: idle_bdr,
            hover_border: hov_bdr,
            idle_fg: fg,
            hover_fg: fg,
            padding: Vec2::new(14.0, 4.0),
            min_size: Vec2::new(0.0, 26.0),
            corner: 6,
            enabled: true,
        },
        (ui_icon_image(icon, 12.0), RichText::new(label).size(12.0).strong()),
    )
    .on_hover_text("Start / Stop Real-Time Audio Engine")
    .clicked()
    {
        *cmd = TitlebarCommand::ToggleEngine;
    }

    if studio_button(
        ui,
        ButtonStyle {
            idle_bg: BG_SURFACE_CARD,
            hover_bg: BG_HOVER,
            pressed_bg: BG_PRESSED,
            idle_border: BORDER_STRONG,
            hover_border: BORDER_HOVER,
            idle_fg: TEXT_INPUT,
            hover_fg: TEXT_PRIMARY,
            padding: Vec2::new(11.0, 4.0),
            min_size: Vec2::new(0.0, 26.0),
            corner: 6,
            enabled: true,
        },
        (ui_icon_image(UiIcon::Refresh, 14.0), RichText::new("Refresh").size(12.0)),
    )
    .on_hover_text("Refresh Windows Audio Devices & Processes (F5)")
    .clicked()
    {
        *cmd = TitlebarCommand::RefreshDevices;
    }

    if studio_button(
        ui,
        ButtonStyle {
            idle_bg: BG_SURFACE_CARD,
            hover_bg: BG_HOVER,
            pressed_bg: BG_PRESSED,
            idle_border: BORDER_STRONG,
            hover_border: BORDER_HOVER,
            idle_fg: TEXT_INPUT,
            hover_fg: TEXT_PRIMARY,
            padding: Vec2::new(11.0, 4.0),
            min_size: Vec2::new(0.0, 26.0),
            corner: 6,
            enabled: true,
        },
        (ui_icon_image(UiIcon::SaveFile, 14.0), RichText::new("Save").size(12.0)),
    )
    .on_hover_text("Save Workflow (Ctrl+S)")
    .clicked()
    {
        *cmd = TitlebarCommand::SaveFile;
    }

    let can_redo = tab.undo.can_redo();
    if studio_button(
        ui,
        ButtonStyle {
            idle_bg: Color32::TRANSPARENT,
            hover_bg: BG_SURFACE_CARD,
            pressed_bg: BG_HOVER,
            idle_border: Color32::TRANSPARENT,
            hover_border: BORDER_SUBTLE,
            idle_fg: TEXT_SECONDARY,
            hover_fg: TEXT_PRIMARY,
            padding: Vec2::new(6.0, 4.0),
            min_size: Vec2::splat(26.0),
            corner: 6,
            enabled: can_redo,
        },
        ui_icon_image(UiIcon::Redo, 16.0),
    )
    .on_hover_text("Redo (Ctrl+Y)")
    .clicked()
    {
        *cmd = TitlebarCommand::Redo;
    }

    let can_undo = tab.undo.can_undo();
    if studio_button(
        ui,
        ButtonStyle {
            idle_bg: Color32::TRANSPARENT,
            hover_bg: BG_SURFACE_CARD,
            pressed_bg: BG_HOVER,
            idle_border: Color32::TRANSPARENT,
            hover_border: BORDER_SUBTLE,
            idle_fg: TEXT_SECONDARY,
            hover_fg: TEXT_PRIMARY,
            padding: Vec2::new(6.0, 4.0),
            min_size: Vec2::splat(26.0),
            corner: 6,
            enabled: can_undo,
        },
        ui_icon_image(UiIcon::Undo, 16.0),
    )
    .on_hover_text("Undo (Ctrl+Z)")
    .clicked()
    {
        *cmd = TitlebarCommand::Undo;
    }
}

fn show_electron_window_controls(ui: &mut Ui, ctrl_rect: Rect, cmd: &mut TitlebarCommand) {
    let w = ctrl_rect.width() / 3.0;
    let h = ctrl_rect.height();
    let min_rect = Rect::from_min_size(ctrl_rect.min, Vec2::new(w, h));
    let max_rect = Rect::from_min_size(Pos2::new(ctrl_rect.min.x + w, ctrl_rect.min.y), Vec2::new(w, h));
    let close_rect = Rect::from_min_size(Pos2::new(ctrl_rect.min.x + w * 2.0, ctrl_rect.min.y), Vec2::new(w, h));

    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let hover_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 20);
    let press_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 36);

    let min_resp = ui.interact(min_rect, ui.scope_id().with("win_min"), Sense::click());
    if min_resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(min_rect, 0.0, press_fill);
    } else if min_resp.hovered() {
        ui.painter().rect_filled(min_rect, 0.0, hover_fill);
    }
    paint_centered_icon(ui, min_rect, UiIcon::WinMinimize, 11.0);
    if min_resp.clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    let max_resp = ui.interact(max_rect, ui.scope_id().with("win_max"), Sense::click());
    if max_resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(max_rect, 0.0, press_fill);
    } else if max_resp.hovered() {
        ui.painter().rect_filled(max_rect, 0.0, hover_fill);
    }
    paint_centered_icon(
        ui,
        max_rect,
        if maximized {
            UiIcon::WinRestore
        } else {
            UiIcon::WinMaximize
        },
        11.0,
    );
    if max_resp.clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }

    let close_resp = ui.interact(close_rect, ui.scope_id().with("win_close"), Sense::click());
    let close_hovered = close_resp.hovered();
    let close_pressed = close_resp.is_pointer_button_down_on();
    if close_pressed {
        ui.painter().rect_filled(close_rect, 0.0, WIN_CLOSE_PRESSED);
    } else if close_hovered {
        ui.painter().rect_filled(close_rect, 0.0, WIN_CLOSE_RED);
    }
    paint_centered_icon(
        ui,
        close_rect,
        if close_hovered || close_pressed {
            UiIcon::WinCloseHover
        } else {
            UiIcon::WinClose
        },
        11.0,
    );
    if close_resp.clicked() {
        *cmd = TitlebarCommand::ExitApp;
    }
}

fn paint_centered_icon(ui: &mut Ui, cell: Rect, icon: UiIcon, size: f32) {
    let icon_rect = Rect::from_center_size(cell.center(), Vec2::splat(size));
    ui_icon_image(icon, size).paint_at(ui, icon_rect);
}
