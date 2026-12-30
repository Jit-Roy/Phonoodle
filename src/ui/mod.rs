#![forbid(unsafe_code)]

pub mod canvas;
pub mod chrome;
pub mod empty_state;
pub mod icons;
pub mod panels;
pub mod state;
pub mod theme;

use std::path::PathBuf;

use craft_quit::{CloseAnswer, CloseGuard, CloseScope, GuardStep, intercept_close};
use egui::{
    Align, CentralPanel, Color32, CornerRadius, Frame, Key, Layout, Margin, Modifiers, Order,
    Panel, Pos2, RichText, Sense, Stroke, Vec2, ViewportCommand,
};
use crate::core::{
    ConnectionModel, UiStateCache, default_workflows_dir, discover_saved_workflows,
};
use web_time::{Duration, Instant};

use crate::ui::canvas::show_patchbay_canvas;
use crate::ui::chrome::{TitlebarCommand, show_title_bar, show_workflow_tab_bar};
use crate::ui::empty_state::{
    EmptyStateAction, StarterTemplateId, build_starter_template_tab, show_empty_workspace,
};
use crate::ui::icons::{UiIcon, ui_icon_image};
use crate::ui::panels::{
    show_activity_bar, show_palette_panel, show_status_bar, show_terminal_panel,
};
use crate::ui::state::{
    ClipboardData, IdlePaletteState, PaletteDragPayload, WorkflowPaletteContext,
    WorkflowTabState, load_initial_studio_state, persist_studio_state,
};
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_AMBER_HOVER, BG_ACTIVITY_BAR, BG_CHROME, BG_HOVER, BG_PRESSED,
    BG_SURFACE_CARD, BG_SURFACE_HEADER, BG_WINDOW, BORDER_HOVER, BORDER_STRONG,
    BORDER_SUBTLE, ButtonStyle, CLOSE_BTN_HOVER_BG, CLOSE_BTN_HOVER_FG, MENU_BG, MENU_BORDER,
    TEXT_INPUT, TEXT_PRIMARY, TEXT_SECONDARY, apply_studio_theme, studio_button,
};

/// Root Studio state implementing `eframe::App`.
pub struct PhonoodleApp {
    pub tabs: Vec<WorkflowTabState>,
    pub active_tab: usize,
    pub ui_state: UiStateCache,
    pub clipboard: Option<ClipboardData>,
    pub active_drag: Option<PaletteDragPayload>,
    close_guard: Option<CloseGuard<usize>>,
    force_close_confirmed: bool,
    last_cache_save: Instant,
    last_poll: Instant,
    dirty_cache: bool,
    status_toast: Option<(String, Instant)>,
    missing_devices_modal: Option<String>,
    startup_frames: u8,
    idle_palette: IdlePaletteState,
    recent_workflows: Vec<String>,
    saved_workflows: Vec<PathBuf>,
    workflow_filter_text: String,
    template_filter_text: String,
    empty_search_query: String,
    empty_search_selected_idx: usize,
    pub last_activity_rect: egui::Rect,
    pub last_palette_rect: egui::Rect,
    pub last_tabbar_rect: egui::Rect,
    pub last_terminal_rect: egui::Rect,
    pub last_statusbar_rect: egui::Rect,
    pub last_minimap_rect: egui::Rect,
    pub last_cursor_icon: egui::CursorIcon,
}

impl PhonoodleApp {
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_startup(cc, None)
    }

    #[must_use]
    pub fn new_with_startup(
        cc: &eframe::CreationContext<'_>,
        startup_path: Option<PathBuf>,
    ) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        apply_studio_theme(&cc.egui_ctx);
        let mut app = Self::new_with_initial_state(load_initial_studio_state(), true);
        cc.egui_ctx
            .set_zoom_factor(app.ui_state.ui_zoom_factor.clamp(0.5, 2.5));
        if let Some(path) = startup_path
            && let Some(tab) = app.current_tab_mut()
        {
            if let Err(err) = tab.load_from_path(path) {
                app.set_toast(format!("Failed to open workflow: {err}"));
            } else {
                app.mark_cache_dirty();
            }
        }
        app
    }

    /// Headless constructor used in UI tests without requiring `eframe::CreationContext`.
    #[must_use]
    pub fn new_headless(ctx: &egui::Context) -> Self {
        egui_extras::install_image_loaders(ctx);
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        apply_studio_theme(ctx);
        let tab = WorkflowTabState::new("Untitled Workflow");
        Self::new_with_initial_state((vec![tab], 0, Vec::new(), UiStateCache::default()), false)
    }

    fn new_with_initial_state(
        initial: (Vec<WorkflowTabState>, usize, Vec<String>, UiStateCache),
        scan_disk: bool,
    ) -> Self {
        let (tabs, active_tab, recent_workflows, ui_state) = initial;
        let idle_palette = tabs
            .get(active_tab)
            .or_else(|| tabs.first())
            .map_or_else(IdlePaletteState::default, |t| IdlePaletteState {
                cached_devices: t.cached_devices.clone(),
                cached_processes: t.cached_processes.clone(),
                ..IdlePaletteState::default()
            });
        let saved_workflows = if scan_disk {
            discover_saved_workflows(&default_workflows_dir(), &recent_workflows)
        } else {
            Vec::new()
        };
        Self {
            tabs,
            active_tab,
            ui_state,
            clipboard: None,
            active_drag: None,
            close_guard: None,
            force_close_confirmed: false,
            last_cache_save: Instant::now(),
            last_poll: Instant::now(),
            dirty_cache: false,
            status_toast: None,
            missing_devices_modal: None,
            startup_frames: 0,
            idle_palette,
            recent_workflows,
            saved_workflows,
            workflow_filter_text: String::new(),
            template_filter_text: String::new(),
            empty_search_query: String::new(),
            empty_search_selected_idx: 0,
            last_activity_rect: egui::Rect::NOTHING,
            last_palette_rect: egui::Rect::NOTHING,
            last_tabbar_rect: egui::Rect::NOTHING,
            last_terminal_rect: egui::Rect::NOTHING,
            last_statusbar_rect: egui::Rect::NOTHING,
            last_minimap_rect: egui::Rect::NOTHING,
            last_cursor_icon: egui::CursorIcon::Default,
        }
    }

    fn refresh_saved_workflows(&mut self) {
        self.saved_workflows =
            discover_saved_workflows(&default_workflows_dir(), &self.recent_workflows);
    }

    fn record_recent_workflow(&mut self, path: &std::path::Path) {
        let s = path.to_string_lossy().into_owned();
        self.recent_workflows.retain(|p| p != &s);
        self.recent_workflows.insert(0, s);
        self.recent_workflows.truncate(20);
        self.refresh_saved_workflows();
    }

    fn current_tab(&self) -> Option<&WorkflowTabState> {
        self.tabs.get(self.active_tab)
    }

    fn current_tab_mut(&mut self) -> Option<&mut WorkflowTabState> {
        self.tabs.get_mut(self.active_tab)
    }

    fn open_new_blank_tab(&mut self) {
        let next_title = self.next_untitled_workflow_title(None);
        self.tabs.push(WorkflowTabState::new(next_title));
        self.active_tab = self.tabs.len() - 1;
        self.mark_cache_dirty();
    }

    fn create_tab_from_template(&mut self, id: StarterTemplateId) {
        let mut tab = build_starter_template_tab(
            id,
            &self.idle_palette.cached_devices,
            &self.idle_palette.cached_processes,
        );
        let base_title = tab.title.clone();
        if self.tabs.iter().any(|t| t.title == base_title) {
            let mut n = 2usize;
            while self
                .tabs
                .iter()
                .any(|t| t.title == format!("{base_title} {n}"))
            {
                n += 1;
            }
            tab.title = format!("{base_title} {n}");
        }
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        self.mark_cache_dirty();
    }

    fn handle_empty_state_action(&mut self, action: EmptyStateAction) {
        match action {
            EmptyStateAction::None => {}
            EmptyStateAction::NewWorkflow => self.open_new_blank_tab(),
            EmptyStateAction::ImportWorkflow => self.open_file_dialog(),
            EmptyStateAction::OpenWorkflowPath(path) => self.open_workflow_from_path(path),
            EmptyStateAction::CreateFromTemplate(tpl) => {
                self.empty_search_query.clear();
                self.empty_search_selected_idx = 0;
                self.create_tab_from_template(tpl);
            }
        }
    }

    fn mark_cache_dirty(&mut self) {
        self.dirty_cache = true;
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn has_any_dirty_tab(&self) -> bool {
        self.tabs.iter().any(|t| t.dirty)
    }

    fn begin_close_guard(&mut self, scope: CloseScope, tab_indices: Vec<usize>) {
        self.close_guard = Some(CloseGuard::new(scope, tab_indices));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let text_focused = ctx.text_edit_focused();
        let mut tool_mode_req: Option<bool> = None;
        let cmd = ctx.input(|i| {
            let m = i.modifiers;
            if !text_focused {
                if i.events.iter().any(|e| matches!(e, egui::Event::Copy)) {
                    return TitlebarCommand::Copy;
                }
                if i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_)))
                {
                    return TitlebarCommand::Paste;
                }
                if !m.any() {
                    if i.key_pressed(Key::V) {
                        tool_mode_req = Some(false);
                        return TitlebarCommand::None;
                    }
                    if i.key_pressed(Key::H) {
                        tool_mode_req = Some(true);
                        return TitlebarCommand::None;
                    }
                }
            }
            if !m.any() && i.key_pressed(Key::F5) {
                return TitlebarCommand::RefreshDevices;
            }
            if !text_focused && m.matches_logically(Modifiers::CTRL | Modifiers::SHIFT) && i.key_pressed(Key::Z) {
                return TitlebarCommand::Redo;
            }
            if m.matches_logically(Modifiers::CTRL | Modifiers::SHIFT) && i.key_pressed(Key::S) {
                return TitlebarCommand::SaveFileAs;
            }
            if m.matches_logically(Modifiers::CTRL) {
                if i.key_pressed(Key::S) {
                    return TitlebarCommand::SaveFile;
                }
                if i.key_pressed(Key::O) {
                    return TitlebarCommand::OpenFile;
                }
                if i.key_pressed(Key::N) {
                    return TitlebarCommand::NewTab;
                }
                if i.key_pressed(Key::W) {
                    return TitlebarCommand::CloseTab(usize::MAX);
                }
                if i.key_pressed(Key::Backtick) {
                    return TitlebarCommand::ToggleTerminal;
                }
                if i.key_pressed(Key::Num0) {
                    return TitlebarCommand::ZoomFit;
                }
                if !text_focused {
                    if i.key_pressed(Key::Z) {
                        return TitlebarCommand::Undo;
                    }
                    if i.key_pressed(Key::Y) {
                        return TitlebarCommand::Redo;
                    }
                    if i.key_pressed(Key::A) {
                        return TitlebarCommand::SelectAll;
                    }
                    if i.key_pressed(Key::C) {
                        return TitlebarCommand::Copy;
                    }
                    if i.key_pressed(Key::V) {
                        return TitlebarCommand::Paste;
                    }
                }
            }
            TitlebarCommand::None
        });
        if let Some(hand_mode) = tool_mode_req
            && self.ui_state.canvas_hand_mode != hand_mode
        {
            self.ui_state.canvas_hand_mode = hand_mode;
            self.mark_cache_dirty();
        }
        if cmd != TitlebarCommand::None {
            self.execute_command(ctx, cmd);
        }
    }

    fn execute_command(&mut self, ctx: &egui::Context, cmd: TitlebarCommand) {
        match cmd {
            TitlebarCommand::None => {}
            TitlebarCommand::NewTab => {
                self.open_new_blank_tab();
            }
            TitlebarCommand::SwitchTab(idx) => {
                if idx < self.tabs.len() {
                    self.active_tab = idx;
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::MoveTab(from, to) => {
                if from < self.tabs.len() && to < self.tabs.len() && from != to {
                    let active_is_from = self.active_tab == from;
                    let active_is_to = self.active_tab == to;
                    let tab = self.tabs.remove(from);
                    self.tabs.insert(to, tab);
                    if active_is_from {
                        self.active_tab = to;
                    } else if active_is_to {
                        self.active_tab = from;
                    }
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::RenameTab(idx, new_name) => {
                self.rename_workflow_tab(idx, &new_name);
            }
            TitlebarCommand::CloseTab(idx) => {
                let target = if idx == usize::MAX {
                    self.active_tab
                } else {
                    idx
                };
                self.request_close_tab(target);
            }
            TitlebarCommand::OpenFile => self.open_file_dialog(),
            TitlebarCommand::SaveFile => {
                if self.save_tab(self.active_tab) {
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::SaveFileAs => {
                if self.save_tab_as(self.active_tab) {
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::ExitApp => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            TitlebarCommand::Undo => {
                if let Some(tab) = self.current_tab_mut() {
                    tab.undo_edit();
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::Redo => {
                if let Some(tab) = self.current_tab_mut() {
                    tab.redo_edit();
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::SelectAll => {
                if let Some(tab) = self.current_tab_mut() {
                    tab.select_all();
                }
            }
            TitlebarCommand::Copy => {
                if let Some(clip) = self.current_tab().and_then(WorkflowTabState::copy_selected) {
                    let count = clip.nodes.len();
                    self.clipboard = Some(clip);
                    self.set_toast(format!("Copied {count} node(s)"));
                }
            }
            TitlebarCommand::Paste => {
                if let Some(clip) = self.clipboard.clone()
                    && let Some(tab) = self.current_tab_mut()
                {
                    tab.paste_clipboard(&clip);
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::DeleteSelected => {
                if let Some(tab) = self.current_tab_mut() {
                    tab.delete_selected();
                    self.mark_cache_dirty();
                }
            }
            TitlebarCommand::ToggleTerminal => {
                self.ui_state.terminal_visible = !self.ui_state.terminal_visible;
                self.mark_cache_dirty();
            }
            TitlebarCommand::ZoomIn => {
                egui::gui_zoom::zoom_in(ctx);
                let next = ctx.options(|o| o.zoom_factor).clamp(0.5, 2.5);
                ctx.set_zoom_factor(next);
                self.ui_state.ui_zoom_factor = next;
                self.mark_cache_dirty();
            }
            TitlebarCommand::ZoomOut => {
                egui::gui_zoom::zoom_out(ctx);
                let next = ctx.options(|o| o.zoom_factor).clamp(0.5, 2.5);
                ctx.set_zoom_factor(next);
                self.ui_state.ui_zoom_factor = next;
                self.mark_cache_dirty();
            }
            TitlebarCommand::ZoomFit => {
                ctx.set_zoom_factor(1.0);
                self.ui_state.ui_zoom_factor = 1.0;
                if let Some(tab) = self.current_tab_mut() {
                    tab.zoom_fit();
                }
                self.mark_cache_dirty();
            }
            TitlebarCommand::RefreshDevices => {
                if let Some(tab) = self.current_tab_mut() {
                    tab.refresh_catalogs(true);
                } else {
                    self.idle_palette.refresh_catalogs();
                }
                self.set_toast("Refreshed Windows audio devices & applications");
            }
            TitlebarCommand::ToggleEngine => {
                if let Some(tab) = self.current_tab_mut() {
                    tab.toggle_engine();
                }
            }
        }
    }

    fn request_close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].dirty {
            self.begin_close_guard(CloseScope::Close, vec![idx]);
        } else {
            self.remove_tab_now(idx);
        }
    }

    fn next_untitled_workflow_title(&self, exclude_idx: Option<usize>) -> String {
        let existing: std::collections::HashSet<&str> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != exclude_idx)
            .map(|(_, t)| t.title.trim())
            .collect();
        if !existing.contains("Untitled Workflow") && !existing.contains("Untitled Workflow 1") {
            return "Untitled Workflow".to_owned();
        }
        let mut n = 2usize;
        while existing.contains(format!("Untitled Workflow {n}").as_str()) {
            n += 1;
        }
        format!("Untitled Workflow {n}")
    }

    fn rename_workflow_tab(&mut self, idx: usize, new_name: &str) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let clean: String = new_name
            .trim()
            .chars()
            .filter(|c| *c != '/' && *c != '\\')
            .collect();
        if clean.is_empty() || clean == tab.title {
            return;
        }
        let mut renamed_target: Option<PathBuf> = None;
        if let Some(cur_path) = tab.file_path.clone() {
            let ext = cur_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("json");
            let target = cur_path.with_file_name(format!("{clean}.{ext}"));
            if target != cur_path {
                if target.exists() {
                    self.set_toast(format!(
                        "A workflow file named '{}' already exists.",
                        target.file_name().and_then(|s| s.to_str()).unwrap_or(&clean)
                    ));
                    return;
                }
                if cur_path.is_file()
                    && let Err(err) = std::fs::rename(&cur_path, &target)
                {
                    self.set_toast(format!("Failed to rename file: {err}"));
                    return;
                }
                tab.file_path = Some(target.clone());
                renamed_target = Some(target);
            }
        }
        tab.title = clean;
        if let Some(target) = renamed_target {
            self.record_recent_workflow(&target);
        }
        self.mark_cache_dirty();
    }

    fn remove_tab_now(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(idx);
        removed.engine.player_stop_all();
        removed.engine.stop();
        if self.tabs.is_empty() {
            self.idle_palette.cached_devices = removed.cached_devices;
            self.idle_palette.cached_processes = removed.cached_processes;
            self.active_tab = 0;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.mark_cache_dirty();
    }

    fn open_workflow_from_path(&mut self, path: PathBuf) {
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|t| t.file_path.as_deref() == Some(path.as_path()))
        {
            self.active_tab = existing;
            self.mark_cache_dirty();
            return;
        }
        let target_current = self
            .tabs
            .get(self.active_tab)
            .is_some_and(|t| !t.dirty && t.file_path.is_none() && t.project.nodes.is_empty());
        if target_current && let Some(tab) = self.current_tab_mut() {
            if let Err(err) = tab.load_from_path(path.clone()) {
                self.set_toast(format!("Failed to open workflow: {err}"));
            } else {
                self.record_recent_workflow(&path);
                self.mark_cache_dirty();
            }
        } else {
            let mut imported = WorkflowTabState::new("Untitled Workflow");
            if let Err(err) = imported.load_from_path(path.clone()) {
                self.set_toast(format!("Failed to open workflow: {err}"));
            } else {
                self.tabs.push(imported);
                self.active_tab = self.tabs.len() - 1;
                self.record_recent_workflow(&path);
                self.mark_cache_dirty();
            }
        }
    }

    fn open_file_dialog(&mut self) {
        let dir = default_workflows_dir();
        let _ = std::fs::create_dir_all(&dir);
        let Some(path) = rfd::FileDialog::new()
            .set_directory(&dir)
            .add_filter("Phonoodle Workflow", &["json", "aflow", "afgraph"])
            .pick_file()
        else {
            return;
        };
        self.open_workflow_from_path(path);
    }

    fn save_tab(&mut self, idx: usize) -> bool {
        if let Some(path) = self.tabs.get(idx).and_then(|t| t.file_path.clone()) {
            return self.save_tab_to_path(idx, path);
        }
        self.save_tab_as(idx)
    }

    fn save_tab_as(&mut self, idx: usize) -> bool {
        let dir = default_workflows_dir();
        let _ = std::fs::create_dir_all(&dir);
        let default_name = self
            .tabs
            .get(idx)
            .map_or_else(|| "workflow.json".to_owned(), |t| format!("{}.json", t.title));
        let Some(path) = rfd::FileDialog::new()
            .set_directory(&dir)
            .add_filter("Phonoodle Workflow", &["json", "aflow", "afgraph"])
            .set_file_name(default_name)
            .save_file()
        else {
            return false;
        };
        self.save_tab_to_path(idx, path)
    }

    fn save_tab_to_path(&mut self, idx: usize, path: PathBuf) -> bool {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return false;
        };
        match tab.save_to_path(path.clone()) {
            Ok(()) => {
                self.record_recent_workflow(&path);
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("workflow");
                self.set_toast(format!("Saved {name}"));
                true
            }
            Err(err) => {
                self.set_toast(format!("Save failed: {err}"));
                false
            }
        }
    }

    fn handle_close_guard_ui(&mut self, ctx: &egui::Context) {
        if !self.force_close_confirmed && intercept_close(ctx, self.has_any_dirty_tab()) {
            let dirty_indices: Vec<usize> = self
                .tabs
                .iter()
                .enumerate()
                .filter_map(|(i, t)| t.dirty.then_some(i))
                .collect();
            self.begin_close_guard(CloseScope::Quit, dirty_indices);
        }

        let Some(guard) = self.close_guard.as_ref() else {
            return;
        };
        let Some(&doc_idx) = guard.current() else {
            return;
        };
        let title = self
            .tabs
            .get(doc_idx)
            .map_or_else(|| "Workflow".to_owned(), |t| t.title.clone());
        let scope = guard.scope();
        let remaining = guard.remaining();
        let multiple = remaining > 1;

        let mut answer: Option<(CloseAnswer, bool)> = None;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            answer = Some((CloseAnswer::Cancel, false));
        }

        // Modal dim backdrop blocking clicks on underlying canvas/chrome
        let screen_rect = ctx.content_rect();
        let base_id = egui::Id::from(ctx.viewport_id());
        egui::Area::new(base_id.with("close_guard_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (_, bg_resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
                ui.painter()
                    .rect_filled(bg_resp.rect, 0.0, Color32::from_black_alpha(145));
            });

        let modal_w = if multiple { 440.0 } else { 400.0 };
        egui::Area::new(base_id.with("close_guard_modal"))
            .order(Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(MENU_BG)
                    .stroke(Stroke::new(1.0, MENU_BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(160),
                    })
                    .show(ui, |ui| {
                        ui.set_width(modal_w);
                        ui.spacing_mut().item_spacing.y = 0.0;

                        // Header bar
                        let (hdr_rect, _) =
                            ui.allocate_exact_size(Vec2::new(modal_w, 40.0), Sense::hover());
                        ui.painter().rect_filled(
                            hdr_rect,
                            CornerRadius {
                                nw: 10,
                                ne: 10,
                                sw: 0,
                                se: 0,
                            },
                            BG_SURFACE_HEADER,
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(hdr_rect.left() + 1.0, hdr_rect.bottom()),
                                Pos2::new(hdr_rect.right() - 1.0, hdr_rect.bottom()),
                            ],
                            Stroke::new(1.0, BORDER_SUBTLE),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(hdr_rect.shrink2(Vec2::new(14.0, 4.0))),
                            |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.add(ui_icon_image(UiIcon::SaveFile, 14.0));
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Unsaved Workflow Changes")
                                            .strong()
                                            .size(13.0)
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if studio_button(
                                                ui,
                                                ButtonStyle {
                                                    idle_bg: Color32::TRANSPARENT,
                                                    hover_bg: CLOSE_BTN_HOVER_BG,
                                                    pressed_bg: CLOSE_BTN_HOVER_BG,
                                                    idle_border: Color32::TRANSPARENT,
                                                    hover_border: Color32::TRANSPARENT,
                                                    idle_fg: TEXT_SECONDARY,
                                                    hover_fg: CLOSE_BTN_HOVER_FG,
                                                    padding: Vec2::ZERO,
                                                    min_size: Vec2::splat(26.0),
                                                    corner: 5,
                                                    enabled: true,
                                                },
                                                RichText::new("×").size(15.0),
                                            )
                                            .clicked()
                                            {
                                                answer = Some((CloseAnswer::Cancel, false));
                                            }
                                        },
                                    );
                                });
                            },
                        );

                        // Body copy
                        Frame::NONE
                            .inner_margin(Margin::symmetric(20, 18))
                            .show(ui, |ui| {
                                ui.set_width((modal_w - 40.0).max(200.0));
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "Save changes to \"{title}\" before closing?"
                                        ))
                                        .size(13.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                    )
                                    .wrap(),
                                );
                                let subtext = if multiple {
                                    format!(
                                        "{} unsaved workflows have pending edits that will be lost if you close without saving.",
                                        remaining
                                    )
                                } else {
                                    "Your unsaved edits will be lost if you close without saving."
                                        .to_owned()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(subtext).size(11.5).color(TEXT_SECONDARY),
                                    )
                                    .wrap(),
                                );
                            });

                        // Footer bar
                        ui.painter().line_segment(
                            [
                                Pos2::new(ui.min_rect().left() + 1.0, ui.cursor().top()),
                                Pos2::new(ui.min_rect().left() + modal_w - 1.0, ui.cursor().top()),
                            ],
                            Stroke::new(1.0, BORDER_SUBTLE),
                        );
                        Frame::NONE
                            .fill(BG_CHROME)
                            .corner_radius(CornerRadius {
                                nw: 0,
                                ne: 0,
                                sw: 10,
                                se: 10,
                            })
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width((modal_w - 32.0).max(200.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;

                                    if studio_button(
                                        ui,
                                        ButtonStyle {
                                            idle_bg: ACCENT_AMBER,
                                            hover_bg: ACCENT_AMBER_HOVER,
                                            pressed_bg: ACCENT_AMBER_HOVER,
                                            idle_border: Color32::TRANSPARENT,
                                            hover_border: Color32::TRANSPARENT,
                                            idle_fg: Color32::WHITE,
                                            hover_fg: Color32::WHITE,
                                            padding: Vec2::new(16.0, 4.0),
                                            min_size: Vec2::new(72.0, 28.0),
                                            corner: 6,
                                            enabled: true,
                                        },
                                        RichText::new("Save").size(12.0).strong(),
                                    )
                                    .clicked()
                                    {
                                        answer = Some((CloseAnswer::Save, false));
                                    }

                                    let discard_hover_border =
                                        Color32::from_rgb(0x63, 0x35, 0x31);
                                    if studio_button(
                                        ui,
                                        ButtonStyle {
                                            idle_bg: BG_SURFACE_CARD,
                                            hover_bg: CLOSE_BTN_HOVER_BG,
                                            pressed_bg: CLOSE_BTN_HOVER_BG,
                                            idle_border: BORDER_STRONG,
                                            hover_border: discard_hover_border,
                                            idle_fg: TEXT_INPUT,
                                            hover_fg: CLOSE_BTN_HOVER_FG,
                                            padding: Vec2::new(14.0, 4.0),
                                            min_size: Vec2::new(88.0, 28.0),
                                            corner: 6,
                                            enabled: true,
                                        },
                                        RichText::new("Don't Save").size(12.0),
                                    )
                                    .clicked()
                                    {
                                        answer = Some((CloseAnswer::DontSave, false));
                                    }

                                    if multiple
                                        && studio_button(
                                            ui,
                                            ButtonStyle {
                                                idle_bg: BG_SURFACE_CARD,
                                                hover_bg: CLOSE_BTN_HOVER_BG,
                                                pressed_bg: CLOSE_BTN_HOVER_BG,
                                                idle_border: BORDER_STRONG,
                                                hover_border: discard_hover_border,
                                                idle_fg: TEXT_INPUT,
                                                hover_fg: CLOSE_BTN_HOVER_FG,
                                                padding: Vec2::new(14.0, 4.0),
                                                min_size: Vec2::new(86.0, 28.0),
                                                corner: 6,
                                                enabled: true,
                                            },
                                            RichText::new("Discard All").size(12.0),
                                        )
                                        .clicked()
                                    {
                                        answer = Some((CloseAnswer::DontSave, true));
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
                                            padding: Vec2::new(14.0, 4.0),
                                            min_size: Vec2::new(72.0, 28.0),
                                            corner: 6,
                                            enabled: true,
                                        },
                                        RichText::new("Cancel").size(12.0),
                                    )
                                    .clicked()
                                    {
                                        answer = Some((CloseAnswer::Cancel, false));
                                    }
                                });
                            });
                    });
            });

        if let Some((ans, apply_all)) = answer {
            self.step_close_guard(ctx, scope, ans, apply_all);
        }
    }

    fn step_close_guard(
        &mut self,
        ctx: &egui::Context,
        scope: CloseScope,
        ans: CloseAnswer,
        apply_all: bool,
    ) {
        let Some(mut guard) = self.close_guard.take() else {
            return;
        };
        let mut step = if apply_all {
            guard.answer_all(ans)
        } else {
            guard.answer(ans)
        };
        loop {
            match step {
                GuardStep::Save(idx) => {
                    if self.save_tab(idx) {
                        step = guard.saved();
                    } else {
                        step = guard.save_failed();
                    }
                }
                GuardStep::Discard(idx) => {
                    if scope == CloseScope::Close {
                        self.remove_tab_now(idx);
                    } else if let Some(t) = self.tabs.get_mut(idx) {
                        t.dirty = false;
                    }
                    step = guard.discarded();
                }
                GuardStep::Ask(_) => {
                    self.close_guard = Some(guard);
                    break;
                }
                GuardStep::Cancelled => break,
                GuardStep::Finished => {
                    if scope == CloseScope::Quit {
                        self.force_close_confirmed = true;
                        persist_studio_state(
                            &self.tabs,
                            self.active_tab,
                            &self.recent_workflows,
                            &self.ui_state,
                        );
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    break;
                }
            }
        }
    }

    fn handle_missing_devices_modal(&mut self, ctx: &egui::Context) {
        let Some(details) = self.missing_devices_modal.clone() else {
            return;
        };
        let mut dismiss = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter));
        let screen_rect = ctx.content_rect();
        let base_id = egui::Id::from(ctx.viewport_id());
        egui::Area::new(base_id.with("missing_dev_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (_, bg_resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
                ui.painter()
                    .rect_filled(bg_resp.rect, 0.0, Color32::from_black_alpha(145));
            });
        egui::Area::new(base_id.with("missing_dev_modal"))
            .order(Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(MENU_BG)
                    .stroke(Stroke::new(1.0, MENU_BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(430.0);
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.label(
                            RichText::new("Unavailable Audio Devices")
                                .strong()
                                .size(14.0)
                                .color(TEXT_PRIMARY),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(details).size(12.0).color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if studio_button(
                                ui,
                                ButtonStyle {
                                    idle_bg: ACCENT_AMBER,
                                    hover_bg: ACCENT_AMBER_HOVER,
                                    pressed_bg: ACCENT_AMBER_HOVER,
                                    idle_border: Color32::TRANSPARENT,
                                    hover_border: Color32::TRANSPARENT,
                                    idle_fg: Color32::WHITE,
                                    hover_fg: Color32::WHITE,
                                    padding: Vec2::new(16.0, 4.0),
                                    min_size: Vec2::new(72.0, 28.0),
                                    corner: 6,
                                    enabled: true,
                                },
                                RichText::new("OK").size(12.0).strong(),
                            )
                            .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    });
            });
        if dismiss {
            self.missing_devices_modal = None;
        }
    }

    fn render_left_docks(&mut self, ui: &mut egui::Ui) {
        let before_dock = (
            self.ui_state.palette_visible,
            self.ui_state.palette_tab,
            self.ui_state.terminal_visible,
        );
        let act_resp = Panel::left("phonoodle_activity_bar")
            .exact_size(52.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(BG_ACTIVITY_BAR).inner_margin(Margin::ZERO))
            .show(ui, |ui| show_activity_bar(ui, &mut self.ui_state));
        self.last_activity_rect = act_resp.response.rect;
        if before_dock
            != (
                self.ui_state.palette_visible,
                self.ui_state.palette_tab,
                self.ui_state.terminal_visible,
            )
        {
            self.mark_cache_dirty();
        }

        if self.ui_state.palette_visible {
            let saved_paths = self.saved_workflows.clone();
            let panel_resp = Panel::left("phonoodle_palette")
                .exact_size(240.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(Frame::NONE.fill(BG_WINDOW).inner_margin(Margin::ZERO))
                .show(ui, |ui| {
                    let palette = if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        tab.palette_state_mut()
                    } else {
                        self.idle_palette.palette_state_mut()
                    };
                    let wf_ctx = WorkflowPaletteContext {
                        filter_text: &mut self.workflow_filter_text,
                        template_filter_text: &mut self.template_filter_text,
                        saved_paths: &saved_paths,
                    };
                    let act = show_palette_panel(
                        ui,
                        palette,
                        wf_ctx,
                        &mut self.ui_state,
                        &mut self.active_drag,
                    );
                    let r = ui.max_rect();
                    ui.painter().line_segment(
                        [r.right_top(), r.right_bottom()],
                        egui::Stroke::new(1.0, BORDER_SUBTLE),
                    );
                    act
                });
            self.last_palette_rect = panel_resp.response.rect;
            let act = panel_resp.inner;
            if act.close_palette {
                self.ui_state.palette_visible = false;
                self.mark_cache_dirty();
            }
            if let Some(wf_path) = act.open_workflow_path {
                self.open_workflow_from_path(wf_path);
            }
            if let Some(tpl) = act.create_template {
                self.create_tab_from_template(tpl);
            }
            if let Some(payload) = act.add_to_canvas {
                if self.tabs.is_empty() {
                    self.open_new_blank_tab();
                }
                if let Some(tab) = self.current_tab_mut() {
                    let center = tab.view.center.to_pos2();
                    tab.add_node_at(payload, Pos2::new(center.x - 130.0, center.y - 40.0));
                    self.mark_cache_dirty();
                }
            }
            if act.refresh_requested {
                if let Some(tab) = self.current_tab_mut() {
                    tab.refresh_catalogs(true);
                } else {
                    self.idle_palette.refresh_catalogs();
                }
            }
        } else {
            self.last_palette_rect = egui::Rect::NOTHING;
        }
    }

    fn handle_terminal_action(&mut self, act: panels::PanelAction) {
        if act.close_terminal {
            self.ui_state.terminal_visible = false;
            self.mark_cache_dirty();
        }
        if let Some((sn, sp, dn, dp)) = act.disconnect
            && let Some(tab) = self.current_tab_mut()
        {
            let before = tab.project.clone();
            tab.project.remove_connection(ConnectionModel {
                src_node: sn,
                src_port: sp,
                dst_node: dn,
                dst_port: dp,
            });
            tab.commit_edit("Disconnect Wire", before);
            self.mark_cache_dirty();
        }
    }

    fn render_bottom_terminal(&mut self, ui: &mut egui::Ui, can_sync_dock_sizes: bool) {
        if !self.ui_state.terminal_visible {
            self.last_terminal_rect = egui::Rect::NOTHING;
            return;
        }
        let prev_hov = ui.visuals().widgets.hovered.fg_stroke;
        let prev_act = ui.visuals().widgets.active.fg_stroke;
        ui.visuals_mut().widgets.hovered.fg_stroke = egui::Stroke::NONE;
        ui.visuals_mut().widgets.active.fg_stroke = egui::Stroke::NONE;
        let term_resp = Panel::bottom("phonoodle_terminal")
            .resizable(true)
            .default_size(self.ui_state.terminal_height.clamp(120.0, 560.0))
            .size_range(120.0..=560.0)
            .show_separator_line(false)
            .frame(
                Frame::NONE
                    .fill(crate::ui::theme::BG_TERMINAL_BODY)
                    .inner_margin(Margin::ZERO),
            )
            .show(ui, |ui| {
                show_terminal_panel(ui, self.tabs.get(self.active_tab), &mut self.ui_state)
            });
        ui.visuals_mut().widgets.hovered.fg_stroke = prev_hov;
        ui.visuals_mut().widgets.active.fg_stroke = prev_act;
        let measured_h = term_resp.response.rect.height().round();
        self.last_terminal_rect = term_resp.response.rect;
        if can_sync_dock_sizes && (measured_h - self.ui_state.terminal_height).abs() >= 1.0 {
            self.ui_state.terminal_height = measured_h.clamp(120.0, 560.0);
            self.mark_cache_dirty();
        }
        self.handle_terminal_action(term_resp.inner);
    }

    /// Renders the Terminal as an opaque top-layer drawer over the empty workspace
    /// so expanding the terminal covers lower content without shifting or squishing the launcher.
    fn render_overlay_terminal(&mut self, ctx: &egui::Context, empty_rect: egui::Rect) {
        if !self.ui_state.terminal_visible {
            self.last_terminal_rect = egui::Rect::NOTHING;
            return;
        }
        let max_h = empty_rect.height().clamp(120.0, 560.0);
        let term_h = self.ui_state.terminal_height.clamp(120.0, max_h);
        let term_rect = egui::Rect::from_min_max(
            Pos2::new(empty_rect.left(), (empty_rect.bottom() - term_h).max(empty_rect.top())),
            empty_rect.right_bottom(),
        );
        self.last_terminal_rect = term_rect;
        let base_id = egui::Id::from(ctx.viewport_id());

        egui::Area::new(base_id.with("overlay_terminal_backdrop"))
            .order(Order::Middle)
            .fixed_pos(term_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(term_rect.size(), Sense::click());
                ui.painter()
                    .rect_filled(r, 0.0, crate::ui::theme::BG_TERMINAL_BODY);
            });

        let act = egui::Area::new(base_id.with("overlay_terminal_content"))
            .order(Order::Middle)
            .fixed_pos(term_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_min_size(term_rect.size());
                ui.set_max_size(term_rect.size());
                ui.set_clip_rect(term_rect);
                show_terminal_panel(ui, None, &mut self.ui_state)
            })
            .inner;

        egui::Area::new(base_id.with("overlay_terminal_resize"))
            .order(Order::Middle)
            .fixed_pos(Pos2::new(term_rect.left(), term_rect.top() - 3.0))
            .interactable(true)
            .show(ctx, |ui| {
                let (_, resize_resp) = ui
                    .allocate_exact_size(Vec2::new(term_rect.width(), 6.0), Sense::drag());
                let resize_resp = resize_resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
                if resize_resp.dragged()
                    && let Some(ptr) = ctx.input(|i| i.pointer.interact_pos())
                {
                    let next_h = (empty_rect.bottom() - ptr.y).clamp(120.0, max_h).round();
                    if (next_h - self.ui_state.terminal_height).abs() >= 1.0 {
                        self.ui_state.terminal_height = next_h;
                        self.mark_cache_dirty();
                    }
                }
            });

        self.handle_terminal_action(act);
    }

    /// Runs one complete UI pass of Phonoodle Studio.
    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ctx.set_cursor_image(None);
        if self.last_poll.elapsed() >= Duration::from_millis(60) {
            self.last_poll = Instant::now();
            if let Some(tab) = self.current_tab_mut() {
                tab.poll_runtime();
            }
        }
        if self.current_tab().is_some_and(|t| t.stats.running) {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        self.handle_shortcuts(&ctx);

        Panel::top("phonoodle_titlebar")
            .exact_size(38.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                let cmd = show_title_bar(
                    ui,
                    &self.tabs,
                    self.active_tab,
                    self.clipboard.is_some(),
                );
                if cmd != TitlebarCommand::None {
                    self.execute_command(&ctx, cmd);
                }
            });

        self.startup_frames = self.startup_frames.saturating_add(1);
        let can_sync_dock_sizes = self.startup_frames >= 6
            && !ctx.input(|i| i.viewport().minimized.unwrap_or(false))
            && !(self.ui_state.window_maximized && ctx.content_rect().height() < 640.0);

        self.render_left_docks(ui);

        if let Some(tab) = self.current_tab_mut()
            && let Some(msg) = tab.status_notice.take()
        {
            self.set_toast(msg);
        }
        if self
            .status_toast
            .as_ref()
            .is_some_and(|(_, t0)| t0.elapsed() >= Duration::from_secs(3))
        {
            self.status_toast = None;
        }

        let status_resp = Panel::bottom("phonoodle_status_bar")
            .exact_size(26.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                let bg_running = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| *i != self.active_tab && t.engine.is_running())
                    .count();
                let transient = self
                    .status_toast
                    .as_ref()
                    .filter(|(_, t0)| t0.elapsed() < Duration::from_secs(3))
                    .map(|(m, _)| m.as_str());
                show_status_bar(
                    ui,
                    self.tabs.get(self.active_tab),
                    bg_running,
                    transient,
                );
            });
        self.last_statusbar_rect = status_resp.response.rect;

        let tabbar_resp = Panel::top("phonoodle_workflow_tabs")
            .exact_size(36.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                let cmd = show_workflow_tab_bar(ui, &mut self.tabs, self.active_tab);
                if cmd != TitlebarCommand::None {
                    self.execute_command(&ctx, cmd);
                }
            });
        self.last_tabbar_rect = tabbar_resp.response.rect;

        if self.active_tab < self.tabs.len() {
            self.render_bottom_terminal(ui, can_sync_dock_sizes);
        }

        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            let clip_avail = self.clipboard.is_some();
            let minimap_collapsed = self.ui_state.minimap_collapsed;
            let hand_pan_mode = self.ui_state.canvas_hand_mode;
            let view_before = tab.view;
            let canvas_action = CentralPanel::no_frame()
                .show(ui, |ui| {
                    show_patchbay_canvas(
                        ui,
                        tab,
                        &mut self.active_drag,
                        clip_avail,
                        minimap_collapsed,
                        hand_pan_mode,
                    )
                })
                .inner;
            let view_after = self.tabs[self.active_tab].view;
            if (view_after.zoom - view_before.zoom).abs() > 1e-4
                || (view_after.center - view_before.center).length_sq() > 1e-3
            {
                self.mark_cache_dirty();
            }
            let cur_ui_zoom = ctx.options(|o| o.zoom_factor).clamp(0.5, 2.5);
            if (cur_ui_zoom - self.ui_state.ui_zoom_factor).abs() > 0.001 {
                self.ui_state.ui_zoom_factor = cur_ui_zoom;
                self.mark_cache_dirty();
            }
            self.last_minimap_rect = canvas_action.minimap_rect;
            if canvas_action.toggle_minimap_requested {
                self.ui_state.minimap_collapsed = !self.ui_state.minimap_collapsed;
                self.mark_cache_dirty();
            }
            if let Some(next_hand_mode) = canvas_action.set_hand_mode {
                self.ui_state.canvas_hand_mode = next_hand_mode;
                self.mark_cache_dirty();
            }
            if canvas_action.copy_requested {
                self.execute_command(&ctx, TitlebarCommand::Copy);
            }
            if canvas_action.paste_requested {
                self.execute_command(&ctx, TitlebarCommand::Paste);
            }
            if canvas_action.save_requested {
                self.execute_command(&ctx, TitlebarCommand::SaveFile);
            }
            if canvas_action.refresh_requested {
                self.execute_command(&ctx, TitlebarCommand::RefreshDevices);
            }
            if canvas_action.toggle_engine_requested {
                self.execute_command(&ctx, TitlebarCommand::ToggleEngine);
            }
        } else {
            self.last_minimap_rect = egui::Rect::NOTHING;
            let cur_ui_zoom = ctx.options(|o| o.zoom_factor).clamp(0.5, 2.5);
            if (cur_ui_zoom - self.ui_state.ui_zoom_factor).abs() > 0.001 {
                self.ui_state.ui_zoom_factor = cur_ui_zoom;
                self.mark_cache_dirty();
            }
            let saved_list: Vec<String> = self
                .saved_workflows
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            let (empty_action, empty_rect) = CentralPanel::no_frame()
                .show(ui, |ui| {
                    show_empty_workspace(
                        ui,
                        &mut self.empty_search_query,
                        &mut self.empty_search_selected_idx,
                        &saved_list,
                    )
                })
                .inner;
            self.render_overlay_terminal(&ctx, empty_rect);
            if ctx.input(|i| i.pointer.any_released())
                && let Some(ptr) = ctx.input(|i| i.pointer.interact_pos())
                && empty_rect.contains(ptr)
                && !self.last_terminal_rect.contains(ptr)
                && let Some(payload) = self.active_drag.take()
            {
                self.open_new_blank_tab();
                if let Some(tab) = self.current_tab_mut() {
                    tab.add_node_at(payload, Pos2::new(-115.0, -40.0));
                }
            }
            self.handle_empty_state_action(empty_action);
        }

        self.handle_close_guard_ui(&ctx);
        self.handle_missing_devices_modal(&ctx);

        if let Some(tab) = self.current_tab_mut()
            && let Some(msg) = tab.missing_devices_notice.take()
        {
            self.missing_devices_modal = Some(msg);
        }

        if self.dirty_cache && self.last_cache_save.elapsed() >= Duration::from_millis(750) {
            self.dirty_cache = false;
            self.last_cache_save = Instant::now();
            persist_studio_state(
                &self.tabs,
                self.active_tab,
                &self.recent_workflows,
                &self.ui_state,
            );
        }

        self.last_cursor_icon = ctx.output(|o| o.cursor_icon);
    }
}

impl eframe::App for PhonoodleApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        persist_studio_state(
            &self.tabs,
            self.active_tab,
            &self.recent_workflows,
            &self.ui_state,
        );
        for tab in &self.tabs {
            tab.engine.player_stop_all();
            tab.engine.stop();
        }
    }
}
