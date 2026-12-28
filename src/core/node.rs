use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum DataFlow {
    Render = 0,
    Capture = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum DeviceRoleHint {
    Unknown = 0,
    Speakers = 1,
    Headphones = 2,
    Microphone = 3,
    LineIn = 4,
    Virtual = 5,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub flow: DataFlow,
    pub role_hint: DeviceRoleHint,
    pub state: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub is_default: bool,
    pub is_virtual: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub exe_name: String,
    pub exe_path: String,
    pub window_title: String,
    pub has_audio_session: bool,
    pub session_peak: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum NodeType {
    AppCapture = 1,
    SystemCapture = 2,
    MicInput = 3,
    VirtualInput = 5,
    AudioPlayer = 6,

    Volume = 101,
    Gain = 102,
    Mixer = 103,
    Splitter = 104,
    Mute = 105,
    StereoToMono = 107,
    MonoToStereo = 108,
    ChannelMap = 109,
    Equalizer = 110,

    SpeakerOutput = 201,
    VirtualOutput = 203,
    FileRecording = 205,
}

impl NodeType {
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    #[must_use]
    pub const fn from_i32(raw: i32) -> Option<Self> {
        match raw {
            1 => Some(Self::AppCapture),
            2 => Some(Self::SystemCapture),
            3 => Some(Self::MicInput),
            5 => Some(Self::VirtualInput),
            6 => Some(Self::AudioPlayer),
            101 => Some(Self::Volume),
            102 => Some(Self::Gain),
            103 => Some(Self::Mixer),
            104 => Some(Self::Splitter),
            105 => Some(Self::Mute),
            107 => Some(Self::StereoToMono),
            108 => Some(Self::MonoToStereo),
            109 => Some(Self::ChannelMap),
            110 => Some(Self::Equalizer),
            201 => Some(Self::SpeakerOutput),
            203 => Some(Self::VirtualOutput),
            205 => Some(Self::FileRecording),
            _ => None,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AppCapture => "APP_CAPTURE",
            Self::SystemCapture => "SYSTEM_CAPTURE",
            Self::MicInput => "MIC_INPUT",
            Self::VirtualInput => "VIRTUAL_INPUT",
            Self::AudioPlayer => "AUDIO_PLAYER",
            Self::Volume => "VOLUME",
            Self::Gain => "GAIN",
            Self::Mixer => "MIXER",
            Self::Splitter => "SPLITTER",
            Self::Mute => "MUTE",
            Self::StereoToMono => "STEREO_TO_MONO",
            Self::MonoToStereo => "MONO_TO_STEREO",
            Self::ChannelMap => "CHANNEL_MAP",
            Self::Equalizer => "EQUALIZER",
            Self::SpeakerOutput => "SPEAKER_OUTPUT",
            Self::VirtualOutput => "VIRTUAL_OUTPUT",
            Self::FileRecording => "FILE_RECORDING",
        }
    }

    #[must_use]
    pub const fn is_source(self) -> bool {
        matches!(
            self,
            Self::AppCapture | Self::SystemCapture | Self::MicInput | Self::VirtualInput | Self::AudioPlayer
        )
    }

    #[must_use]
    pub const fn is_output(self) -> bool {
        matches!(self, Self::SpeakerOutput | Self::VirtualOutput | Self::FileRecording)
    }

    #[must_use]
    pub const fn accent_hex(self) -> &'static str {
        match self.spec().category {
            NodeCategory::Source => "#58B98D",
            NodeCategory::Processing => "#D9708A",
            NodeCategory::Output => "#6B9AD9",
        }
    }

    #[must_use]
    pub const fn spec(self) -> NodeSpec {
        node_spec(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeCategory {
    Source,
    Processing,
    Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeSpec {
    pub node_type: NodeType,
    pub title: &'static str,
    pub category: NodeCategory,
    pub input_ports: &'static [&'static str],
    pub output_ports: &'static [&'static str],
    pub description: &'static str,
}

const PORTS_NONE: &[&str] = &[];
const PORTS_IN: &[&str] = &["In"];
const PORTS_OUT: &[&str] = &["Out"];
const PORTS_MIXER_IN: &[&str] = &["In 1", "In 2", "In 3", "In 4"];
const PORTS_SPLITTER_OUT: &[&str] = &["Out 1", "Out 2", "Out 3", "Out 4"];

#[must_use]
pub const fn node_spec(node_type: NodeType) -> NodeSpec {
    match node_type {
        NodeType::AppCapture => NodeSpec {
            node_type,
            title: "Application Audio Capture",
            category: NodeCategory::Source,
            input_ports: PORTS_NONE,
            output_ports: PORTS_OUT,
            description: "Captures audio from a specific running Windows process (PID).",
        },
        NodeType::SystemCapture => NodeSpec {
            node_type,
            title: "System Audio Capture",
            category: NodeCategory::Source,
            input_ports: PORTS_NONE,
            output_ports: PORTS_OUT,
            description: "Captures system-wide Windows loopback audio from a render endpoint.",
        },
        NodeType::MicInput => NodeSpec {
            node_type,
            title: "Physical Device Input",
            category: NodeCategory::Source,
            input_ports: PORTS_NONE,
            output_ports: PORTS_OUT,
            description: "Captures audio from a physical microphone, line-in, or hardware audio interface.",
        },
        NodeType::VirtualInput => NodeSpec {
            node_type,
            title: "Virtual Device Input",
            category: NodeCategory::Source,
            input_ports: PORTS_NONE,
            output_ports: PORTS_OUT,
            description: "Captures audio from a Windows virtual audio endpoint.",
        },
        NodeType::AudioPlayer => NodeSpec {
            node_type,
            title: "Audio Player",
            category: NodeCategory::Source,
            input_ports: PORTS_NONE,
            output_ports: PORTS_OUT,
            description: "Plays audio from a local audio file (.wav, .mp3, .flac, etc.) with switch trigger and loop repeat.",
        },
        NodeType::Volume => NodeSpec {
            node_type,
            title: "Volume Control",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "Smooth linear volume control (0% - 200%).",
        },
        NodeType::Gain => NodeSpec {
            node_type,
            title: "Gain",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "Preamp / trim gain in decibels (-60 dB to +24 dB).",
        },
        NodeType::Mixer => NodeSpec {
            node_type,
            title: "Audio Mixer",
            category: NodeCategory::Processing,
            input_ports: PORTS_MIXER_IN,
            output_ports: PORTS_OUT,
            description: "Sums multiple incoming audio streams with soft limiting.",
        },
        NodeType::Splitter => NodeSpec {
            node_type,
            title: "Audio Splitter",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_SPLITTER_OUT,
            description: "Duplicates an incoming stream to multiple independent branches.",
        },
        NodeType::Mute => NodeSpec {
            node_type,
            title: "Mute",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "Click-free ramped mute toggle.",
        },
        NodeType::StereoToMono => NodeSpec {
            node_type,
            title: "Stereo-to-Mono",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "Sums Left + Right into balanced dual-mono.",
        },
        NodeType::MonoToStereo => NodeSpec {
            node_type,
            title: "Mono-to-Stereo",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "Duplicates Left channel onto both Left and Right.",
        },
        NodeType::ChannelMap => NodeSpec {
            node_type,
            title: "Channel Mapping",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "Remaps L/R channels (Direct, Swap, Mono Sum, Mute).",
        },
        NodeType::Equalizer => NodeSpec {
            node_type,
            title: "Equalizer",
            category: NodeCategory::Processing,
            input_ports: PORTS_IN,
            output_ports: PORTS_OUT,
            description: "5-band stereo parametric/shelving equalizer.",
        },
        NodeType::SpeakerOutput => NodeSpec {
            node_type,
            title: "Physical Device Output",
            category: NodeCategory::Output,
            input_ports: PORTS_IN,
            output_ports: PORTS_NONE,
            description: "Sends audio to hardware speakers, headphones, monitors, or USB DACs.",
        },
        NodeType::VirtualOutput => NodeSpec {
            node_type,
            title: "Virtual Device Output",
            category: NodeCategory::Output,
            input_ports: PORTS_IN,
            output_ports: PORTS_NONE,
            description: "Feeds a virtual audio endpoint (Chrome, Discord, OBS).",
        },
        NodeType::FileRecording => NodeSpec {
            node_type,
            title: "File Recording Output",
            category: NodeCategory::Output,
            input_ports: PORTS_IN,
            output_ports: PORTS_NONE,
            description: "Records real-time stereo 32-bit float audio to a WAV file.",
        },
    }
}

pub const ALL_NODE_TYPES: [NodeType; 17] = [
    NodeType::AppCapture,
    NodeType::SystemCapture,
    NodeType::MicInput,
    NodeType::VirtualInput,
    NodeType::AudioPlayer,
    NodeType::Volume,
    NodeType::Gain,
    NodeType::Mixer,
    NodeType::Splitter,
    NodeType::Mute,
    NodeType::StereoToMono,
    NodeType::MonoToStereo,
    NodeType::ChannelMap,
    NodeType::Equalizer,
    NodeType::SpeakerOutput,
    NodeType::VirtualOutput,
    NodeType::FileRecording,
];

#[must_use]
pub fn all_node_specs() -> Vec<NodeSpec> {
    ALL_NODE_TYPES.iter().copied().map(node_spec).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeModel {
    pub id: u64,
    pub node_type: NodeType,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub device_id: String,
    pub device_name: String,
    pub device_available: bool,
    pub pid: u32,
    pub process_name: String,
    pub capture_pid: u32,
    pub file_path: String,
    pub volume: f32,
    pub gain_db: f32,
    pub muted: bool,
    pub channel_map: [i32; 2],
    pub eq_gains_db: [f32; 5],
    pub sample_rate: u32,
    pub channels: u16,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub loop_playback: bool,
}

impl NodeModel {
    #[must_use]
    pub fn new(id: u64, node_type: NodeType, x: f32, y: f32) -> Self {
        Self {
            id,
            node_type,
            name: String::new(),
            x,
            y,
            device_id: String::new(),
            device_name: String::new(),
            device_available: true,
            pid: 0,
            process_name: String::new(),
            capture_pid: 0,
            file_path: String::new(),
            volume: 1.0,
            gain_db: 0.0,
            muted: false,
            channel_map: [0, 1],
            eq_gains_db: [0.0; 5],
            sample_rate: 48_000,
            channels: 2,
            width: None,
            height: None,
            loop_playback: false,
        }
    }

    pub fn sanitize(&mut self) {
        self.volume = self.volume.clamp(0.0, 2.0);
        self.gain_db = self.gain_db.clamp(-60.0, 24.0);
        for g in &mut self.eq_gains_db {
            *g = g.clamp(-18.0, 18.0);
        }
        if !(-1..=2).contains(&self.channel_map[0]) {
            self.channel_map[0] = 0;
        }
        if !(-1..=2).contains(&self.channel_map[1]) {
            self.channel_map[1] = 1;
        }
    }

    pub fn set_eq_gain(&mut self, band: usize, db: f32) {
        if band < self.eq_gains_db.len() {
            self.eq_gains_db[band] = db.clamp(-18.0, 18.0);
        }
    }

    #[must_use]
    pub const fn spec(&self) -> NodeSpec {
        node_spec(self.node_type)
    }

    #[must_use]
    pub fn display_title(&self) -> &str {
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            self.spec().title
        } else {
            trimmed
        }
    }

    #[must_use]
    pub fn resolved_device_id(&self) -> String {
        if self.node_type == NodeType::AudioPlayer && self.device_id.is_empty() {
            format!("player://{}", self.id)
        } else {
            self.device_id.clone()
        }
    }

    #[must_use]
    pub fn to_engine_json(&self) -> serde_json::Value {
        let ch_l = if matches!(self.channel_map[0], -1..=2) {
            self.channel_map[0]
        } else {
            0
        };
        let ch_r = if matches!(self.channel_map[1], -1..=2) {
            self.channel_map[1]
        } else {
            1
        };
        let eq: Vec<f32> = self.eq_gains_db.iter().map(|v| v.clamp(-18.0, 18.0)).collect();
        serde_json::json!({
            "id": self.id,
            "type": self.node_type.as_i32(),
            "device_id": self.resolved_device_id(),
            "pid": if self.capture_pid > 0 { self.capture_pid } else { self.pid },
            "file_path": self.file_path,
            "volume": self.volume.clamp(0.0, 2.0),
            "gain_db": self.gain_db.clamp(-60.0, 24.0),
            "muted": self.muted,
            "channel_map": [ch_l, ch_r],
            "eq_gains_db": eq,
        })
    }

    #[must_use]
    pub fn to_project_json(&self) -> serde_json::Value {
        let mut obj = serde_json::json!({
            "id": self.id,
            "type": self.node_type.as_i32(),
            "type_name": self.node_type.name(),
            "name": self.name,
            "x": self.x,
            "y": self.y,
            "device_id": self.device_id,
            "device_name": self.device_name,
            "pid": self.pid,
            "process_name": self.process_name,
            "file_path": self.file_path,
            "volume": self.volume.clamp(0.0, 2.0),
            "gain_db": self.gain_db.clamp(-60.0, 24.0),
            "muted": self.muted,
            "channel_map": self.channel_map,
            "eq_gains_db": self.eq_gains_db.iter().map(|v| v.clamp(-18.0, 18.0)).collect::<Vec<_>>(),
            "sample_rate": self.sample_rate,
            "channels": self.channels,
            "loop": self.loop_playback,
        });
        if let Some(map) = obj.as_object_mut() {
            if let Some(w) = self.width {
                map.insert("width".to_owned(), serde_json::json!(w));
            }
            if let Some(h) = self.height {
                map.insert("height".to_owned(), serde_json::json!(h));
            }
        }
        obj
    }

    pub fn from_project_json(raw: &serde_json::Value) -> Result<Self, String> {
        let json_i64 = |v: &serde_json::Value| -> Option<i64> {
            v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64))
        };
        let json_u64 = |v: &serde_json::Value| -> Option<u64> {
            v.as_u64()
                .or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f.round() as u64))
        };
        let raw_type = raw
            .get("type")
            .and_then(json_i64)
            .ok_or_else(|| "Node missing integer 'type'".to_owned())? as i32;
        let type_name = raw.get("type_name").and_then(serde_json::Value::as_str);
        let dev_id_raw = raw.get("device_id").and_then(serde_json::Value::as_str).unwrap_or("");
        if type_name == Some("TTS")
            || (raw_type == 4 && (raw.get("text").is_some() || dev_id_raw.starts_with("tts://")))
        {
            return Err("Removed node type: TTS".to_owned());
        }
        let mapped_type = if type_name == Some("AUDIO_PLAYER") || raw_type == 6 {
            NodeType::AudioPlayer
        } else {
            let normalized = match raw_type {
                4 => NodeType::MicInput.as_i32(),
                202 => NodeType::SpeakerOutput.as_i32(),
                204 => NodeType::VirtualOutput.as_i32(),
                other => other,
            };
            NodeType::from_i32(normalized).ok_or_else(|| format!("Unknown node type: {raw_type}"))?
        };
        let id = raw
            .get("id")
            .and_then(json_u64)
            .ok_or_else(|| "Node missing 'id'".to_owned())?;
        let mut node = Self::new(
            id,
            mapped_type,
            raw.get("x").and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
            raw.get("y").and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32,
        );
        node.name = raw.get("name").and_then(serde_json::Value::as_str).unwrap_or("").to_owned();
        node.device_id = dev_id_raw.to_owned();
        node.device_name = raw.get("device_name").and_then(serde_json::Value::as_str).unwrap_or("").to_owned();
        node.pid = raw.get("pid").and_then(json_u64).unwrap_or(0) as u32;
        node.process_name = raw.get("process_name").and_then(serde_json::Value::as_str).unwrap_or("").to_owned();
        node.file_path = raw.get("file_path").and_then(serde_json::Value::as_str).unwrap_or("").to_owned();
        node.volume = raw.get("volume").and_then(serde_json::Value::as_f64).unwrap_or(1.0) as f32;
        node.gain_db = raw.get("gain_db").and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
        node.muted = raw.get("muted").and_then(serde_json::Value::as_bool).unwrap_or(false);
        if let Some(arr) = raw.get("channel_map").and_then(serde_json::Value::as_array) {
            if let Some(v0) = arr.first().and_then(json_i64) {
                node.channel_map[0] = v0 as i32;
            }
            if let Some(v1) = arr.get(1).and_then(json_i64) {
                node.channel_map[1] = v1 as i32;
            }
        }
        if let Some(arr) = raw.get("eq_gains_db").and_then(serde_json::Value::as_array) {
            for (i, item) in arr.iter().take(5).enumerate() {
                if let Some(v) = item.as_f64() {
                    node.eq_gains_db[i] = v as f32;
                }
            }
        }
        node.sample_rate = raw.get("sample_rate").and_then(json_u64).unwrap_or(48_000) as u32;
        node.channels = raw.get("channels").and_then(json_u64).unwrap_or(2) as u16;
        node.width = raw.get("width").and_then(serde_json::Value::as_f64).map(|v| v as f32);
        node.height = raw.get("height").and_then(serde_json::Value::as_f64).map(|v| v as f32);
        node.loop_playback = raw.get("loop").and_then(serde_json::Value::as_bool).unwrap_or(false);
        node.sanitize();
        Ok(node)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConnectionModel {
    pub src_node: u64,
    #[serde(default)]
    pub src_port: usize,
    pub dst_node: u64,
    #[serde(default)]
    pub dst_port: usize,
}
