use phonoodle::core::{
    DataFlow, DeviceInfo, DeviceRoleHint, NodeModel, NodeType, ProcessInfo, ProjectModel,
    UiStateCache, UndoStack, WorkspaceCache, build_device_combo_entries,
    build_process_combo_entries, resolve_capture_pid_for_process,
    resolve_project_process_bindings, select_best_process_for_name,
};

#[test]
fn project_graph_gap_ids_validation_and_cycle_rejection() {
    let mut p = ProjectModel::new();
    let src_id = p.add_node(NodeType::AudioPlayer, 10.0, 20.0).id;
    let eq_id = p.add_node(NodeType::Equalizer, 200.0, 20.0).id;
    let out_id = p.add_node(NodeType::SpeakerOutput, 400.0, 20.0).id;
    assert_eq!((src_id, eq_id, out_id), (1, 2, 3));

    p.remove_node(eq_id);
    let reused_id = p.add_node(NodeType::Volume, 200.0, 20.0).id;
    assert_eq!(reused_id, 2);

    assert!(p.add_connection(src_id, 0, reused_id, 0).is_ok());
    assert!(p.add_connection(reused_id, 0, out_id, 0).is_ok());

    // Duplicate rejected
    assert!(p.add_connection(src_id, 0, reused_id, 0).is_err());

    // Single-input port replacement vs cycle rejection
    let gain_id = p.add_node(NodeType::Gain, 300.0, 120.0).id;
    assert!(p.add_connection(gain_id, 0, reused_id, 0).is_err());
    assert!(p.add_connection(reused_id, 0, gain_id, 0).is_ok());
    // Out -> src is invalid (cannot connect into source or form cycle)
    assert!(p.add_connection(gain_id, 0, src_id, 0).is_err());
}

#[test]
fn project_json_roundtrip_and_undo_stack() {
    let mut p = ProjectModel::new();
    let s = p.add_node(NodeType::AudioPlayer, 0.0, 0.0).id;
    let o = p.add_node(NodeType::SpeakerOutput, 320.0, 40.0).id;
    p.nodes.get_mut(&s).expect("src").file_path = "demo.wav".to_owned();
    p.nodes.get_mut(&o).expect("out").volume = 0.85;
    p.add_connection(s, 0, o, 0).expect("connect");

    let json = p.to_project_json();
    let mut loaded = ProjectModel::new();
    let warnings = loaded.load_project_json(&json, None);
    assert!(warnings.is_empty());
    assert_eq!(loaded.nodes.len(), 2);
    assert_eq!(loaded.connections.len(), 1);
    assert_eq!(loaded.nodes[&s].file_path, "demo.wav");

    let mut stack = UndoStack::new();
    let before = loaded.clone();
    let mut after = loaded.clone();
    after.nodes.get_mut(&o).expect("out").muted = true;
    stack.push("Mute Output", before, after);
    assert!(stack.can_undo());
    assert_eq!(stack.undo_text(), Some("Mute Output"));
    let undone = stack.undo().expect("undo");
    assert!(!undone.nodes[&o].muted);
    let redone = stack.redo().expect("redo");
    assert!(redone.nodes[&o].muted);
}

#[test]
fn process_resolution_prefers_audio_session_and_descendant_tree() {
    let procs = vec![
        ProcessInfo {
            pid: 100,
            parent_pid: 1,
            exe_name: "chrome.exe".to_owned(),
            exe_path: "chrome.exe".to_owned(),
            window_title: "Browser".to_owned(),
            has_audio_session: false,
            session_peak: 0.0,
        },
        ProcessInfo {
            pid: 200,
            parent_pid: 100,
            exe_name: "chrome.exe".to_owned(),
            exe_path: "chrome.exe".to_owned(),
            window_title: String::new(),
            has_audio_session: true,
            session_peak: 0.6,
        },
    ];
    let best = select_best_process_for_name("chrome.exe", &procs).expect("best");
    assert_eq!(best.pid, 100);
    assert_eq!(resolve_capture_pid_for_process(100, &procs), 200);

    let mut proj = ProjectModel::new();
    let app = proj.add_node(NodeType::AppCapture, 0.0, 0.0).id;
    proj.nodes.get_mut(&app).expect("app").process_name = "chrome.exe".to_owned();
    let changes = resolve_project_process_bindings(&mut proj, &procs);
    assert_eq!(changes.len(), 1);
    assert_eq!(proj.nodes[&app].pid, 100);
    assert_eq!(proj.nodes[&app].capture_pid, 200);

    let combo = build_process_combo_entries(&proj.nodes[&app], &procs);
    assert!(combo.len() >= 2);
}

#[test]
fn device_combo_filtering_and_workspace_cache_defaults() {
    let devices = vec![
        DeviceInfo {
            id: "spk-1".to_owned(),
            name: "Headphones".to_owned(),
            flow: DataFlow::Render,
            role_hint: DeviceRoleHint::Headphones,
            state: 1,
            sample_rate: 48_000,
            channels: 2,
            is_default: true,
            is_virtual: false,
        },
        DeviceInfo {
            id: "v-1".to_owned(),
            name: "VB-Audio Virtual Cable".to_owned(),
            flow: DataFlow::Render,
            role_hint: DeviceRoleHint::Virtual,
            state: 1,
            sample_rate: 48_000,
            channels: 2,
            is_default: false,
            is_virtual: true,
        },
    ];
    let spk_node = NodeModel::new(1, NodeType::SpeakerOutput, 0.0, 0.0);
    let phys_out = build_device_combo_entries(&spk_node, &devices);
    assert_eq!(phys_out.len(), 2);
    assert_eq!(phys_out[1].device_id, "spk-1");

    let virt_node = NodeModel::new(2, NodeType::VirtualOutput, 0.0, 0.0);
    let virt_out = build_device_combo_entries(&virt_node, &devices);
    assert_eq!(virt_out.len(), 2);
    assert_eq!(virt_out[1].device_id, "v-1");

    let ui = UiStateCache {
        ui_zoom_factor: 1.25,
        ..UiStateCache::default()
    };
    let cache = WorkspaceCache {
        active_tab_index: 0,
        tabs: Vec::new(),
        recent_workflows: Vec::new(),
        ui,
    };
    let roundtrip: WorkspaceCache =
        serde_json::from_str(&serde_json::to_string(&cache).expect("ser")).expect("de");
    assert_eq!(roundtrip.active_tab_index, 0);
    assert!((roundtrip.ui.ui_zoom_factor - 1.25).abs() < 1e-4);

    let dir = std::env::temp_dir().join("phonoodle_wf_storage_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p1 = dir.join("studio_chain.json");
    let p2 = dir.join("voice.aflow");
    let ignored = dir.join("notes.txt");
    std::fs::write(&p1, "{}").expect("w1");
    std::fs::write(&p2, "{}").expect("w2");
    std::fs::write(&ignored, "ignore").expect("w3");

    let extra = vec![p1.to_string_lossy().into_owned()];
    let found = phonoodle::core::discover_saved_workflows(&dir, &extra);
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|p| p == &p1));
    assert!(found.iter().any(|p| p == &p2));
    let _ = std::fs::remove_dir_all(&dir);
}
