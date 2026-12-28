#[derive(Clone, Copy, Debug, Default)]
pub struct MeterSnapshot {
    pub peak_left: f32,
    pub peak_right: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub active: bool,
}

#[must_use]
pub fn db_to_linear(db: f32) -> f32 {
    if db <= -60.0 {
        0.0
    } else {
        10.0f32.powf(db / 20.0)
    }
}

pub fn apply_volume_ramped(stereo: &mut [f32], target_gain: f32, current_gain: &mut f32) {
    let frames = stereo.len() / 2;
    if frames == 0 {
        return;
    }
    if (*current_gain - target_gain).abs() < 1e-5 {
        *current_gain = target_gain;
        if (target_gain - 1.0).abs() < 1e-5 {
            return;
        }
        for s in stereo.iter_mut() {
            *s *= target_gain;
        }
        return;
    }
    let step = (target_gain - *current_gain) / frames as f32;
    let mut g = *current_gain;
    let chunks = stereo.as_chunks_mut::<2>().0;
    for (i, pair) in chunks.iter_mut().enumerate() {
        g = if i + 1 == frames {
            target_gain
        } else {
            g + step
        };
        pair[0] *= g;
        pair[1] *= g;
    }
    *current_gain = target_gain;
}

pub fn mix_accumulate(dst_stereo: &mut [f32], src_stereo: &[f32]) {
    for (d, &s) in dst_stereo.iter_mut().zip(src_stereo.iter()) {
        *d += s;
    }
}

pub fn apply_soft_limiter(stereo: &mut [f32]) {
    for s in stereo.iter_mut() {
        let x = *s;
        if x.abs() > 1.0 {
            *s = x.tanh();
        }
    }
}

pub fn apply_stereo_to_mono(stereo: &mut [f32]) {
    for pair in stereo.as_chunks_mut::<2>().0 {
        let m = 0.5 * (pair[0] + pair[1]);
        pair[0] = m;
        pair[1] = m;
    }
}

pub fn apply_mono_to_stereo(stereo: &mut [f32]) {
    for pair in stereo.as_chunks_mut::<2>().0 {
        pair[1] = pair[0];
    }
}

pub fn apply_channel_map(stereo: &mut [f32], map_l: i32, map_r: i32) {
    for pair in stereo.as_chunks_mut::<2>().0 {
        let l = pair[0];
        let r = pair[1];
        let pick = |code: i32| match code {
            0 => l,
            1 => r,
            2 => 0.5 * (l + r),
            _ => 0.0,
        };
        pair[0] = pick(map_l);
        pair[1] = pick(map_r);
    }
}

#[must_use]
pub fn compute_meters(stereo: &[f32]) -> MeterSnapshot {
    compute_meters_with_decay(stereo, 0.0, 0.0)
}

#[must_use]
pub fn compute_meters_with_decay(stereo: &[f32], prev_peak_l: f32, prev_peak_r: f32) -> MeterSnapshot {
    let frames = stereo.len() / 2;
    if frames == 0 {
        return MeterSnapshot {
            peak_left: prev_peak_l * 0.85,
            peak_right: prev_peak_r * 0.85,
            rms_left: 0.0,
            rms_right: 0.0,
            active: (prev_peak_l * 0.85) > 1e-4 || (prev_peak_r * 0.85) > 1e-4,
        };
    }
    let mut pk_l = 0.0f32;
    let mut pk_r = 0.0f32;
    let mut sum_l = 0.0f64;
    let mut sum_r = 0.0f64;
    for pair in stereo.as_chunks::<2>().0 {
        let l = pair[0];
        let r = pair[1];
        let al = l.abs();
        let ar = r.abs();
        if al > pk_l {
            pk_l = al;
        }
        if ar > pk_r {
            pk_r = ar;
        }
        sum_l += f64::from(l) * f64::from(l);
        sum_r += f64::from(r) * f64::from(r);
    }
    let inv = 1.0 / frames as f64;
    let rms_l = (sum_l * inv).sqrt() as f32;
    let rms_r = (sum_r * inv).sqrt() as f32;
    let peak_left = pk_l.max(prev_peak_l * 0.85);
    let peak_right = pk_r.max(prev_peak_r * 0.85);
    MeterSnapshot {
        peak_left,
        peak_right,
        rms_left: rms_l,
        rms_right: rms_r,
        active: peak_left > 1e-4 || peak_right > 1e-4,
    }
}
