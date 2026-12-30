use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use egui::{Pos2, Vec2};
use crate::engine::{AudioPlayerStatus, EngineStats, LogEntry, NodeMeter, PhonoodleEngine};
use crate::core::{
    ConnectionModel, DeviceInfo, NodeCategory, NodeModel, NodeType, ProcessInfo, ProjectModel,
    UiStateCache, UndoStack, ViewStateCache, WorkflowTabCache, WorkspaceCache, default_cache_path,
    load_workspace_cache, resolve_project_process_bindings, save_workspace_cache,
    virtual_driver_missing_text,
};
use web_time::{Duration, Instant};

use crate::ui::theme::{
    NODE_DEFAULT_WIDTH, NODE_FOOTER_HEIGHT, NODE_HEADER_HEIGHT, NODE_MIN_WIDTH,
    NODE_PORT_ROW_HEIGHT,
};

#[derive(Clone, Copy, Debug)]
pub struct ViewState {
    pub center: Vec2,
    pub zoom: f32,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            center: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl From<&ViewStateCache> for ViewState {
    fn from(v: &ViewStateCache) -> Self {
        Self {
            center: Vec2::new(v.center_x, v.center_y),
            zoom: v.zoom.clamp(0.15, 4.0),
        }
    }
}

impl From<&ViewState> for ViewStateCache {
    fn from(v: &ViewState) -> Self {
        Self {
            center_x: v.center.x,
            center_y: v.center.y,
            zoom: v.zoom,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortSide {
    Input,
    Output,
}

#[derive(Clone, Copy, Debug)]
pub struct PendingWire {
    pub node_id: u64,
    pub side: PortSide,
    pub port_idx: usize,
    pub detaching_conn: Option<ConnectionModel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeCorner {
    Nw,
    Ne,
    Sw,
    Se,
    N,
    S,
    W,
    E,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceFilter {
    Input,
    Output,
    Physical,
    Virtual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowFilter {
    Open,
    Saved,
}

#[derive(Clone, Debug)]
pub struct OpenWorkflowSummary {
    pub index: usize,
    pub title: String,
    pub file_path: Option<PathBuf>,
    pub node_count: usize,
    pub dirty: bool,
    pub running: bool,
    pub is_active: bool,
}

#[derive(Clone, Debug)]
pub struct PaletteDragPayload {
    pub node_type: NodeType,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub pid: Option<u32>,
    pub process_name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ClipboardData {
    pub nodes: Vec<NodeModel>,
    pub connections: Vec<ConnectionModel>,
}

#[derive(Clone, Copy, Debug)]
pub struct NodeResizeDrag {
    pub node_id: u64,
    pub corner: ResizeCorner,
}

#[derive(Clone, Debug)]
pub struct NodeRenameState {
    pub node_id: u64,
    pub buf: String,
    pub needs_focus: bool,
}

#[derive(Clone, Debug)]
pub struct WireDropPickerState {
    pub pending: PendingWire,
    pub screen_pos: Pos2,
    pub world_pos: Pos2,
    pub dialog_pos: Option<Pos2>,
    pub query: String,
    pub category: Option<NodeCategory>,
    pub enforce_port_compat: bool,
    pub selected_idx: usize,
    pub needs_focus: bool,
}

pub struct WorkflowTabState {
    pub title: String,
    pub file_path: Option<PathBuf>,
    pub dirty: bool,
    pub renaming: bool,
    pub rename_needs_focus: bool,
    pub rename_buf: String,
    pub project: ProjectModel,
    pub undo: UndoStack,
    pub engine: Arc<PhonoodleEngine>,
    pub view: ViewState,
    pub canvas_rect_size: Vec2,
    pub selected_nodes: HashSet<u64>,
    pub selected_conns: HashSet<ConnectionModel>,
    pub collapsed_nodes: HashSet<u64>,
    pub pending_wire: Option<PendingWire>,
    pub drag_before: Option<ProjectModel>,
    pub resizing_node: Option<NodeResizeDrag>,
    pub box_select_origin: Option<Pos2>,
    pub pan_active: bool,
    pub meters: HashMap<u64, NodeMeter>,
    pub stats: EngineStats,
    pub player_statuses: HashMap<u64, AudioPlayerStatus>,
    pub logs: Vec<LogEntry>,
    pub cached_devices: Vec<DeviceInfo>,
    pub cached_processes: Vec<ProcessInfo>,
    pub last_device_seq: u64,
    pub last_proc_refresh: Instant,
    pub node_filter_text: String,
    pub node_category_filter: Option<NodeCategory>,
    pub device_filter_text: String,
    pub device_filter: Option<DeviceFilter>,
    pub app_filter_text: String,
    pub apps_audio_only: bool,
    pub combo_filters: HashMap<String, String>,
    pub recording_path_bufs: HashMap<u64, String>,
    pub context_click_world: Option<Pos2>,
    pub renaming_node: Option<NodeRenameState>,
    pub wire_drop_picker: Option<WireDropPickerState>,
    pub status_notice: Option<String>,
    pub missing_devices_notice: Option<String>,
}

/// Borrowed filter & catalog view passed to [`crate::ui::panels::show_palette_panel`],
/// shared seamlessly whether a workflow tab is open or all tabs are closed.
pub struct PaletteStateMut<'a> {
    pub node_filter_text: &'a mut String,
    pub node_category_filter: &'a mut Option<NodeCategory>,
    pub device_filter_text: &'a mut String,
    pub device_filter: &'a mut Option<DeviceFilter>,
    pub app_filter_text: &'a mut String,
    pub apps_audio_only: &'a mut bool,
    pub cached_devices: &'a [DeviceInfo],
    pub cached_processes: &'a [ProcessInfo],
}

/// Summary of workflows, templates, & filters passed into the Workflows/Templates sidebar tabs.
pub struct WorkflowPaletteContext<'a> {
    pub filter_text: &'a mut String,
    pub filter: &'a mut Option<WorkflowFilter>,
    pub template_filter_text: &'a mut String,
    pub open_tabs: &'a [OpenWorkflowSummary],
    pub recent_paths: &'a [String],
}

/// Standalone palette filter & catalog cache used when no workflow tab is open.
#[derive(Clone, Debug, Default)]
pub struct IdlePaletteState {
    pub node_filter_text: String,
    pub node_category_filter: Option<NodeCategory>,
    pub device_filter_text: String,
    pub device_filter: Option<DeviceFilter>,
    pub app_filter_text: String,
    pub apps_audio_only: bool,
    pub cached_devices: Vec<DeviceInfo>,
    pub cached_processes: Vec<ProcessInfo>,
}

impl IdlePaletteState {
    pub fn palette_state_mut(&mut self) -> PaletteStateMut<'_> {
        PaletteStateMut {
            node_filter_text: &mut self.node_filter_text,
            node_category_filter: &mut self.node_category_filter,
            device_filter_text: &mut self.device_filter_text,
            device_filter: &mut self.device_filter,
            app_filter_text: &mut self.app_filter_text,
            apps_audio_only: &mut self.apps_audio_only,
            cached_devices: &self.cached_devices,
            cached_processes: &self.cached_processes,
        }
    }

    pub fn refresh_catalogs(&mut self) {
        let probe = PhonoodleEngine::new(48_000, 480);
        self.cached_devices = probe.enumerate_devices();
        self.cached_processes = probe.enumerate_processes();
    }
}

impl WorkflowTabState {
    pub fn palette_state_mut(&mut self) -> PaletteStateMut<'_> {
        PaletteStateMut {
            node_filter_text: &mut self.node_filter_text,
            node_category_filter: &mut self.node_category_filter,
            device_filter_text: &mut self.device_filter_text,
            device_filter: &mut self.device_filter,
            app_filter_text: &mut self.app_filter_text,
            apps_audio_only: &mut self.apps_audio_only,
            cached_devices: &self.cached_devices,
            cached_processes: &self.cached_processes,
        }
    }

    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        let engine = Arc::new(PhonoodleEngine::new(48_000, 480));
        let cached_devices = engine.enumerate_devices();
        let cached_processes = engine.enumerate_processes();
        let seq = engine.device_change_seq();
        let mut tab = Self {
            title: title.into(),
            file_path: None,
            dirty: false,
            renaming: false,
            rename_needs_focus: false,
            rename_buf: String::new(),
            project: ProjectModel::new(),
            undo: UndoStack::new(),
            engine,
            view: ViewState::default(),
            canvas_rect_size: Vec2::new(900.0, 520.0),
            selected_nodes: HashSet::new(),
            selected_conns: HashSet::new(),
            collapsed_nodes: HashSet::new(),
            pending_wire: None,
            drag_before: None,
            resizing_node: None,
            box_select_origin: None,
            pan_active: false,
            meters: HashMap::new(),
            stats: EngineStats::default(),
            player_statuses: HashMap::new(),
            logs: Vec::new(),
            cached_devices,
            cached_processes,
            last_device_seq: seq,
            last_proc_refresh: Instant::now(),
            node_filter_text: String::new(),
            node_category_filter: None,
            device_filter_text: String::new(),
            device_filter: None,
            app_filter_text: String::new(),
            apps_audio_only: false,
            combo_filters: HashMap::new(),
            recording_path_bufs: HashMap::new(),
            context_click_world: None,
            renaming_node: None,
            wire_drop_picker: None,
            status_notice: None,
            missing_devices_notice: None,
        };
        let available: HashSet<String> =
            tab.cached_devices.iter().map(|d| d.id.clone()).collect();
        tab.project.refresh_device_availability(&available);
        tab
    }

    pub fn from_cache(cache: &WorkflowTabCache) -> Self {
        let mut tab = Self::new(&cache.title);
        tab.file_path = cache.file_path.as_ref().map(PathBuf::from);
        tab.dirty = cache.dirty && tab.file_path.is_some();
        if let Some(vs) = &cache.view_state {
            tab.view = ViewState::from(vs);
        }
        let available: HashSet<String> =
            tab.cached_devices.iter().map(|d| d.id.clone()).collect();
        let _ = tab.project.load_project_json(&cache.project, Some(&available));
        let _ = resolve_project_process_bindings(&mut tab.project, &tab.cached_processes);
        tab.apply_graph();
        tab
    }

    #[must_use]
    pub fn to_cache(&self) -> WorkflowTabCache {
        WorkflowTabCache {
            title: self.title.clone(),
            file_path: self
                .file_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            dirty: self.dirty,
            view_state: Some(ViewStateCache::from(&self.view)),
            project: self.project.to_project_json(),
        }
    }

    pub fn refresh_catalogs(&mut self, force_processes: bool) {
        let seq = self.engine.device_change_seq();
        if force_processes || seq != self.last_device_seq {
            self.last_device_seq = seq;
            self.cached_devices = self.engine.enumerate_devices();
            let available: HashSet<String> =
                self.cached_devices.iter().map(|d| d.id.clone()).collect();
            self.project.refresh_device_availability(&available);
            if force_processes {
                self.apply_graph();
            }
        }
        if force_processes || self.last_proc_refresh.elapsed() >= Duration::from_secs(3) {
            self.last_proc_refresh = Instant::now();
            self.cached_processes = self.engine.enumerate_processes();
            if !resolve_project_process_bindings(&mut self.project, &self.cached_processes)
                .is_empty()
            {
                self.apply_graph();
            }
        }
    }

    pub fn poll_runtime(&mut self) {
        self.refresh_catalogs(false);
        self.stats = self.engine.get_stats();
        self.meters = self.engine.get_node_meters();
        self.player_statuses = self.engine.all_player_statuses();
        let drained = self.engine.poll_logs();
        if !drained.is_empty() {
            self.logs.extend(drained);
            if self.logs.len() > 600 {
                let extra = self.logs.len() - 600;
                self.logs.drain(0..extra);
            }
        }
    }

    pub fn apply_graph(&self) {
        let _ = self.engine.apply_project(&self.project);
    }

    pub fn commit_edit(&mut self, label: impl Into<String>, before: ProjectModel) {
        self.undo.push(label, before, self.project.clone());
        self.dirty = true;
        self.apply_graph();
    }

    pub fn undo_edit(&mut self) {
        if let Some(prev) = self.undo.undo() {
            self.project = prev;
            self.dirty = true;
            self.selected_nodes
                .retain(|id| self.project.nodes.contains_key(id));
            self.collapsed_nodes
                .retain(|id| self.project.nodes.contains_key(id));
            self.recording_path_bufs.clear();
            self.apply_graph();
        }
    }

    pub fn redo_edit(&mut self) {
        if let Some(next) = self.undo.redo() {
            self.project = next;
            self.dirty = true;
            self.selected_nodes
                .retain(|id| self.project.nodes.contains_key(id));
            self.collapsed_nodes
                .retain(|id| self.project.nodes.contains_key(id));
            self.recording_path_bufs.clear();
            self.apply_graph();
        }
    }

    pub fn connect_or_replace_wire(
        &mut self,
        src_id: u64,
        src_port: usize,
        dst_id: u64,
        dst_port: usize,
        detaching: Option<ConnectionModel>,
    ) -> Result<(), String> {
        let mut ignore = HashSet::new();
        if let Some(prev) = detaching {
            ignore.insert(prev);
        }
        self.project
            .validate_connection(src_id, src_port, dst_id, dst_port, &ignore, true)?;
        let before = self.project.clone();
        if let Some(prev) = detaching {
            self.project.remove_connection(prev);
        }
        let is_mixer = self
            .project
            .nodes
            .get(&dst_id)
            .is_some_and(|n| n.node_type == NodeType::Mixer);
        self.project.connections.retain(|c| {
            if c.dst_node != dst_id {
                return true;
            }
            if is_mixer {
                c.dst_port != dst_port
            } else {
                false
            }
        });
        self.project.connections.push(ConnectionModel {
            src_node: src_id,
            src_port,
            dst_node: dst_id,
            dst_port,
        });
        if before != self.project {
            self.commit_edit("Connect Nodes", before);
        }
        Ok(())
    }

    pub fn add_node_at(&mut self, payload: PaletteDragPayload, world_pos: Pos2) -> u64 {
        let before = self.project.clone();
        let nid = {
            let node = self
                .project
                .add_node(payload.node_type, world_pos.x, world_pos.y);
            if let Some(did) = payload.device_id {
                node.device_id = did;
                node.device_available = true;
            }
            if let Some(dname) = payload.device_name {
                node.device_name = dname;
            }
            if let Some(pid) = payload.pid {
                node.pid = pid;
                node.capture_pid = crate::core::resolve_capture_pid_for_process(
                    pid,
                    &self.cached_processes,
                );
            }
            if let Some(pname) = payload.process_name {
                node.process_name = pname;
            }
            node.id
        };
        self.selected_nodes.clear();
        self.selected_nodes.insert(nid);
        self.selected_conns.clear();
        self.commit_edit(format!("Add {}", payload.node_type.spec().title), before);
        nid
    }

    pub fn spawn_and_connect_from_wire(
        &mut self,
        pending: PendingWire,
        node_type: NodeType,
        world_pos: Pos2,
    ) -> Result<u64, String> {
        let spec = node_type.spec();
        if (pending.side == PortSide::Output && spec.input_ports.is_empty())
            || (pending.side == PortSide::Input && spec.output_ports.is_empty())
        {
            return Err("Selected node has no compatible port".to_owned());
        }
        let before = self.project.clone();
        let new_id = self.project.add_node(node_type, world_pos.x, world_pos.y).id;
        let (src_id, src_port, dst_id, dst_port) = match pending.side {
            PortSide::Output => (pending.node_id, pending.port_idx, new_id, 0),
            PortSide::Input => (new_id, 0, pending.node_id, pending.port_idx),
        };
        if let Err(err) = self.project.add_connection(src_id, src_port, dst_id, dst_port) {
            self.project = before;
            return Err(err.to_string());
        }
        self.selected_nodes.clear();
        self.selected_nodes.insert(new_id);
        self.selected_conns.clear();
        self.commit_edit(format!("Add & Connect {}", spec.title), before);
        Ok(new_id)
    }

    pub fn rename_node(&mut self, node_id: u64, new_name: &str) {
        let trimmed = new_name.trim();
        let before = self.project.clone();
        if let Some(node) = self.project.nodes.get_mut(&node_id) {
            let next = if trimmed.is_empty() || trimmed == node.spec().title {
                String::new()
            } else {
                trimmed.to_owned()
            };
            if node.name == next {
                return;
            }
            node.name = next;
        } else {
            return;
        }
        self.commit_edit("Rename Node", before);
    }

    pub fn delete_selected(&mut self) {
        if self.selected_nodes.is_empty() && self.selected_conns.is_empty() {
            return;
        }
        let before = self.project.clone();
        let nids: Vec<u64> = self.selected_nodes.iter().copied().collect();
        for nid in &nids {
            self.engine.player_stop(*nid);
            self.project.remove_node(*nid);
            self.collapsed_nodes.remove(nid);
            if self.renaming_node.as_ref().is_some_and(|r| r.node_id == *nid) {
                self.renaming_node = None;
            }
            if self
                .wire_drop_picker
                .as_ref()
                .is_some_and(|w| w.pending.node_id == *nid)
            {
                self.wire_drop_picker = None;
            }
        }
        let conns: Vec<ConnectionModel> = self.selected_conns.iter().copied().collect();
        for c in conns {
            self.project.remove_connection(c);
        }
        self.selected_nodes.clear();
        self.selected_conns.clear();
        self.commit_edit("Delete Selection", before);
    }

    pub fn select_all(&mut self) {
        self.selected_nodes = self.project.nodes.keys().copied().collect();
        self.selected_conns = self.project.connections.iter().copied().collect();
    }

    pub fn resize_selected_to_fit(&mut self) {
        let ids: Vec<u64> = self.selected_nodes.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let before = self.project.clone();
        for id in ids {
            if let Some(n) = self.project.nodes.get_mut(&id) {
                n.width = None;
                n.height = None;
            }
        }
        self.commit_edit("Resize Nodes to Fit", before);
    }

    #[must_use]
    pub fn copy_selected(&self) -> Option<ClipboardData> {
        if self.selected_nodes.is_empty() {
            return None;
        }
        let nodes = self
            .selected_nodes
            .iter()
            .filter_map(|id| self.project.nodes.get(id).cloned())
            .collect();
        let connections = self
            .project
            .connections
            .iter()
            .copied()
            .filter(|c| {
                self.selected_nodes.contains(&c.src_node)
                    && self.selected_nodes.contains(&c.dst_node)
            })
            .collect();
        Some(ClipboardData { nodes, connections })
    }

    pub fn paste_clipboard(&mut self, clip: &ClipboardData) {
        if clip.nodes.is_empty() {
            return;
        }
        let before = self.project.clone();
        let mut id_map = HashMap::new();
        self.selected_nodes.clear();
        self.selected_conns.clear();
        for n in &clip.nodes {
            let mut copy = n.clone();
            copy.id = 0;
            copy.x += 36.0;
            copy.y += 36.0;
            let new_id = self.project.insert_node(copy);
            id_map.insert(n.id, new_id);
            self.selected_nodes.insert(new_id);
        }
        for c in &clip.connections {
            if let (Some(&s), Some(&d)) = (id_map.get(&c.src_node), id_map.get(&c.dst_node)) {
                let _ = self.project.add_connection(s, c.src_port, d, c.dst_port);
            }
        }
        self.commit_edit("Paste Nodes", before);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        self.view.zoom = (self.view.zoom * factor).clamp(0.15, 4.0);
    }

    pub fn reset_zoom(&mut self) {
        self.view.zoom = 1.0;
    }

    pub fn center_origin(&mut self) {
        self.view.center = Vec2::ZERO;
    }

    pub fn zoom_fit(&mut self) {
        if self.project.nodes.is_empty() {
            self.view = ViewState::default();
            return;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for n in self.project.nodes.values() {
            let (w, h) = estimate_node_size_with_devices(
                n,
                self.collapsed_nodes.contains(&n.id),
                &self.cached_devices,
            );
            min_x = min_x.min(n.x);
            min_y = min_y.min(n.y);
            max_x = max_x.max(n.x + w);
            max_y = max_y.max(n.y + h);
        }
        let span_x = (max_x - min_x + 120.0).max(200.0);
        let span_y = (max_y - min_y + 120.0).max(200.0);
        let zx = self.canvas_rect_size.x / span_x;
        let zy = self.canvas_rect_size.y / span_y;
        self.view.zoom = zx.min(zy).clamp(0.35, 1.4);
        self.view.center = Vec2::new((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
    }

    pub fn toggle_engine(&mut self) {
        if self.engine.is_running() {
            self.engine.player_stop_all();
            self.engine.stop();
        } else {
            self.apply_graph();
            self.engine.start();
        }
        self.stats = self.engine.get_stats();
    }

    pub fn save_to_path(&mut self, path: PathBuf) -> Result<(), String> {
        let extra = serde_json::json!({
            "ds": {
                "scale": self.view.zoom,
                "offset": [self.view.center.x, self.view.center.y],
            },
            "viewport": {
                "center_x": self.view.center.x,
                "center_y": self.view.center.y,
                "zoom": self.view.zoom,
            }
        });
        self.project
            .save_file(&path, Some(extra))
            .map_err(|e| e.to_string())?;
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            self.title = stem.to_owned();
        }
        self.file_path = Some(path);
        self.dirty = false;
        Ok(())
    }

    pub fn load_from_path(&mut self, path: PathBuf) -> Result<(), String> {
        self.engine.player_stop_all();
        let was_running = self.engine.is_running();
        let available: HashSet<String> =
            self.cached_devices.iter().map(|d| d.id.clone()).collect();
        let missing = self
            .project
            .load_file(&path, Some(&available))
            .map_err(|e| e.to_string())?;
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
        {
            let extra = val.get("extra");
            if let Some(vp) = extra
                .and_then(|e| e.get("viewport"))
                .or_else(|| val.get("viewport"))
                && let (Some(cx), Some(cy), Some(z)) = (
                    vp.get("center_x").and_then(serde_json::Value::as_f64),
                    vp.get("center_y").and_then(serde_json::Value::as_f64),
                    vp.get("zoom").and_then(serde_json::Value::as_f64),
                )
            {
                self.view.center = Vec2::new(cx as f32, cy as f32);
                self.view.zoom = (z as f32).clamp(0.15, 4.0);
            } else if let Some(ds) = extra.and_then(|e| e.get("ds"))
                && let Some(off) = ds.get("offset").and_then(serde_json::Value::as_array)
                && off.len() >= 2
                && let (Some(cx), Some(cy)) = (off[0].as_f64(), off[1].as_f64())
            {
                let z = ds.get("scale").and_then(serde_json::Value::as_f64).unwrap_or(1.0);
                self.view.center = Vec2::new(cx as f32, cy as f32);
                self.view.zoom = (z as f32).clamp(0.15, 4.0);
            } else {
                self.zoom_fit();
            }
        } else {
            self.zoom_fit();
        }
        let _ = resolve_project_process_bindings(&mut self.project, &self.cached_processes);
        self.undo.clear();
        self.selected_nodes.clear();
        self.selected_conns.clear();
        self.collapsed_nodes.clear();
        self.recording_path_bufs.clear();
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            self.title = stem.to_owned();
        }
        self.file_path = Some(path);
        self.dirty = false;
        if missing.is_empty() {
            self.missing_devices_notice = None;
        } else {
            let details: Vec<String> = missing
                .iter()
                .filter_map(|id| self.project.nodes.get(id))
                .map(|n| {
                    let dev = if n.device_name.is_empty() {
                        &n.device_id
                    } else {
                        &n.device_name
                    };
                    format!("- #{} {}: {}", n.id, n.display_title(), dev)
                })
                .collect();
            self.missing_devices_notice = Some(format!(
                "The following saved audio devices are currently unavailable.\nOriginal device bindings have been preserved and were NOT replaced:\n\n{}",
                details.join("\n")
            ));
        }
        self.apply_graph();
        if was_running {
            self.engine.start();
        }
        Ok(())
    }
}

#[must_use]
pub fn node_min_width(node_type: NodeType) -> f32 {
    match node_type {
        NodeType::AudioPlayer => 230.0,
        NodeType::Equalizer | NodeType::FileRecording | NodeType::ChannelMap => 210.0,
        _ => NODE_MIN_WIDTH,
    }
}

#[must_use]
pub fn estimate_node_size_with_devices(
    node: &NodeModel,
    collapsed: bool,
    devices: &[DeviceInfo],
) -> (f32, f32) {
    let has_warning = (!node.device_available && !node.device_id.is_empty())
        || virtual_driver_missing_text(node.node_type, devices).is_some();
    estimate_node_size_inner(node, collapsed, has_warning)
}

fn estimate_node_size_inner(node: &NodeModel, collapsed: bool, has_warning: bool) -> (f32, f32) {
    let spec = node.node_type.spec();
    let width = node
        .width
        .unwrap_or(NODE_DEFAULT_WIDTH)
        .max(node_min_width(node.node_type));
    let port_rows = spec.input_ports.len().max(spec.output_ports.len());
    let ports_h = if port_rows <= 1 {
        6.0
    } else {
        5.0 + port_rows as f32 * NODE_PORT_ROW_HEIGHT
    };
    if collapsed {
        return (width, NODE_HEADER_HEIGHT + ports_h + NODE_FOOTER_HEIGHT);
    }
    let warn_extra = if has_warning { 20.0 } else { 0.0 };
    let body_h = match node.node_type {
        NodeType::AudioPlayer => 65.0,
        NodeType::Equalizer => 135.0,
        NodeType::SpeakerOutput | NodeType::VirtualOutput => 75.0 + warn_extra,
        NodeType::MicInput | NodeType::VirtualInput => 55.0 + warn_extra,
        NodeType::SystemCapture | NodeType::Mute => 30.0,
        NodeType::AppCapture => 55.0,
        NodeType::FileRecording => 55.0,
        NodeType::Volume | NodeType::Mixer => 55.0,
        NodeType::Gain => 55.0,
        NodeType::ChannelMap => 60.0,
        NodeType::Splitter | NodeType::StereoToMono | NodeType::MonoToStereo => 0.0,
    };
    let h = NODE_HEADER_HEIGHT + ports_h + body_h + NODE_FOOTER_HEIGHT;
    (width, node.height.unwrap_or(h).max(h))
}

#[must_use]
pub fn load_initial_studio_state() -> (Vec<WorkflowTabState>, usize, Vec<String>, UiStateCache) {
    let cache = load_workspace_cache(&default_cache_path()).unwrap_or_default();
    let mut tabs: Vec<WorkflowTabState> = cache
        .tabs
        .iter()
        .map(WorkflowTabState::from_cache)
        .collect();
    if tabs.is_empty() {
        tabs.push(WorkflowTabState::new("Untitled Workflow"));
    }
    let active = cache.active_tab_index.min(tabs.len().saturating_sub(1));
    (tabs, active, cache.recent_workflows, cache.ui)
}

pub fn persist_studio_state(
    tabs: &[WorkflowTabState],
    active_tab: usize,
    recent_workflows: &[String],
    ui_state: &UiStateCache,
) {
    let cache = WorkspaceCache {
        active_tab_index: active_tab.min(tabs.len().saturating_sub(1)),
        tabs: tabs.iter().map(WorkflowTabState::to_cache).collect(),
        recent_workflows: recent_workflows.to_vec(),
        ui: ui_state.clone(),
    };
    let _ = save_workspace_cache(&default_cache_path(), &cache);
}
