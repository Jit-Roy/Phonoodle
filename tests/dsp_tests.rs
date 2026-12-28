use phonoodle::engine::dsp::{
    DriftController, FiveBandEq, StereoConverterResampler, StereoRingBuffer, apply_channel_map,
    apply_mono_to_stereo, apply_soft_limiter, apply_stereo_to_mono, apply_volume_ramped,
    compute_meters, compute_meters_with_decay, db_to_linear, mix_accumulate, resample_stereo,
    resample_stereo_with_state,
};
use proptest::prelude::{prop_assert, proptest};

#[test]
fn ring_buffer_write_read_skip_and_reset() {
    let rb = StereoRingBuffer::new(100);
    assert!(rb.capacity_frames() >= 100);
    assert!(rb.capacity_frames().is_power_of_two());

    let input: Vec<f32> = (0..120).map(|i| i as f32 * 0.01).collect();
    assert_eq!(rb.write(&input), 60);
    assert_eq!(rb.available_read(), 60);

    let mut out = vec![0.0f32; 40];
    assert_eq!(rb.read(&mut out), 20);
    assert!((out[0] - 0.0).abs() < 1e-6);
    assert!((out[39] - 0.39).abs() < 1e-6);
    assert_eq!(rb.available_read(), 40);

    assert_eq!(rb.skip(15), 15);
    assert_eq!(rb.available_read(), 25);

    rb.reset();
    assert_eq!(rb.available_read(), 0);
}

#[test]
fn drift_controller_nudges_around_target() {
    let mut drift = DriftController::with_deadband(960, 192, 2e-7, 0.0005);
    assert!((drift.update(960) - 1.0).abs() < 1e-12);
    assert!((drift.update(960 + 190) - 1.0).abs() < 1e-12);
    let r_low = drift.update(480);
    assert!(r_low < 1.0);
    let r_high = drift.update(1600);
    assert!(r_high > 1.0);
    assert!((drift.current_ratio() - r_high).abs() < 1e-12);

    // Transparent soft limiter below 1.0 + exact peak decay
    let mut passthrough = [0.97f32, -0.97];
    apply_soft_limiter(&mut passthrough);
    assert!((passthrough[0] - 0.97).abs() < 1e-6);
    let decayed = compute_meters_with_decay(&[0.0, 0.0], 1.0, 0.5);
    assert!((decayed.peak_left - 0.85).abs() < 1e-6);

    // StereoConverterResampler exact out & SRC
    let mut conv = StereoConverterResampler::new(48_000, 44_100);
    let need = conv.frames_needed_for_exact_out(441, 1.0);
    let src = vec![0.35f32; need * 2];
    let mut out = Vec::new();
    let consumed = conv.resample_exact_out(&src, 441, 1.0, &mut out);
    assert_eq!(out.len(), 441 * 2);
    assert!(consumed > 0 && consumed <= need);
}

#[test]
fn dsp_nodes_volume_eq_channel_ops_and_limiter() {
    let mut buf = [0.5f32, -0.5, 0.5, -0.5];
    let mut current = 0.0f32;
    apply_volume_ramped(&mut buf, 1.0, &mut current);
    assert!((current - 1.0).abs() < 1e-5);
    assert!(buf[2].abs() > buf[0].abs());

    let mut s2m = [0.6f32, 0.2, -0.4, 0.4];
    apply_stereo_to_mono(&mut s2m);
    assert!((s2m[0] - 0.4).abs() < 1e-6);
    assert!((s2m[1] - 0.4).abs() < 1e-6);
    assert!(s2m[2].abs() < 1e-6);

    let mut m2s = [0.3f32, 0.9, -0.2, 0.8];
    apply_mono_to_stereo(&mut m2s);
    assert!((m2s[0] - 0.3).abs() < 1e-6);
    assert!((m2s[1] - 0.3).abs() < 1e-6);
    assert!((m2s[2] + 0.2).abs() < 1e-6);
    assert!((m2s[3] + 0.2).abs() < 1e-6);

    let mut swapped = [0.2f32, 0.8];
    apply_channel_map(&mut swapped, 1, 0);
    assert!((swapped[0] - 0.8).abs() < 1e-6);
    assert!((swapped[1] - 0.2).abs() < 1e-6);

    let mut dst = [0.2f32, 0.3];
    mix_accumulate(&mut dst, &[0.5, -0.1]);
    assert!((dst[0] - 0.7).abs() < 1e-6);
    assert!((dst[1] - 0.2).abs() < 1e-6);

    let mut hot = [2.5f32, -3.0];
    apply_soft_limiter(&mut hot);
    assert!(hot[0] < 1.0);
    assert!(hot[1] > -1.0);

    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(-6.0206) - 0.5).abs() < 0.01);

    let meter = compute_meters(&[0.5, -0.25, -0.5, 0.25]);
    assert!((meter.peak_left - 0.5).abs() < 1e-6);
    assert!((meter.peak_right - 0.25).abs() < 1e-6);
}

#[test]
fn five_band_eq_boosts_and_attenuates_sine() {
    let mut eq = FiveBandEq::new(48_000);
    eq.update_if_needed([0.0, 0.0, 6.0, 0.0, 0.0]);
    let frames = 2048;
    let mut buf = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let s = (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin() * 0.25;
        buf.push(s);
        buf.push(s);
    }
    let before = compute_meters(&buf);
    eq.process(&mut buf);
    let after = compute_meters(&buf[frames..]);
    assert!(after.rms_left > before.rms_left * 1.4);
}

#[test]
fn resamplers_preserve_dc_and_expected_frame_counts() {
    let src = vec![0.4f32; 441 * 2];
    let out = resample_stereo(&src, 44_100, 48_000);
    assert_eq!(out.len(), 480 * 2);
    for &sample in &out {
        assert!((sample - 0.4).abs() < 0.02);
    }

    let mut phase = 0.0;
    let mut prev = [0.25, -0.25];
    let mut dst = Vec::new();
    resample_stereo_with_state(
        &[0.25, -0.25, 0.25, -0.25, 0.25, -0.25],
        1.0,
        &mut phase,
        &mut prev,
        &mut dst,
    );
    assert_eq!(dst.len(), 6);
}

#[test]
fn resampler_multi_packet_phase_continuity() {
    let mut conv = StereoConverterResampler::new(48_000, 44_100);
    let freq = 440.0f32;
    let total_packets = 12usize;
    let pkt_frames = 480usize;
    let mut all_out = Vec::new();
    let mut out_pkt = Vec::new();
    let mut phase_rad = 0.0f32;
    let dphi = 2.0 * std::f32::consts::PI * freq / 48_000.0;

    for _ in 0..total_packets {
        let mut pkt = Vec::with_capacity(pkt_frames * 2);
        for _ in 0..pkt_frames {
            let s = phase_rad.sin() * 0.5;
            pkt.push(s);
            pkt.push(s);
            phase_rad += dphi;
        }
        conv.resample_stereo(&pkt, 1.0005, &mut out_pkt);
        all_out.extend_from_slice(&out_pkt);
    }

    assert!(all_out.len() > 2000);
    // Check for discontinuities after initial warmup
    let mono: Vec<f32> = all_out.as_chunks::<2>().0.iter().map(|c| c[0]).collect();
    let max_step = mono
        .into_iter()
        .skip(32)
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_step < 0.08,
        "unexpected packet-boundary discontinuity in resampled sine: max_step={max_step}"
    );
}

proptest! {
    #[test]
    fn soft_limiter_stays_bounded(samples in proptest::collection::vec(-10.0f32..10.0f32, 0..128)) {
        let mut s = samples;
        apply_soft_limiter(&mut s);
        for v in s {
            prop_assert!(v.abs() <= 1.0001);
        }
    }
}
