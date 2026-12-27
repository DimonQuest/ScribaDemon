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
    suppress: bool,
    pause: Option<usize>,
    voiced: usize,
    quiet: usize,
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
            suppress: false,
            pause: None,
            voiced: 0,
            quiet: 0,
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
                    if self.pause.is_some() && self.pcm.len().is_multiple_of(320) {
                        self.analyze();
                    }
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
impl Input {
    pub fn processing(mut self, suppress: bool, seconds: Option<u8>) -> Self {
        self.suppress = suppress;
        self.pause = seconds.filter(|s| *s >= 2).map(|s| s as usize * 50);
        self
    }
    fn analyze(&mut self) {
        // 20 ms frames, RMS threshold near -44 dBFS.
        let energy: i64 = self.pcm[self.pcm.len() - 320..]
            .iter()
            .map(|&s| i64::from(s).pow(2))
            .sum();
        if energy > 320 * 200 * 200 {
            self.voiced += 1;
            self.quiet = 0;
        } else {
            if self.voiced < 3 {
                self.voiced = 0;
            }
            self.quiet += 1;
        }
    }
    pub fn finished(&self) -> bool {
        self.voiced >= 3 && self.pause.is_some_and(|p| self.quiet >= p)
    }
}
#[test]
fn suppresses_quiet_noise_but_preserves_quiet_syllables_near_speech() {
    let mut input = Input::new(16000, 1, true).processing(true, None);
    let noise: Vec<f32> = (0..8000)
        .map(|i| if i % 2 == 0 { 0.003 } else { -0.003 })
        .collect();
    input.push(&noise);
    input.push(&[0.15; 1600]);
    input.push(&noise);
    input.finish();
    let pcm = input.samples();
    assert!(pcm[0].abs() < 50);
    assert_eq!(pcm[7999], -98);
    assert_eq!(pcm[9600], 98);
    assert!(pcm[17599].abs() < 50);
}
impl Input {
    pub fn finish(&mut self) {
        if !self.suppress {
            return;
        }
        // Preserve 200ms of context either side of every loud frame.
        let mut keep = vec![false; self.pcm.len().div_ceil(320)];
        let length = keep.len();
        for (i, frame) in self.pcm.chunks(320).enumerate() {
            if frame.iter().any(|s| s.unsigned_abs() > 200) {
                keep[i.saturating_sub(10)..(i + 11).min(length)].fill(true);
            }
        }
        // Ramp over 5ms to avoid sharp transitions.
        let mut gain = 0.25_f32;
        for (keep, frame) in keep.into_iter().zip(self.pcm.chunks_mut(320)) {
            let target = if keep { 1.0 } else { 0.25 };
            for sample in frame {
                gain += (target - gain).clamp(-0.01, 0.01);
                *sample = (*sample as f32 * gain).round() as i16;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_ends_speech_only_after_configured_pause() {
        for seconds in [None, Some(2)] {
            let mut input = Input::new(16000, 1, true).processing(false, seconds);
            input.push(&vec![0.; 48000]);
            assert!(!input.finished());
            input.push(&[0.2; 1600]);
            input.push(&vec![0.; 16000]);
            assert!(!input.finished());
            input.push(&[0.2; 1600]);
            input.push(&vec![0.; 31999]);
            assert!(!input.finished());
            input.push(&[0.]);
            assert_eq!(input.finished(), seconds.is_some());
        }
    }
}
