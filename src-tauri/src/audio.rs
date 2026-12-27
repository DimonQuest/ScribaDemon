/// Convert interleaved shared-mode audio to mono PCM16 without retaining
/// source buffers. Split fractional frames across callback boundaries.
pub struct Input {
    rate: u32,
    channels: usize,
    keep: bool,
    remaining: u32,
    sum: f64,
    level: u8,
    pcm: Vec<i16>,
}

impl Input {
    pub fn new(rate: u32, channels: usize, keep: bool) -> Self {
        assert!(rate > 0 && channels > 0);
        Self {
            rate,
            channels,
            keep,
            remaining: rate,
            sum: 0.0,
            level: 0,
            pcm: Vec::new(),
        }
    }

    pub fn push(&mut self, data: &[f32]) {
        let mut peak = 0f32;
        for frame in data.chunks_exact(self.channels) {
            let mono = (frame.iter().sum::<f32>() / self.channels as f32).clamp(-1., 1.);
            peak = peak.max(mono.abs());
            if !self.keep {
                continue;
            }
            let mut width = 16_000;
            while width > 0 {
                let taken = width.min(self.remaining);
                self.sum += mono as f64 * taken as f64;
                width -= taken;
                self.remaining -= taken;
                if self.remaining == 0 {
                    self.pcm
                        .push((self.sum / self.rate as f64 * 32768.).round() as i16);
                    self.remaining = self.rate;
                    self.sum = 0.;
                }
            }
        }
        self.level = (peak * 100.).round() as u8;
    }

    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn samples(&self) -> &[i16] {
        &self.pcm
    }
}
