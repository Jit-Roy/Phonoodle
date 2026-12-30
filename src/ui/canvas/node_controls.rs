use egui::{Align, Color32, CornerRadius, Frame, Key, Margin, Pos2, Rect, RichText, Stroke, TextEdit, Ui, Vec2};

use crate::core::{
    EQ_BAND_LABELS, NodeModel, NodeType, build_device_combo_entries, build_process_combo_entries,
    node_needs_device_selector, node_supports_mute, node_supports_volume,
    virtual_driver_missing_text,
};
use crate::ui::icons::{UiIcon, ui_icon_image};
use crate::ui::state::WorkflowTabState;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_AMBER_HOVER, BG_HOVER, BG_PRESSED, BG_WIDGET, BORDER_STRONG,
    ButtonStyle, LOOP_ON_BG, LOOP_ON_BORDER, LOOP_ON_HOVER_BG, LOOP_ON_TEXT, NODE_PORT_ROW_HEIGHT,
    STATUS_GREEN, STATUS_RED, STATUS_YELLOW, TEXT_INPUT, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, WIDGET_OUTLINE, studio_button, studio_checkbox, studio_combo_box,
    studio_slider, studio_truncated_label,
};

pub(super) fn draw_node_body_controls(
    ui: &mut Ui,
    canvas_rect: Rect,
    node_rect: Rect,
    header_h: f32,
    tab: &mut WorkflowTabState,
    snapshot: &NodeModel,
) {
    let z = tab.view.zoom;
    if z < 0.20 {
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
    let pad = (8.5 * z).clamp(1.5, 14.0);
    let body_rect = Rect::from_min_max(
        Pos2::new(node_rect.min.x + pad, body_top),
        Pos2::new(node_rect.max.x - pad, node_rect.max.y - 4.0 * z),
    );
    if !canvas_rect.intersects(body_rect) || body_rect.height() < 4.0 {
        return;
    }

    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .id_salt(("node_body", snapshot.id)),
    );
    body_ui.set_clip_rect(body_rect.intersect(canvas_rect));
    body_ui.spacing_mut().item_spacing = Vec2::new((4.5 * z).clamp(1.0, 10.0), (3.5 * z).clamp(0.8, 8.0));
    body_ui.spacing_mut().button_padding = Vec2::new((5.0 * z).clamp(1.0, 12.0), (2.5 * z).clamp(0.5, 7.0));
    body_ui.spacing_mut().interact_size = Vec2::new((24.0 * z).max(4.0), (14.0 * z).max(3.0));
    let font_sz = (9.5 * z).clamp(2.5, 24.0);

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
    ui.allocate_ui_with_layout(Vec2::new(w, (font_sz * 1.55).max(3.0)), egui::Layout::left_to_right(Align::Center), |ui| {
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

    let sc = zoom.clamp(0.15, 2.5);
    let lbl_w = 40.0 * sc;
    let combo_w = (ui.available_width() - lbl_w - 5.0 * sc).max(16.0 * sc);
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

    let sc = zoom.clamp(0.15, 2.5);
    let lbl_w = 26.0 * sc;
    let combo_w = (ui.available_width() - lbl_w - 5.0 * sc).max(16.0 * sc);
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
    let sc = zoom.clamp(0.15, 2.5);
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
        let box_w = (row_w - lbl_w - browse_sz.x - 10.0 * sc).max(16.0 * sc);
        ui.allocate_ui_with_layout(
            Vec2::new(box_w, 19.0 * sc),
            egui::Layout::left_to_right(Align::Center),
            |ui| {
                Frame::NONE
                    .fill(BG_WIDGET)
                    .stroke(Stroke::new(1.0, BORDER_STRONG))
                    .corner_radius(CornerRadius::same((5.0 * sc).round().clamp(1.0, 5.0) as u8))
                    .inner_margin(Margin::symmetric((5.0 * sc).round() as i8, (2.5 * sc).round() as i8))
                    .show(ui, |ui| {
                        ui.set_width((box_w - 12.0 * sc).max(10.0 * sc));
                        studio_truncated_label(
                            ui,
                            file_name,
                            egui::FontId::proportional((9.0 * zoom).clamp(2.5, 20.0)),
                            if has_file { TEXT_INPUT } else { TEXT_MUTED },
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
            ui_icon_image(UiIcon::Folder, (12.0 * zoom).clamp(3.5, 20.0)),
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
    let icon_sz = (10.0 * zoom).clamp(3.0, 18.0);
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
            let lbl = ui.label(RichText::new(st_text).size((9.0 * zoom).clamp(2.5, 20.0)).color(st_col));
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
    let sc = zoom.clamp(0.15, 2.5);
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
                .margin(Margin::symmetric((4.0 * sc).round() as i8, (2.0 * sc).round() as i8))
                .font(egui::FontId::proportional(font_sz))
                .desired_width((ui.available_width() - btn_w - 5.0 * sc).max(18.0 * sc)),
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
    let sc = zoom.clamp(0.15, 2.5);
    let mut pct = (initial * 100.0).round();
    let lbl_w = 38.0 * sc;
    let val_w = 30.0 * sc;
    let sw = (ui.available_width() - lbl_w - val_w - 12.0 * sc).max(12.0 * sc);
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
    let sc = zoom.clamp(0.15, 2.5);
    let mut gain = initial_db;
    let lbl_w = 30.0 * sc;
    let val_w = 40.0 * sc;
    let sw = (ui.available_width() - lbl_w - val_w - 12.0 * sc).max(12.0 * sc);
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
    let sc = zoom.clamp(0.15, 2.5);
    let lbl_w = 42.0 * sc;
    let combo_w = (ui.available_width() - lbl_w - 5.0 * sc).max(16.0 * sc);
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
    let sc = zoom.clamp(0.15, 2.5);
    ui.label(
        RichText::new("Band Gains (-12 to +12 dB)")
            .size((9.0 * zoom).clamp(2.5, 20.0))
            .color(Color32::from_rgb(0x99, 0x99, 0x99)),
    );
    let lbl_w = 56.0 * sc;
    let val_w = 42.0 * sc;
    let sw = (ui.available_width() - lbl_w - val_w - 12.0 * sc).max(12.0 * sc);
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
