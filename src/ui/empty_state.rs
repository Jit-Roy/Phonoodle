use std::path::PathBuf;

use egui::{
    Align, Color32, CornerRadius, Frame, Key, Layout, Margin, Order, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::core::{DataFlow, DeviceInfo, NodeType};
use crate::ui::icons::{UiIcon, node_icon_image, ui_icon_image};
use crate::ui::state::{PaletteDragPayload, WorkflowTabState};
use crate::ui::theme::{
    BG_CANVAS, BG_HOVER, BG_PRESSED, BG_SURFACE, BG_SURFACE_CARD, BG_SURFACE_HEADER, BORDER_STRONG,
    BORDER_SUBTLE, CLOSE_BTN_HOVER_BG, CLOSE_BTN_HOVER_FG, MENU_BG, MENU_BORDER, TEXT_INPUT,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, layout_elided_line, node_accent_color,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarterTemplateId {
    AppToVirtualCable,
    MicVoiceChain,
    MultiSourceMixer,
    DesktopAudioSplitter,
    PlayerAndWavRecorder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmptyStateAction {
    None,
    NewWorkflow,
    ImportWorkflow,
    OpenWorkflowPath(PathBuf),
    CreateFromTemplate(StarterTemplateId),
}

pub struct StarterTemplateSpec {
    pub id: StarterTemplateId,
    pub title: &'static str,
    pub description: &'static str,
    pub tag: &'static str,
    pub icon_node: NodeType,
    pub keywords: &'static str,
}

pub const STARTER_TEMPLATES: &[StarterTemplateSpec] = &[
    StarterTemplateSpec {
        id: StarterTemplateId::AppToVirtualCable,
        title: "App Audio to Virtual Cable",
        description: "Route a running Windows app through Volume & 5-band Equalizer into a virtual cable",
        tag: "4 nodes",
        icon_node: NodeType::AppCapture,
        keywords: "app process application virtual cable eq volume capture",
    },
    StarterTemplateSpec {
        id: StarterTemplateId::MicVoiceChain,
        title: "Microphone Voice Chain",
        description: "Capture physical microphone audio through 5-band Equalizer & Gain trim",
        tag: "4 nodes",
        icon_node: NodeType::MicInput,
        keywords: "mic microphone voice eq gain virtual input physical",
    },
    StarterTemplateSpec {
        id: StarterTemplateId::MultiSourceMixer,
        title: "Multi-Source Audio Mixer",
        description: "Blend System Audio, Microphone, and Audio Player into a single master output",
        tag: "5 nodes",
        icon_node: NodeType::Mixer,
        keywords: "mixer blend system loopback mic player speaker master",
    },
    StarterTemplateSpec {
        id: StarterTemplateId::DesktopAudioSplitter,
        title: "Desktop Audio Splitter",
        description: "Split Windows loopback audio simultaneously to Headphones and a Virtual Cable",
        tag: "4 nodes",
        icon_node: NodeType::Splitter,
        keywords: "system loopback splitter broadcast speaker virtual",
    },
    StarterTemplateSpec {
        id: StarterTemplateId::PlayerAndWavRecorder,
        title: "Audio Player & WAV Recorder",
        description: "Play an audio track while monitoring on Speakers and recording a clean WAV file",
        tag: "4 nodes",
        icon_node: NodeType::FileRecording,
        keywords: "player wav record file monitor speaker splitter",
    },
];

/// Renders the ComfyUI-inspired empty-workspace launcher when all workflow tabs are closed.
pub fn show_empty_workspace(
    ui: &mut Ui,
    search_query: &mut String,
    search_selected_idx: &mut usize,
    recent_paths: &[String],
) -> (EmptyStateAction, Rect) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, BG_CANVAS);

    let mut action = EmptyStateAction::None;
    let col_w = (rect.width() - 48.0).clamp(280.0, 520.0);
    let top_pad = ((rect.height() - 460.0) * 0.34).clamp(22.0, 84.0);
    let col_left = rect.center().x - col_w * 0.5;
    let content_rect = Rect::from_min_max(
        Pos2::new(col_left, rect.top() + top_pad),
        Pos2::new(
            col_left + col_w,
            (rect.bottom() - 16.0).max(rect.top() + top_pad + 140.0),
        ),
    );

    let mut search_bar_rect = Rect::NOTHING;
    let mut enter_pressed = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.vertical(|ui| {
            ui.set_width(col_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            let (bar_r, enter) = show_template_search_bar(ui, col_w, search_query);
            search_bar_rect = bar_r;
            enter_pressed = enter;
            ui.add_space(20.0);
            show_start_from_scratch_section(ui, col_w, &mut action);
            ui.add_space(16.0);
            show_starter_templates_section(ui, col_w, &mut action);
        });
    });

    if !search_query.trim().is_empty() {
        show_empty_search_dropdown(
            ui,
            rect,
            search_bar_rect,
            search_query,
            search_selected_idx,
            recent_paths,
            enter_pressed,
            &mut action,
        );
    } else {
        *search_selected_idx = 0;
    }

    ui.allocate_rect(rect, Sense::hover());
    (action, rect)
}

fn show_template_search_bar(
    ui: &mut Ui,
    col_w: f32,
    search_query: &mut String,
) -> (Rect, bool) {
    let (bar_rect, bar_resp) = ui.allocate_exact_size(Vec2::new(col_w, 38.0), Sense::click());
    let te_id = ui.make_persistent_id("empty_workspace_search_input");
    let has_focus = ui.ctx().memory(|m| m.has_focus(te_id));
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(8), BG_SURFACE);
    ui.painter().rect_stroke(
        bar_rect,
        CornerRadius::same(8),
        Stroke::new(
            1.0,
            if has_focus || bar_resp.hovered() {
                Color32::from_rgb(0x52, 0x4D, 0x47)
            } else {
                BORDER_STRONG
            },
        ),
        egui::StrokeKind::Inside,
    );

    let mut enter_pressed = false;
    let mut focus_requested = bar_resp.clicked();
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(bar_rect.shrink2(Vec2::new(12.0, 4.0))),
        |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(ui_icon_image(UiIcon::Search, 14.5));

                let right_badge_w = if search_query.is_empty() { 0.0 } else { 24.0 };
                let te_w = (ui.available_width() - right_badge_w - 6.0).max(80.0);
                let te_resp = ui.add(
                    TextEdit::singleline(search_query)
                        .id(te_id)
                        .hint_text("Search workflows and templates...")
                        .frame(Frame::NONE)
                        .margin(Margin::ZERO)
                        .align(egui::Align2::LEFT_CENTER)
                        .font(egui::FontId::proportional(12.5))
                        .text_color(TEXT_INPUT)
                        .desired_width(te_w),
                );
                if focus_requested {
                    te_resp.request_focus();
                    focus_requested = false;
                }
                if (has_focus || te_resp.has_focus() || te_resp.lost_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    enter_pressed = true;
                }

                if !search_query.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (crect, cresp) =
                            ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        let chov = cresp.hovered();
                        if chov {
                            ui.painter().rect_filled(
                                crect,
                                CornerRadius::same(4),
                                CLOSE_BTN_HOVER_BG,
                            );
                        }
                        ui.painter().text(
                            crect.center(),
                            egui::Align2::CENTER_CENTER,
                            "×",
                            egui::FontId::proportional(13.0),
                            if chov { CLOSE_BTN_HOVER_FG } else { TEXT_MUTED },
                        );
                        let cresp = cresp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Clear search");
                        cresp.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                "Clear Template Search",
                            )
                        });
                        if cresp.clicked() {
                            search_query.clear();
                        }
                    });
                }
            });
        },
    );
    (bar_rect, enter_pressed)
}

enum SearchHitKind {
    SavedWorkflow(PathBuf),
    Template(&'static StarterTemplateSpec),
}

struct SearchHit {
    title: String,
    subtitle: String,
    kind: SearchHitKind,
}

fn collect_empty_search_hits(search_query: &str, recent_paths: &[String]) -> Vec<SearchHit> {
    let needle = search_query.trim().to_ascii_lowercase();
    let mut hits = Vec::new();

    for raw in recent_paths {
        let p = PathBuf::from(raw);
        if !p.is_file() {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.to_ascii_lowercase().contains(&needle)
            || raw.to_ascii_lowercase().contains(&needle)
        {
            hits.push(SearchHit {
                title: stem.to_owned(),
                subtitle: p.to_string_lossy().into_owned(),
                kind: SearchHitKind::SavedWorkflow(p),
            });
        }
    }

    for spec in STARTER_TEMPLATES {
        if spec.title.to_ascii_lowercase().contains(&needle)
            || spec.description.to_ascii_lowercase().contains(&needle)
            || spec.keywords.contains(&needle)
        {
            hits.push(SearchHit {
                title: spec.title.to_owned(),
                subtitle: spec.description.to_owned(),
                kind: SearchHitKind::Template(spec),
            });
        }
    }

    hits.sort_by_key(|h| {
        let is_tpl = u8::from(matches!(h.kind, SearchHitKind::Template(_)));
        let title_lc = h.title.to_ascii_lowercase();
        let rank = if title_lc.starts_with(&needle) {
            0u8
        } else if title_lc.contains(&needle) {
            1
        } else {
            2
        };
        (is_tpl, rank)
    });
    hits
}

#[allow(clippy::too_many_arguments)]
fn show_empty_search_dropdown(
    ui: &mut Ui,
    canvas_rect: Rect,
    bar_rect: Rect,
    search_query: &mut String,
    selected_idx: &mut usize,
    recent_paths: &[String],
    enter_pressed: bool,
    action: &mut EmptyStateAction,
) {
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        search_query.clear();
        *selected_idx = 0;
        return;
    }

    let hits = collect_empty_search_hits(search_query, recent_paths);
    if hits.is_empty() {
        *selected_idx = 0;
    } else {
        *selected_idx = (*selected_idx).min(hits.len() - 1);
        if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
            *selected_idx = (*selected_idx + 1) % hits.len();
        } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
            *selected_idx = (*selected_idx + hits.len() - 1) % hits.len();
        }
    }

    let mut chosen: Option<usize> = None;
    let max_h = (canvas_rect.bottom() - bar_rect.bottom() - 24.0).clamp(140.0, 360.0);
    let area_pos = Pos2::new(bar_rect.left(), bar_rect.bottom() + 4.0);
    let area_resp = egui::Area::new(ui.make_persistent_id("empty_search_dropdown"))
        .fixed_pos(area_pos)
        .fade_in(false)
        .order(Order::Foreground)
        .show(ui.ctx(), |ui| {
            Frame::NONE
                .fill(MENU_BG)
                .stroke(Stroke::new(1.0, MENU_BORDER))
                .corner_radius(CornerRadius::same(10))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                })
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width((bar_rect.width() - 12.0).max(200.0));
                    ui.scope(|ui| {
                        let w = &mut ui.visuals_mut().widgets;
                        w.inactive.fg_stroke.color = Color32::WHITE;
                        w.hovered.fg_stroke.color = Color32::WHITE;
                        w.active.fg_stroke.color = Color32::WHITE;
                        let s = &mut ui.spacing_mut().scroll;
                        s.floating = false;
                        s.bar_width = 6.0;
                        s.bar_inner_margin = 4.0;
                        s.bar_outer_margin = 2.0;
                        s.dormant_handle_opacity = 0.55;
                        s.active_handle_opacity = 0.90;
                        s.interact_handle_opacity = 1.0;

                        ScrollArea::vertical()
                            .id_salt("empty_search_dropdown_scroll")
                            .max_height(max_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                if hits.is_empty() {
                                    ui.add_space(14.0);
                                    ui.centered_and_justified(|ui| {
                                        ui.label(
                                            RichText::new("No matching workflows or templates")
                                                .size(12.0)
                                                .color(TEXT_MUTED),
                                        );
                                    });
                                    ui.add_space(14.0);
                                    return;
                                }

                                let mut shown_wf_hdr = false;
                                let mut shown_tpl_hdr = false;
                                for (idx, hit) in hits.iter().enumerate() {
                                    match hit.kind {
                                        SearchHitKind::SavedWorkflow(_) if !shown_wf_hdr => {
                                            shown_wf_hdr = true;
                                            ui.add_space(2.0);
                                            ui.label(
                                                RichText::new("  Workflows")
                                                    .size(11.0)
                                                    .color(TEXT_MUTED),
                                            );
                                            ui.add_space(2.0);
                                        }
                                        SearchHitKind::Template(_) if !shown_tpl_hdr => {
                                            shown_tpl_hdr = true;
                                            ui.add_space(if shown_wf_hdr { 6.0 } else { 2.0 });
                                            ui.label(
                                                RichText::new("  Templates")
                                                    .size(11.0)
                                                    .color(TEXT_MUTED),
                                            );
                                            ui.add_space(2.0);
                                        }
                                        _ => {}
                                    }
                                    if show_search_dropdown_row(ui, hit, idx == *selected_idx)
                                        .clicked()
                                    {
                                        chosen = Some(idx);
                                    }
                                }
                            });
                    });
                });
        });

    if enter_pressed && !hits.is_empty() {
        chosen = Some(*selected_idx);
    }
    if let Some(idx) = chosen
        && let Some(hit) = hits.get(idx)
    {
        search_query.clear();
        *selected_idx = 0;
        *action = match &hit.kind {
            SearchHitKind::SavedWorkflow(path) => EmptyStateAction::OpenWorkflowPath(path.clone()),
            SearchHitKind::Template(spec) => EmptyStateAction::CreateFromTemplate(spec.id),
        };
        return;
    }

    let dropdown_rect = area_resp.response.rect;
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(ptr) = ui.input(|i| i.pointer.interact_pos())
        && !bar_rect.contains(ptr)
        && !dropdown_rect.contains(ptr)
    {
        search_query.clear();
        *selected_idx = 0;
    }
}

fn show_search_dropdown_row(ui: &mut Ui, hit: &SearchHit, is_selected: bool) -> egui::Response {
    let w = ui.available_width().max(180.0);
    let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::click());
    let hov = resp.hovered();
    if is_selected || hov {
        let fill = if hov { BG_PRESSED } else { BG_HOVER };
        ui.painter().rect_filled(row_rect, CornerRadius::same(7), fill);
    }

    let icon_center = Pos2::new(row_rect.left() + 22.0, row_rect.center().y);
    match hit.kind {
        SearchHitKind::SavedWorkflow(_) => {
            let accent = Color32::from_rgb(0x6B, 0x9A, 0xD9);
            let badge_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
            ui.painter().circle_filled(icon_center, 13.0, badge_col);
            let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(14.0));
            ui_icon_image(UiIcon::ActivityWorkflows, 14.0)
                .tint(accent)
                .paint_at(ui, icon_rect);
        }
        SearchHitKind::Template(spec) => {
            let accent = node_accent_color(spec.icon_node);
            let badge_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
            ui.painter().circle_filled(icon_center, 13.0, badge_col);
            let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(14.5));
            node_icon_image(spec.icon_node, 14.5).paint_at(ui, icon_rect);
        }
    }

    let hint_reserve = if is_selected || hov { 32.0 } else { 8.0 };
    if is_selected || hov {
        let ret_rect = Rect::from_center_size(
            Pos2::new(row_rect.right() - 18.0, row_rect.center().y),
            Vec2::new(20.0, 18.0),
        );
        ui.painter()
            .rect_filled(ret_rect, CornerRadius::same(4), BG_SURFACE_HEADER);
        ui.painter().rect_stroke(
            ret_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, BORDER_STRONG),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            ret_rect.center(),
            egui::Align2::CENTER_CENTER,
            "↵",
            egui::FontId::proportional(11.0),
            TEXT_SECONDARY,
        );
    }

    let text_left = row_rect.left() + 44.0;
    let max_w = (row_rect.right() - text_left - hint_reserve).max(60.0);
    let (title_galley, _) = layout_elided_line(
        ui,
        &hit.title,
        egui::FontId::proportional(12.5),
        Color32::WHITE,
        max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 5.0),
        title_galley,
        Color32::WHITE,
    );

    let (sub_galley, _) = layout_elided_line(
        ui,
        &hit.subtitle,
        egui::FontId::proportional(10.5),
        Color32::from_rgb(0xD8, 0xD4, 0xCE),
        max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 24.0),
        sub_galley,
        Color32::from_rgb(0xD8, 0xD4, 0xCE),
    );

    let title_owned = hit.title.clone();
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{}\n{}", hit.title, hit.subtitle));
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &title_owned));
    resp
}

fn show_start_from_scratch_section(
    ui: &mut Ui,
    col_w: f32,
    action: &mut EmptyStateAction,
) {
    ui.label(RichText::new("Start from scratch").size(12.0).color(TEXT_MUTED));
    ui.add_space(6.0);

    if show_scratch_action_row(
        ui,
        col_w,
        None,
        "Empty workflow",
        "Create a blank audio canvas — drag nodes from the palette or right-click to add",
        "Create Empty Workflow (Ctrl+N)",
    )
    .clicked()
    {
        *action = EmptyStateAction::NewWorkflow;
    }

    ui.add_space(6.0);

    if show_scratch_action_row(
        ui,
        col_w,
        Some(UiIcon::Folder),
        "Import workflow",
        "Open an existing Phonoodle workflow file (.json, .aflow, .afgraph)",
        "Import Workflow File (Ctrl+O)",
    )
    .clicked()
    {
        *action = EmptyStateAction::ImportWorkflow;
    }
}

fn show_scratch_action_row(
    ui: &mut Ui,
    col_w: f32,
    badge_icon: Option<UiIcon>,
    title: &str,
    desc: &str,
    tooltip: &str,
) -> egui::Response {
    let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(col_w, 48.0), Sense::click());
    let hov = resp.hovered();
    let fill = if resp.is_pointer_button_down_on() {
        BG_PRESSED
    } else if hov {
        BG_HOVER
    } else {
        Color32::from_rgba_unmultiplied(0x20, 0x1E, 0x1C, 150)
    };
    ui.painter().rect_filled(row_rect, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(
        row_rect,
        CornerRadius::same(8),
        Stroke::new(1.0, if hov { BORDER_STRONG } else { BORDER_SUBTLE }),
        egui::StrokeKind::Inside,
    );

    let badge_rect = Rect::from_center_size(
        Pos2::new(row_rect.left() + 26.0, row_rect.center().y),
        Vec2::splat(32.0),
    );
    ui.painter()
        .rect_filled(badge_rect, CornerRadius::same(7), BG_SURFACE_CARD);
    ui.painter().rect_stroke(
        badge_rect,
        CornerRadius::same(7),
        Stroke::new(1.0, BORDER_STRONG),
        egui::StrokeKind::Inside,
    );
    if let Some(ic) = badge_icon {
        let icon_rect = Rect::from_center_size(badge_rect.center(), Vec2::splat(15.0));
        ui_icon_image(ic, 15.0).paint_at(ui, icon_rect);
    } else {
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional(17.0),
            if hov { Color32::WHITE } else { TEXT_PRIMARY },
        );
    }

    let text_left = row_rect.left() + 52.0;
    let max_w = (row_rect.right() - text_left - 12.0).max(80.0);
    let (title_galley, _) = layout_elided_line(
        ui,
        title,
        egui::FontId::proportional(13.0),
        Color32::WHITE,
        max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 7.0),
        title_galley,
        Color32::WHITE,
    );

    let (desc_galley, _) = layout_elided_line(
        ui,
        desc,
        egui::FontId::proportional(11.0),
        Color32::from_rgb(0xD8, 0xD4, 0xCE),
        max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 26.0),
        desc_galley,
        Color32::from_rgb(0xD8, 0xD4, 0xCE),
    );

    let title_owned = title.to_owned();
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &title_owned));
    resp
}

fn show_starter_templates_section(
    ui: &mut Ui,
    col_w: f32,
    action: &mut EmptyStateAction,
) {
    ui.label(RichText::new("Starter templates").size(12.0).color(TEXT_MUTED));
    ui.add_space(6.0);

    let scroll_h = ui.available_height().max(90.0);
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.fg_stroke.color = Color32::WHITE;
        w.hovered.fg_stroke.color = Color32::WHITE;
        w.active.fg_stroke.color = Color32::WHITE;
        let s = &mut ui.spacing_mut().scroll;
        s.floating = false;
        s.bar_width = 6.0;
        s.bar_inner_margin = 4.0;
        s.bar_outer_margin = 2.0;
        s.dormant_handle_opacity = 0.55;
        s.active_handle_opacity = 0.90;
        s.interact_handle_opacity = 1.0;

        ScrollArea::vertical()
            .id_salt("empty_workspace_templates")
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(col_w);
                ui.spacing_mut().item_spacing.y = 4.0;
                for spec in STARTER_TEMPLATES {
                    if show_template_row(ui, spec).clicked() {
                        *action = EmptyStateAction::CreateFromTemplate(spec.id);
                    }
                }
            });
    });
}

fn show_template_row(ui: &mut Ui, spec: &StarterTemplateSpec) -> egui::Response {
    let w = ui.available_width().max(180.0);
    let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::click());
    let hov = resp.hovered();
    let bg = if resp.is_pointer_button_down_on() {
        BG_PRESSED
    } else if hov {
        BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(row_rect, CornerRadius::same(7), bg);
    }

    let accent = node_accent_color(spec.icon_node);
    let icon_center = Pos2::new(row_rect.left() + 24.0, row_rect.center().y);
    let badge_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34);
    ui.painter().circle_filled(icon_center, 14.0, badge_col);
    let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(15.0));
    node_icon_image(spec.icon_node, 15.0).paint_at(ui, icon_rect);

    let tag_galley = ui.painter().layout_no_wrap(
        spec.tag.to_owned(),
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

    let text_left = row_rect.left() + 50.0;
    let title_max_w = (tag_rect.left() - text_left - 8.0).max(60.0);
    let (title_galley, _) = layout_elided_line(
        ui,
        spec.title,
        egui::FontId::proportional(12.5),
        Color32::WHITE,
        title_max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 6.0),
        title_galley,
        Color32::WHITE,
    );

    let sub_max_w = (row_rect.right() - text_left - 10.0).max(60.0);
    let (sub_galley, _) = layout_elided_line(
        ui,
        spec.description,
        egui::FontId::proportional(10.5),
        Color32::from_rgb(0xD8, 0xD4, 0xCE),
        sub_max_w,
    );
    ui.painter().galley(
        Pos2::new(text_left, row_rect.top() + 25.0),
        sub_galley,
        Color32::from_rgb(0xD8, 0xD4, 0xCE),
    );

    let title_owned = spec.title.to_owned();
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{}\n{}", spec.title, spec.description));
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &title_owned));
    resp
}

fn find_device(devices: &[DeviceInfo], flow: DataFlow, want_virtual: bool) -> (Option<String>, Option<String>) {
    let picked = devices
        .iter()
        .find(|d| d.flow == flow && d.is_virtual == want_virtual && d.is_default)
        .or_else(|| {
            devices
                .iter()
                .find(|d| d.flow == flow && d.is_virtual == want_virtual)
        });
    picked.map_or((None, None), |d| (Some(d.id.clone()), Some(d.name.clone())))
}

fn payload_for(node_type: NodeType, dev: (Option<String>, Option<String>)) -> PaletteDragPayload {
    PaletteDragPayload {
        node_type,
        device_id: dev.0,
        device_name: dev.1,
        pid: None,
        process_name: None,
    }
}

/// Builds a new [`WorkflowTabState`] populated from the selected starter template.
pub fn build_starter_template_tab(
    id: StarterTemplateId,
    devices: &[DeviceInfo],
    processes: &[crate::core::ProcessInfo],
) -> WorkflowTabState {
    let title = STARTER_TEMPLATES
        .iter()
        .find(|t| t.id == id)
        .map_or("Untitled Workflow", |t| t.title);
    let mut tab = WorkflowTabState::new(title);
    if !devices.is_empty() && tab.cached_devices.is_empty() {
        tab.cached_devices = devices.to_vec();
    }
    if !processes.is_empty() && tab.cached_processes.is_empty() {
        tab.cached_processes = processes.to_vec();
    }

    let phys_in = find_device(&tab.cached_devices, DataFlow::Capture, false);
    let phys_out = find_device(&tab.cached_devices, DataFlow::Render, false);
    let virt_out = find_device(&tab.cached_devices, DataFlow::Render, true);

    match id {
        StarterTemplateId::AppToVirtualCable => {
            let n1 = tab.add_node_at(payload_for(NodeType::AppCapture, (None, None)), Pos2::new(-320.0, -45.0));
            let n2 = tab.add_node_at(payload_for(NodeType::Volume, (None, None)), Pos2::new(-60.0, -45.0));
            let n3 = tab.add_node_at(payload_for(NodeType::Equalizer, (None, None)), Pos2::new(200.0, -85.0));
            let n4 = tab.add_node_at(payload_for(NodeType::VirtualOutput, virt_out), Pos2::new(465.0, -55.0));
            let _ = tab.project.add_connection(n1, 0, n2, 0);
            let _ = tab.project.add_connection(n2, 0, n3, 0);
            let _ = tab.project.add_connection(n3, 0, n4, 0);
        }
        StarterTemplateId::MicVoiceChain => {
            let n1 = tab.add_node_at(payload_for(NodeType::MicInput, phys_in), Pos2::new(-320.0, -45.0));
            let n2 = tab.add_node_at(payload_for(NodeType::Equalizer, (None, None)), Pos2::new(-60.0, -85.0));
            let n3 = tab.add_node_at(payload_for(NodeType::Gain, (None, None)), Pos2::new(200.0, -45.0));
            let n4 = tab.add_node_at(payload_for(NodeType::VirtualOutput, virt_out), Pos2::new(460.0, -55.0));
            let _ = tab.project.add_connection(n1, 0, n2, 0);
            let _ = tab.project.add_connection(n2, 0, n3, 0);
            let _ = tab.project.add_connection(n3, 0, n4, 0);
        }
        StarterTemplateId::MultiSourceMixer => {
            let n1 = tab.add_node_at(payload_for(NodeType::SystemCapture, (None, None)), Pos2::new(-310.0, -145.0));
            let n2 = tab.add_node_at(payload_for(NodeType::MicInput, phys_in), Pos2::new(-310.0, -35.0));
            let n3 = tab.add_node_at(payload_for(NodeType::AudioPlayer, (None, None)), Pos2::new(-310.0, 95.0));
            let mix = tab.add_node_at(payload_for(NodeType::Mixer, (None, None)), Pos2::new(-15.0, -45.0));
            let out = tab.add_node_at(payload_for(NodeType::SpeakerOutput, phys_out), Pos2::new(255.0, -45.0));
            let _ = tab.project.add_connection(n1, 0, mix, 0);
            let _ = tab.project.add_connection(n2, 0, mix, 1);
            let _ = tab.project.add_connection(n3, 0, mix, 2);
            let _ = tab.project.add_connection(mix, 0, out, 0);
        }
        StarterTemplateId::DesktopAudioSplitter => {
            let src = tab.add_node_at(payload_for(NodeType::SystemCapture, (None, None)), Pos2::new(-280.0, -35.0));
            let spl = tab.add_node_at(payload_for(NodeType::Splitter, (None, None)), Pos2::new(-20.0, -25.0));
            let spk = tab.add_node_at(payload_for(NodeType::SpeakerOutput, phys_out), Pos2::new(240.0, -110.0));
            let vrt = tab.add_node_at(payload_for(NodeType::VirtualOutput, virt_out), Pos2::new(240.0, 40.0));
            let _ = tab.project.add_connection(src, 0, spl, 0);
            let _ = tab.project.add_connection(spl, 0, spk, 0);
            let _ = tab.project.add_connection(spl, 1, vrt, 0);
        }
        StarterTemplateId::PlayerAndWavRecorder => {
            let ply = tab.add_node_at(payload_for(NodeType::AudioPlayer, (None, None)), Pos2::new(-290.0, -40.0));
            let spl = tab.add_node_at(payload_for(NodeType::Splitter, (None, None)), Pos2::new(-20.0, -25.0));
            let spk = tab.add_node_at(payload_for(NodeType::SpeakerOutput, phys_out), Pos2::new(240.0, -110.0));
            let rec = tab.add_node_at(payload_for(NodeType::FileRecording, (None, None)), Pos2::new(240.0, 40.0));
            let _ = tab.project.add_connection(ply, 0, spl, 0);
            let _ = tab.project.add_connection(spl, 0, spk, 0);
            let _ = tab.project.add_connection(spl, 1, rec, 0);
        }
    }

    tab.undo.clear();
    tab.dirty = false;
    tab.selected_nodes.clear();
    tab.zoom_fit();
    tab
}
