use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::project::ModelError;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewStateCache {
    #[serde(default)]
    pub center_x: f32,
    #[serde(default)]
    pub center_y: f32,
    #[serde(default = "default_zoom")]
    pub zoom: f32,
}

const fn default_zoom() -> f32 {
    1.0
}

impl Default for ViewStateCache {
    fn default() -> Self {
        Self {
            center_x: 0.0,
            center_y: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiStateCache {
    #[serde(default = "default_win_x")]
    pub window_x: f32,
    #[serde(default = "default_win_y")]
    pub window_y: f32,
    #[serde(default = "default_win_w")]
    pub window_width: f32,
    #[serde(default = "default_win_h")]
    pub window_height: f32,
    #[serde(default)]
    pub window_maximized: bool,
    #[serde(default = "default_true")]
    pub palette_visible: bool,
    #[serde(default = "default_palette_w")]
    pub palette_width: f32,
    #[serde(default)]
    pub palette_tab: usize,
    #[serde(default = "default_true")]
    pub terminal_visible: bool,
    #[serde(default = "default_terminal_h")]
    pub terminal_height: f32,
    #[serde(default)]
    pub terminal_tab: usize,
    #[serde(default)]
    pub minimap_collapsed: bool,
    #[serde(default)]
    pub canvas_hand_mode: bool,
    #[serde(default = "default_zoom")]
    pub ui_zoom_factor: f32,
}

const fn default_win_x() -> f32 {
    120.0
}
const fn default_win_y() -> f32 {
    90.0
}
const fn default_win_w() -> f32 {
    1380.0
}
const fn default_win_h() -> f32 {
    820.0
}
const fn default_true() -> bool {
    true
}
const fn default_palette_w() -> f32 {
    240.0
}
const fn default_terminal_h() -> f32 {
    210.0
}

impl Default for UiStateCache {
    fn default() -> Self {
        Self {
            window_x: default_win_x(),
            window_y: default_win_y(),
            window_width: default_win_w(),
            window_height: default_win_h(),
            window_maximized: false,
            palette_visible: true,
            palette_width: default_palette_w(),
            palette_tab: 0,
            terminal_visible: true,
            terminal_height: default_terminal_h(),
            terminal_tab: 0,
            minimap_collapsed: false,
            canvas_hand_mode: false,
            ui_zoom_factor: default_zoom(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkflowTabCache {
    pub title: String,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub view_state: Option<ViewStateCache>,
    pub project: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct WorkspaceCache {
    #[serde(default)]
    pub active_tab_index: usize,
    #[serde(default)]
    pub tabs: Vec<WorkflowTabCache>,
    #[serde(default)]
    pub recent_workflows: Vec<String>,
    #[serde(default)]
    pub ui: UiStateCache,
}

#[must_use]
pub fn default_cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Phonoodle")
}

#[must_use]
pub fn default_cache_path() -> PathBuf {
    default_cache_dir().join("workspace_cache.json")
}

#[must_use]
pub fn default_workflows_dir() -> PathBuf {
    default_cache_dir().join("workflows")
}

/// Lists saved workflow files (`.json`, `.aflow`, `.afgraph`) stored in [`default_workflows_dir`]
/// merged with any additional existing recent file paths, deduplicated by canonical/lowercase path.
#[must_use]
pub fn discover_saved_workflows(dir: &Path, extra_paths: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push_if_valid = |p: PathBuf| {
        if !p.is_file() {
            return;
        }
        let ok_ext = p
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "json" | "aflow" | "afgraph"));
        if !ok_ext {
            return;
        }
        let key = p.to_string_lossy().to_ascii_lowercase();
        if seen.insert(key) {
            out.push(p);
        }
    };

    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut dir_files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .collect();
        dir_files.sort_by(|a, b| {
            let ta = std::fs::metadata(a).and_then(|m| m.modified()).ok();
            let tb = std::fs::metadata(b).and_then(|m| m.modified()).ok();
            tb.cmp(&ta).then_with(|| a.file_name().cmp(&b.file_name()))
        });
        for p in dir_files {
            push_if_valid(p);
        }
    }

    for raw in extra_paths {
        push_if_valid(PathBuf::from(raw));
    }
    out
}

pub fn load_workspace_cache(path: &Path) -> Result<WorkspaceCache, ModelError> {
    let text = std::fs::read_to_string(path)?;
    let val: serde_json::Value = serde_json::from_str(&text)?;
    let mut parsed: WorkspaceCache = serde_json::from_value(val.clone())?;
    // Support legacy single-tab cache format (top-level "nodes" instead of "tabs")
    if parsed.tabs.is_empty() && val.get("nodes").is_some() {
        parsed.tabs.push(WorkflowTabCache {
            title: "Untitled Workflow".to_owned(),
            file_path: val
                .get("file_path")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            dirty: val
                .get("dirty")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            view_state: None,
            project: val,
        });
    }
    Ok(parsed)
}

pub fn save_workspace_cache(path: &Path, cache: &WorkspaceCache) -> Result<(), ModelError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let has_nodes = cache.tabs.iter().any(|t| {
        t.project
            .get("nodes")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|arr| !arr.is_empty())
    });
    if has_nodes && path.is_file()
        && let Ok(existing) = std::fs::read_to_string(path)
        && !existing.contains("\"nodes\": []")
    {
        let bak = path.with_extension("bak.json");
        let _ = std::fs::write(bak, existing);
    }
    let text = serde_json::to_string_pretty(cache)?;
    std::fs::write(path, text)?;
    Ok(())
}
