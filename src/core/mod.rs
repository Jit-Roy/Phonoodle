#![forbid(unsafe_code)]

pub mod cache;
pub mod catalog;
pub mod history;
pub mod node;
pub mod project;

pub use cache::{
    UiStateCache, ViewStateCache, WorkflowTabCache, WorkspaceCache, default_cache_dir,
    default_cache_path, default_workflows_dir, discover_saved_workflows, load_workspace_cache,
    save_workspace_cache,
};
pub use catalog::{
    ComboDeviceEntry, ComboProcessEntry, EQ_BAND_LABELS, VIRTUAL_DRIVER_MISSING_TEXT,
    build_device_combo_entries, build_process_combo_entries, node_needs_device_selector,
    node_supports_mute, node_supports_volume, resolve_capture_pid_for_process,
    resolve_project_process_bindings, select_best_process_for_name, virtual_driver_missing_text,
};
pub use history::UndoStack;
pub use node::{
    ConnectionModel, DataFlow, DeviceInfo, DeviceRoleHint, NodeCategory, NodeModel, NodeSpec,
    NodeType, ProcessInfo, all_node_specs, node_spec,
};
pub use project::{ModelError, ProjectModel};
