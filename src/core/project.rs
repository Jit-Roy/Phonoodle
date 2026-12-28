use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;

use thiserror::Error;

use crate::core::node::{ConnectionModel, NodeCategory, NodeModel, NodeType};

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("{0}")]
    Validation(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ProjectModel {
    pub nodes: BTreeMap<u64, NodeModel>,
    pub connections: Vec<ConnectionModel>,
    next_node_id: u64,
}

impl ProjectModel {
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            connections: Vec::new(),
            next_node_id: 1,
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.connections.clear();
        self.next_node_id = 1;
    }

    pub fn allocate_node_id(&mut self) -> u64 {
        let mut nid = 1u64;
        while self.nodes.contains_key(&nid) {
            nid += 1;
        }
        if nid >= self.next_node_id {
            self.next_node_id = nid + 1;
        }
        nid
    }

    pub fn add_node(&mut self, node_type: NodeType, x: f32, y: f32) -> &mut NodeModel {
        let nid = self.allocate_node_id();
        self.nodes.insert(nid, NodeModel::new(nid, node_type, x, y));
        self.nodes.get_mut(&nid).expect("just inserted")
    }

    pub fn insert_node(&mut self, mut node: NodeModel) -> u64 {
        if node.id == 0 {
            node.id = self.allocate_node_id();
        } else if node.id >= self.next_node_id {
            self.next_node_id = node.id + 1;
        }
        let id = node.id;
        node.sanitize();
        self.nodes.insert(id, node);
        id
    }

    pub fn remove_node(&mut self, node_id: u64) {
        self.nodes.remove(&node_id);
        self.connections
            .retain(|c| c.src_node != node_id && c.dst_node != node_id);
    }

    #[must_use]
    pub fn would_create_cycle(
        &self,
        src_node: u64,
        dst_node: u64,
        ignored: &HashSet<ConnectionModel>,
    ) -> bool {
        if src_node == dst_node {
            return true;
        }
        let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
        for c in &self.connections {
            if !ignored.contains(c) {
                adj.entry(c.src_node).or_default().push(c.dst_node);
            }
        }
        let mut visited = HashSet::from([dst_node]);
        let mut queue = VecDeque::from([dst_node]);
        while let Some(cur) = queue.pop_front() {
            if cur == src_node {
                return true;
            }
            if let Some(nexts) = adj.get(&cur) {
                for &nxt in nexts {
                    if visited.insert(nxt) {
                        queue.push_back(nxt);
                    }
                }
            }
        }
        false
    }

    pub fn validate_connection(
        &self,
        src_node: u64,
        src_port: usize,
        dst_node: u64,
        dst_port: usize,
        ignored: &HashSet<ConnectionModel>,
        allow_replace_input: bool,
    ) -> Result<(), String> {
        let Some(sn) = self.nodes.get(&src_node) else {
            return Err("Source or destination node does not exist.".to_owned());
        };
        let Some(dn) = self.nodes.get(&dst_node) else {
            return Err("Source or destination node does not exist.".to_owned());
        };
        if src_node == dst_node {
            return Err("Cannot connect a node to itself.".to_owned());
        }
        let s_spec = sn.spec();
        let d_spec = dn.spec();
        if s_spec.category == NodeCategory::Output || s_spec.output_ports.is_empty() {
            return Err("Output nodes cannot originate outgoing audio connections.".to_owned());
        }
        if d_spec.category == NodeCategory::Source || d_spec.input_ports.is_empty() {
            return Err("Source nodes cannot receive incoming audio connections.".to_owned());
        }
        if src_port >= s_spec.output_ports.len() {
            return Err("Invalid source output port index.".to_owned());
        }
        if dst_port >= d_spec.input_ports.len() {
            return Err("Invalid destination input port index.".to_owned());
        }
        let candidate = ConnectionModel {
            src_node,
            src_port,
            dst_node,
            dst_port,
        };
        if self.connections.contains(&candidate) && !ignored.contains(&candidate) {
            return Err("Connection already exists.".to_owned());
        }
        if !allow_replace_input {
            if dn.node_type != NodeType::Mixer {
                if self
                    .connections
                    .iter()
                    .any(|c| c.dst_node == dst_node && !ignored.contains(c))
                {
                    return Err("Only Audio Mixer nodes can accept multiple inputs.".to_owned());
                }
            } else if self
                .connections
                .iter()
                .any(|c| c.dst_node == dst_node && c.dst_port == dst_port && !ignored.contains(c))
            {
                return Err(format!("Mixer input port {} is already connected.", dst_port + 1));
            }
        }
        if self.would_create_cycle(src_node, dst_node, ignored) {
            return Err("Feedback loops (cycles) are not allowed.".to_owned());
        }
        Ok(())
    }

    pub fn add_connection(
        &mut self,
        src_node: u64,
        src_port: usize,
        dst_node: u64,
        dst_port: usize,
    ) -> Result<(), String> {
        let empty = HashSet::new();
        self.validate_connection(src_node, src_port, dst_node, dst_port, &empty, false)?;
        self.connections.push(ConnectionModel {
            src_node,
            src_port,
            dst_node,
            dst_port,
        });
        Ok(())
    }

    pub fn remove_connection(&mut self, conn: ConnectionModel) -> bool {
        let before = self.connections.len();
        self.connections.retain(|c| *c != conn);
        self.connections.len() != before
    }

    pub fn refresh_device_availability(&mut self, available_ids: &HashSet<String>) -> Vec<u64> {
        let mut missing = Vec::new();
        for node in self.nodes.values_mut() {
            if node.device_id.is_empty() || node.device_id.starts_with("test://") {
                node.device_available = true;
                continue;
            }
            node.device_available = available_ids.contains(&node.device_id);
            if !node.device_available {
                missing.push(node.id);
            }
        }
        missing
    }

    #[must_use]
    pub fn to_engine_payload(&self) -> serde_json::Value {
        serde_json::json!({
            "nodes": self.nodes.values().map(NodeModel::to_engine_json).collect::<Vec<_>>(),
            "connections": self.connections,
        })
    }

    #[must_use]
    pub fn to_project_json(&self) -> serde_json::Value {
        serde_json::json!({
            "version": 1,
            "app": "Phonoodle",
            "nodes": self.nodes.values().map(NodeModel::to_project_json).collect::<Vec<_>>(),
            "connections": self.connections,
        })
    }

    pub fn load_project_json(
        &mut self,
        data: &serde_json::Value,
        available_ids: Option<&HashSet<String>>,
    ) -> Vec<u64> {
        self.clear();
        let mut removed_passthrough = HashSet::new();
        if let Some(raw_nodes) = data.get("nodes").and_then(serde_json::Value::as_array) {
            for raw_n in raw_nodes {
                match NodeModel::from_project_json(raw_n) {
                    Ok(node) => {
                        self.insert_node(node);
                    }
                    Err(_) => {
                        if raw_n.get("type").and_then(serde_json::Value::as_i64) == Some(106)
                            && let Some(id) = raw_n.get("id").and_then(serde_json::Value::as_u64)
                        {
                            removed_passthrough.insert(id);
                        }
                    }
                }
            }
        }

        let mut raw_conns = Vec::new();
        if let Some(conn_arr) = data.get("connections").and_then(serde_json::Value::as_array) {
            for item in conn_arr {
                if let Ok(conn) = serde_json::from_value::<ConnectionModel>(item.clone()) {
                    raw_conns.push(conn);
                }
            }
        }

        if !removed_passthrough.is_empty() {
            let mut incoming: HashMap<u64, ConnectionModel> = HashMap::new();
            for c in &raw_conns {
                if removed_passthrough.contains(&c.dst_node) && self.nodes.contains_key(&c.src_node) {
                    incoming.insert(c.dst_node, *c);
                }
            }
            let mut bridged = Vec::with_capacity(raw_conns.len());
            for c in raw_conns {
                if removed_passthrough.contains(&c.src_node) {
                    if let Some(up) = incoming.get(&c.src_node)
                        && self.nodes.contains_key(&c.dst_node)
                    {
                        bridged.push(ConnectionModel {
                            src_node: up.src_node,
                            src_port: up.src_port,
                            dst_node: c.dst_node,
                            dst_port: c.dst_port,
                        });
                    }
                } else if !removed_passthrough.contains(&c.dst_node) {
                    bridged.push(c);
                }
            }
            raw_conns = bridged;
        }

        for c in raw_conns {
            if self.nodes.contains_key(&c.src_node) && self.nodes.contains_key(&c.dst_node) {
                self.connections.push(c);
            }
        }

        if let Some(avail) = available_ids {
            self.refresh_device_availability(avail)
        } else {
            Vec::new()
        }
    }

    pub fn save_file(
        &self,
        path: &Path,
        extra: Option<serde_json::Value>,
    ) -> Result<(), ModelError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut payload = self.to_project_json();
        if let Some(ext) = extra
            && let Some(map) = payload.as_object_mut()
        {
            map.insert("extra".to_owned(), ext);
        }
        let text = serde_json::to_string_pretty(&payload)?;
        std::fs::write(path, text)?;
        Ok(())
    }

    pub fn load_file(
        &mut self,
        path: &Path,
        available_ids: Option<&HashSet<String>>,
    ) -> Result<Vec<u64>, ModelError> {
        let raw = std::fs::read_to_string(path)?;
        let val: serde_json::Value = serde_json::from_str(&raw)?;
        Ok(self.load_project_json(&val, available_ids))
    }
}
