use crate::vad::SimpleVad;
use anyhow::{anyhow, Result};
use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};

static ORT_ENV: Mutex<Option<Environment>> = Mutex::new(None);

pub fn find_onnxruntime_dll(model: &Path) -> Option<PathBuf> {
    let sibling = std::path::absolute(model).ok()?.with_file_name("onnxruntime.dll");
    if sibling.is_file() {
        return Some(sibling);
    }
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    if !local.is_absolute() { return None; }
    [r"BUADive-Computer\voice-0.6", "Handy"].iter()
        .map(|dir| local.join(dir).join("onnxruntime.dll"))
        .find(|path| path.is_file())
}

fn ensure_ort_env(model: &Path) -> Result<Environment> {
    // An incomplete pack can be repaired in Settings without restarting the app.
    let mut loaded = ORT_ENV.lock();
    if let Some(env) = loaded.as_ref() {
        return Ok(env.clone());
    }
    let dll = find_onnxruntime_dll(model)
        .ok_or_else(|| anyhow!("ONNX Runtime is missing. Install the voice pack in Settings."))?;
    let env = ort::init_from(&dll)
        .map_err(|e| anyhow!("ort::init_from({}): {e}", dll.display()))?
        .build()
        .map_err(|e| anyhow!("ort::EnvironmentBuilder::build: {e}"))?;
    tracing::info!("Loaded native ONNX Runtime dynamically from {}", dll.display());
    *loaded = Some(env.clone());
    Ok(env)
}

/// Real neural Silero VAD (`silero_vad.onnx`) running locally on CPU via `onnxruntime.dll`.
/// Each 32 ms frame uses 512 new samples, 64 context samples and recurrent state.
pub struct SileroVad {
    session: Session,
    // Fixed-shape CPU tensors stay allocated for the life of the session.
    input: Tensor<f32>,
    state: Tensor<f32>,
    sample_rate: Tensor<i64>,
    in_speech: bool,
    silence_frames: usize,
    silence_limit_frames: usize,
    threshold: f32,
}

impl SileroVad {
    pub fn load(model_path: &Path, silence_ms: u64, frame_ms: u64) -> Result<Self> {
        if !model_path.is_file() {
            return Err(anyhow!("silero_vad.onnx not found at {}", model_path.display()));
        }
        let env = ensure_ort_env(model_path)?;
        let session = Session::builder(&env)
            .map_err(|e| anyhow!("Session::builder: {e}"))?
            // This small model runs once per 32 ms frame. Keep the work on the
            // calling thread so a helper does not spin between microphone callbacks.
            // The separate transcription engine still uses its configured thread pool.
            .with_intra_threads(1)
            .map_err(|e| anyhow!("with_intra_threads: {e}"))?
            .with_intra_op_spinning(false)
            .map_err(|e| anyhow!("with_intra_op_spinning: {e}"))?
            .with_inter_threads(1)
            .map_err(|e| anyhow!("with_inter_threads: {e}"))?
            .commit_from_file(model_path)
            .map_err(|e| anyhow!("failed to load {}: {e}", model_path.display()))?;

        let silence_limit_frames = ((silence_ms / frame_ms.max(1)).max(12)) as usize;
        Ok(Self {
            session,
            input: Tensor::from_array(([1usize, 576], vec![0.0f32; 576]))?,
            state: Tensor::from_array(([2usize, 1, 128], vec![0.0f32; 256]))?,
            sample_rate: Tensor::from_array((Vec::<usize>::new(), vec![16000_i64]))?,
            in_speech: false,
            silence_frames: 0,
            silence_limit_frames,
            threshold: 0.53,
        })
    }

    pub fn reset(&mut self) {
        self.state.extract_tensor_mut().1.fill(0.0);
        self.input.extract_tensor_mut().1.fill(0.0);
        self.in_speech = false;
        self.silence_frames = 0;
    }

    pub fn reset_utterance(&mut self) {
        self.in_speech = false;
        self.silence_frames = 0;
    }

    pub fn silence_limit_frames(&self) -> usize {
        self.silence_limit_frames
    }

    /// Runs Silero VAD on a 512-sample 16 kHz mono frame.
    /// Returns `(is_voiced_now, rms, speech_prob, utterance_ended)`.
    pub fn process(&mut self, frame: &[f32]) -> Result<(bool, f32, f32, bool)> {
        if frame.len() != 512 {
            return Err(anyhow!("SileroVad expects 512-sample frames, got {}", frame.len()));
        }
        let sum_sq: f32 = frame.iter().map(|s| s * s).sum();
        let rms = (sum_sq / frame.len() as f32).sqrt();

        self.input.extract_tensor_mut().1[64..].copy_from_slice(frame);
        let outputs = self.session.run(ort::inputs![
            "input" => &self.input,
            "state" => &self.state,
            "sr" => &self.sample_rate,
        ])?;

        let (_, prob_slice) = outputs[0].try_extract_tensor::<f32>()?;
        let prob = prob_slice.first().copied().unwrap_or(0.0);

        let (_, next_state) = outputs[1].try_extract_tensor::<f32>()?;
        let state = self.state.extract_tensor_mut().1;
        if next_state.len() == state.len() {
            state.copy_from_slice(next_state);
        }

        self.input.extract_tensor_mut().1[..64].copy_from_slice(&frame[512 - 64..]);

        let voiced = prob >= self.threshold;
        if voiced {
            self.in_speech = true;
            self.silence_frames = 0;
            Ok((true, rms, prob, false))
        } else if self.in_speech {
            self.silence_frames += 1;
            if self.silence_frames >= self.silence_limit_frames {
                self.in_speech = false;
                self.silence_frames = 0;
                return Ok((false, rms, prob, true));
            }
            Ok((false, rms, prob, false))
        } else {
            Ok((false, rms, prob, false))
        }
    }
}

/// Unified VAD that uses neural `SileroVad` whenever `silero_vad.onnx` + `onnxruntime.dll` are
/// available, and falls back to `SimpleVad` otherwise.
pub enum VadEngine {
    Silero(SileroVad),
    Fallback(SimpleVad),
}

impl VadEngine {
    pub fn load_or_fallback(vad_model_path: &Path, silence_ms: u64, frame_ms: u64) -> Self {
        match SileroVad::load(vad_model_path, silence_ms, frame_ms) {
            Ok(s) => {
                tracing::info!("Neural Silero VAD ready ({})", vad_model_path.display());
                Self::Silero(s)
            }
            Err(e) => {
                tracing::warn!("Silero VAD unavailable, using fallback RMS VAD: {e:#}");
                Self::Fallback(SimpleVad::new(silence_ms, frame_ms))
            }
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Silero(_) => "Silero Neural VAD",
            Self::Fallback(_) => "Adaptive RMS VAD",
        }
    }

    pub fn reset(&mut self) {
        match self {
            Self::Silero(s) => s.reset(),
            Self::Fallback(f) => f.reset(),
        }
    }

    pub fn reset_utterance(&mut self) {
        match self {
            Self::Silero(s) => s.reset_utterance(),
            Self::Fallback(f) => f.reset_utterance(),
        }
    }

    pub fn silence_limit_frames(&self) -> usize {
        match self {
            Self::Silero(s) => s.silence_limit_frames(),
            Self::Fallback(f) => f.silence_limit_frames(),
        }
    }

    /// Returns `(is_voiced_now, rms, speech_prob, utterance_ended)`
    pub fn process(&mut self, frame: &[f32]) -> (bool, f32, f32, bool) {
        match self {
            Self::Silero(s) => match s.process(frame) {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("SileroVad frame error: {e:#}");
                    (false, 0.0, 0.0, false)
                }
            },
            Self::Fallback(f) => {
                let (v, rms, ended) = f.process(frame);
                (v, rms, if v { 1.0 } else { 0.0 }, ended)
            }
        }
    }
}
