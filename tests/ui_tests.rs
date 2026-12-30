use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use phonoodle::core::NodeType;
use phonoodle::ui::PhonoodleApp;
use phonoodle::ui::state::PaletteDragPayload;

fn test_harness() -> Harness<'static, PhonoodleApp> {
    Harness::builder()
        .allow_missing_glyphs()
        .with_size(Vec2::new(1380.0, 820.0))
        .build_eframe(|cc| PhonoodleApp::new_headless(&cc.egui_ctx))
}

fn has_label(harness: &Harness<'_, PhonoodleApp>, lbl: &str) -> bool {
    harness.query_all_by_label(lbl).next().is_some()
}

fn count_label(harness: &Harness<'_, PhonoodleApp>, lbl: &str) -> usize {
    harness.query_all_by_label(lbl).count()
}

#[test]
fn parity_titlebar_docks_and_all_palette_pages() {
    let mut harness = test_harness();
    harness.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
    harness.step();

    // 1. Top title bar chrome (Menus only — tabs moved below, actions moved to canvas top-right)
    for lbl in ["File", "Edit", "View", "Engine"] {
        assert!(has_label(&harness, lbl), "missing titlebar label: {lbl}");
    }
    assert!(has_label(&harness, "Untitled Workflow"));
    // Two '+' buttons exist: Workflow Tab Bar New Tab & Floating Canvas Zoom In
    assert_eq!(count_label(&harness, "+"), 2);

    // 2. Status bar toggle ("Terminal"; Node Palette is controlled by the Activity Bar)
    assert!(!has_label(&harness, "Node Palette"));
    assert!(has_label(&harness, "Terminal"));

    // 3. Floating bottom-right canvas zoom & hand tool bar
    for lbl in ["Canvas Pointer Mode", "Canvas Mode Menu", "Fit", "−", "100%", "+"] {
        assert!(has_label(&harness, lbl), "missing floating bar button: {lbl}");
    }

    // 4. Left Activity Bar + Sidebar: Page 1 (Nodes) — sections & nodes
    for section in ["SOURCE NODES", "PROCESSING NODES", "OUTPUT NODES"] {
        assert!(has_label(&harness, section), "missing section: {section}");
    }
    for node_title in [
        "Application Audio Capture",
        "System Audio Capture",
        "Audio Player",
        "Volume Control",
        "Equalizer",
        "Physical Device Output",
        "File Recording Output",
    ] {
        assert!(has_label(&harness, node_title), "missing palette node: {node_title}");
    }

    let click_activity_tab = |h: &mut Harness<'_, PhonoodleApp>, lbl: &str| {
        h.query_all_by_label(lbl)
            .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
            .unwrap_or_else(|| panic!("activity bar tab: {lbl}"))
            .click();
        h.step();
    };
    click_activity_tab(&mut harness, "Devices");
    assert_eq!(harness.state().ui_state.palette_tab, 1);
    assert!(has_label(&harness, "Filter Devices: All"));

    click_activity_tab(&mut harness, "Apps");
    assert_eq!(harness.state().ui_state.palette_tab, 2);
    assert!(has_label(&harness, "Filter Apps: All"));
    assert!(!has_label(&harness, "Audio-producing sessions only"));

    // Clicking active Activity Bar item toggles sidebar closed, clicking again reopens
    click_activity_tab(&mut harness, "Apps");
    assert!(!harness.state().ui_state.palette_visible);
    click_activity_tab(&mut harness, "Nodes");
    assert!(harness.state().ui_state.palette_visible);
    assert_eq!(harness.state().ui_state.palette_tab, 0);

    // 6. Toggle Terminal open/closed via Activity Bar
    harness.get_by_label("Terminal").click();
    harness.step();
    assert!(!harness.state().ui_state.terminal_visible);
    harness.get_by_label("Terminal").click();
    harness.step();
    assert!(harness.state().ui_state.terminal_visible);
}

#[test]
fn view_menu_omits_terminal_and_palette_toggles() {
    let mut harness = test_harness();
    harness.step();
    harness.get_by_label("View").click();
    settle(&mut harness);
    assert!(!has_label(&harness, "Meters, Status & Logs Terminal"));
    assert!(!has_label(&harness, "Node Palette Sidebar"));
    for item in ["Zoom In", "Zoom Out", "Reset View"] {
        assert!(has_label(&harness, item), "missing View menu item: {item}");
    }

    // Clicking View -> Zoom In with a tab open scales App UI, leaving canvas zoom at 1.0
    let z0 = harness.state().ui_state.ui_zoom_factor;
    harness.get_by_label("Zoom In").click();
    settle(&mut harness);
    assert!(
        harness.state().ui_state.ui_zoom_factor > z0,
        "expected View -> Zoom In click to scale App UI"
    );
    assert!(
        (harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-4,
        "expected canvas zoom to remain at 1.0"
    );

    // Close all tabs -> View -> Zoom In / Zoom Out / Reset View must stay enabled and clickable
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::W);
    settle(&mut harness);
    assert!(harness.state().tabs.is_empty());

    let z_before = harness.state().ui_state.ui_zoom_factor;
    harness.get_by_label("View").click();
    settle(&mut harness);
    harness.get_by_label("Zoom In").click();
    settle(&mut harness);
    assert!(
        harness.state().ui_state.ui_zoom_factor > z_before,
        "expected View -> Zoom In to work with no workflow open"
    );

    let z_peak = harness.state().ui_state.ui_zoom_factor;
    harness.get_by_label("View").click();
    settle(&mut harness);
    harness.get_by_label("Zoom Out").click();
    settle(&mut harness);
    assert!(
        harness.state().ui_state.ui_zoom_factor < z_peak,
        "expected View -> Zoom Out to work with no workflow open"
    );

    harness.get_by_label("View").click();
    settle(&mut harness);
    harness.get_by_label("Reset View").click();
    settle(&mut harness);
    assert!(
        (harness.state().ui_state.ui_zoom_factor - 1.0).abs() < 1e-4,
        "expected View -> Reset View to restore 1.0 UI zoom with no workflow open"
    );
}

#[test]
fn top_right_canvas_icon_actions_show_hover_labels() {
    let mut harness = test_harness();
    harness.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
    harness.step();

    let r_save = harness.get_by_label("Save Workflow (Ctrl+S)").rect();
    let r_refresh = harness.get_by_label("Refresh Devices & Processes (F5)").rect();
    let r_start = harness.get_by_label("Start Audio Engine").rect();
    assert!(
        (r_save.center().y - r_refresh.center().y).abs() <= 1.0
            && (r_refresh.center().y - r_start.center().y).abs() <= 1.0
            && r_save.max.x < r_refresh.min.x
            && r_refresh.max.x < r_start.min.x,
        "expected Save, Refresh, Start buttons aligned horizontally side-by-side: {r_save:?}, {r_refresh:?}, {r_start:?}"
    );

    for tip in [
        "Save Workflow (Ctrl+S)",
        "Refresh Devices & Processes (F5)",
        "Start Audio Engine",
    ] {
        let btn_rect = harness.get_by_label(tip).rect();
        harness.hover_at(btn_rect.center());
        for _ in 0..4 {
            harness.step();
        }
        assert!(
            count_label(&harness, tip) >= 2,
            "expected hover tooltip text for canvas icon button: {tip}"
        );
        harness.hover_at(egui::pos2(500.0, 400.0));
        harness.step();
    }

    // Floating zoom '+' right edge aligns above bottom-right Status Bar text
    let zoom_plus = harness
        .query_all_by_label("+")
        .max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("zoom plus")
        .rect();
    let status_lbl = harness
        .get_by_label("Engine Stopped  •  48000 Hz  •  0 nodes  •  Blocks: 0")
        .rect();
    assert!(
        status_lbl.min.x > 900.0 && (zoom_plus.max.x - status_lbl.max.x).abs() <= 8.0,
        "expected Engine status text on bottom-right ({status_lbl:?}) aligned near zoom '+' right ({:.1})",
        zoom_plus.max.x
    );
    assert_eq!(phonoodle::ui::theme::BG_STATUS_BAR, phonoodle::ui::theme::BG_CANVAS);

    // Notifications render ONLY inside the bottom-right status text panel (no floating canvas toast)
    harness
        .get_by_label("Refresh Devices & Processes (F5)")
        .click();
    settle(&mut harness);
    let notif_rect = harness
        .get_by_label("Refreshed Windows audio devices & applications")
        .rect();
    let sbar_rect = harness.state().last_statusbar_rect;
    assert!(
        notif_rect.min.y >= sbar_rect.min.y - 1.0 && notif_rect.min.x >= sbar_rect.min.x,
        "expected notification inside bottom-right status panel ({sbar_rect:?}), got {notif_rect:?}"
    );
    assert_eq!(
        count_label(&harness, "Refreshed Windows audio devices & applications"),
        1
    );

    // Filter Category popup opens with "All", "Source Node", "Processing Node", "Output Nodes"
    harness.get_by_label("Filter Category: All").click();
    settle(&mut harness);
    for item in ["All", "Source Node", "Processing Node", "Output Nodes"] {
        assert!(has_label(&harness, item), "missing category filter item: {item}");
    }
    harness.get_by_label("Source Node").click();
    settle(&mut harness);
    assert_eq!(
        harness.state().tabs[0].node_category_filter,
        Some(phonoodle::core::NodeCategory::Source)
    );
}

#[test]
fn vscode_dock_geometry_and_toggle_bounds() {
    let mut harness = test_harness();
    harness.step();

    // VS Code dock layout:
    // - Activity Bar on far left (x=0..52), full height to window bottom
    // - Sidebar Palette immediately right of Activity Bar, full height to window bottom
    // - Workflow Tab Bar, Status Bar, & Bottom Terminal sit ONLY to the right of Sidebar Palette
    let act_rect = harness.state().last_activity_rect;
    let pal_rect = harness.state().last_palette_rect;
    let tab_rect = harness.state().last_tabbar_rect;
    let term_rect = harness.state().last_terminal_rect;
    let status_rect = harness.state().last_statusbar_rect;
    assert!(act_rect.min.x <= 1.0 && (act_rect.width() - 52.0).abs() <= 2.0);
    assert!(
        pal_rect.min.x >= act_rect.max.x - 1.0,
        "expected Palette left ({:.1}) >= Activity Bar right ({:.1})",
        pal_rect.min.x,
        act_rect.max.x
    );
    assert!(
        tab_rect.min.x >= pal_rect.max.x - 1.0 && tab_rect.min.y >= 37.0,
        "expected Workflow Tab Bar below titlebar and right of Palette: {tab_rect:?}"
    );
    assert!(
        status_rect.min.x >= pal_rect.max.x - 1.0,
        "expected Status Bar left ({:.1}) to start right of Palette ({:.1})",
        status_rect.min.x,
        pal_rect.max.x
    );
    assert!(
        term_rect.min.x >= pal_rect.max.x - 1.0,
        "expected Terminal left ({:.1}) to sit to the right of Palette ({:.1})",
        term_rect.min.x,
        pal_rect.max.x
    );
    assert!(
        act_rect.max.y >= 818.0 && pal_rect.max.y >= 818.0 && term_rect.max.y <= status_rect.min.y + 1.0,
        "expected Activity Bar ({:.1}) & Palette ({:.1}) full-height to window bottom, and Terminal ({:.1}) above Status Bar ({:.1})",
        act_rect.max.y,
        pal_rect.max.y,
        term_rect.max.y,
        status_rect.min.y
    );

    harness.get_by_label("Terminal").click();
    harness.step();
    let pal_bottom_closed = harness.state().last_palette_rect.max.y;
    assert!(
        (pal_bottom_closed - pal_rect.max.y).abs() <= 1.0,
        "expected Palette height to stay full-height regardless of Terminal ({pal_bottom_closed:.1} vs {:.1})",
        pal_rect.max.y
    );
    harness.get_by_label("Terminal").click();
    harness.step();

    // When Node Palette is hidden via Activity Bar, Workflow Tab Bar and Terminal extend cleanly to Activity Bar right edge
    let toggle_nodes_sidebar = |h: &mut Harness<'_, PhonoodleApp>| {
        h.query_all_by_label("Nodes")
            .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
            .expect("activity bar Nodes")
            .click();
        h.step();
    };
    toggle_nodes_sidebar(&mut harness);
    assert!(!harness.state().ui_state.palette_visible);
    assert!(
        (harness.state().last_terminal_rect.min.x - act_rect.max.x).abs() <= 2.0,
        "expected Terminal to span to Activity Bar edge when Palette is hidden (min.x={:.1} vs act.max.x={:.1})",
        harness.state().last_terminal_rect.min.x,
        act_rect.max.x
    );
    toggle_nodes_sidebar(&mut harness);
    harness.step();
    assert!(harness.state().ui_state.palette_visible);

    // Neither the Activity Bar right border nor the Palette right border is draggable/resizable
    for edge_x in [act_rect.max.x, pal_rect.max.x] {
        harness.hover_at(egui::pos2(edge_x, 450.0));
        settle(&mut harness);
        let cursor = harness.state().last_cursor_icon;
        assert_eq!(
            cursor,
            egui::CursorIcon::Default,
            "left dock edge x={edge_x:.1} must not show resize cursor (got {cursor:?})"
        );
    }

    // Sidebar Close button sits directly above the Filter Category button (exact horizontal alignment)
    let close_rect = harness.get_by_label("Close Node Palette Sidebar").rect();
    let filter_rect = harness.get_by_label("Filter Category: All").rect();
    assert!(
        (close_rect.center().x - filter_rect.center().x).abs() <= 0.5,
        "Close button ({:.1}) must sit directly above Filter button ({:.1})",
        close_rect.center().x,
        filter_rect.center().x
    );

    // Palette list items have taller (>= 40px) row spacing and compact workflow tab close width
    let n0 = harness.get_by_label("Application Audio Capture").rect();
    let n1 = harness.get_by_label("System Audio Capture").rect();
    assert!(
        (n1.center().y - n0.center().y) >= 40.0,
        "expected taller palette list rows (>= 40px pitch), got {:.1}",
        n1.center().y - n0.center().y
    );
    let untitled_tab = harness.get_by_label("Untitled Workflow").rect();
    assert!(
        untitled_tab.width() <= 146.0,
        "expected compact Untitled Workflow tab with tight close button, got width {:.1}",
        untitled_tab.width()
    );
    let tab_close_rect = harness.get_by_label("Close Untitled Workflow").rect();
    let palette_close_rect = harness.get_by_label("Close Node Palette Sidebar").rect();
    let term_close_rect = harness.get_by_label("Close Terminal").rect();
    let tab_plus_rect = harness
        .query_all_by_label("+")
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("tabbar plus")
        .rect();
    let zoom_plus_rect = harness
        .query_all_by_label("+")
        .max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("zoom plus")
        .rect();
    let zoom_minus_rect = harness.get_by_label("−").rect();
    for (name, r) in [
        ("Close Untitled Workflow", tab_close_rect),
        ("Close Node Palette Sidebar", palette_close_rect),
        ("Close Terminal", term_close_rect),
        ("Tabbar +", tab_plus_rect),
        ("Zoom +", zoom_plus_rect),
        ("Zoom −", zoom_minus_rect),
    ] {
        assert!(
            (r.width() - 26.0).abs() <= 0.5 && (r.height() - 26.0).abs() <= 0.5,
            "expected {name} hover box to be 26x26, got {:?}",
            r.size()
        );
    }

    // VS Code hover overlay scrollbar: floating, zero layout allocation, hidden when dormant
    let scroll_style = harness.ctx.style_of(egui::Theme::Dark).spacing.scroll;
    assert!(
        scroll_style.foreground_color,
        "expected vertical scrollbars to use bright foreground color"
    );
    assert!(scroll_style.floating);
    assert_eq!(scroll_style.floating_allocated_width, 0.0);
    assert_eq!(scroll_style.dormant_handle_opacity, 0.0);

    // Overflowing workflow tabs enable horizontal scrollbar + wheel scrolling when hovered
    for _ in 0..9 {
        harness
            .query_all_by_label("+")
            .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
            .expect("tabbar plus")
            .click();
        settle(&mut harness);
    }
    assert_eq!(harness.state().tabs.len(), 10);
    let t0_before = harness.get_by_label("Untitled Workflow").rect();
    let tab_hover = egui::pos2(tab_rect.min.x + 120.0, tab_rect.center().y);
    harness.hover_at(tab_hover);
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    settle(&mut harness);
    let t0_after = harness.get_by_label("Untitled Workflow").rect();
    assert!(
        t0_after.min.x < t0_before.min.x - 10.0,
        "expected vertical wheel over overflowing workflow tabs to scroll horizontally ({} -> {})",
        t0_before.min.x,
        t0_after.min.x
    );
}

#[test]
fn parity_node_cards_and_all_bottom_terminal_pages() {
    let mut harness = test_harness();
    {
        let app = harness.state_mut();
        let tab = &mut app.tabs[0];
        let p = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::AudioPlayer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-360.0, -120.0),
        );
        let eq = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::Equalizer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-40.0, -120.0),
        );
        let out = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::SpeakerOutput,
                device_id: Some("test://sink".to_owned()),
                device_name: Some("Test Headphones".to_owned()),
                pid: None,
                process_name: None,
            },
            egui::pos2(260.0, -120.0),
        );
        let before = tab.project.clone();
        tab.project.add_connection(p, 0, eq, 0).expect("p->eq");
        tab.project.add_connection(eq, 0, out, 0).expect("eq->out");
        tab.commit_edit("Wire Player -> EQ -> Output", before);
    }

    harness.step();

    // Appears in BOTH node card headers AND Meters table rows (2 instances each)
    assert_eq!(count_label(&harness, "#1 Audio Player"), 2);
    assert_eq!(count_label(&harness, "#2 Equalizer"), 2);
    assert_eq!(count_label(&harness, "#3 Physical Device Output"), 2);

    // AudioPlayer exact controls (Play button + Loop: Off + Ready)
    assert!(has_label(&harness, "Play"));
    assert!(has_label(&harness, "Loop: Off"));
    assert!(has_label(&harness, "Ready"));

    // Equalizer horizontal bands matching Python (`EQ_BAND_LABELS`)
    assert!(has_label(&harness, "Band Gains (-12 to +12 dB)"));
    for band in phonoodle::core::EQ_BAND_LABELS {
        assert!(has_label(&harness, band), "missing EQ band: {band}");
    }

    // SpeakerOutput exact controls (Device, Volume, 100%, Mute)
    assert!(has_label(&harness, "Device"));
    assert!(has_label(&harness, "Volume"));
    assert!(has_label(&harness, "Mute"));
    assert_eq!(count_label(&harness, "100%"), 2); // Canvas floating zoom + Volume readout

    // Terminal Page 1: Meters
    for col in ["Node", "Left Peak", "Right Peak", "XRUNs"] {
        assert!(has_label(&harness, col), "missing Meters column: {col}");
    }

    // Terminal Page 2: Active Connections
    harness.get_by_label("Active Connections").click();
    harness.step();
    for col in ["Source Node", "Out Port", "Dest Node", "In Port", "Disconnect"] {
        assert!(has_label(&harness, col), "missing Connections label: {col}");
    }

    // Terminal Page 3: Logs (Engine & Devices removed from Terminal; no Clear button in Logs)
    assert!(!has_label(&harness, "Engine & Devices"));
    harness.get_by_label("Logs").click();
    harness.step();
    assert_eq!(harness.state().ui_state.terminal_tab, 2);
    assert!(!has_label(&harness, "Clear"));

    // Undo connection check
    harness.state_mut().tabs[0].undo_edit();
    harness.step();
    assert_eq!(harness.state().tabs[0].project.connections.len(), 0);
}

#[test]
fn terminal_engine_devices_and_logs_omit_summary_headers() {
    let mut harness = test_harness();
    harness.step();

    // Empty Meters omits column headers & centers empty message inside terminal body
    let term_rect = harness.state().last_terminal_rect;
    let body_center_x = term_rect.center().x;
    let body_center_y = (term_rect.min.y + 32.0 + term_rect.max.y) * 0.5;
    for col in ["Node", "Left Peak", "Right Peak", "XRUNs"] {
        assert!(!has_label(&harness, col), "unexpected empty Meters column: {col}");
    }
    let no_nodes = harness.get_by_label("No nodes in workflow").rect();
    assert!(
        (no_nodes.center().x - body_center_x).abs() <= 16.0
            && (no_nodes.center().y - body_center_y).abs() <= 16.0,
        "expected 'No nodes in workflow' centered in terminal body ({no_nodes:?})"
    );

    // Empty Active Connections omits column headers & centers empty message
    harness.get_by_label("Active Connections").click();
    harness.step();
    for col in ["Source Node", "Out Port", "Dest Node", "In Port"] {
        assert!(!has_label(&harness, col), "unexpected empty Connections column: {col}");
    }
    let no_conns = harness.get_by_label("No active wires connected").rect();
    assert!(
        (no_conns.center().x - body_center_x).abs() <= 16.0
            && (no_conns.center().y - body_center_y).abs() <= 16.0,
        "expected 'No active wires connected' centered in terminal body ({no_conns:?})"
    );

    assert!(!has_label(&harness, "Engine & Devices"));
    assert!(!has_label(&harness, "Virtual Endpoints"));

    harness.get_by_label("Logs").click();
    harness.step();
    assert_eq!(harness.state().ui_state.terminal_tab, 2);
    assert!(!has_label(&harness, "Engine & Session Logs"));
    let no_logs = harness.get_by_label("No engine logs yet").rect();
    assert!(
        (no_logs.center().x - body_center_x).abs() <= 16.0
            && (no_logs.center().y - body_center_y).abs() <= 16.0,
        "expected 'No engine logs yet' centered in terminal body ({no_logs:?})"
    );
    assert!(!has_label(&harness, "Clear"));
}

fn settle(harness: &mut Harness<'_, PhonoodleApp>) {
    harness.step();
    harness.step();
}

#[test]
fn interactive_buttons_and_discrete_wheel_zoom() {
    let mut harness = test_harness();
    {
        let app = harness.state_mut();
        let tab = &mut app.tabs[0];
        let p = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::AudioPlayer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-280.0, -90.0),
        );
        let out = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::SpeakerOutput,
                device_id: Some("test://sink".to_owned()),
                device_name: Some("Test Headphones".to_owned()),
                pid: None,
                process_name: None,
            },
            egui::pos2(140.0, -90.0),
        );
        let before = tab.project.clone();
        tab.project.add_connection(p, 0, out, 0).expect("p->out");
        tab.commit_edit("Connect Player -> Output", before);
    }
    settle(&mut harness);

    // 1. Titlebar '+' creates a second workflow tab, and clicking tab headers switches active_tab
    let plus_boxes: Vec<_> = harness.query_all_by_label("+").collect();
    assert_eq!(plus_boxes.len(), 2);
    // Titlebar '+' has smaller y (y < 60) than floating zoom '+' (bottom-right canvas)
    let titlebar_plus = plus_boxes
        .iter()
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("titlebar plus");
    titlebar_plus.click();
    settle(&mut harness);
    assert_eq!(harness.state().tabs.len(), 2);
    assert_eq!(harness.state().active_tab, 1);
    assert!(has_label(&harness, "Untitled Workflow 2"));

    let t0 = harness.get_by_label("Untitled Workflow*").rect();
    let t1 = harness.get_by_label("Untitled Workflow 2").rect();
    assert!(
        t1.min.x >= t0.max.x && t0.width() >= 140.0 && t1.width() >= 140.0,
        "expected non-overlapping atomic workflow tabs: t0={t0:?} t1={t1:?}"
    );

    harness.get_by_label("Untitled Workflow*").click();
    settle(&mut harness);
    assert_eq!(harness.state().active_tab, 0);

    // 2. Top-right canvas Start -> Stop -> Start icon button toggles engine state cleanly
    harness.get_by_label("Start Audio Engine").click();
    settle(&mut harness);
    assert!(harness.state().tabs[0].engine.is_running());
    assert!(has_label(&harness, "Stop Audio Engine"));

    harness.get_by_label("Stop Audio Engine").click();
    settle(&mut harness);
    assert!(!harness.state().tabs[0].engine.is_running());
    assert!(has_label(&harness, "Start Audio Engine"));

    // 3. Top-right canvas Refresh icon button updates catalogs cleanly without error
    harness.get_by_label("Refresh Devices & Processes (F5)").click();
    settle(&mut harness);

    // 4. Floating canvas zoom bar ('+', '−', '100%', 'Fit')
    assert!((harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-4);
    let canvas_plus = harness
        .query_all_by_label("+")
        .max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("canvas plus");
    canvas_plus.click();
    settle(&mut harness);
    assert!((harness.state().tabs[0].view.zoom - 1.15).abs() < 1e-3);

    harness.get_by_label("−").click();
    settle(&mut harness);
    assert!((harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-3);

    harness.get_by_label("−").click();
    settle(&mut harness);
    assert!((harness.state().tabs[0].view.zoom - (1.0 / 1.15)).abs() < 1e-3);

    harness.get_by_label("87%").click();
    settle(&mut harness);
    assert!((harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-4);

    // 5. Discrete MouseWheel event zooms by EXACTLY 1.15x per notch (no smooth-scroll overshoot)
    let canvas_center = egui::pos2(760.0, 260.0);
    {
        let input = harness.input_mut();
        input.events.push(egui::Event::PointerMoved(canvas_center));
        input.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 3.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
    }
    // Step multiple frames to confirm smooth_scroll doesn't accumulate extra zoom on subsequent frames
    harness.step();
    harness.step();
    harness.step();
    assert!(
        (harness.state().tabs[0].view.zoom - 1.15).abs() < 1e-3,
        "expected exact 1.15x zoom after 1 wheel notch, got {}",
        harness.state().tabs[0].view.zoom
    );

    {
        let input = harness.input_mut();
        input.events.push(egui::Event::PointerMoved(canvas_center));
        input.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -3.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(&mut harness);
    assert!(
        (harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-3,
        "expected exact 1.0x zoom after reversing 1 notch, got {}",
        harness.state().tabs[0].view.zoom
    );

    harness.get_by_label("Fit").click();
    settle(&mut harness);

    // Reset zoom to 100% via the current zoom percentage button
    let pct_lbl = format!("{}%", (harness.state().tabs[0].view.zoom * 100.0).round() as u32);
    harness.get_by_label(&pct_lbl).click();
    settle(&mut harness);
}

#[test]
fn interactive_node_controls_popup_and_docks() {
    let mut harness = test_harness();
    {
        let app = harness.state_mut();
        let tab = &mut app.tabs[0];
        let p = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::AudioPlayer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-280.0, -90.0),
        );
        let out = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::SpeakerOutput,
                device_id: Some("test://sink".to_owned()),
                device_name: Some("Test Headphones".to_owned()),
                pid: None,
                process_name: None,
            },
            egui::pos2(140.0, -90.0),
        );
        let before = tab.project.clone();
        tab.project.add_connection(p, 0, out, 0).expect("p->out");
        tab.commit_edit("Connect Player -> Output", before);
    }
    settle(&mut harness);

    // 6. Node interactive controls: Loop: Off -> Loop: On, Mute toggle, Undo/Redo via Edit menu
    harness.get_by_label("Loop: Off").click();
    settle(&mut harness);
    assert!(has_label(&harness, "Loop: On"));

    // Click Device ComboBox '<Unassigned>' / 'Test Headphones' and assert left-aligned popup opens
    let combo_lbl = if has_label(&harness, "[OFFLINE] Test Headphones") {
        "[OFFLINE] Test Headphones"
    } else if has_label(&harness, "Test Headphones") {
        "Test Headphones"
    } else {
        "<Unassigned>"
    };
    harness.query_all_by_label(combo_lbl).next().expect("device combo").click();
    settle(&mut harness);
    assert!(
        harness.query_all_by_label("<Unassigned>").count() >= 1,
        "expected ComboBox popup items to appear"
    );
    // Select '<Unassigned>' from open popup to confirm popup clicks assign device & close cleanly
    harness
        .query_all_by_label("<Unassigned>")
        .next()
        .expect("popup <Unassigned> item")
        .click();
    settle(&mut harness);
    assert!(
        harness.state().tabs[0]
            .project
            .nodes
            .values()
            .any(|n| n.device_id.is_empty()),
        "expected device_id reset after selecting <Unassigned> in popup"
    );
    harness
        .query_all_by_label("Mute")
        .max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("canvas node Mute checkbox")
        .click();
    settle(&mut harness);
    let muted_any = harness.state().tabs[0]
        .project
        .nodes
        .values()
        .any(|n| n.muted);
    assert!(muted_any);

    verify_edit_undo_and_file_import(&mut harness);

    // 7. Palette Devices & Apps filter popups + Terminal Active Connections Disconnect button
    harness.get_by_label("Devices").click();
    settle(&mut harness);
    assert!(harness.state().tabs[0].device_filter.is_none());
    harness.get_by_label("Filter Devices: All").click();
    settle(&mut harness);
    harness.get_by_label("Input Devices").click();
    settle(&mut harness);
    assert_eq!(
        harness.state().tabs[0].device_filter,
        Some(phonoodle::ui::state::DeviceFilter::Input)
    );

    harness.get_by_label("Apps").click();
    settle(&mut harness);
    assert!(!harness.state().tabs[0].apps_audio_only);
    harness.get_by_label("Filter Apps: All").click();
    settle(&mut harness);
    harness.get_by_label("Audio Processes Only").click();
    settle(&mut harness);
    assert!(harness.state().tabs[0].apps_audio_only);

    harness.get_by_label("Active Connections").click();
    settle(&mut harness);
    assert_eq!(harness.state().tabs[0].project.connections.len(), 1);
    harness.get_by_label("Disconnect").click();
    settle(&mut harness);
    assert_eq!(harness.state().tabs[0].project.connections.len(), 0);

    // 8. Close dirty tab via File -> Close Workflow Tab opens custom Unsaved Workflow Changes modal
    let file_menu_btn = harness
        .query_all_by_label("File")
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("File menu button");
    file_menu_btn.click();
    settle(&mut harness);
    harness.get_by_label("Close Workflow Tab").click();
    settle(&mut harness);
    assert!(has_label(&harness, "Unsaved Workflow Changes"));
    assert!(has_label(&harness, "Save"));
    assert!(has_label(&harness, "Don't Save"));
    assert!(has_label(&harness, "Cancel"));
    harness.get_by_label("Cancel").click();
    settle(&mut harness);
    assert!(!has_label(&harness, "Unsaved Workflow Changes"));
}

#[test]
fn parity_wire_replace_node_body_select_and_sequential_tabs() {
    let mut harness = test_harness();
    {
        let app = harness.state_mut();
        let tab = &mut app.tabs[0];
        let p = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::AudioPlayer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-280.0, -90.0),
        );
        let v = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::Volume,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-280.0, 90.0),
        );
        let out = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::SpeakerOutput,
                device_id: Some("test://sink".to_owned()),
                device_name: Some("Test Headphones".to_owned()),
                pid: None,
                process_name: None,
            },
            egui::pos2(140.0, 0.0),
        );
        assert!(tab.connect_or_replace_wire(p, 0, out, 0, None).is_ok());
        // Replacing occupied single-input port succeeds cleanly and creates an undo step
        assert!(tab.connect_or_replace_wire(v, 0, out, 0, None).is_ok());
        assert_eq!(tab.project.connections.len(), 1);
        assert_eq!(tab.project.connections[0].src_node, v);

        tab.undo_edit();
        assert_eq!(tab.project.connections.len(), 1);
        assert_eq!(tab.project.connections[0].src_node, p);

        // Selecting a VirtualOutput with empty device_id accounts for missing-driver banner height
        let vo_id = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::VirtualOutput,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(140.0, 160.0),
        );
        let (_, h_with_warn) = phonoodle::ui::state::estimate_node_size_with_devices(
            &tab.project.nodes[&vo_id],
            false,
            &[],
        );
        let (_, h_no_warn) = phonoodle::ui::state::estimate_node_size_with_devices(
            &tab.project.nodes[&out],
            false,
            &[],
        );
        assert!(h_with_warn > h_no_warn + 18.0);
    }
    settle(&mut harness);

    // Creating tabs yields unique sequential untitled names without duplicates
    let click_titlebar_plus = |h: &Harness<'_, PhonoodleApp>| {
        h.query_all_by_label("+")
            .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
            .expect("titlebar plus")
            .click();
    };
    click_titlebar_plus(&harness);
    settle(&mut harness);
    click_titlebar_plus(&harness);
    settle(&mut harness);
    let titles: Vec<String> = harness.state().tabs.iter().map(|t| t.title.clone()).collect();
    assert_eq!(titles, vec!["Untitled Workflow", "Untitled Workflow 2", "Untitled Workflow 3"]);

    // Confirm workflow tab stays vertically centered inside the 36px workflow tab bar
    let tabbar_rect = harness.state().last_tabbar_rect;
    let t0_rect = harness.get_by_label("Untitled Workflow*").rect();
    assert!(
        (t0_rect.center().y - tabbar_rect.center().y).abs() <= 1.5 && t0_rect.height() >= 34.0,
        "expected tab vertically centered in workflow tab bar ({tabbar_rect:?}): {t0_rect:?}"
    );
}

#[test]
fn truncated_buttons_and_dropdown_items_show_full_hover_tooltip() {
    use phonoodle::core::{DataFlow, DeviceInfo, DeviceRoleHint};

    let long_dev_name = "Line 1 (Virtual Audio Cable Extremely Long Endpoint Name For Hover Tooltip)";
    let full_combo_label = format!("[Virtual] {long_dev_name}");
    let full_audio_path = r"C:\Users\Jitroy\Music\VeryLongRecordingFilenameThatTruncatesOnNodeCard.mp3";

    let mut harness = test_harness();
    harness.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
    {
        let app = harness.state_mut();
        let tab = &mut app.tabs[0];
        tab.cached_devices = vec![DeviceInfo {
            id: "vac_long_1".to_owned(),
            name: long_dev_name.to_owned(),
            flow: DataFlow::Render,
            is_virtual: true,
            is_default: false,
            state: 1,
            sample_rate: 48_000,
            channels: 2,
            role_hint: DeviceRoleHint::Virtual,
        }];
        let vo_id = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::VirtualOutput,
                device_id: Some("vac_long_1".to_owned()),
                device_name: Some(long_dev_name.to_owned()),
                pid: None,
                process_name: None,
            },
            egui::pos2(220.0, -80.0),
        );
        if let Some(n) = tab.project.nodes.get_mut(&vo_id) {
            n.device_id = "vac_long_1".to_owned();
            n.device_name = long_dev_name.to_owned();
        }
        let ap_id = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::AudioPlayer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-120.0, -80.0),
        );
        if let Some(n) = tab.project.nodes.get_mut(&ap_id) {
            n.file_path = full_audio_path.to_owned();
        }
    }
    settle(&mut harness);

    // 1. Hover truncated combo box button -> full device name tooltip appears
    assert_eq!(count_label(&harness, &full_combo_label), 1);
    let combo_rect = harness.get_by_label(&full_combo_label).rect();
    harness.hover_at(combo_rect.center());
    settle(&mut harness);
    assert!(
        count_label(&harness, &full_combo_label) >= 2,
        "expected hover tooltip with full device name on truncated combo box"
    );

    // 2. Open combo dropdown and hover truncated list row -> full device name tooltip appears
    harness
        .query_all_by_label(&full_combo_label)
        .min_by(|a, b| a.rect().width().total_cmp(&b.rect().width()))
        .expect("combo trigger")
        .click();
    settle(&mut harness);
    let row_rect = harness
        .query_all_by_label(&full_combo_label)
        .filter(|n| (n.rect().min.y - combo_rect.min.y).abs() > 8.0)
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("dropdown row")
        .rect();
    harness.hover_at(row_rect.center());
    settle(&mut harness);
    assert!(
        count_label(&harness, &full_combo_label) >= 2,
        "expected hover tooltip on truncated dropdown item"
    );

    // Dismiss popup, then hover truncated Audio Player File box -> full file path tooltip appears
    harness.key_press(egui::Key::Escape);
    settle(&mut harness);
    let file_rect = harness
        .get_by_label("VeryLongRecordingFilenameThatTruncatesOnNodeCard.mp3")
        .rect();
    harness.hover_at(file_rect.center());
    settle(&mut harness);
    assert!(has_label(&harness, full_audio_path));
}

#[test]
fn node_card_edges_show_resize_cursors_and_resize_dimensions() {
    let mut harness = test_harness();
    let eq_id = {
        let tab = &mut harness.state_mut().tabs[0];
        tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::Equalizer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(0.0, -90.0),
        )
    };
    settle(&mut harness);

    let (rect_screen, init_w, init_h) = {
        let st = harness.state();
        let canvas_rect = egui::Rect::from_min_max(
            egui::pos2(st.last_palette_rect.max.x, st.last_tabbar_rect.max.y),
            egui::pos2(1380.0, st.last_statusbar_rect.min.y),
        );
        let tab = &st.tabs[0];
        let node = &tab.project.nodes[&eq_id];
        let sz = phonoodle::ui::state::estimate_node_size_with_devices(
            node,
            false,
            &tab.cached_devices,
        );
        let top_left =
            phonoodle::ui::canvas::world_to_screen(canvas_rect, &tab.view, egui::pos2(node.x, node.y));
        (
            egui::Rect::from_min_size(top_left, egui::vec2(sz.0, sz.1) * tab.view.zoom),
            sz.0,
            sz.1,
        )
    };

    // Hovering Top / Bottom edge middles -> ResizeVertical
    harness.hover_at(egui::pos2(rect_screen.center().x, rect_screen.top()));
    settle(&mut harness);
    assert_eq!(harness.state().last_cursor_icon, egui::CursorIcon::ResizeVertical);

    harness.hover_at(egui::pos2(rect_screen.center().x, rect_screen.bottom()));
    settle(&mut harness);
    assert_eq!(harness.state().last_cursor_icon, egui::CursorIcon::ResizeVertical);

    // Hovering Left / Right edge middles -> ResizeHorizontal
    harness.hover_at(egui::pos2(rect_screen.left(), rect_screen.center().y));
    settle(&mut harness);
    assert_eq!(harness.state().last_cursor_icon, egui::CursorIcon::ResizeHorizontal);

    harness.hover_at(egui::pos2(rect_screen.right(), rect_screen.center().y));
    settle(&mut harness);
    assert_eq!(harness.state().last_cursor_icon, egui::CursorIcon::ResizeHorizontal);

    // Drag Right edge +40px -> width increases
    let right_mid = egui::pos2(rect_screen.right(), rect_screen.center().y);
    let right_end = right_mid + egui::vec2(40.0, 0.0);
    harness.hover_at(right_mid);
    harness.step();
    harness.drag_at(right_mid);
    harness.step();
    harness.hover_at(right_end);
    harness.step();
    harness.drop_at(right_end);
    settle(&mut harness);
    let new_w = harness.state().tabs[0].project.nodes[&eq_id].width.unwrap_or(0.0);
    assert!(new_w > init_w + 30.0, "expected width > {}, got {new_w}", init_w + 30.0);

    // Drag Bottom edge +30px -> height increases
    let bottom_mid = egui::pos2(rect_screen.center().x, rect_screen.bottom());
    let bottom_end = bottom_mid + egui::vec2(0.0, 30.0);
    harness.hover_at(bottom_mid);
    harness.step();
    harness.drag_at(bottom_mid);
    harness.step();
    harness.hover_at(bottom_end);
    harness.step();
    harness.drop_at(bottom_end);
    settle(&mut harness);
    let new_h = harness.state().tabs[0].project.nodes[&eq_id].height.unwrap_or(0.0);
    assert!(new_h > init_h + 20.0, "expected height > {}, got {new_h}", init_h + 20.0);
}

#[test]
fn canvas_minimap_renders_collapses_and_navigates() {
    let mut harness = test_harness();
    let far_id = {
        let tab = &mut harness.state_mut().tabs[0];
        let a = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::AudioPlayer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-200.0, -80.0),
        );
        let b = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::SpeakerOutput,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(2400.0, 1200.0),
        );
        let _ = tab.project.add_connection(a, 0, b, 0);
        tab.selected_nodes.insert(a);
        b
    };
    settle(&mut harness);

    let st = harness.state();
    let mm_rect = st.last_minimap_rect;
    let pal_rect = st.last_palette_rect;
    let term_rect = st.last_terminal_rect;
    let zoom_fit = harness.get_by_label("Fit").rect();
    assert!(
        mm_rect.min.x >= pal_rect.max.x && mm_rect.max.y <= term_rect.min.y + 1.0,
        "expected Minimap inside canvas bottom-left ({mm_rect:?}, palette={pal_rect:?}, term={term_rect:?})"
    );
    assert!(
        mm_rect.max.x < zoom_fit.min.x,
        "expected Minimap ({mm_rect:?}) not to overlap floating zoom bar ({zoom_fit:?})"
    );
    assert!(has_label(&harness, "Minimap"));
    assert!(has_label(&harness, "Canvas Minimap Viewport"));

    // Clicking inside the lower-right region of the minimap jumps toward the far node
    let vp_rect = harness.get_by_label("Canvas Minimap Viewport").rect();
    let before_center = harness.state().tabs[0].view.center;
    let target_pt = egui::pos2(vp_rect.right() - 14.0, vp_rect.bottom() - 14.0);
    harness.hover_at(target_pt);
    harness.step();
    harness.drag_at(target_pt);
    harness.step();
    let mid_drag = harness.state().tabs[0].view.center;
    harness.hover_at(vp_rect.right_bottom() - egui::vec2(8.0, 8.0));
    harness.step();
    harness.drop_at(vp_rect.right_bottom() - egui::vec2(8.0, 8.0));
    settle(&mut harness);
    let after_center = harness.state().tabs[0].view.center;
    assert!(
        after_center.x > before_center.x + 400.0 && after_center.y > before_center.y + 200.0,
        "expected minimap click/drag to jump toward far node {far_id} ({before_center:?} -> {mid_drag:?} -> {after_center:?})"
    );

    // Collapsing switches to compact corner bar and expanding restores viewport map
    let expanded_h = harness.state().last_minimap_rect.height();
    harness.get_by_label("Collapse Minimap").click();
    settle(&mut harness);
    assert!(harness.state().ui_state.minimap_collapsed);
    assert!(!has_label(&harness, "Canvas Minimap Viewport"));
    assert!(has_label(&harness, "Expand Minimap"));
    let collapsed_mm_rect = harness.state().last_minimap_rect;
    assert!(collapsed_mm_rect.height() < expanded_h * 0.5);
    let minimap_lbl_rect = harness.get_by_label("Minimap").rect();
    let expand_btn_rect = harness.get_by_label("Expand Minimap").rect();
    assert!(
        (minimap_lbl_rect.center().y - expand_btn_rect.center().y).abs() <= 1.5,
        "expected collapsed Minimap label ({:.1}) and arrow button ({:.1}) vertically centered",
        minimap_lbl_rect.center().y,
        expand_btn_rect.center().y
    );
    assert!(
        (collapsed_mm_rect.max.x - expand_btn_rect.max.x) <= 12.0,
        "expected arrow button ({expand_btn_rect:?}) aligned near right edge of collapsed Minimap ({collapsed_mm_rect:?})"
    );

    harness.get_by_label("Expand Minimap").click();
    settle(&mut harness);
    assert!(!harness.state().ui_state.minimap_collapsed);
    assert!(has_label(&harness, "Canvas Minimap Viewport"));
    for lbl in ["Minimap Zoom In", "Minimap Zoom Out", "Minimap Center Origin"] {
        assert!(has_label(&harness, lbl), "missing minimap side button: {lbl}");
    }
    assert!(!has_label(&harness, "Minimap Fit"));
    let mm_collapse = harness.get_by_label("Collapse Minimap").rect();
    let mm_zin = harness.get_by_label("Minimap Zoom In").rect();
    let mm_zout = harness.get_by_label("Minimap Zoom Out").rect();
    let mm_origin = harness.get_by_label("Minimap Center Origin").rect();
    assert!(
        (mm_zin.width() - 26.0).abs() <= 0.5 && (mm_zin.height() - 26.0).abs() <= 0.5,
        "expected square 26x26 minimap side button, got {mm_zin:?}"
    );
    assert!(
        (mm_collapse.center().x - mm_zin.center().x).abs() <= 1.0
            && (mm_zin.center().x - mm_zout.center().x).abs() <= 0.5
            && (mm_zout.center().x - mm_origin.center().x).abs() <= 0.5,
        "expected Collapse ({:?}), +, −, Center Origin aligned vertically: {mm_zin:?}, {mm_zout:?}, {mm_origin:?}",
        mm_collapse.center()
    );
    let zoom_before_mm = harness.state().tabs[0].view.zoom;
    harness.get_by_label("Minimap Zoom In").click();
    settle(&mut harness);
    assert!(harness.state().tabs[0].view.zoom > zoom_before_mm);
    assert_ne!(harness.state().tabs[0].view.center, egui::Vec2::ZERO);
    harness.get_by_label("Minimap Center Origin").click();
    settle(&mut harness);
    assert_eq!(harness.state().tabs[0].view.center, egui::Vec2::ZERO);
}

#[test]
fn bottom_right_hand_mode_and_fit_icon_bar() {
    let mut harness = test_harness();
    harness.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
    let node_id = harness.state_mut().tabs[0].add_node_at(
        PaletteDragPayload {
            node_type: NodeType::Volume,
            device_id: None,
            device_name: None,
            pid: None,
            process_name: None,
        },
        egui::pos2(0.0, 0.0),
    );
    settle(&mut harness);

    let hand_rect = harness.get_by_label("Canvas Pointer Mode").rect();
    let menu_rect = harness.get_by_label("Canvas Mode Menu").rect();
    let fit_rect = harness.get_by_label("Fit").rect();
    assert!(
        hand_rect.max.x < menu_rect.max.x && menu_rect.max.x < fit_rect.min.x,
        "expected Hand tool selector ({hand_rect:?}, {menu_rect:?}) left of Fit ({fit_rect:?})"
    );

    harness.hover_at(fit_rect.center());
    for _ in 0..4 {
        harness.step();
    }
    assert!(
        count_label(&harness, "Fit") >= 2,
        "expected hover tooltip 'Fit' on Fit icon button"
    );
    harness.hover_at(egui::pos2(500.0, 400.0));
    harness.step();

    // Default mode is Select (false); menu shows Select (V) and Hand (H)
    assert!(!harness.state().ui_state.canvas_hand_mode);
    harness.get_by_label("Canvas Mode Menu").click();
    settle(&mut harness);
    assert!(has_label(&harness, "Select") && has_label(&harness, "Hand"));
    harness.get_by_label("Hand").click();
    settle(&mut harness);
    assert!(harness.state().ui_state.canvas_hand_mode);

    // In Hand mode, clicking or dragging directly over a node MUST NOT select or move the node
    harness.state_mut().tabs[0].selected_nodes.clear();
    settle(&mut harness);
    let (node_screen_center, node_world_before, cam_before) = {
        let st = harness.state();
        let canvas_rect = egui::Rect::from_min_max(
            egui::pos2(st.last_palette_rect.max.x, st.last_tabbar_rect.max.y),
            egui::pos2(1380.0, st.last_statusbar_rect.min.y),
        );
        let tab = &st.tabs[0];
        let n = &tab.project.nodes[&node_id];
        let sz = phonoodle::ui::state::estimate_node_size_with_devices(
            n,
            false,
            &tab.cached_devices,
        );
        let c = phonoodle::ui::canvas::world_to_screen(
            canvas_rect,
            &tab.view,
            egui::pos2(n.x + sz.0 * 0.5, n.y + 12.0),
        );
        (c, (n.x, n.y), tab.view.center)
    };
    harness.hover_at(node_screen_center);
    harness.step();
    harness.drag_at(node_screen_center);
    harness.step();
    harness.hover_at(node_screen_center + egui::vec2(50.0, 20.0));
    harness.step();
    harness.drop_at(node_screen_center + egui::vec2(50.0, 20.0));
    settle(&mut harness);
    assert!(
        harness.state().tabs[0].selected_nodes.is_empty(),
        "expected node NOT to be selected while Hand mode is active"
    );
    let n_after = &harness.state().tabs[0].project.nodes[&node_id];
    assert_eq!((n_after.x, n_after.y), node_world_before);
    assert_ne!(harness.state().tabs[0].view.center, cam_before);

    // Hovering empty canvas or node in Hand mode applies the custom Hand bitmap cursor
    harness.hover_at(egui::pos2(600.0, 300.0));
    settle(&mut harness);
    assert_eq!(harness.state().last_cursor_icon, egui::CursorIcon::Grab);
    assert!(
        harness.output().platform_output.cursor_image.is_some(),
        "expected Hand custom bitmap cursor image on Windows when Hand mode is active"
    );

    // Shortcuts V (Select) and H (Hand) toggle mode cleanly (and clear hand cursor in Select)
    harness.key_press(egui::Key::V);
    settle(&mut harness);
    assert!(!harness.state().ui_state.canvas_hand_mode);
    assert!(
        harness.output().platform_output.cursor_image.is_none(),
        "expected custom Hand bitmap cursor cleared after switching to Select mode"
    );
    harness.key_press(egui::Key::H);
    settle(&mut harness);
    assert!(harness.state().ui_state.canvas_hand_mode);
}

fn verify_edit_undo_and_file_import(harness: &mut Harness<'_, PhonoodleApp>) {
    harness.get_by_label("Edit").click();
    settle(harness);
    assert!(
        !has_label(harness, "Group Selected Nodes"),
        "Group Selected Nodes should be removed from Edit menu"
    );
    assert!(!has_label(harness, "Undo Toggle Mute"));
    assert!(!has_label(harness, "Undo Mute"));
    assert!(has_label(harness, "Redo"));
    harness.get_by_label("Undo").click();
    settle(harness);
    assert!(harness.state().tabs[0].project.nodes.values().all(|n| !n.muted));

    let file_menu_btn = harness
        .query_all_by_label("File")
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("File menu button");
    file_menu_btn.click();
    settle(harness);
    assert!(has_label(harness, "New Workflow"));
    assert!(has_label(harness, "Import Workflow"));
    assert!(!has_label(harness, "Open Workflow..."));
    assert!(has_label(harness, "Save Workflow"));
    assert!(has_label(harness, "Close Workflow Tab"));
    assert!(!has_label(harness, "Exit"));
    assert!(!has_label(harness, "Stop audio playback"));
    let file_menu_btn = harness
        .query_all_by_label("File")
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("File menu button");
    file_menu_btn.click();
    settle(harness);
}

#[test]
fn node_right_click_context_menu_rename_copy_delete() {
    let mut harness = test_harness();
    let nid = harness.state_mut().tabs[0].add_node_at(
        PaletteDragPayload {
            node_type: NodeType::Volume,
            device_id: None,
            device_name: None,
            pid: None,
            process_name: None,
        },
        egui::pos2(0.0, 0.0),
    );
    settle(&mut harness);

    let (hdr_center, card_body_pt) = {
        let st = harness.state();
        let canvas_rect = egui::Rect::from_min_max(
            egui::pos2(st.last_palette_rect.max.x, st.last_tabbar_rect.max.y),
            egui::pos2(1380.0, st.last_statusbar_rect.min.y),
        );
        let tab = &st.tabs[0];
        let n = &tab.project.nodes[&nid];
        let sz = phonoodle::ui::state::estimate_node_size_with_devices(
            n,
            false,
            &tab.cached_devices,
        );
        let hdr = phonoodle::ui::canvas::world_to_screen(
            canvas_rect,
            &tab.view,
            egui::pos2(n.x + sz.0 * 0.5, n.y + 12.0),
        );
        let body = phonoodle::ui::canvas::world_to_screen(
            canvas_rect,
            &tab.view,
            egui::pos2(n.x + sz.0 * 0.5, n.y + sz.1 - 8.0),
        );
        (hdr, body)
    };

    let secondary_click_at = |h: &mut Harness<'_, PhonoodleApp>, pos: egui::Pos2| {
        h.hover_at(pos);
        h.step();
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        settle(h);
    };

    secondary_click_at(&mut harness, hdr_center);
    for lbl in ["Rename", "Copy", "Paste", "Resize to Fit", "Delete"] {
        assert!(has_label(&harness, lbl), "missing node context menu option: {lbl}");
    }

    // Rename node inline via context menu
    harness.get_by_label("Rename").click();
    settle(&mut harness);
    assert!(
        harness
            .state()
            .tabs[0]
            .renaming_node
            .as_ref()
            .is_some_and(|r| r.node_id == nid),
        "expected inline node rename edit to be open"
    );
    harness.input_mut().events.push(egui::Event::Text("Master Bus".to_owned()));
    harness.step();
    harness.key_press(egui::Key::Enter);
    settle(&mut harness);
    assert_eq!(
        harness.state().tabs[0].project.nodes[&nid].display_title(),
        "Master Bus"
    );

    // Copy via right-click on card body
    secondary_click_at(&mut harness, card_body_pt);
    harness.get_by_label("Copy").click();
    settle(&mut harness);
    assert!(harness.state().clipboard.is_some());

    // Delete via right-click context menu
    secondary_click_at(&mut harness, hdr_center);
    harness.get_by_label("Delete").click();
    settle(&mut harness);
    assert!(
        harness.state().tabs[0].project.nodes.is_empty(),
        "expected node deleted from right-click menu"
    );
}

#[test]
fn wire_drop_to_empty_canvas_opens_comfy_node_picker() {
    let mut harness = test_harness();
    let player_id = harness.state_mut().tabs[0].add_node_at(
        PaletteDragPayload {
            node_type: NodeType::AudioPlayer,
            device_id: None,
            device_name: None,
            pid: None,
            process_name: None,
        },
        egui::pos2(-220.0, 0.0),
    );
    settle(&mut harness);

    let (out_port_screen, empty_drop_screen) = {
        let st = harness.state();
        let canvas_rect = egui::Rect::from_min_max(
            egui::pos2(st.last_palette_rect.max.x, st.last_tabbar_rect.max.y),
            egui::pos2(1380.0, st.last_statusbar_rect.min.y),
        );
        let tab = &st.tabs[0];
        let n = &tab.project.nodes[&player_id];
        let sz = phonoodle::ui::state::estimate_node_size_with_devices(
            n,
            false,
            &tab.cached_devices,
        );
        let out_port = phonoodle::ui::canvas::world_to_screen(
            canvas_rect,
            &tab.view,
            egui::pos2(n.x + sz.0, n.y + 32.0 + 13.0),
        );
        let empty = phonoodle::ui::canvas::world_to_screen(canvas_rect, &tab.view, egui::pos2(80.0, 20.0));
        (out_port, empty)
    };

    harness.hover_at(out_port_screen);
    harness.step();
    harness.drag_at(out_port_screen);
    harness.step();
    harness.hover_at(empty_drop_screen);
    harness.step();
    harness.drop_at(empty_drop_screen);
    settle(&mut harness);

    assert!(
        harness.state().tabs[0].wire_drop_picker.is_some(),
        "expected ComfyUI-style quick-add picker to open on wire drop to empty canvas"
    );
    assert!(!has_label(&harness, "Input: Audio"));
    assert!(!has_label(&harness, "Output: Audio"));
    assert!(!has_label(&harness, "Most relevant"));
    assert!(has_label(&harness, "All"));
    assert!(has_label(&harness, "Processing"));
    assert!(has_label(&harness, "Output Nodes"));
    assert!(has_label(&harness, "Close node picker"));

    // Picker dialog is draggable via empty sidebar background area and wire endpoint moves with it
    let (pos_before, wire_before) = {
        let p = harness
            .state()
            .tabs[0]
            .wire_drop_picker
            .as_ref()
            .expect("picker open");
        (p.dialog_pos.expect("picker dialog_pos"), p.screen_pos)
    };
    let out_nodes_rect = harness
        .query_all_by_label("Output Nodes")
        .max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("Output Nodes sidebar item")
        .rect();
    assert!(
        out_nodes_rect.width() <= 115.0,
        "expected narrowed picker sidebar width, got {}",
        out_nodes_rect.width()
    );
    let drag_start = egui::pos2(out_nodes_rect.center().x, out_nodes_rect.max.y + 40.0);
    let drag_end = drag_start + egui::vec2(-60.0, 40.0);
    harness.hover_at(drag_start);
    harness.step();
    harness.drag_at(drag_start);
    harness.step();
    harness.hover_at(drag_end);
    harness.step();
    harness.drop_at(drag_end);
    settle(&mut harness);
    let (pos_after, wire_after) = {
        let p = harness
            .state()
            .tabs[0]
            .wire_drop_picker
            .as_ref()
            .expect("picker open after drag");
        (p.dialog_pos.expect("picker dialog_pos after drag"), p.screen_pos)
    };
    assert_ne!(pos_before, pos_after, "expected wire picker box to be draggable");
    assert_eq!(
        wire_after - wire_before,
        pos_after - pos_before,
        "expected wire preview endpoint to move with picker dialog"
    );

    // Clicking empty canvas outside the picker must NOT dismiss it
    let outside_pt = egui::pos2(harness.state().last_palette_rect.max.x + 25.0, 120.0);
    harness.hover_at(outside_pt);
    harness.step();
    harness.drag_at(outside_pt);
    harness.step();
    harness.drop_at(outside_pt);
    settle(&mut harness);
    assert!(
        harness.state().tabs[0].wire_drop_picker.is_some(),
        "expected clicking empty canvas NOT to dismiss node picker"
    );

    // Floating hover scrollbar must keep row widths identical across scrollable ('All') vs short ('Output Nodes') categories
    let palette_max_x = harness.state().last_palette_rect.max.x;
    let w_all = harness
        .query_all_by_label("Physical Device Output")
        .find(|n| n.rect().min.x > palette_max_x)
        .expect("Physical Device Output row in All")
        .rect()
        .width();
    harness.get_by_label("Output Nodes").click();
    settle(&mut harness);
    let w_output = harness
        .query_all_by_label("Physical Device Output")
        .find(|n| n.rect().min.x > palette_max_x)
        .expect("Physical Device Output row in Output Nodes")
        .rect()
        .width();
    assert!(
        (w_all - w_output).abs() <= 0.5,
        "expected constant picker row width across categories (All={w_all:.1}, Output Nodes={w_output:.1})"
    );
    harness.get_by_label("All").click();
    settle(&mut harness);

    // Focus search box inside moved dialog, filter down to Equalizer, then click it
    let search_pt = pos_after + egui::vec2(80.0, 24.0);
    harness.hover_at(search_pt);
    harness.step();
    harness.drag_at(search_pt);
    harness.step();
    harness.drop_at(search_pt);
    settle(&mut harness);
    harness.input_mut().events.push(egui::Event::Text("eq".to_owned()));
    settle(&mut harness);
    let palette_max_x = harness.state().last_palette_rect.max.x;
    assert!(
        harness
            .query_all_by_label("Volume Control")
            .all(|n| n.rect().min.x <= palette_max_x),
        "expected Volume Control filtered out of wire picker when searching 'eq'"
    );
    harness
        .query_all_by_label("Equalizer")
        .find(|n| n.rect().min.x > palette_max_x)
        .expect("Equalizer row inside wire drop picker")
        .click();
    settle(&mut harness);

    let tab = &harness.state().tabs[0];
    assert!(
        tab.wire_drop_picker.is_none(),
        "expected wire picker to close after choosing node"
    );
    assert_eq!(tab.project.nodes.len(), 2);
    assert_eq!(tab.project.connections.len(), 1);
    let conn = &tab.project.connections[0];
    assert_eq!(conn.src_node, player_id);
    assert_eq!(
        tab.project.nodes[&conn.dst_node].node_type,
        NodeType::Equalizer
    );
}

#[test]
fn ctrl_zoom_updates_cache_state_and_hand_cursor_is_20px() {
    let mut harness = test_harness();
    let nid = harness.state_mut().tabs[0].add_node_at(
        PaletteDragPayload {
            node_type: NodeType::Volume,
            device_id: None,
            device_name: None,
            pid: None,
            process_name: None,
        },
        egui::pos2(0.0, 0.0),
    );
    harness.state_mut().tabs[0].selected_nodes.clear();
    settle(&mut harness);

    // Clicking a body control ("Mute" checkbox) inside the node MUST select the node,
    // and Ctrl+C (Event::Copy) / Ctrl+V (Event::Paste) must still work even while focused!
    let palette_max_x = harness.state().last_palette_rect.max.x;
    harness
        .query_all_by_label("Mute")
        .find(|n| n.rect().min.x > palette_max_x)
        .expect("Mute checkbox inside node")
        .click();
    settle(&mut harness);
    assert!(
        harness.state().tabs[0].selected_nodes.contains(&nid),
        "expected clicking node body widget to select node"
    );
    harness.input_mut().events.push(egui::Event::Copy);
    settle(&mut harness);
    assert!(
        harness.state().clipboard.is_some(),
        "expected Ctrl+C / Event::Copy to copy selected node even after widget click"
    );
    harness
        .input_mut()
        .events
        .push(egui::Event::PasteImage(std::sync::Arc::new(
            egui::ColorImage::filled([2, 2], egui::Color32::BLACK),
        )));
    settle(&mut harness);
    assert_eq!(harness.state().tabs[0].project.nodes.len(), 2);

    // Ctrl+= / Ctrl+Shift+= / Ctrl+- scale only the App UI & cache, leaving canvas zoom at 100%
    let ui_zoom_before = harness.state().ui_state.ui_zoom_factor;
    let ctrl_cmd = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
    harness.key_press_modifiers(ctrl_cmd, egui::Key::Equals);
    settle(&mut harness);
    assert!(
        (harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-4,
        "expected canvas zoom to remain unchanged at 1.0 on Ctrl+="
    );
    let ui_zoom_after_eq = harness.state().ui_state.ui_zoom_factor;
    assert!(
        ui_zoom_after_eq > ui_zoom_before,
        "expected Ctrl+= to scale App UI ({ui_zoom_before} -> {ui_zoom_after_eq})"
    );
    harness.key_press_modifiers(ctrl_cmd, egui::Key::Minus);
    settle(&mut harness);
    assert!(
        (harness.state().tabs[0].view.zoom - 1.0).abs() < 1e-4,
        "expected canvas zoom to remain unchanged at 1.0 on Ctrl+-"
    );
    assert!(
        harness.state().ui_state.ui_zoom_factor < ui_zoom_after_eq,
        "expected Ctrl+- to shrink App UI"
    );

    // Delete works even after clicking a widget inside the node
    harness.key_press(egui::Key::Delete);
    settle(&mut harness);
    assert_eq!(harness.state().tabs[0].project.nodes.len(), 1);

    // Activate Hand mode and confirm cursor size is 20x20
    harness.key_press(egui::Key::H);
    settle(&mut harness);
    harness.hover_at(egui::pos2(600.0, 300.0));
    settle(&mut harness);
    let img = harness
        .output()
        .platform_output
        .cursor_image
        .as_ref()
        .expect("hand cursor image");
    assert_eq!(img.size, [20, 20]);
}

fn click_activity_item(harness: &mut Harness<'_, PhonoodleApp>, label: &str) {
    harness
        .query_all_by_label(label)
        .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .unwrap_or_else(|| panic!("activity bar item: {label}"))
        .click();
    settle(harness);
}

#[test]
fn close_all_tabs_opens_empty_workspace_with_templates() {
    let mut harness = test_harness();
    settle(&mut harness);
    assert_eq!(harness.state().tabs.len(), 1);

    // Closing the last clean tab removes all tabs and shows the Empty Workspace launcher
    harness.get_by_label("Close Untitled Workflow").click();
    settle(&mut harness);
    assert!(
        harness.state().tabs.is_empty(),
        "expected closing last tab to leave 0 tabs open"
    );

    // Top action pills and stray '+' in workflow tab bar are removed when no tabs exist
    assert!(!has_label(&harness, "Refresh Devices"));
    assert_eq!(
        count_label(&harness, "+"),
        0,
        "expected no stray '+' button in tab bar when 0 tabs are open"
    );

    // "Start from scratch" shows both "Empty workflow" and "Import workflow"
    for lbl in [
        "Start from scratch",
        "Empty workflow",
        "Import workflow",
        "Starter templates",
        "App Audio to Virtual Cable",
        "Desktop Audio Splitter",
        "No workflow open  •  Ready",
    ] {
        assert!(has_label(&harness, lbl), "missing empty workspace label: {lbl}");
    }

    // Expanding Terminal renders it as a top z-index overlay: empty launcher does not shift or squish
    assert!(harness.state().ui_state.terminal_visible);
    let term_rect = harness.state().last_terminal_rect;
    assert!(term_rect.height() >= 120.0);
    let scratch_y_open = harness.get_by_label("Start from scratch").rect().min.y;
    let last_tpl_y_open = harness.get_by_label("Audio Player & WAV Recorder").rect().min.y;
    harness.get_by_label("Close Terminal").click();
    settle(&mut harness);
    assert!(!harness.state().ui_state.terminal_visible);
    assert!(
        (harness.get_by_label("Start from scratch").rect().min.y - scratch_y_open).abs() <= 0.5
            && (harness.get_by_label("Audio Player & WAV Recorder").rect().min.y
                - last_tpl_y_open)
                .abs()
                <= 0.5,
        "expected empty workspace launcher layout to stay stationary beneath overlay terminal"
    );

    // Activity Bar "Workflows" and "Templates" open separate dedicated sidebar panels
    click_activity_item(&mut harness, "Workflows");
    assert_eq!(harness.state().ui_state.palette_tab, 3);
    assert!(!has_label(&harness, "Filter Workflows: All"));
    assert!(!has_label(&harness, "OPEN WORKFLOWS"));
    assert!(has_label(&harness, "No saved workflows yet"));

    click_activity_item(&mut harness, "Templates");
    assert_eq!(harness.state().ui_state.palette_tab, 4);
    assert!(!has_label(&harness, "STARTER TEMPLATES"));
    assert!(
        harness
            .query_all_by_label("App Audio to Virtual Cable")
            .count()
            == 2
    );

    // Clicking "Empty workflow" creates a fresh blank workflow tab with centered canvas hint
    harness.get_by_label("Empty workflow").click();
    settle(&mut harness);
    assert_eq!(harness.state().tabs.len(), 1);
    assert_eq!(harness.state().tabs[0].title, "Untitled Workflow");
    assert!(has_label(&harness, "Add nodes to start"));
    verify_terminal_overlay_keeps_canvas_stationary(&mut harness);

    // Switching to "Workflows" omits open tabs and centers the empty message inside the palette
    click_activity_item(&mut harness, "Workflows");
    assert_eq!(harness.state().ui_state.palette_tab, 3);
    assert!(!has_label(&harness, "OPEN WORKFLOWS"));
    let pal_rect = harness.state().last_palette_rect;
    let empty_wf = harness.get_by_label("No saved workflows yet").rect();
    assert!(
        (empty_wf.center().x - pal_rect.center().x).abs() <= 16.0
            && empty_wf.center().y > pal_rect.min.y + 120.0,
        "expected 'No saved workflows yet' centered in palette ({empty_wf:?} inside {pal_rect:?})"
    );

    // Closing via Ctrl+W returns to Empty Workspace launcher; typing opens floating search dropdown
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::W);
    settle(&mut harness);
    assert!(harness.state().tabs.is_empty());

    verify_empty_search_dropdown(&mut harness);
}

fn verify_terminal_overlay_keeps_canvas_stationary(harness: &mut Harness<'_, PhonoodleApp>) {
    let hint_y_closed = harness.get_by_label("Add nodes to start").rect().center().y;
    let mm_bottom_closed = harness.state().last_minimap_rect.max.y;
    let fit_bottom_closed = harness.get_by_label("Fit").rect().max.y;

    click_activity_item(harness, "Terminal");
    assert!(harness.state().ui_state.terminal_visible);
    let term_top = harness.state().last_terminal_rect.min.y;
    let hint_y_open = harness.get_by_label("Add nodes to start").rect().center().y;
    assert!(
        (hint_y_open - hint_y_closed).abs() <= 0.5,
        "expected 'Add nodes to start' to stay centered without shifting when Terminal opens ({hint_y_closed:.1} -> {hint_y_open:.1})"
    );
    assert!(
        harness.state().last_minimap_rect.max.y <= term_top + 1.0
            && harness.state().last_minimap_rect.max.y < mm_bottom_closed - 80.0,
        "expected Minimap to shift above Terminal ({mm_bottom_closed:.1} -> {:.1}, term_top={term_top:.1})",
        harness.state().last_minimap_rect.max.y
    );
    assert!(
        harness.get_by_label("Fit").rect().max.y <= term_top + 1.0
            && harness.get_by_label("Fit").rect().max.y < fit_bottom_closed - 80.0,
        "expected bottom-right zoom/fit bar to shift above Terminal ({fit_bottom_closed:.1} -> {:.1}, term_top={term_top:.1})",
        harness.get_by_label("Fit").rect().max.y
    );

    // Canvas nodes stay stationary when Terminal closes/opens
    harness.state_mut().tabs[0].add_node_at(
        PaletteDragPayload {
            node_type: NodeType::Volume,
            device_id: None,
            device_name: None,
            pid: None,
            process_name: None,
        },
        egui::pos2(-80.0, -40.0),
    );
    settle(harness);
    let node_y_open = harness
        .query_all_by_label("#1 Volume Control")
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("canvas node header")
        .rect()
        .min
        .y;
    click_activity_item(harness, "Terminal");
    assert!(!harness.state().ui_state.terminal_visible);
    let node_y_closed = harness.get_by_label("#1 Volume Control").rect().min.y;
    assert!(
        (node_y_closed - node_y_open).abs() <= 0.5,
        "expected canvas nodes not to shift when Terminal closes/opens ({node_y_open:.1} -> {node_y_closed:.1})"
    );
    harness.state_mut().tabs[0].project = phonoodle::core::ProjectModel::default();
    harness.state_mut().tabs[0].dirty = false;
    settle(harness);
}

fn verify_empty_search_dropdown(harness: &mut Harness<'_, PhonoodleApp>) {
    assert!(!has_label(harness, "Clear Template Search"));
    let scratch_hdr = harness.get_by_label("Start from scratch").rect();
    let search_pt = egui::pos2(scratch_hdr.left() + 80.0, scratch_hdr.min.y - 38.0);
    harness.hover_at(search_pt);
    harness.drag_at(search_pt);
    harness.drop_at(search_pt);
    settle(harness);
    harness.input_mut().events.push(egui::Event::Text("splitter".to_owned()));
    settle(harness);
    assert!(has_label(harness, "Clear Template Search"));
    harness.key_press(egui::Key::Enter);
    settle(harness);
    assert_eq!(harness.state().tabs.len(), 1);
    assert_eq!(harness.state().tabs[0].title, "Desktop Audio Splitter");
    assert_eq!(harness.state().tabs[0].project.nodes.len(), 4);
    assert_eq!(harness.state().tabs[0].project.connections.len(), 3);
    assert!(!has_label(harness, "Add nodes to start"));
}

#[test]
fn zoomed_out_nodes_keep_controls_visible_without_clipping() {
    let mut harness = test_harness();
    {
        let tab = &mut harness.state_mut().tabs[0];
        let _eq = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::Equalizer,
                device_id: None,
                device_name: None,
                pid: None,
                process_name: None,
            },
            egui::pos2(-240.0, -90.0),
        );
        let _vo = tab.add_node_at(
            PaletteDragPayload {
                node_type: NodeType::VirtualOutput,
                device_id: Some("vac_1".to_owned()),
                device_name: Some("Line 1 (Virtual Audio Cable)".to_owned()),
                pid: None,
                process_name: None,
            },
            egui::pos2(80.0, -60.0),
        );
        tab.view.zoom = 0.45;
        tab.view.center = egui::Vec2::ZERO;
    }
    settle(&mut harness);

    let eq_id = harness.state().tabs[0]
        .project
        .nodes
        .values()
        .find(|n| n.node_type == NodeType::Equalizer)
        .expect("eq node")
        .id;
    let vo_id = harness.state().tabs[0]
        .project
        .nodes
        .values()
        .find(|n| n.node_type == NodeType::VirtualOutput)
        .expect("vo node")
        .id;

    let canvas_rect = {
        let st = harness.state();
        egui::Rect::from_min_max(
            egui::pos2(st.last_palette_rect.max.x, st.last_tabbar_rect.max.y),
            egui::pos2(1380.0, st.last_statusbar_rect.min.y),
        )
    };
    let eq_rect = {
        let tab = &harness.state().tabs[0];
        let n = &tab.project.nodes[&eq_id];
        let sz = phonoodle::ui::state::estimate_node_size_with_devices(n, false, &tab.cached_devices);
        let tl = phonoodle::ui::canvas::world_to_screen(canvas_rect, &tab.view, egui::pos2(n.x, n.y));
        let br = phonoodle::ui::canvas::world_to_screen(
            canvas_rect,
            &tab.view,
            egui::pos2(n.x + sz.0, n.y + sz.1),
        );
        egui::Rect::from_min_max(tl, br)
    };
    let vo_rect = {
        let tab = &harness.state().tabs[0];
        let n = &tab.project.nodes[&vo_id];
        let sz = phonoodle::ui::state::estimate_node_size_with_devices(n, false, &tab.cached_devices);
        let tl = phonoodle::ui::canvas::world_to_screen(canvas_rect, &tab.view, egui::pos2(n.x, n.y));
        let br = phonoodle::ui::canvas::world_to_screen(
            canvas_rect,
            &tab.view,
            egui::pos2(n.x + sz.0, n.y + sz.1),
        );
        egui::Rect::from_min_max(tl, br)
    };

    let air_rect = harness.get_by_label("Air 10kHz").rect();
    assert!(
        air_rect.max.y <= eq_rect.max.y - 1.0,
        "expected zoomed-out Equalizer 'Air 10kHz' ({air_rect:?}) inside card ({eq_rect:?})"
    );
    let mute_rect = harness
        .query_all_by_label("Mute")
        .max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("VirtualOutput Mute checkbox")
        .rect();
    assert!(
        mute_rect.max.y <= vo_rect.max.y - 1.0,
        "expected zoomed-out VirtualOutput 'Mute' ({mute_rect:?}) inside card ({vo_rect:?})"
    );
}


