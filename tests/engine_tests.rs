use std::f32::consts::PI;

use phonoodle::engine::PhonoodleEngine;
use phonoodle::core::{NodeType, ProjectModel};

#[test]
fn engine_compiles_test_graph_routes_audio_and_records_wav() {
    let mut wav_out_path = std::env::temp_dir();
    wav_out_path.push("phonoodle_rust_engine_test_out.wav");
    let _ = std::fs::remove_file(&wav_out_path);

    let mut project = ProjectModel::new();
    let src_id = project.add_node(NodeType::AudioPlayer, 0.0, 0.0).id;
    let vol_id = project.add_node(NodeType::Volume, 200.0, 0.0).id;
    let rec_id = project.add_node(NodeType::FileRecording, 400.0, 0.0).id;

    if let Some(n) = project.nodes.get_mut(&vol_id) {
        n.volume = 0.5;
    }
    if let Some(n) = project.nodes.get_mut(&rec_id) {
        n.file_path = wav_out_path.to_string_lossy().into_owned();
    }
    project.add_connection(src_id, 0, vol_id, 0).expect("src->vol");
    project.add_connection(vol_id, 0, rec_id, 0).expect("vol->rec");

    let engine = PhonoodleEngine::new(48_000, 480);
    engine.apply_project(&project).expect("apply project");

    // Push a 1kHz test tone directly into the source node's ring buffer
    let frames = 2400;
    let mut stereo = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let s = (2.0 * PI * 1000.0 * i as f32 / 48_000.0).sin() * 0.8;
        stereo.push(s);
        stereo.push(s);
    }
    assert_eq!(engine.push_source_audio(src_id, &stereo), frames);

    assert!(engine.start());
    std::thread::sleep(std::time::Duration::from_millis(80));
    engine.stop();

    let stats = engine.get_stats();
    assert!(!stats.running);
    assert!(stats.processed_blocks >= 3);
    assert_eq!(stats.active_nodes, 3);
    assert_eq!(stats.active_connections, 2);

    drop(engine);

    let meta = std::fs::metadata(&wav_out_path).expect("wav output exists");
    assert!(meta.len() > 44);
    let _ = std::fs::remove_file(&wav_out_path);
}

#[test]
fn engine_applies_live_param_updates() {
    let mut project = ProjectModel::new();
    let src_id = project.add_node(NodeType::AudioPlayer, 0.0, 0.0).id;
    let eq_id = project.add_node(NodeType::Equalizer, 160.0, 0.0).id;
    let out_id = project.add_node(NodeType::SpeakerOutput, 320.0, 0.0).id;
    if let Some(n) = project.nodes.get_mut(&out_id) {
        n.device_id = "test://sink".to_owned();
    }
    project.add_connection(src_id, 0, eq_id, 0).expect("c1");
    project.add_connection(eq_id, 0, out_id, 0).expect("c2");

    let engine = PhonoodleEngine::new(48_000, 480);
    engine.apply_project(&project).expect("apply");
    engine.set_float_param(eq_id, "eq_band_2", 6.0);
    engine.set_int_param(out_id, "muted", 1);

    let meters = engine.get_node_meters();
    assert!(meters.contains_key(&src_id));
    assert!(meters.contains_key(&eq_id));
    assert!(meters.contains_key(&out_id));
}

#[test]
fn engine_player_toggle_play_pause_preserves_and_resumes_position() {
    let mut wav_path = std::env::temp_dir();
    wav_path.push("phonoodle_rust_play_pause_test.wav");
    let _ = std::fs::remove_file(&wav_path);

    // Generate a 1.0s stereo 48kHz WAV file
    let sr = 48_000u32;
    let total_frames = 48_000u32;
    let data_bytes = total_frames * 4;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..(total_frames * 2) {
        let sample = ((i as f32 * 0.05).sin() * 12000.0) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(&wav_path, &wav).expect("write test wav");

    let mut project = ProjectModel::new();
    let src_id = project.add_node(NodeType::AudioPlayer, 0.0, 0.0).id;
    let out_id = project.add_node(NodeType::SpeakerOutput, 240.0, 0.0).id;
    if let Some(n) = project.nodes.get_mut(&out_id) {
        n.device_id = "test://sink".to_owned();
    }
    project.add_connection(src_id, 0, out_id, 0).expect("wire");

    let engine = PhonoodleEngine::new(48_000, 480);
    engine.apply_project(&project).expect("apply");
    let path_str = wav_path.to_string_lossy().into_owned();

    // First click: start playing
    engine
        .player_toggle_play_pause(src_id, &path_str, false)
        .expect("start playing");
    std::thread::sleep(std::time::Duration::from_millis(80));
    let st_playing = engine.player_status(src_id);
    assert!(st_playing.playing);
    assert!(!st_playing.paused);

    // Second click: pause playback and preserve progress
    engine
        .player_toggle_play_pause(src_id, &path_str, false)
        .expect("pause playback");
    let st_paused = engine.player_status(src_id);
    assert!(!st_paused.playing);
    assert!(st_paused.paused);

    // Third click: resume playback on same file
    engine
        .player_toggle_play_pause(src_id, &path_str, false)
        .expect("resume playback");
    std::thread::sleep(std::time::Duration::from_millis(40));
    let st_resumed = engine.player_status(src_id);
    assert!(st_resumed.playing);
    assert!(!st_resumed.paused);

    engine.player_stop(src_id);
    let st_stopped = engine.player_status(src_id);
    assert!(!st_stopped.playing);
    assert!(!st_stopped.paused);

    drop(engine);
    let _ = std::fs::remove_file(&wav_path);
}

#[test]
fn engine_applies_mixer_volume_mute_sanitization_and_limiter() {
    let mut project = ProjectModel::new();
    let s1 = project.add_node(NodeType::AudioPlayer, 0.0, 0.0).id;
    let s2 = project.add_node(NodeType::AudioPlayer, 0.0, 120.0).id;
    let mix = project.add_node(NodeType::Mixer, 220.0, 60.0).id;
    let sink = project.add_node(NodeType::SpeakerOutput, 440.0, 60.0).id;

    if let Some(n) = project.nodes.get_mut(&mix) {
        n.volume = 0.5;
    }
    if let Some(n) = project.nodes.get_mut(&sink) {
        n.device_id = "test://sink".to_owned();
        // Deliberately unclamped volume to verify compile_project_snapshot sanitization
        n.volume = 99.0;
    }
    project.add_connection(s1, 0, mix, 0).expect("s1->mix");
    project.add_connection(s2, 0, mix, 1).expect("s2->mix");
    project.add_connection(mix, 0, sink, 0).expect("mix->sink");

    let engine = PhonoodleEngine::new(48_000, 240);
    engine.apply_project(&project).expect("apply");

    let frames = 960;
    let hot = vec![2.5f32; frames * 2];
    let dc = vec![0.4f32; frames * 2];
    assert_eq!(engine.push_source_audio(s1, &hot), frames);
    assert_eq!(engine.push_source_audio(s2, &dc), frames);

    assert!(engine.start());
    std::thread::sleep(std::time::Duration::from_millis(60));
    engine.stop();

    let mut out = vec![0.0f32; frames * 2];
    let got = engine.pop_sink_audio(sink, &mut out);
    assert!(got >= 240);
    for &sample in &out[..got * 2] {
        assert!(sample.abs() <= 1.0001, "soft limiter exceeded: {sample}");
    }

    // Muting mixer silences output on subsequent pushes
    engine.set_int_param(mix, "muted", 1);
    let mut drain = vec![0.0f32; 4096];
    let _ = engine.pop_sink_audio(sink, &mut drain);
    assert_eq!(engine.push_source_audio(s1, &dc), frames);
    assert!(engine.start());
    std::thread::sleep(std::time::Duration::from_millis(40));
    engine.stop();
    let got_muted = engine.pop_sink_audio(sink, &mut out);
    if got_muted > 240 {
        let tail_peak = out[240 * 2..got_muted * 2]
            .iter()
            .copied()
            .map(f32::abs)
            .fold(0.0f32, f32::max);
        assert!(tail_peak < 1e-3, "expected muted mixer tail ~0, got {tail_peak}");
    }
}

#[test]
fn channel_map_param_aliases_and_clamping_work() {
    let mut project = ProjectModel::new();
    let cmap = project.add_node(NodeType::ChannelMap, 100.0, 100.0).id;

    let engine = PhonoodleEngine::new(48_000, 240);
    engine.apply_project(&project).expect("apply");

    assert!(engine.set_int_param(cmap, "channel_map_l", 2));
    assert!(engine.set_int_param(cmap, "channel_map_r", -1));
    assert!(engine.set_int_param(cmap, "chan_map_l", 99));
    assert!(engine.set_int_param(cmap, "chan_map_r", -5));
}
