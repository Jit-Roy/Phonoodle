use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    fn process_stereo(&mut self, stereo: &mut [f32]) {
        for pair in stereo.as_chunks_mut::<2>().0 {
            let xl = pair[0];
            let yl = self.b0 * xl + self.z1_l;
            self.z1_l = self.b1 * xl - self.a1 * yl + self.z2_l;
            self.z2_l = self.b2 * xl - self.a2 * yl;
            pair[0] = yl;

            let xr = pair[1];
            let yr = self.b0 * xr + self.z1_r;
            self.z1_r = self.b1 * xr - self.a1 * yr + self.z2_r;
            self.z2_r = self.b2 * xr - self.a2 * yr;
            pair[1] = yr;
        }
    }
}

fn calc_shelf(bq: &mut BiquadState, high: bool, fs: f32, f0: f32, db_gain: f32, slope: f32) {
    let amp = 10.0f32.powf(db_gain / 40.0);
    let w0 = 2.0 * PI * f0 / fs;
    let cw = w0.cos();
    let sw = w0.sin();
    let alpha = (sw / 2.0) * ((amp + 1.0 / amp) * (1.0 / slope - 1.0) + 2.0).max(0.0).sqrt();
    let two_sqrt_a_alpha = 2.0 * amp.sqrt() * alpha;

    let (b0, b1, b2, a0, a1, a2) = if !high {
        (
            amp * ((amp + 1.0) - (amp - 1.0) * cw + two_sqrt_a_alpha),
            2.0 * amp * ((amp - 1.0) - (amp + 1.0) * cw),
            amp * ((amp + 1.0) - (amp - 1.0) * cw - two_sqrt_a_alpha),
            (amp + 1.0) + (amp - 1.0) * cw + two_sqrt_a_alpha,
            -2.0 * ((amp - 1.0) + (amp + 1.0) * cw),
            (amp + 1.0) + (amp - 1.0) * cw - two_sqrt_a_alpha,
        )
    } else {
        (
            amp * ((amp + 1.0) + (amp - 1.0) * cw + two_sqrt_a_alpha),
            -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cw),
            amp * ((amp + 1.0) + (amp - 1.0) * cw - two_sqrt_a_alpha),
            (amp + 1.0) - (amp - 1.0) * cw + two_sqrt_a_alpha,
            2.0 * ((amp - 1.0) - (amp + 1.0) * cw),
            (amp + 1.0) - (amp - 1.0) * cw - two_sqrt_a_alpha,
        )
    };
    bq.b0 = b0 / a0;
    bq.b1 = b1 / a0;
    bq.b2 = b2 / a0;
    bq.a1 = a1 / a0;
    bq.a2 = a2 / a0;
}

fn calc_peaking(bq: &mut BiquadState, fs: f32, f0: f32, db_gain: f32, q: f32) {
    let amp = 10.0f32.powf(db_gain / 40.0);
    let w0 = 2.0 * PI * f0 / fs;
    let cw = w0.cos();
    let sw = w0.sin();
    let alpha = sw / (2.0 * q);

    let b0 = 1.0 + alpha * amp;
    let b1 = -2.0 * cw;
    let b2 = 1.0 - alpha * amp;
    let a0 = 1.0 + alpha / amp;
    let a1 = -2.0 * cw;
    let a2 = 1.0 - alpha / amp;

    bq.b0 = b0 / a0;
    bq.b1 = b1 / a0;
    bq.b2 = b2 / a0;
    bq.a1 = a1 / a0;
    bq.a2 = a2 / a0;
}

#[derive(Clone, Debug)]
pub struct FiveBandEq {
    sample_rate: u32,
    bands: [BiquadState; 5],
    last_gains: [f32; 5],
    dirty: bool,
}

impl Default for FiveBandEq {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl FiveBandEq {
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        let mut eq = Self {
            sample_rate: sample_rate.max(8_000),
            bands: [BiquadState::default(); 5],
            last_gains: [0.0; 5],
            dirty: true,
        };
        eq.prepare(sample_rate);
        eq
    }

    pub fn prepare(&mut self, sample_rate: u32) {
        self.sample_rate = if sample_rate > 0 { sample_rate } else { 48_000 };
        for band in &mut self.bands {
            band.reset();
        }
        self.dirty = true;
    }

    pub fn update_if_needed(&mut self, target_gains_db: [f32; 5]) {
        let changed = self.dirty
            || target_gains_db
                .iter()
                .zip(self.last_gains.iter())
                .any(|(t, l)| (t - l).abs() > 0.05);
        if !changed {
            return;
        }
        self.last_gains = target_gains_db;
        self.dirty = false;
        let fs = self.sample_rate as f32;
        calc_shelf(&mut self.bands[0], false, fs, 100.0, self.last_gains[0], 0.707);
        calc_peaking(&mut self.bands[1], fs, 350.0, self.last_gains[1], 1.0);
        calc_peaking(&mut self.bands[2], fs, 1000.0, self.last_gains[2], 1.0);
        calc_peaking(&mut self.bands[3], fs, 3500.0, self.last_gains[3], 1.0);
        calc_shelf(&mut self.bands[4], true, fs, 10000.0, self.last_gains[4], 0.707);
    }

    pub fn process(&mut self, stereo: &mut [f32]) {
        for (i, band) in self.bands.iter_mut().enumerate() {
            if self.last_gains[i].abs() > 0.05 {
                band.process_stereo(stereo);
            }
        }
    }
}
