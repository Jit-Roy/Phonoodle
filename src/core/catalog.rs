use std::collections::{HashMap, HashSet, VecDeque};

use crate::core::node::{DataFlow, DeviceInfo, NodeModel, NodeType, ProcessInfo};
use crate::core::project::ProjectModel;

pub const VIRTUAL_DRIVER_MISSING_TEXT: &str = "No Windows virtual audio driver detected. Install the open-source MIT \
     VirtualDrivers/Virtual-Audio-Driver (or another virtual cable) to expose \
     virtual endpoints to Chrome, Discord, and OBS.";

pub const EQ_BAND_LABELS: [&str; 5] = [
    "Sub 100Hz",
    "Low 350Hz",
    "Mid 1kHz",
    "High 3.5kHz",
    "Air 10kHz",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboDeviceEntry {
    pub label: String,
    pub device_id: String,
    pub device_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboProcessEntry {
    pub label: String,
    pub pid: u32,
    pub exe_name: String,
}

#[must_use]
pub const fn node_needs_device_selector(node_type: NodeType) -> bool {
    matches!(
        node_type,
        NodeType::MicInput
            | NodeType::VirtualInput
            | NodeType::SpeakerOutput
            | NodeType::VirtualOutput
    )
}

#[must_use]
pub const fn node_supports_mute(node_type: NodeType) -> bool {
    matches!(
        node_type,
        NodeType::AppCapture
            | NodeType::SystemCapture
            | NodeType::MicInput
            | NodeType::VirtualInput
            | NodeType::AudioPlayer
            | NodeType::Volume
            | NodeType::Gain
            | NodeType::Mute
            | NodeType::Mixer
            | NodeType::SpeakerOutput
            | NodeType::VirtualOutput
            | NodeType::FileRecording
    )
}

#[must_use]
pub const fn node_supports_volume(node_type: NodeType) -> bool {
    matches!(
        node_type,
        NodeType::Volume | NodeType::Mixer | NodeType::SpeakerOutput | NodeType::VirtualOutput
    )
}

#[must_use]
pub fn virtual_driver_missing_text(
    node_type: NodeType,
    devices: &[DeviceInfo],
) -> Option<&'static str> {
    if !matches!(node_type, NodeType::VirtualInput | NodeType::VirtualOutput) {
        return None;
    }
    let want_flow = if node_type == NodeType::VirtualInput {
        DataFlow::Capture
    } else {
        DataFlow::Render
    };
    if devices
        .iter()
        .any(|d| d.is_virtual && d.flow == want_flow)
    {
        None
    } else {
        Some(VIRTUAL_DRIVER_MISSING_TEXT)
    }
}

#[must_use]
pub fn build_device_combo_entries(
    node: &NodeModel,
    devices: &[DeviceInfo],
) -> Vec<ComboDeviceEntry> {
    let mut entries = vec![ComboDeviceEntry {
        label: "<Unassigned>".to_owned(),
        device_id: String::new(),
        device_name: String::new(),
    }];
    let want_capture = matches!(node.node_type, NodeType::MicInput | NodeType::VirtualInput);
    let is_virtual_node = matches!(
        node.node_type,
        NodeType::VirtualInput | NodeType::VirtualOutput
    );
    let is_physical_only = matches!(
        node.node_type,
        NodeType::MicInput | NodeType::SpeakerOutput
    );
    let mut candidates: Vec<&DeviceInfo> = devices
        .iter()
        .filter(|d| {
            let flow_ok = if want_capture {
                d.flow == DataFlow::Capture
            } else {
                d.flow == DataFlow::Render
            };
            flow_ok && (!is_virtual_node || d.is_virtual) && (!is_physical_only || !d.is_virtual)
        })
        .collect();
    candidates.sort_by_key(|d| d.name.to_ascii_lowercase());

    let mut seen_ids = HashSet::new();
    seen_ids.insert(String::new());
    for d in &candidates {
        let label = if d.is_virtual {
            format!("[Virtual] {}", d.name)
        } else {
            d.name.clone()
        };
        entries.push(ComboDeviceEntry {
            label,
            device_id: d.id.clone(),
            device_name: d.name.clone(),
        });
        seen_ids.insert(d.id.clone());
    }

    if !node.device_id.is_empty() && !seen_ids.contains(&node.device_id) {
        if let Some(existing) = devices.iter().find(|d| d.id == node.device_id) {
            let label = if existing.is_virtual {
                format!("[Virtual] {}", existing.name)
            } else {
                existing.name.clone()
            };
            entries.push(ComboDeviceEntry {
                label,
                device_id: existing.id.clone(),
                device_name: existing.name.clone(),
            });
        } else {
            let fallback = if node.device_name.is_empty() {
                node.device_id.clone()
            } else {
                node.device_name.clone()
            };
            entries.push(ComboDeviceEntry {
                label: format!("[OFFLINE] {fallback}"),
                device_id: node.device_id.clone(),
                device_name: node.device_name.clone(),
            });
        }
    }
    entries
}

#[must_use]
pub fn build_process_combo_entries(
    node: &NodeModel,
    processes: &[ProcessInfo],
) -> Vec<ComboProcessEntry> {
    let mut entries = vec![ComboProcessEntry {
        label: "<Select running process...>".to_owned(),
        pid: 0,
        exe_name: String::new(),
    }];
    let mut sorted: Vec<&ProcessInfo> = processes.iter().collect();
    sorted.sort_by(|a, b| {
        (!a.has_audio_session)
            .cmp(&!b.has_audio_session)
            .then_with(|| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()))
    });
    let mut seen_pids = HashSet::from([0u32]);
    for p in sorted {
        let prefix = if p.has_audio_session { "♪ " } else { "" };
        entries.push(ComboProcessEntry {
            label: format!("{prefix}{} (PID {})", p.exe_name, p.pid),
            pid: p.pid,
            exe_name: p.exe_name.clone(),
        });
        seen_pids.insert(p.pid);
    }
    if node.pid != 0 && !seen_pids.contains(&node.pid) {
        entries.push(ComboProcessEntry {
            label: format!("[Not Running] {} (PID {})", node.process_name, node.pid),
            pid: node.pid,
            exe_name: node.process_name.clone(),
        });
    } else if node.pid == 0 && !node.process_name.trim().is_empty() {
        entries.push(ComboProcessEntry {
            label: format!("[Waiting] {}", node.process_name),
            pid: 0,
            exe_name: node.process_name.clone(),
        });
    }
    entries
}

fn build_process_tree_index(
    processes: &[ProcessInfo],
) -> (HashMap<u32, &ProcessInfo>, HashMap<u32, Vec<&ProcessInfo>>) {
    let mut by_pid = HashMap::new();
    let mut children: HashMap<u32, Vec<&ProcessInfo>> = HashMap::new();
    for p in processes {
        by_pid.insert(p.pid, p);
        if p.parent_pid > 0 && p.parent_pid != p.pid {
            children.entry(p.parent_pid).or_default().push(p);
        }
    }
    (by_pid, children)
}

fn collect_subtree<'a>(
    root_pid: u32,
    by_pid: &HashMap<u32, &'a ProcessInfo>,
    children: &HashMap<u32, Vec<&'a ProcessInfo>>,
) -> Vec<(usize, &'a ProcessInfo)> {
    let Some(&root) = by_pid.get(&root_pid) else {
        return Vec::new();
    };
    let mut visited = HashSet::from([root_pid]);
    let mut out = vec![(0, root)];
    let mut queue = VecDeque::from([(0usize, root_pid)]);
    while let Some((depth, pid)) = queue.pop_front() {
        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                if visited.insert(kid.pid) {
                    out.push((depth + 1, kid));
                    queue.push_back((depth + 1, kid.pid));
                }
            }
        }
    }
    out
}

#[must_use]
pub fn resolve_capture_pid_for_process(selected_pid: u32, processes: &[ProcessInfo]) -> u32 {
    if selected_pid == 0 {
        return 0;
    }
    let (by_pid, children) = build_process_tree_index(processes);
    let Some(&root_proc) = by_pid.get(&selected_pid) else {
        return selected_pid;
    };
    let subtree = collect_subtree(selected_pid, &by_pid, &children);
    let root_name = root_proc.exe_name.trim().to_ascii_lowercase();
    let audio_desc: Vec<(usize, &ProcessInfo)> = subtree
        .into_iter()
        .filter(|(depth, p)| *depth > 0 && p.has_audio_session)
        .collect();
    if audio_desc.is_empty() {
        return selected_pid;
    }
    let desc_has_peak = audio_desc.iter().any(|(_, p)| p.session_peak > 0.0);
    if root_proc.has_audio_session && root_proc.session_peak > 0.0 && !desc_has_peak {
        return selected_pid;
    }
    audio_desc
        .into_iter()
        .max_by(|(da, a), (db, b)| {
            (a.session_peak > 0.0)
                .cmp(&(b.session_peak > 0.0))
                .then_with(|| a.session_peak.total_cmp(&b.session_peak))
                .then_with(|| {
                    (a.exe_name.trim().to_ascii_lowercase() != root_name)
                        .cmp(&(b.exe_name.trim().to_ascii_lowercase() != root_name))
                })
                .then_with(|| da.cmp(db))
                .then_with(|| b.pid.cmp(&a.pid))
        })
        .map_or(selected_pid, |(_, p)| p.pid)
}

#[must_use]
pub fn select_best_process_for_name<'a>(
    process_name: &str,
    processes: &'a [ProcessInfo],
) -> Option<&'a ProcessInfo> {
    let target = process_name.trim().to_ascii_lowercase();
    if target.is_empty() {
        return None;
    }
    let matches: Vec<&ProcessInfo> = processes
        .iter()
        .filter(|p| p.exe_name.trim().to_ascii_lowercase() == target)
        .collect();
    if matches.is_empty() {
        return None;
    }
    let (by_pid, children) = build_process_tree_index(processes);
    let match_pids: HashSet<u32> = matches.iter().map(|p| p.pid).collect();
    let mut child_counts: HashMap<u32, usize> = matches.iter().map(|p| (p.pid, 0)).collect();
    for p in &matches {
        if let Some(cnt) = child_counts.get_mut(&p.parent_pid) {
            *cnt += 1;
        }
    }

    matches.into_iter().max_by(|a, b| {
        let score = |proc: &ProcessInfo| {
            let subtree = collect_subtree(proc.pid, &by_pid, &children);
            let tree_peak = subtree.iter().any(|(_, c)| c.session_peak > 0.0);
            let max_peak = subtree
                .iter()
                .map(|(_, c)| c.session_peak)
                .fold(0.0f32, f32::max);
            let tree_audio = subtree.iter().any(|(_, c)| c.has_audio_session);
            (
                tree_peak,
                max_peak,
                tree_audio,
                !match_pids.contains(&proc.parent_pid),
                child_counts.get(&proc.pid).copied().unwrap_or(0) > 0,
                !proc.window_title.trim().is_empty(),
            )
        };
        let sa = score(a);
        let sb = score(b);
        sa.0
            .cmp(&sb.0)
            .then_with(|| sa.1.total_cmp(&sb.1))
            .then_with(|| sa.2.cmp(&sb.2))
            .then_with(|| sa.3.cmp(&sb.3))
            .then_with(|| sa.4.cmp(&sb.4))
            .then_with(|| sa.5.cmp(&sb.5))
            .then_with(|| b.pid.cmp(&a.pid))
    })
}

pub fn resolve_project_process_bindings(
    project: &mut ProjectModel,
    processes: &[ProcessInfo],
) -> Vec<(u64, u32, u32)> {
    let mut changes = Vec::new();
    let live_by_pid: HashMap<u32, &ProcessInfo> = processes.iter().map(|p| (p.pid, p)).collect();
    for node in project.nodes.values_mut() {
        if node.node_type != NodeType::AppCapture {
            continue;
        }
        let target_name = node.process_name.trim().to_owned();
        if node.pid == 0 && target_name.is_empty() {
            continue;
        }
        let old_cap = if node.capture_pid > 0 {
            node.capture_pid
        } else {
            node.pid
        };
        if node.pid != 0
            && let Some(live) = live_by_pid.get(&node.pid)
        {
            if target_name.is_empty() {
                node.process_name = live.exe_name.clone();
            }
            if target_name.is_empty() || live.exe_name.eq_ignore_ascii_case(&target_name) {
                let resolved = resolve_capture_pid_for_process(node.pid, processes);
                if resolved != node.capture_pid {
                    node.capture_pid = resolved;
                    if resolved != old_cap {
                        changes.push((node.id, old_cap, resolved));
                    }
                }
                continue;
            }
            // Stale PID reused by a different executable -> clear and re-resolve by process_name.
            node.pid = 0;
            node.capture_pid = 0;
        } else if node.pid != 0 {
            // Tracked PID exited -> switch to [Waiting] state until relaunched.
            node.pid = 0;
            node.capture_pid = 0;
        }

        if !target_name.is_empty()
            && let Some(best) = select_best_process_for_name(&target_name, processes)
        {
            node.pid = best.pid;
            node.process_name = best.exe_name.clone();
            let resolved = resolve_capture_pid_for_process(best.pid, processes);
            node.capture_pid = resolved;
            if resolved != old_cap {
                changes.push((node.id, old_cap, resolved));
            }
        }
    }
    changes
}
