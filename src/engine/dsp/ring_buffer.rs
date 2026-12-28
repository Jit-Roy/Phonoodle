use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Wait-free single-producer single-consumer stereo `f32` ring buffer with zero `unsafe`.
pub struct StereoRingBuffer {
    cap_frames: usize,
    mask: usize,
    samples: Vec<AtomicU32>,
    write_pos: AtomicUsize,
    read_pos: AtomicUsize,
    underruns: AtomicU32,
    overruns: AtomicU32,
    clearing: AtomicBool,
}

impl StereoRingBuffer {
    #[must_use]
    pub fn new(min_frames: usize) -> Self {
        let cap = min_frames.max(64).next_power_of_two();
        let mut samples = Vec::with_capacity(cap * 2);
        samples.resize_with(cap * 2, || AtomicU32::new(0));
        Self {
            cap_frames: cap,
            mask: cap - 1,
            samples,
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
            underruns: AtomicU32::new(0),
            overruns: AtomicU32::new(0),
            clearing: AtomicBool::new(false),
        }
    }

    #[must_use]
    pub const fn capacity_frames(&self) -> usize {
        self.cap_frames
    }

    #[must_use]
    pub fn available_read(&self) -> usize {
        let w = self.write_pos.load(Ordering::Acquire);
        let r = self.read_pos.load(Ordering::Acquire);
        w.wrapping_sub(r).min(self.cap_frames)
    }

    #[must_use]
    pub fn available_write(&self) -> usize {
        self.cap_frames.saturating_sub(self.available_read())
    }

    pub fn write(&self, stereo: &[f32]) -> usize {
        if self.clearing.load(Ordering::Acquire) {
            return 0;
        }
        let frames = stereo.len() / 2;
        if frames == 0 {
            return 0;
        }
        let w = self.write_pos.load(Ordering::Relaxed);
        let r = self.read_pos.load(Ordering::Acquire);
        let used = w.wrapping_sub(r);
        let free = self.cap_frames.saturating_sub(used);
        let take = frames.min(free);
        if take < frames {
            self.overruns.fetch_add(1, Ordering::Relaxed);
        }
        for i in 0..take {
            let slot = ((w + i) & self.mask) * 2;
            self.samples[slot].store(stereo[i * 2].to_bits(), Ordering::Relaxed);
            self.samples[slot + 1].store(stereo[i * 2 + 1].to_bits(), Ordering::Relaxed);
        }
        self.write_pos.store(w.wrapping_add(take), Ordering::Release);
        take
    }

    pub fn read(&self, out_stereo: &mut [f32]) -> usize {
        if self.clearing.load(Ordering::Acquire) {
            out_stereo.fill(0.0);
            return 0;
        }
        let frames = out_stereo.len() / 2;
        if frames == 0 {
            return 0;
        }
        let r = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        let avail = w.wrapping_sub(r).min(self.cap_frames);
        let take = frames.min(avail);
        for i in 0..take {
            let slot = ((r + i) & self.mask) * 2;
            out_stereo[i * 2] = f32::from_bits(self.samples[slot].load(Ordering::Relaxed));
            out_stereo[i * 2 + 1] = f32::from_bits(self.samples[slot + 1].load(Ordering::Relaxed));
        }
        if take < frames {
            self.underruns.fetch_add(1, Ordering::Relaxed);
            out_stereo[take * 2..frames * 2].fill(0.0);
        }
        self.read_pos.store(r.wrapping_add(take), Ordering::Release);
        take
    }

    pub fn peek(&self, out_stereo: &mut [f32]) -> usize {
        if self.clearing.load(Ordering::Acquire) {
            out_stereo.fill(0.0);
            return 0;
        }
        let frames = out_stereo.len() / 2;
        if frames == 0 {
            return 0;
        }
        let r = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        let avail = w.wrapping_sub(r).min(self.cap_frames);
        let take = frames.min(avail);
        for i in 0..take {
            let slot = ((r + i) & self.mask) * 2;
            out_stereo[i * 2] = f32::from_bits(self.samples[slot].load(Ordering::Relaxed));
            out_stereo[i * 2 + 1] = f32::from_bits(self.samples[slot + 1].load(Ordering::Relaxed));
        }
        if take < frames {
            out_stereo[take * 2..frames * 2].fill(0.0);
        }
        take
    }

    pub fn skip(&self, frames: usize) -> usize {
        let r = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        let avail = w.wrapping_sub(r).min(self.cap_frames);
        let drop_n = frames.min(avail);
        self.read_pos.store(r.wrapping_add(drop_n), Ordering::Release);
        drop_n
    }

    pub fn reset(&self) {
        self.clearing.store(true, Ordering::Release);
        let w = self.write_pos.load(Ordering::Acquire);
        self.read_pos.store(w, Ordering::Release);
        self.clearing.store(false, Ordering::Release);
    }

    #[must_use]
    pub fn is_clearing(&self) -> bool {
        self.clearing.load(Ordering::Acquire)
    }

    pub fn record_underrun(&self) {
        self.underruns.fetch_add(1, Ordering::Relaxed);
    }

    #[must_use]
    pub fn underruns(&self) -> u32 {
        self.underruns.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn overruns(&self) -> u32 {
        self.overruns.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn xruns(&self) -> u32 {
        self.underruns() + self.overruns()
    }
}
