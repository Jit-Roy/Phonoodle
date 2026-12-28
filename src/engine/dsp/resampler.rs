use std::f64::consts::PI;

fn catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

fn blackman_sinc_fir(orig_sr: u32, target_sr: u32) -> Vec<f32> {
    let taps = 31usize;
    let cutoff = 0.45 * target_sr as f64 / orig_sr as f64;
    let half = (taps - 1) as f64 * 0.5;
    let mut fir = Vec::with_capacity(taps);
    let mut sum = 0.0f64;
    for i in 0..taps {
        let k = i as f64 - half;
        let sinc = if k.abs() < 1e-9 {
            2.0 * cutoff
        } else {
            (2.0 * PI * cutoff * k).sin() / (PI * k)
        };
        let win = 0.42
            - 0.5 * (2.0 * PI * i as f64 / (taps - 1) as f64).cos()
            + 0.08 * (4.0 * PI * i as f64 / (taps - 1) as f64).cos();
        let val = sinc * win;
        fir.push(val as f32);
        sum += val;
    }
    if sum.abs() > 1e-12 {
        for v in &mut fir {
            *v = (*v as f64 / sum) as f32;
        }
    }
    fir
}

fn convolve_stereo_in_place(stereo: &[f32], fir: &[f32]) -> Vec<f32> {
    let frames = stereo.len() / 2;
    let half = fir.len() / 2;
    let mut out = vec![0.0f32; frames * 2];
    for i in 0..frames {
        let mut acc_l = 0.0f32;
        let mut acc_r = 0.0f32;
        for (k, &coeff) in fir.iter().enumerate() {
            let src_idx = (i as isize + k as isize - half as isize).clamp(0, frames as isize - 1) as usize;
            acc_l += stereo[src_idx * 2] * coeff;
            acc_r += stereo[src_idx * 2 + 1] * coeff;
        }
        out[i * 2] = acc_l;
        out[i * 2 + 1] = acc_r;
    }
    out
}

/// Offline high-quality interleaved stereo resampler (Blackman-sinc lowpass + Catmull-Rom cubic).
#[must_use]
pub fn resample_stereo(stereo: &[f32], orig_sr: u32, target_sr: u32) -> Vec<f32> {
    let in_frames = stereo.len() / 2;
    if orig_sr == 0 || target_sr == 0 || orig_sr == target_sr || in_frames == 0 {
        return stereo.to_vec();
    }
    let filtered = if orig_sr as f64 > target_sr as f64 * 1.05 && in_frames >= 31 {
        let fir = blackman_sinc_fir(orig_sr, target_sr);
        convolve_stereo_in_place(stereo, &fir)
    } else {
        stereo.to_vec()
    };

    let out_frames = ((in_frames as f64 * target_sr as f64) / orig_sr as f64)
        .round()
        .max(1.0) as usize;
    let step = orig_sr as f64 / target_sr as f64;
    let mut out = Vec::with_capacity(out_frames * 2);
    let max_idx = in_frames.saturating_sub(1);
    for o in 0..out_frames {
        let pos = (o as f64 * step).clamp(0.0, max_idx as f64);
        let idx = pos.floor() as usize;
        let t = (pos - idx as f64) as f32;
        let i0 = idx.saturating_sub(1);
        let i1 = idx.min(max_idx);
        let i2 = (idx + 1).min(max_idx);
        let i3 = (idx + 2).min(max_idx);
        out.push(catmull_rom(
            filtered[i0 * 2],
            filtered[i1 * 2],
            filtered[i2 * 2],
            filtered[i3 * 2],
            t,
        ));
        out.push(catmull_rom(
            filtered[i0 * 2 + 1],
            filtered[i1 * 2 + 1],
            filtered[i2 * 2 + 1],
            filtered[i3 * 2 + 1],
            t,
        ));
    }
    out
}

/// Real-time fractional linear resampler used by live WASAPI capture endpoints with drift compensation.
pub fn resample_stereo_with_state(
    src_stereo: &[f32],
    ratio: f64,
    phase: &mut f64,
    prev_sample: &mut [f32; 2],
    out_stereo: &mut Vec<f32>,
) {
    let in_frames = src_stereo.len() / 2;
    out_stereo.clear();
    if in_frames == 0 || ratio <= 0.0 {
        return;
    }
    let mut p = *phase;
    while p < in_frames as f64 {
        let idx = p.floor() as isize;
        let frac = (p - idx as f64) as f32;
        let (l0, r0) = if idx < 0 {
            (prev_sample[0], prev_sample[1])
        } else {
            let i = (idx as usize).min(in_frames - 1);
            (src_stereo[i * 2], src_stereo[i * 2 + 1])
        };
        let i1 = ((idx + 1).max(0) as usize).min(in_frames - 1);
        let (l1, r1) = (src_stereo[i1 * 2], src_stereo[i1 * 2 + 1]);
        out_stereo.push(l0 + (l1 - l0) * frac);
        out_stereo.push(r0 + (r1 - r0) * frac);
        p += ratio;
    }
    *phase = p - in_frames as f64;
    let last = in_frames - 1;
    *prev_sample = [src_stereo[last * 2], src_stereo[last * 2 + 1]];
}

const SINC_RADIUS: usize = 4;

fn sinc_f32(x: f32) -> f32 {
    if x.abs() < 1e-6 {
        return 1.0;
    }
    let px = std::f32::consts::PI * x;
    px.sin() / px
}

fn blackman_f32(x: f32, radius: f32) -> f32 {
    let t = x / radius;
    if t.abs() >= 1.0 {
        return 0.0;
    }
    let pi = std::f32::consts::PI;
    0.42 + 0.5 * (pi * t).cos() + 0.08 * (2.0 * pi * t).cos()
}

fn hermite_cubic(ym1: f32, y0: f32, y1: f32, y2: f32, t: f32) -> f32 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * t + c2) * t + c1) * t + c0
}

/// Real-time windowed-sinc + Hermite-cubic stereo resampler matching C++ `af::StereoConverterResampler`.
#[derive(Clone, Debug)]
pub struct StereoConverterResampler {
    src_rate: u32,
    dst_rate: u32,
    base_ratio: f64,
    phase: f64,
    prev_l: [f32; SINC_RADIUS],
    prev_r: [f32; SINC_RADIUS],
    has_prev: bool,
}

impl StereoConverterResampler {
    #[must_use]
    pub fn new(src_rate: u32, dst_rate: u32) -> Self {
        let s = if src_rate > 0 { src_rate } else { 48_000 };
        let d = if dst_rate > 0 { dst_rate } else { 48_000 };
        Self {
            src_rate: s,
            dst_rate: d,
            base_ratio: f64::from(s) / f64::from(d),
            phase: 0.0,
            prev_l: [0.0; SINC_RADIUS],
            prev_r: [0.0; SINC_RADIUS],
            has_prev: false,
        }
    }

    pub fn configure(&mut self, src_rate: u32, dst_rate: u32) {
        self.src_rate = if src_rate > 0 { src_rate } else { 48_000 };
        self.dst_rate = if dst_rate > 0 { dst_rate } else { 48_000 };
        self.base_ratio = f64::from(self.src_rate) / f64::from(self.dst_rate);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.prev_l = [0.0; SINC_RADIUS];
        self.prev_r = [0.0; SINC_RADIUS];
        self.has_prev = false;
    }

    #[must_use]
    pub fn is_phase_zero(&self) -> bool {
        self.phase.abs() < 1e-4
    }

    fn init_history(&mut self, l: f32, r: f32) {
        self.prev_l.fill(l);
        self.prev_r.fill(r);
        self.has_prev = true;
    }

    fn update_history(&mut self, in_stereo: &[f32], count_frames: usize) {
        if count_frames == 0 {
            return;
        }
        if count_frames >= SINC_RADIUS {
            for i in 0..SINC_RADIUS {
                let src_idx = count_frames - SINC_RADIUS + i;
                self.prev_l[i] = in_stereo[src_idx * 2];
                self.prev_r[i] = in_stereo[src_idx * 2 + 1];
            }
        } else {
            let shift = SINC_RADIUS - count_frames;
            for i in 0..shift {
                self.prev_l[i] = self.prev_l[i + count_frames];
                self.prev_r[i] = self.prev_r[i + count_frames];
            }
            for i in 0..count_frames {
                self.prev_l[shift + i] = in_stereo[i * 2];
                self.prev_r[shift + i] = in_stereo[i * 2 + 1];
            }
        }
        self.has_prev = true;
    }

    fn get_sample(&self, in_stereo: &[f32], in_frames: usize, idx: isize) -> (f32, f32) {
        if idx < 0 {
            let h_idx = SINC_RADIUS as isize + idx;
            let safe_h = h_idx.max(0).min((SINC_RADIUS - 1) as isize) as usize;
            (self.prev_l[safe_h], self.prev_r[safe_h])
        } else if idx as usize >= in_frames {
            let last = in_frames.saturating_sub(1);
            (in_stereo[last * 2], in_stereo[last * 2 + 1])
        } else {
            let u = idx as usize;
            (in_stereo[u * 2], in_stereo[u * 2 + 1])
        }
    }

    fn interpolate_cubic(&self, in_stereo: &[f32], in_frames: usize, idx: isize, frac: f32) -> (f32, f32) {
        let (lm1, rm1) = self.get_sample(in_stereo, in_frames, idx - 1);
        let (l0, r0) = self.get_sample(in_stereo, in_frames, idx);
        let (l1, r1) = self.get_sample(in_stereo, in_frames, idx + 1);
        let (l2, r2) = self.get_sample(in_stereo, in_frames, idx + 2);
        (
            hermite_cubic(lm1, l0, l1, l2, frac),
            hermite_cubic(rm1, r0, r1, r2, frac),
        )
    }

    fn interpolate_sinc(
        &self,
        in_stereo: &[f32],
        in_frames: usize,
        idx: isize,
        frac: f32,
        cutoff: f32,
    ) -> (f32, f32) {
        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        let mut weight_sum = 0.0f32;
        for j in -3..=4isize {
            let x = j as f32 - frac;
            let w = sinc_f32(x * cutoff) * blackman_f32(x, 4.0) * cutoff;
            let (sl, sr) = self.get_sample(in_stereo, in_frames, idx + j);
            sum_l += w * sl;
            sum_r += w * sr;
            weight_sum += w;
        }
        if weight_sum.abs() > 1e-6 {
            let inv = 1.0 / weight_sum;
            (sum_l * inv, sum_r * inv)
        } else {
            self.get_sample(in_stereo, in_frames, idx)
        }
    }

    pub fn resample_stereo(
        &mut self,
        in_stereo: &[f32],
        drift_adjust: f64,
        out_stereo: &mut Vec<f32>,
    ) -> usize {
        out_stereo.clear();
        let in_frames = in_stereo.len() / 2;
        if in_frames == 0 {
            return 0;
        }
        if self.src_rate == self.dst_rate
            && (drift_adjust - 1.0).abs() < 1e-6
            && self.is_phase_zero()
        {
            self.phase = 0.0;
            out_stereo.extend_from_slice(&in_stereo[..in_frames * 2]);
            self.update_history(in_stereo, in_frames);
            return in_frames;
        }

        let step = self.base_ratio * drift_adjust;
        if step <= 0.0 {
            return 0;
        }
        if !self.has_prev {
            self.init_history(in_stereo[0], in_stereo[1]);
        }

        let use_sinc = self.src_rate != self.dst_rate;
        let lookahead = if use_sinc { 4.0 } else { 2.0 };
        let limit = if (in_frames as f64) > lookahead {
            in_frames as f64 - lookahead
        } else {
            0.0
        };
        let cutoff = if use_sinc {
            if step > 1.0 { (0.95 / step) as f32 } else { 0.95 }
        } else {
            1.0
        };
        let mut pos = self.phase;
        while pos < limit {
            let idx = pos.floor() as isize;
            let frac = (pos - idx as f64) as f32;
            let (ol, or_s) = if use_sinc {
                self.interpolate_sinc(in_stereo, in_frames, idx, frac, cutoff)
            } else {
                self.interpolate_cubic(in_stereo, in_frames, idx, frac)
            };
            out_stereo.push(ol);
            out_stereo.push(or_s);
            pos += step;
        }
        self.update_history(in_stereo, in_frames);
        self.phase = pos - in_frames as f64;
        out_stereo.len() / 2
    }

    #[must_use]
    pub fn frames_needed_for_exact_out(&self, out_frames: usize, drift_adjust: f64) -> usize {
        if out_frames == 0 {
            return 0;
        }
        if self.src_rate == self.dst_rate
            && (drift_adjust - 1.0).abs() < 1e-6
            && self.is_phase_zero()
        {
            return out_frames;
        }
        let step = self.base_ratio * drift_adjust;
        let last_pos = self.phase + (out_frames - 1) as f64 * step;
        let last_idx = last_pos.floor() as isize;
        let min_read = if last_idx >= 0 {
            last_idx as usize + SINC_RADIUS + 1
        } else {
            SINC_RADIUS
        };
        let end_pos = self.phase + out_frames as f64 * step;
        let consumed = if end_pos > 0.0 {
            end_pos.floor() as usize
        } else {
            0
        };
        min_read.max(consumed)
    }

    /// Produces up to `out_frames` output frames into `out_stereo` and returns consumed input frames.
    pub fn resample_exact_out(
        &mut self,
        in_stereo: &[f32],
        out_frames: usize,
        drift_adjust: f64,
        out_stereo: &mut Vec<f32>,
    ) -> usize {
        out_stereo.clear();
        let in_frames = in_stereo.len() / 2;
        if out_frames == 0 || in_frames == 0 {
            return 0;
        }
        if self.src_rate == self.dst_rate
            && (drift_adjust - 1.0).abs() < 1e-6
            && self.is_phase_zero()
        {
            self.phase = 0.0;
            let n = in_frames.min(out_frames);
            out_stereo.extend_from_slice(&in_stereo[..n * 2]);
            self.update_history(in_stereo, n);
            return n;
        }

        let step = self.base_ratio * drift_adjust;
        if !self.has_prev {
            self.init_history(in_stereo[0], in_stereo[1]);
        }

        let use_sinc = self.src_rate != self.dst_rate;
        let cutoff = if use_sinc {
            if step > 1.0 { (0.95 / step) as f32 } else { 0.95 }
        } else {
            1.0
        };
        let mut pos = self.phase;
        for _ in 0..out_frames {
            let idx = pos.floor() as isize;
            let frac = (pos - idx as f64) as f32;
            let (ol, or_s) = if use_sinc {
                self.interpolate_sinc(in_stereo, in_frames, idx, frac, cutoff)
            } else {
                self.interpolate_cubic(in_stereo, in_frames, idx, frac)
            };
            out_stereo.push(ol);
            out_stereo.push(or_s);
            pos += step;
        }

        let consumed = if pos > 0.0 {
            in_frames.min(pos.floor() as usize)
        } else {
            0
        };
        if consumed > 0 {
            self.update_history(in_stereo, consumed);
        }
        self.phase = pos - consumed as f64;
        consumed
    }
}
