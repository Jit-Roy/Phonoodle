use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::engine::dsp::{
    FiveBandEq, StereoRingBuffer, apply_channel_map, apply_mono_to_stereo, apply_soft_limiter,
    apply_stereo_to_mono, apply_volume_ramped, compute_meters_with_decay, db_to_linear,
    mix_accumulate,
};
use crate::core::{NodeType, ProjectModel};

use crate::engine::recorder::WavFileRecorder;
use crate::engine::types::{LogLevel, LogQueue, NodeRuntimeParams};

#[cfg(target_os = "windows")]
use crate::engine::wasapi::{EndpointMode, WasapiEndpointWorker};

pub struct NodeResource {
    pub node_type: NodeType,
    pub device_id: String,
    pub pid: u32,
    pub file_path: String,
    pub params: Arc<NodeRuntimeParams>,
    pub test_in_ring: Option<Arc<StereoRingBuffer>>,
    pub test_out_ring: Option<Arc<StereoRingBuffer>>,
    #[cfg(target_os = "windows")]
    pub endpoint: Option<Arc<WasapiEndpointWorker>>,
    pub recorder: Option<Arc<WavFileRecorder>>,
}

pub struct CompiledNode {
    pub id: u64,
    pub node_type: NodeType,
    pub params: Arc<NodeRuntimeParams>,
    pub in_edges: Vec<usize>,
    pub out_edges: Vec<usize>,
    pub test_in_ring: Option<Arc<StereoRingBuffer>>,
    pub test_out_ring: Option<Arc<StereoRingBuffer>>,
    #[cfg(target_os = "windows")]
    pub endpoint: Option<Arc<WasapiEndpointWorker>>,
    pub recorder: Option<Arc<WavFileRecorder>>,
    pub eq: FiveBandEq,
    pub current_gain: f32,
}

pub struct CompiledGraphSnapshot {
    pub sample_rate: u32,
    pub block_frames: usize,
    pub topo_nodes: Vec<CompiledNode>,
    pub edge_buffers: Vec<Vec<f32>>,
    pub scratch_mix: Vec<f32>,
    pub connection_count: u32,
    #[cfg(target_os = "windows")]
    pub master_endpoint: Option<Arc<WasapiEndpointWorker>>,
    pub master_period_us: u32,
}

impl CompiledGraphSnapshot {
    pub fn process_single_block(&mut self) {
        let frames = self.block_frames;
        let mix_len = frames * 2;

        for idx in 0..self.topo_nodes.len() {
            self.scratch_mix[..mix_len].fill(0.0);
            let node_type = self.topo_nodes[idx].node_type;

            if node_type.is_source() {
                Self::process_source_node(&mut self.topo_nodes[idx], &mut self.scratch_mix[..mix_len]);
                for &edge_idx in &self.topo_nodes[idx].out_edges {
                    self.edge_buffers[edge_idx][..mix_len].copy_from_slice(&self.scratch_mix[..mix_len]);
                }
                continue;
            }

            if node_type == NodeType::Mixer {
                for &edge_idx in &self.topo_nodes[idx].in_edges {
                    mix_accumulate(&mut self.scratch_mix[..mix_len], &self.edge_buffers[edge_idx][..mix_len]);
                }
                apply_soft_limiter(&mut self.scratch_mix[..mix_len]);
                let muted = self.topo_nodes[idx].params.muted.load(Ordering::Relaxed) != 0;
                let target = if muted {
                    0.0
                } else {
                    NodeRuntimeParams::load_f32(&self.topo_nodes[idx].params.volume)
                };
                apply_volume_ramped(
                    &mut self.scratch_mix[..mix_len],
                    target,
                    &mut self.topo_nodes[idx].current_gain,
                );
            } else if let Some(&first_in) = self.topo_nodes[idx].in_edges.first() {
                self.scratch_mix[..mix_len].copy_from_slice(&self.edge_buffers[first_in][..mix_len]);
            }

            Self::apply_processing_node(&mut self.topo_nodes[idx], &mut self.scratch_mix[..mix_len]);

            if node_type.is_output() {
                Self::write_output_node(&mut self.topo_nodes[idx], &mut self.scratch_mix[..mix_len]);
            }

            let params = &self.topo_nodes[idx].params;
            let prev_pl = NodeRuntimeParams::load_f32(&params.peak_l);
            let prev_pr = NodeRuntimeParams::load_f32(&params.peak_r);
            let meter = compute_meters_with_decay(&self.scratch_mix[..mix_len], prev_pl, prev_pr);
            NodeRuntimeParams::store_f32(&params.peak_l, meter.peak_left);
            NodeRuntimeParams::store_f32(&params.peak_r, meter.peak_right);
            NodeRuntimeParams::store_f32(&params.rms_l, meter.rms_left);
            NodeRuntimeParams::store_f32(&params.rms_r, meter.rms_right);
            params.active.store(u32::from(meter.active), Ordering::Relaxed);

            for &edge_idx in &self.topo_nodes[idx].out_edges {
                self.edge_buffers[edge_idx][..mix_len].copy_from_slice(&self.scratch_mix[..mix_len]);
            }
        }
    }

    fn process_source_node(node: &mut CompiledNode, work: &mut [f32]) {
        if let Some(ref ring) = node.test_in_ring
            && !ring.is_clearing()
            && ring.available_read() > 0
        {
            ring.read(work);
        } else {
            #[cfg(target_os = "windows")]
            if let Some(ref ep) = node.endpoint {
                ep.read_capture_block(work);
            }
        }
        let muted = node.params.muted.load(Ordering::Relaxed) != 0;
        let target = if muted {
            0.0
        } else {
            NodeRuntimeParams::load_f32(&node.params.volume)
        };
        apply_volume_ramped(work, target, &mut node.current_gain);
        let prev_pl = NodeRuntimeParams::load_f32(&node.params.peak_l);
        let prev_pr = NodeRuntimeParams::load_f32(&node.params.peak_r);
        let meter = compute_meters_with_decay(work, prev_pl, prev_pr);
        NodeRuntimeParams::store_f32(&node.params.peak_l, meter.peak_left);
        NodeRuntimeParams::store_f32(&node.params.peak_r, meter.peak_right);
        NodeRuntimeParams::store_f32(&node.params.rms_l, meter.rms_left);
        NodeRuntimeParams::store_f32(&node.params.rms_r, meter.rms_right);
        node.params.active.store(u32::from(meter.active), Ordering::Relaxed);
    }

    fn apply_processing_node(node: &mut CompiledNode, work: &mut [f32]) {
        match node.node_type {
            NodeType::Volume => {
                let muted = node.params.muted.load(Ordering::Relaxed) != 0;
                let target = if muted { 0.0 } else { NodeRuntimeParams::load_f32(&node.params.volume) };
                apply_volume_ramped(work, target, &mut node.current_gain);
            }
            NodeType::Gain => {
                let muted = node.params.muted.load(Ordering::Relaxed) != 0;
                let db = NodeRuntimeParams::load_f32(&node.params.gain_db);
                let target = if muted { 0.0 } else { db_to_linear(db) };
                apply_volume_ramped(work, target, &mut node.current_gain);
            }
            NodeType::Mute => {
                let target = if node.params.muted.load(Ordering::Relaxed) != 0 { 0.0 } else { 1.0 };
                apply_volume_ramped(work, target, &mut node.current_gain);
            }
            NodeType::StereoToMono => apply_stereo_to_mono(work),
            NodeType::MonoToStereo => apply_mono_to_stereo(work),
            NodeType::ChannelMap => {
                let ml = node.params.chan_map_l.load(Ordering::Relaxed);
                let mr = node.params.chan_map_r.load(Ordering::Relaxed);
                apply_channel_map(work, ml, mr);
            }
            NodeType::Equalizer => {
                let mut gains = [0.0f32; 5];
                for (i, g) in gains.iter_mut().enumerate() {
                    *g = NodeRuntimeParams::load_f32(&node.params.eq_gains_db[i]);
                }
                node.eq.update_if_needed(gains);
                node.eq.process(work);
            }
            _ => {}
        }
    }

    fn write_output_node(node: &mut CompiledNode, work: &mut [f32]) {
        let muted = node.params.muted.load(Ordering::Relaxed) != 0;
        let target = if muted {
            0.0
        } else {
            NodeRuntimeParams::load_f32(&node.params.volume)
        };
        apply_volume_ramped(work, target, &mut node.current_gain);
        apply_soft_limiter(work);
        if let Some(ref ring) = node.test_out_ring {
            ring.write(work);
        }
        #[cfg(target_os = "windows")]
        if let Some(ref ep) = node.endpoint {
            ep.ring().write(work);
        }
        if let Some(ref rec) = node.recorder {
            rec.push_stereo(work);
        }
    }
}

fn stop_removed_resources(resources: &mut HashMap<u64, NodeResource>, active_set: &HashSet<u64>) {
    let removed_ids: Vec<u64> = resources
        .keys()
        .copied()
        .filter(|id| !active_set.contains(id))
        .collect();
    for rid in removed_ids {
        if let Some(mut res) = resources.remove(&rid) {
            #[cfg(target_os = "windows")]
            if let Some(ep) = res.endpoint.take() {
                ep.stop();
            }
            if let Some(rec) = res.recorder.take() {
                rec.stop();
            }
        }
    }
}

struct TopoSortResult {
    ids: Vec<u64>,
    id_to_idx: HashMap<u64, usize>,
    topo: Vec<usize>,
}

fn toposort_project_nodes(
    project: &ProjectModel,
    logs: &Arc<LogQueue>,
) -> Result<TopoSortResult, String> {
    let ids: Vec<u64> = project.nodes.keys().copied().collect();
    if ids.contains(&0) {
        return Err("Node ID 0 is reserved and invalid".to_owned());
    }
    let id_to_idx: HashMap<u64, usize> = ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut adj = vec![Vec::new(); ids.len()];
    let mut in_deg = vec![0usize; ids.len()];

    for c in &project.connections {
        let Some(&si) = id_to_idx.get(&c.src_node) else {
            return Err("Connection references unknown source node".to_owned());
        };
        let Some(&di) = id_to_idx.get(&c.dst_node) else {
            return Err("Connection references unknown destination node".to_owned());
        };
        if si == di {
            return Err("Self-loop connection rejected".to_owned());
        }
        if project.nodes[&c.src_node].node_type.is_output() {
            return Err("Output nodes cannot originate outgoing audio connections".to_owned());
        }
        if project.nodes[&c.dst_node].node_type.is_source() {
            return Err("Source nodes cannot receive incoming audio connections".to_owned());
        }
        adj[si].push(di);
        in_deg[di] += 1;
        if project.nodes[&c.dst_node].node_type != NodeType::Mixer && in_deg[di] > 1 {
            return Err("Only Audio Mixer nodes may accept multiple inputs".to_owned());
        }
    }

    let mut temp_in = in_deg;
    let mut q = VecDeque::new();
    for (i, &deg) in temp_in.iter().enumerate() {
        if deg == 0 {
            q.push_back(i);
        }
    }
    let mut topo = Vec::with_capacity(ids.len());
    while let Some(u) = q.pop_front() {
        topo.push(u);
        for &v in &adj[u] {
            temp_in[v] -= 1;
            if temp_in[v] == 0 {
                q.push_back(v);
            }
        }
    }
    if topo.len() != ids.len() {
        let err = "Cycle detected in audio graph (feedback loops are not allowed)".to_owned();
        logs.push(LogLevel::Error, 0, err.clone());
        return Err(err);
    }
    Ok(TopoSortResult {
        ids,
        id_to_idx,
        topo,
    })
}

pub fn compile_project_snapshot(
    project: &ProjectModel,
    sample_rate: u32,
    block_frames: usize,
    resources: &mut HashMap<u64, NodeResource>,
    logs: &Arc<LogQueue>,
    master_tick_event: isize,
) -> Result<CompiledGraphSnapshot, String> {
    let TopoSortResult {
        ids,
        id_to_idx,
        topo,
    } = toposort_project_nodes(project, logs)?;

    let active_set: HashSet<u64> = ids.iter().copied().collect();
    stop_removed_resources(resources, &active_set);

    let mut idx_to_topo = vec![0usize; ids.len()];
    for (t, &old_i) in topo.iter().enumerate() {
        idx_to_topo[old_i] = t;
    }

    let mut topo_nodes = Vec::with_capacity(topo.len());
    for &old_i in &topo {
        let nid = ids[old_i];
        let spec = &project.nodes[&nid];
        let cap_pid = if spec.capture_pid > 0 { spec.capture_pid } else { spec.pid };
        let res = resources.entry(nid).or_insert_with(|| NodeResource {
            node_type: spec.node_type,
            device_id: spec.device_id.clone(),
            pid: cap_pid,
            file_path: spec.file_path.clone(),
            params: Arc::new(NodeRuntimeParams::default()),
            test_in_ring: None,
            test_out_ring: None,
            #[cfg(target_os = "windows")]
            endpoint: None,
            recorder: None,
        });

        let endpoint_changed = res.node_type != spec.node_type
            || res.device_id != spec.device_id
            || res.pid != cap_pid
            || (res.endpoint_missing() && !spec.device_id.starts_with("test://") && spec.node_type != NodeType::AudioPlayer);
        let file_changed = res.node_type != spec.node_type
            || res.file_path != spec.file_path
            || (spec.node_type == NodeType::FileRecording
                && !spec.file_path.is_empty()
                && res.recorder.is_none());

        let sanitized_vol = spec.volume.clamp(0.0, 2.0);
        let sanitized_gain_db = spec.gain_db.clamp(-60.0, 24.0);
        let sanitized_map_l = if (-1..=2).contains(&spec.channel_map[0]) {
            spec.channel_map[0]
        } else {
            0
        };
        let sanitized_map_r = if (-1..=2).contains(&spec.channel_map[1]) {
            spec.channel_map[1]
        } else {
            1
        };
        let mut sanitized_eq = [0.0f32; 5];
        for b in 0..5 {
            sanitized_eq[b] = spec.eq_gains_db[b].clamp(-18.0, 18.0);
        }

        NodeRuntimeParams::store_f32(&res.params.volume, sanitized_vol);
        NodeRuntimeParams::store_f32(&res.params.gain_db, sanitized_gain_db);
        res.params.muted.store(i32::from(spec.muted), Ordering::Relaxed);
        res.params.chan_map_l.store(sanitized_map_l, Ordering::Relaxed);
        res.params.chan_map_r.store(sanitized_map_r, Ordering::Relaxed);
        for (b, &eq_val) in sanitized_eq.iter().enumerate() {
            NodeRuntimeParams::store_f32(&res.params.eq_gains_db[b], eq_val);
        }

        let is_test = spec.device_id.starts_with("test://");
        let is_player = spec.node_type == NodeType::AudioPlayer || spec.device_id.starts_with("player://");
        if (is_test || is_player) && spec.node_type.is_source() && res.test_in_ring.is_none() {
            let cap = if is_player { 524_288 } else { 32_768 };
            res.test_in_ring = Some(Arc::new(StereoRingBuffer::new(cap)));
        }
        if is_test && spec.node_type.is_output() && res.test_out_ring.is_none() {
            res.test_out_ring = Some(Arc::new(StereoRingBuffer::new(32_768)));
        }

        #[cfg(target_os = "windows")]
        if endpoint_changed {
            if let Some(ep) = res.endpoint.take() {
                ep.stop();
            }
            if !is_test && !is_player {
                let maybe_ep = match spec.node_type {
                    NodeType::AppCapture => Some(EndpointMode::ProcessLoopback),
                    NodeType::SystemCapture => Some(EndpointMode::SystemLoopback),
                    NodeType::MicInput | NodeType::VirtualInput if !spec.device_id.is_empty() => {
                        Some(EndpointMode::InputCapture)
                    }
                    NodeType::SpeakerOutput | NodeType::VirtualOutput if !spec.device_id.is_empty() => {
                        Some(EndpointMode::OutputRender)
                    }
                    _ => None,
                };
                if let Some(mode) = maybe_ep {
                    let ep = Arc::new(WasapiEndpointWorker::new(
                        nid,
                        mode,
                        spec.device_id.clone(),
                        cap_pid,
                        sample_rate,
                        Arc::clone(logs),
                    ));
                    ep.start();
                    res.endpoint = Some(ep);
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = endpoint_changed;

        if file_changed {
            if let Some(prev_rec) = res.recorder.take() {
                prev_rec.stop();
            }
            if spec.node_type == NodeType::FileRecording && !spec.file_path.is_empty() {
                let rec = Arc::new(WavFileRecorder::new(&spec.file_path, sample_rate, Arc::clone(logs)));
                rec.start();
                res.recorder = Some(rec);
            }
        }

        res.node_type = spec.node_type;
        res.device_id = spec.device_id.clone();
        res.pid = cap_pid;
        res.file_path = spec.file_path.clone();

        let mut eq = FiveBandEq::new(sample_rate);
        eq.update_if_needed(sanitized_eq);

        let initial_gain = if spec.muted {
            0.0
        } else if spec.node_type == NodeType::Gain {
            db_to_linear(sanitized_gain_db)
        } else if spec.node_type == NodeType::Mute {
            1.0
        } else {
            sanitized_vol
        };

        topo_nodes.push(CompiledNode {
            id: nid,
            node_type: spec.node_type,
            params: Arc::clone(&res.params),
            in_edges: Vec::new(),
            out_edges: Vec::new(),
            test_in_ring: res.test_in_ring.clone(),
            test_out_ring: res.test_out_ring.clone(),
            #[cfg(target_os = "windows")]
            endpoint: res.endpoint.clone(),
            recorder: res.recorder.clone(),
            eq,
            current_gain: initial_gain,
        });
    }

    for (edge_idx, c) in project.connections.iter().enumerate() {
        let si = idx_to_topo[id_to_idx[&c.src_node]];
        let di = idx_to_topo[id_to_idx[&c.dst_node]];
        topo_nodes[si].out_edges.push(edge_idx);
        topo_nodes[di].in_edges.push(edge_idx);
    }

    #[cfg(target_os = "windows")]
    let master_endpoint = elect_master_endpoint(project, resources, master_tick_event);
    #[cfg(not(target_os = "windows"))]
    let _ = master_tick_event;

    #[cfg(target_os = "windows")]
    let master_period_us = master_endpoint
        .as_ref()
        .map_or(10_000, |ep| ep.device_period_us());
    #[cfg(not(target_os = "windows"))]
    let master_period_us = 10_000;

    Ok(CompiledGraphSnapshot {
        sample_rate,
        block_frames,
        topo_nodes,
        edge_buffers: vec![vec![0.0; block_frames * 2]; project.connections.len()],
        scratch_mix: vec![0.0; block_frames * 2],
        connection_count: project.connections.len() as u32,
        #[cfg(target_os = "windows")]
        master_endpoint,
        master_period_us,
    })
}

impl NodeResource {
    fn endpoint_missing(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            self.endpoint.is_none()
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }
}

#[cfg(target_os = "windows")]
fn elect_master_endpoint(
    project: &ProjectModel,
    resources: &HashMap<u64, NodeResource>,
    master_tick_event: isize,
) -> Option<Arc<WasapiEndpointWorker>> {
    let mut elected: Option<Arc<WasapiEndpointWorker>> = None;
    for node in project.nodes.values() {
        if node.node_type == NodeType::SpeakerOutput
            && !node.device_id.starts_with("test://")
            && let Some(ep) = resources.get(&node.id).and_then(|r| r.endpoint.as_ref())
        {
            elected = Some(Arc::clone(ep));
            break;
        }
    }
    if elected.is_none() {
        for node in project.nodes.values() {
            if node.node_type == NodeType::VirtualOutput
                && !node.device_id.starts_with("test://")
                && let Some(ep) = resources.get(&node.id).and_then(|r| r.endpoint.as_ref())
            {
                elected = Some(Arc::clone(ep));
                break;
            }
        }
    }
    for res in resources.values() {
        if let Some(ep) = &res.endpoint {
            let match_ep = elected.as_ref().is_some_and(|e| Arc::ptr_eq(e, ep));
            ep.set_master_clock(if match_ep { master_tick_event } else { 0 });
        }
    }
    elected
}
