use std::f64::consts::PI;

const OUTPUT_RATE: u32 = 16_000;
const HALF_TAPS: usize = 8;
const TAPS: usize = HALF_TAPS * 2 + 1;

struct SincKernel {
    weights: [f64; TAPS],
    norm: f64,
}

impl SincKernel {
    fn new(cutoff: f64, fraction: f64) -> Self {
        let mut norm = 0.;
        let weights = std::array::from_fn(|i| {
            let x = (i as f64 - HALF_TAPS as f64) - fraction;
            let arg = PI * cutoff * x;
            let sinc = if x.abs() < 1e-9 { 1. } else { arg.sin() / arg };
            let window = 0.5 * (1. + (PI * x / (HALF_TAPS + 1) as f64).cos());
            let weight = sinc * window;
            norm += weight;
            weight
        });
        Self { weights, norm }
    }

    fn sample(&self, input: &[f32]) -> f32 {
        let mut acc = 0.;
        for (&value, &weight) in input[..TAPS].iter().zip(&self.weights) {
            acc += f64::from(value) * weight;
        }
        if self.norm.abs() > 1e-9 {
            (acc / self.norm) as f32
        } else {
            0.
        }
    }
}

/// Stateful, anti-aliased windowed-sinc resampler that converts arbitrary-rate interleaved
/// microphone callbacks (e.g. 48 kHz / 44.1 kHz stereo WASAPI) into clean 16 kHz mono f32 PCM
/// with continuous phase across callback boundaries (zero clicks, zero aliasing).
pub struct Resampler16k {
    src_rate: u32,
    channels: usize,
    step: f64,
    phase: f64,
    /// Rolling mono input history to support the windowed-sinc kernel across chunks
    buf: Vec<f32>,
    kernels: Vec<SincKernel>,
    cutoff_ratio: f64,
    /// Sticky mono-in-stereo channel lock (determined once after 200ms of audio, never flipping per callback!)
    locked_channel: Option<Option<usize>>,
    calib_frames: usize,
    calib_e0: f64,
    calib_e1: f64,
    /// 1-pole 80 Hz DC-blocking high-pass filter state on the 16 kHz output
    hp_prev_x: f32,
    hp_prev_y: f32,
}

impl Resampler16k {
    pub fn new(src_rate: u32, channels: usize) -> Self {
        let src_rate = src_rate.max(8000);
        let channels = channels.max(1);
        let step = f64::from(src_rate) / f64::from(OUTPUT_RATE);
        // Cutoff at 0.90 of the Nyquist limit of the lower rate to eliminate aliasing cleanly
        let cutoff_ratio = if src_rate > 16000 { 0.90 / step } else { 0.95 };
        // The filter repeats after 16000 / gcd(rate, 16000) output samples.
        // One phase covers 48 kHz, 160 cover 44.1 kHz. Bound memory for unusual
        // devices by evaluating their exact phases directly instead of rounding.
        let (mut a, mut b) = (src_rate, OUTPUT_RATE);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let phases = OUTPUT_RATE / a;
        let kernels = if src_rate != OUTPUT_RATE && phases <= 320 {
            // Keep the right endpoint too. A phase just below 1.0 still uses
            // the previous 17-sample window, not phase zero of the next one.
            (0..=phases)
                .map(|p| SincKernel::new(cutoff_ratio, f64::from(p) / f64::from(phases)))
                .collect()
        } else {
            Vec::new()
        };
        Self {
            src_rate,
            channels,
            step,
            phase: HALF_TAPS as f64,
            buf: vec![0.0f32; HALF_TAPS * 2],
            kernels,
            cutoff_ratio,
            locked_channel: if channels == 1 { Some(Some(0)) } else { None },
            calib_frames: 0,
            calib_e0: 0.0,
            calib_e1: 0.0,
            hp_prev_x: 0.0,
            hp_prev_y: 0.0,
        }
    }

    #[inline]
    fn highpass_16k(&mut self, x: f32) -> f32 {
        // 1-pole DC blocker / ~80 Hz high-pass at 16 kHz (R = 0.969) removes analog mic DC bias & 50/60 Hz hum
        let y = 0.969 * (self.hp_prev_y + x - self.hp_prev_x);
        self.hp_prev_x = x;
        self.hp_prev_y = if y.is_finite() { y } else { 0.0 };
        self.hp_prev_y.clamp(-1.0, 1.0)
    }

    pub fn push_interleaved(&mut self, interleaved: &[f32]) -> Vec<f32> {
        let frames = interleaved.len() / self.channels;
        if frames == 0 {
            return Vec::new();
        }

        // Fast-path when mic is already 16 kHz mono
        if self.src_rate == 16000 && self.channels == 1 {
            return interleaved
                .iter()
                .map(|&s| {
                    let clean = if s.is_finite() {
                        s.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    self.highpass_16k(clean)
                })
                .collect();
        }

        // Convert interleaved multi-channel to clean mono with ZERO per-callback channel flipping.
        self.buf.reserve(frames);
        if self.channels == 1 {
            for &s in interleaved {
                self.buf.push(if s.is_finite() {
                    s.clamp(-1.0, 1.0)
                } else {
                    0.0
                });
            }
        } else {
            if self.locked_channel.is_none() {
                for i in 0..frames {
                    let s0 = interleaved[i * self.channels] as f64;
                    let s1 = interleaved[i * self.channels + 1] as f64;
                    if s0.is_finite() {
                        self.calib_e0 += s0 * s0;
                    }
                    if s1.is_finite() {
                        self.calib_e1 += s1 * s1;
                    }
                }
                self.calib_frames += frames;
                // Lock channel mode once after ~200ms of audio so we never inject 100 Hz switching clicks
                if self.calib_frames >= (self.src_rate as usize / 5).max(1600) {
                    let chosen = if self.calib_e1 > 1e-9 && self.calib_e0 < self.calib_e1 * 1e-4 {
                        Some(1)
                    } else if self.calib_e0 > 1e-9 && self.calib_e1 < self.calib_e0 * 1e-4 {
                        Some(0)
                    } else {
                        None
                    };
                    self.locked_channel = Some(chosen);
                }
            }
            let mode = self.locked_channel.unwrap_or(None);
            for i in 0..frames {
                let v = match mode {
                    Some(c) => interleaved[i * self.channels + c],
                    None => {
                        let mut sum = 0.0f32;
                        for c in 0..self.channels {
                            sum += interleaved[i * self.channels + c];
                        }
                        sum / self.channels as f32
                    }
                };
                self.buf.push(if v.is_finite() {
                    v.clamp(-1.0, 1.0)
                } else {
                    0.0
                });
            }
        }

        if self.src_rate == 16000 {
            let start = HALF_TAPS * 2;
            let mut raw = Vec::with_capacity(frames);
            for i in start..self.buf.len() {
                raw.push(self.highpass_16k(self.buf[i]));
            }
            self.buf.truncate(start);
            return raw;
        }

        let mut out = Vec::with_capacity((frames as f64 / self.step).ceil() as usize + 2);
        let limit = self.buf.len().saturating_sub(HALF_TAPS + 1) as f64;
        let phases = self.kernels.len().saturating_sub(1);

        while self.phase < limit {
            let center = self.phase as usize;
            let input = &self.buf[center - HALF_TAPS..];
            let fraction = self.phase - center as f64;
            let sample = if phases == 0 {
                SincKernel::new(self.cutoff_ratio, fraction).sample(input)
            } else {
                let index = (fraction * phases as f64).round() as usize;
                self.kernels[index].sample(input)
            };
            out.push(self.highpass_16k(sample.clamp(-1.0, 1.0)));
            self.phase += self.step;
        }

        // Keep only the required lookback tail in `self.buf` and shift `self.phase` accordingly
        let consume = self.phase as usize - HALF_TAPS;
        if consume > 0 && consume < self.buf.len() {
            self.buf.drain(0..consume);
            self.phase -= consume as f64;
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_filters_match_direct_evaluation_at_callback_boundaries() {
        for rate in [
            8000, 16000, 22050, 24000, 32000, 44100, 48000, 88200, 96000, 192000, 47999,
        ] {
            let mut cached = Resampler16k::new(rate, 1);
            let mut direct = Resampler16k::new(rate, 1);
            direct.kernels.clear();
            if matches!(rate, 44100 | 48000) {
                assert!(!cached.kernels.is_empty());
            }
            let samples: Vec<_> = (0..6400).map(|i| ((i as f32 * 0.35).sin()) * 0.8).collect();
            for chunk in samples.chunks(137) {
                let actual = cached.push_interleaved(chunk);
                let expected = direct.push_interleaved(chunk);
                assert_eq!(actual.len(), expected.len());
                for (a, b) in actual.iter().zip(&expected) {
                    assert!((a - b).abs() < 1e-6, "rate {rate}, {a} vs {b}");
                    if rate % 8000 == 0 {
                        assert_eq!(a.to_bits(), b.to_bits());
                    }
                }
            }
        }
    }

    #[test]
    fn multichannel_passthrough_keeps_dc_filter_and_channel_lock() {
        let mut stereo = Resampler16k::new(16000, 2);
        let mut mono = Resampler16k::new(16000, 1);
        let samples: Vec<_> = (0..4800).map(|i| (i as f32 * 0.05).sin()).collect();
        for chunk in samples.chunks(320) {
            let interleaved: Vec<_> = chunk.iter().flat_map(|&x| [x, x]).collect();
            assert_eq!(
                stereo.push_interleaved(&interleaved),
                mono.push_interleaved(chunk)
            );
        }
    }

    #[test]
    fn resamples_48k_sine_to_16k_cleanly_across_chunk_boundaries() {
        let mut r = Resampler16k::new(48000, 2);
        // Generate 1 second of 1000 Hz sine at 48 kHz stereo, fed in 480-frame (10ms) WASAPI chunks
        let mut out = Vec::new();
        for chunk_idx in 0..100 {
            let mut chunk = Vec::with_capacity(480 * 2);
            for i in 0..480 {
                let t = (chunk_idx * 480 + i) as f64 / 48000.0;
                let s = (2.0 * PI * 1000.0 * t).sin() as f32 * 0.5;
                chunk.push(s);
                chunk.push(s);
            }
            out.extend(r.push_interleaved(&chunk));
        }
        // Expect ~16000 output samples and clean non-clipped amplitude ~0.5
        assert!(
            (out.len() as i32 - 16000).abs() < 40,
            "got {} samples",
            out.len()
        );
        let peak = out[200..15000]
            .iter()
            .map(|s| s.abs())
            .fold(0.0f32, f32::max);
        assert!(peak > 0.45 && peak < 0.55, "unexpected peak {}", peak);
    }
}
