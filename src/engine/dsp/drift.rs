/// Proportional buffer drift controller matching C++ `af::BufferDriftController` (`drift_controller.hpp`).
/// Returns exact `1.0` inside `[target - deadband, target + deadband]` and clamps trim outside the
/// deadband to `[-max_drift, +max_drift]` (default `±0.0005` = ±500 ppm).
#[derive(Clone, Debug)]
pub struct DriftController {
    target_fill: usize,
    deadband: usize,
    gain: f64,
    max_drift: f64,
    last_ratio: f64,
}

impl DriftController {
    #[must_use]
    pub fn new(target_fill: usize) -> Self {
        let deadband = (target_fill / 4).max(192);
        Self::with_deadband(target_fill, deadband, 2e-7, 0.0005)
    }

    #[must_use]
    pub const fn with_deadband(
        target_fill: usize,
        deadband: usize,
        gain: f64,
        max_drift: f64,
    ) -> Self {
        Self {
            target_fill,
            deadband,
            gain,
            max_drift,
            last_ratio: 1.0,
        }
    }

    pub fn configure(&mut self, target_fill: usize, deadband: usize, gain: f64, max_drift: f64) {
        self.target_fill = target_fill;
        self.deadband = deadband;
        self.gain = gain;
        self.max_drift = max_drift;
        self.last_ratio = 1.0;
    }

    pub fn update(&mut self, current_fill_frames: usize) -> f64 {
        let low = self.target_fill.saturating_sub(self.deadband);
        let high = self.target_fill.saturating_add(self.deadband);
        if current_fill_frames >= low && current_fill_frames <= high {
            self.last_ratio = 1.0;
            return 1.0;
        }
        let err = current_fill_frames as f64 - self.target_fill as f64;
        let trim = (err * self.gain).clamp(-self.max_drift, self.max_drift);
        self.last_ratio = 1.0 + trim;
        self.last_ratio
    }

    #[must_use]
    pub const fn current_ratio(&self) -> f64 {
        self.last_ratio
    }
}
