use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[cfg(windows)]
mod protected_key;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    Antigravity,
    Codex,
    Claude,
    Cursor,
    OpenCode,
    Grok,
    Kiro,
    Pi,
    OpenAiByok,
    AnthropicByok,
    GeminiByok,
}

impl ProviderKind {
    pub fn all_byos() -> &'static [ProviderKind] {
        &[
            ProviderKind::Antigravity,
            ProviderKind::Codex,
            ProviderKind::Claude,
            ProviderKind::Cursor,
            ProviderKind::OpenCode,
            ProviderKind::Grok,
            ProviderKind::Kiro,
            ProviderKind::Pi,
        ]
    }

    pub fn all() -> &'static [ProviderKind] {
        &[
            ProviderKind::Antigravity,
            ProviderKind::Codex,
            ProviderKind::Claude,
            ProviderKind::Cursor,
            ProviderKind::OpenCode,
            ProviderKind::Grok,
            ProviderKind::Kiro,
            ProviderKind::Pi,
            ProviderKind::OpenAiByok,
            ProviderKind::AnthropicByok,
            ProviderKind::GeminiByok,
        ]
    }

    pub fn id(&self) -> &'static str {
        match self {
            ProviderKind::Antigravity => "antigravity",
            ProviderKind::Codex => "codex",
            ProviderKind::Claude => "claude",
            ProviderKind::Cursor => "cursor",
            ProviderKind::OpenCode => "opencode",
            ProviderKind::Grok => "grok",
            ProviderKind::Kiro => "kiro",
            ProviderKind::Pi => "pi",
            ProviderKind::OpenAiByok => "openai-byok",
            ProviderKind::AnthropicByok => "anthropic-byok",
            ProviderKind::GeminiByok => "gemini-byok",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ProviderKind::Antigravity => "Antigravity (Gemini)",
            ProviderKind::Codex => "ChatGPT / Codex",
            ProviderKind::Claude => "Claude Code",
            ProviderKind::Cursor => "Cursor",
            ProviderKind::OpenCode => "OpenCode",
            ProviderKind::Grok => "Grok",
            ProviderKind::Kiro => "Kiro",
            ProviderKind::Pi => "Pi",
            ProviderKind::OpenAiByok => "OpenAI (BYOK)",
            ProviderKind::AnthropicByok => "Anthropic (BYOK)",
            ProviderKind::GeminiByok => "Gemini (BYOK)",
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            ProviderKind::Antigravity => "Antigravity",
            ProviderKind::Codex => "Codex",
            ProviderKind::Claude => "Claude",
            ProviderKind::Cursor => "Cursor",
            ProviderKind::OpenCode => "OpenCode",
            ProviderKind::Grok => "Grok",
            ProviderKind::Kiro => "Kiro",
            ProviderKind::Pi => "Pi",
            ProviderKind::OpenAiByok => "OpenAI",
            ProviderKind::AnthropicByok => "Anthropic",
            ProviderKind::GeminiByok => "Gemini",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "antigravity" | "agy" => Some(ProviderKind::Antigravity),
            "codex" => Some(ProviderKind::Codex),
            "claude" => Some(ProviderKind::Claude),
            "cursor" => Some(ProviderKind::Cursor),
            "opencode" => Some(ProviderKind::OpenCode),
            "grok" => Some(ProviderKind::Grok),
            "kiro" => Some(ProviderKind::Kiro),
            "pi" => Some(ProviderKind::Pi),
            "openai" | "openai-byok" => Some(ProviderKind::OpenAiByok),
            "anthropic" | "anthropic-byok" => Some(ProviderKind::AnthropicByok),
            "gemini" | "gemini-byok" => Some(ProviderKind::GeminiByok),
            _ => None,
        }
    }

    pub fn is_byok(&self) -> bool {
        matches!(
            self,
            ProviderKind::OpenAiByok | ProviderKind::AnthropicByok | ProviderKind::GeminiByok
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Low,
    Medium,
    High,
    XHigh,
}

impl ReasoningEffort {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReasoningEffort::Low => "low",
            ReasoningEffort::Medium => "medium",
            ReasoningEffort::High => "high",
            ReasoningEffort::XHigh => "xhigh",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ReasoningEffort::Low => "Low",
            ReasoningEffort::Medium => "Medium",
            ReasoningEffort::High => "High",
            ReasoningEffort::XHigh => "XHigh",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" | "minimal" => Some(ReasoningEffort::Low),
            "medium" | "med" => Some(ReasoningEffort::Medium),
            "high" => Some(ReasoningEffort::High),
            "xhigh" | "max" | "extra" => Some(ReasoningEffort::XHigh),
            _ => None,
        }
    }
}

fn default_lens_hotkey() -> String {
    "Alt+Shift+L".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    /// Default: "Alt+Shift+Space" (non-conflicting with Handy's Alt+Space & Ctrl+Shift+Space)
    pub toggle_notch: String,
    /// Emergency stop key (always Escape during active execution)
    pub emergency_stop: String,
    /// Hold-to-select Dive Lens visual selection hotkey (default: "Alt+Shift+L")
    #[serde(default = "default_lens_hotkey")]
    pub dive_lens: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            toggle_notch: "Alt+Shift+Space".to_string(),
            emergency_stop: "Escape".to_string(),
            dive_lens: default_lens_hotkey(),
        }
    }
}

fn default_false() -> bool {
    false
}

fn default_true() -> bool {
    true
}

fn default_speaker_threshold() -> f32 {
    0.72
}

fn default_readiness_ttl_secs() -> u64 {
    120
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceFeedbackMode {
    #[default]
    Silent,
    Brief,
    Conversational,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotchMode {
    /// Sleek single-row monotone Dynamic Island pill with expandable/hideable output drawer.
    #[default]
    Compact,
    /// Full original multi-row notch showing live speech, plan, tools, and reply.
    Detailed,
}

impl NotchMode {
    pub fn label(self) -> &'static str {
        match self {
            NotchMode::Compact => "Compact",
            NotchMode::Detailed => "Detailed",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            NotchMode::Compact => NotchMode::Detailed,
            NotchMode::Detailed => NotchMode::Compact,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceConfig {
    pub enabled: bool,
    /// Auto-start always-on mic on app launch (pressing Alt+Shift+Space always toggles always-on mic ON/OFF)
    #[serde(default = "default_false")]
    pub always_listening: bool,
    /// Preferred Windows microphone device name (`None` = system default input device)
    #[serde(default)]
    pub input_device: Option<String>,
    pub transcribe_dll_path: String,
    pub stt_model_path: String,
    pub vad_model_path: String,
    /// Number of new words before firing an incremental mid-flight steer
    pub steer_word_stride: usize,
    pub vad_silence_ms: u64,
    pub n_threads: i32,
    /// Prefer Vulkan for local recognition. The worker retries on CPU if GPU initialization fails.
    #[serde(default = "default_true")]
    pub use_vulkan: bool,
    /// Context-aware phonetic normalization for app names & visible controls (never rewrites quoted/dictated text)
    #[serde(default = "default_true")]
    pub contextual_correction: bool,
    /// Opt-in on-device speaker filtering (off by default; Stop always bypasses speaker checks)
    #[serde(default = "default_false")]
    pub speaker_filter_enabled: bool,
    /// Cosine similarity threshold for enrolled speaker verification (0.50..0.95)
    #[serde(default = "default_speaker_threshold")]
    pub speaker_threshold: f32,
    /// Optional spoken feedback mode (defaults to Silent)
    #[serde(default)]
    pub feedback_mode: VoiceFeedbackMode,
}

fn absolute_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|dir| dir.is_absolute())
}

fn voice_runtime(pack: &std::path::Path, handy: &std::path::Path) -> PathBuf {
    let dirs = [pack, handy];
    // Prefer a complete install, then preserve support for transcription-only
    // setups that rely on the built-in voice activity detector.
    dirs.into_iter().find(|dir| {
        ["transcribe.dll", "onnxruntime.dll", "silero_vad.onnx"]
            .iter().all(|name| dir.join(name).is_file())
    }).or_else(|| dirs.into_iter().find(|dir| dir.join("transcribe.dll").is_file()))
        .unwrap_or(pack).to_owned()
}

impl Default for VoiceConfig {
    fn default() -> Self {
        // Never probe another user's development environment or a relative DLL path.
        let local = absolute_dir("LOCALAPPDATA");
        let pack = local.as_ref().map(|dir| dir.join(r"BUADive-Computer\voice-0.6"));
        let runtime = pack.as_ref().zip(local.as_ref())
            .map(|(pack, base)| voice_runtime(pack, &base.join("Handy")));
        let path_in = |dir: Option<&PathBuf>, name: &str| {
            dir.map(|d| d.join(name).to_string_lossy().into_owned()).unwrap_or_default()
        };
        let stt_model_path = SpeechModel::Nemotron.installed_path()
            .or_else(find_moonshine_medium)
            .or_else(find_handy_q8_nemotron)
            .or_else(|| pack.as_ref().map(|dir| dir.join("nemotron-3.5-asr-streaming-0.6b-Q5_K_M.gguf"))
                .filter(|path| path.is_file()).map(|p| p.to_string_lossy().into_owned()))
            .or_else(|| SpeechModel::GigaAm.installed_path())
            .unwrap_or_else(|| path_in(pack.as_ref(), SpeechModel::default().file_name()));
        Self {
            enabled: true,
            always_listening: false,
            input_device: None,
            transcribe_dll_path: path_in(runtime.as_ref(), "transcribe.dll"),
            stt_model_path,
            vad_model_path: path_in(runtime.as_ref(), "silero_vad.onnx"),
            steer_word_stride: 3,
            vad_silence_ms: 780,
            n_threads: 4,
            use_vulkan: true,
            contextual_correction: true,
            speaker_filter_enabled: false,
            speaker_threshold: default_speaker_threshold(),
            feedback_mode: VoiceFeedbackMode::Silent,
        }
    }
}

impl VoiceConfig {
    // Old installs sometimes saved an absolute path to another machine's
    // Nemotron 3.5 cache. A working path always wins over model discovery.
    fn recover_missing_legacy_model(&mut self) {
        let path = std::path::Path::new(&self.stt_model_path);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        if !name.starts_with("nemotron-3.5-asr-streaming") || path.is_file() {
            return;
        }
        if let Some(replacement) = SpeechModel::Nemotron.installed_path()
            .or_else(find_handy_q8_nemotron)
            .or_else(find_moonshine_medium)
        {
            self.stt_model_path = replacement;
        }
    }
}

/// Speech models offered in Settings. The configured `stt_model_path` decides which one is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpeechModel {
    #[default]
    Nemotron,
    Moonshine,
    GigaAm,
}

impl SpeechModel {
    pub const ALL: [Self; 3] = [Self::Nemotron, Self::Moonshine, Self::GigaAm];

    pub fn from_path(path: &str) -> Self {
        let name = path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase();
        if name.contains("nemotron") {
            Self::Nemotron
        } else if name.contains("gigaam") {
            Self::GigaAm
        } else {
            Self::Moonshine
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Nemotron => "Nemotron",
            Self::Moonshine => "Moonshine Medium",
            Self::GigaAm => "GigaAM v4",
        }
    }

    pub fn languages(self) -> &'static str {
        match self {
            Self::Nemotron | Self::Moonshine => "English",
            Self::GigaAm => "Russian + English",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Nemotron => "nemotron-speech-streaming-en-0.6b-Q8_0.gguf",
            Self::Moonshine => "moonshine-streaming-medium-Q8_0.gguf",
            Self::GigaAm => "gigaam-v4-e2e-rnnt-Q8_0.gguf",
        }
    }

    pub fn installed_path(self) -> Option<String> {
        if self == Self::Moonshine {
            return find_moonshine_medium();
        }
        let base = absolute_dir("LOCALAPPDATA")?.join("BUADive-Computer");
        ["models", "voice-0.6"]
            .iter()
            .map(|dir| base.join(dir).join(self.file_name()))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
    }
}

pub fn find_moonshine_medium() -> Option<String> {
    if let Some(local) = absolute_dir("LOCALAPPDATA") {
        let base = local.join("BUADive-Computer");
        for rel in [
            r"models\moonshine-streaming-medium-Q8_0.gguf",
            r"voice-0.6\moonshine-streaming-medium-Q8_0.gguf",
            r"models\moonshine-streaming-medium-F16.gguf",
        ] {
            let p = base.join(rel);
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    let snapshots = absolute_dir("USERPROFILE")?
        .join(r".cache\huggingface\hub\models--handy-computer--moonshine-streaming-medium-gguf\snapshots");
    let entries = std::fs::read_dir(snapshots).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path().join("moonshine-streaming-medium-Q8_0.gguf");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

pub fn moonshine_medium_installed() -> bool {
    find_moonshine_medium().is_some()
}

fn find_handy_q8_nemotron() -> Option<String> {
    let snapshots = absolute_dir("USERPROFILE")?
        .join(r".cache\huggingface\hub\models--handy-computer--nemotron-3.5-asr-streaming-0.6b-gguf\snapshots");
    let entries = std::fs::read_dir(snapshots).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path().join("nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ByokConfig {
    #[serde(default)]
    #[cfg_attr(windows, serde(with = "protected_key"))]
    pub openai_api_key: String,
    #[serde(default)]
    pub openai_base_url: String,
    #[serde(default)]
    #[cfg_attr(windows, serde(with = "protected_key"))]
    pub anthropic_api_key: String,
    #[serde(default)]
    pub anthropic_base_url: String,
    #[serde(default)]
    #[cfg_attr(windows, serde(with = "protected_key"))]
    pub gemini_api_key: String,
    #[serde(default)]
    pub gemini_base_url: String,
}

impl std::fmt::Debug for ByokConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Custom endpoints can also contain credentials.
        f.debug_struct("ByokConfig").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderAccount {
    pub id: uuid::Uuid,
    pub name: String,
    pub kind: ProviderKind,
    pub selected: bool,
    pub model: String,
    pub effort: ReasoningEffort,
    #[serde(default)]
    pub api: ByokConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub accounts: Vec<ProviderAccount>,
    #[serde(default)]
    pub default_models: std::collections::HashMap<ProviderKind, (String, ReasoningEffort)>,
    pub provider: ProviderKind,
    pub model: String,
    pub reasoning_effort: ReasoningEffort,
    /// Zero uses the no-progress guard. Positive custom values remain hard turn limits.
    pub max_steps: usize,
    pub animate_cursor: bool,
    pub cursor_glide_ms: u64,
    pub dom_event_steering: bool,
    pub dom_debounce_ms: u64,
    pub human_override_enabled: bool,
    /// Execute validated streamed actions incrementally as tokens arrive (can be toggled off per-user)
    #[serde(default = "default_true")]
    pub streaming_execution: bool,
    /// Strict pointer-independent mode: never move the physical OS cursor; explain when foreground pointer is required
    #[serde(default = "default_false")]
    pub pointer_independent_mode: bool,
    /// Log local decision controller choices alongside the planner without double-dispatching
    #[serde(default = "default_false")]
    pub controller_observation_mode: bool,
    /// Short TTL for scoped provider readiness cache (seconds)
    #[serde(default = "default_readiness_ttl_secs")]
    pub readiness_ttl_secs: u64,
    /// Monitor network reachability & latency to distinguish weak internet from slow providers
    #[serde(default = "default_true")]
    pub network_health_monitoring: bool,
    /// Dynamic Notch presentation style (`compact` animated pill or `detailed` 4-row HUD)
    #[serde(default)]
    pub notch_mode: NotchMode,
    /// Keep the notch off screen. Shortcuts, the tray icon and Esc keep working.
    #[serde(default)]
    pub hide_notch: bool,
    /// Closing the companion window hides it and leaves BUA Dive running in the tray
    #[serde(default)]
    pub close_to_tray: bool,
    pub hotkeys: HotkeyConfig,
    pub voice: VoiceConfig,
    pub byok: ByokConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            default_models: Default::default(),
            provider: ProviderKind::Antigravity,
            model: "gemini-helium".to_string(),
            reasoning_effort: ReasoningEffort::Low,
            max_steps: 0,
            animate_cursor: true,
            cursor_glide_ms: 180,
            dom_event_steering: true,
            dom_debounce_ms: 85,
            human_override_enabled: false,
            streaming_execution: true,
            pointer_independent_mode: false,
            controller_observation_mode: false,
            readiness_ttl_secs: default_readiness_ttl_secs(),
            network_health_monitoring: true,
            notch_mode: NotchMode::Compact,
            hide_notch: false,
            close_to_tray: false,
            hotkeys: HotkeyConfig::default(),
            voice: VoiceConfig::default(),
            byok: ByokConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn account(&self, kind: &ProviderKind) -> Option<&ProviderAccount> {
        self.accounts.iter().find(|a| &a.kind == kind && a.selected)
    }

    pub fn account_id(&self, kind: &ProviderKind) -> Option<uuid::Uuid> {
        self.account(kind).map(|a| a.id)
    }

    pub fn api(&self) -> &ByokConfig {
        self.account(&self.provider).filter(|a| a.kind.is_byok()).map_or(&self.byok, |a| &a.api)
    }

    pub fn save_model(&mut self) {
        if let Some(a) = self.accounts.iter_mut().find(|a| a.kind == self.provider && a.selected) {
            a.model = self.model.clone();
            a.effort = self.reasoning_effort;
        } else {
            self.default_models.insert(self.provider.clone(), (self.model.clone(), self.reasoning_effort));
        }
    }

    pub fn select_account(&mut self, kind: ProviderKind, id: Option<uuid::Uuid>, fallback: &str) {
        self.save_model();
        for a in self.accounts.iter_mut().filter(|a| a.kind == kind) {
            a.selected = Some(a.id) == id;
        }
        let (model, effort) = self.account(&kind).map(|a| (a.model.clone(), a.effort))
            .or_else(|| self.default_models.get(&kind).cloned())
            .unwrap_or((fallback.to_string(), self.reasoning_effort));
        self.provider = kind;
        self.model = model;
        self.reasoning_effort = effort;
    }

    pub fn add_account(&mut self, kind: ProviderKind, name: &str, model: &str) -> Result<()> {
        let name = name.trim();
        anyhow::ensure!(!name.is_empty() && name.chars().count() <= 40, "Enter a name of up to 40 characters.");
        anyhow::ensure!(!name.eq_ignore_ascii_case("Default") && !self.accounts.iter()
            .any(|a| a.kind == kind && a.name.eq_ignore_ascii_case(name)), "Choose another account name.");
        let id = uuid::Uuid::new_v4();
        self.accounts.push(ProviderAccount {
            id, name: name.into(), kind: kind.clone(), selected: false, model: model.into(),
            effort: self.reasoning_effort, api: ByokConfig::default(),
        });
        self.select_account(kind, Some(id), model);
        Ok(())
    }

    pub fn config_path() -> PathBuf {
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        base.join("BUADive-Computer").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<Self>(&raw) {
                cfg.normalize_model_variant();
                // Retire the original 24-round default for existing installations.
                if cfg.max_steps == 24 { cfg.max_steps = 0; }
                // Upgrade legacy 512ms VAD silence (which chopped natural sentences mid-clause)
                if cfg.voice.vad_silence_ms <= 512 {
                    cfg.voice.vad_silence_ms = 780;
                }
                cfg.voice.recover_missing_legacy_model();
                return cfg;
            }
        }
        Self::default()
    }

    /// Migrates legacy combined Antigravity IDs like `"gemini-helium-low"` into clean base model
    /// `"gemini-helium"` + `reasoning_effort = Low` so effort is never duplicated in the UI.
    pub fn normalize_model_variant(&mut self) {
        // Guard against cross-provider model mismatches (e.g. Antigravity + gpt-6.3-astra)
        let low = self.model.to_ascii_lowercase();
        match self.provider {
            ProviderKind::Antigravity if low.starts_with("gpt-") || low.is_empty() => {
                self.model = "gemini-helium".to_string();
            }
            ProviderKind::Codex if low.starts_with("gemini-") || low.starts_with("claude-") || low.is_empty() => {
                self.model = "gpt-6.3-astra".to_string();
            }
            ProviderKind::Claude if low.starts_with("gemini-") || low.starts_with("gpt-") || low.is_empty() => {
                self.model = "claude-sonnet-5-6".to_string();
            }
            _ => {}
        }
        if self.provider != ProviderKind::Antigravity {
            return;
        }
        for (suf, eff) in [
            ("-xhigh", ReasoningEffort::XHigh),
            ("-high", ReasoningEffort::High),
            ("-medium", ReasoningEffort::Medium),
            ("-low", ReasoningEffort::Low),
        ] {
            if let Some(base) = self.model.strip_suffix(suf) {
                self.model = base.to_string();
                self.reasoning_effort = eff;
                break;
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create config dir {}", parent.display()))?;
        }
        let body = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, body)
            .with_context(|| format!("failed to write config {}", path.display()))?;
        Ok(())
    }

    pub fn model_display_name(&self) -> String {
        match self.model.as_str() {
            "gemini-helium" => "Gemini Helium".to_string(),
            "gemini-4-neon" => "Gemini Neon".to_string(),
            "gemini-4-carbon" => "Gemini Carbon".to_string(),
            "gemini-4-hydrogen" => "Gemini Hydrogen".to_string(),
            "gemini-pro-orchestrator-neon" => "Orchestrator (Neon)".to_string(),
            "gemini-pro-orchestrator" => "Orchestrator (Carbon)".to_string(),
            "claude-opus-5-6" => "Claude Opus 5.6".to_string(),
            "claude-sonnet-5-6" => "Claude Sonnet 5.6".to_string(),
            "claude-fable-5-2" => "Claude Fable 5.2".to_string(),
            "claude-haiku-5-5" => "Claude Haiku 5.5".to_string(),
            "claude-opus-5-5" => "Claude Opus 5.5".to_string(),
            "claude-sonnet-5-5" => "Claude Sonnet 5.5".to_string(),
            "claude-fable-5-1" => "Claude Fable 5.1".to_string(),
            "claude-sonnet-4-6" => "Claude Sonnet 4.6".to_string(),
            other => other
                .replace("gemini-4-", "")
                .replace("gemini-", "")
                .replace('-', " "),
        }
    }

    /// Row 1 under BUA Dive in sidebar: model name + reasoning effort (e.g. "Gemini Helium · Low").
    pub fn model_effort_label(&self) -> String {
        let model_name = self.model_display_name();
        if self.model.contains("orchestrator") || self.provider.is_byok() {
            model_name
        } else {
            format!("{} · {}", model_name, self.reasoning_effort.label())
        }
    }

    pub fn model_pill_label(&self) -> String {
        format!("{} · {}", self.account(&self.provider).map_or(self.provider.short_name(), |a| a.name.as_str()), self.model_effort_label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_speech_install_does_not_hide_a_complete_runtime() {
        let root = std::env::temp_dir().join(format!("buadive-config-{}", uuid::Uuid::new_v4()));
        let pack = root.join("voice-0.6");
        let handy = root.join("Handy");
        assert_eq!(voice_runtime(&pack, &handy), pack);
        for dir in [&handy, &pack] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("transcribe.dll"), []).unwrap();
            assert_eq!(voice_runtime(&pack, &handy), handy);
            std::fs::write(dir.join("silero_vad.onnx"), []).unwrap();
            std::fs::write(dir.join("onnxruntime.dll"), []).unwrap();
            assert_eq!(voice_runtime(&pack, &handy), *dir);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn accounts_keep_separate_models_and_api_settings() {
        let mut c = AppConfig::default();
        c.provider = ProviderKind::Codex;
        c.model = "gpt-6-luna".into();
        c.add_account(ProviderKind::Codex, "Work", "gpt-6-astra").unwrap();
        assert!(c.add_account(ProviderKind::Codex, "work", "duplicate").is_err());
        let id = c.account_id(&ProviderKind::Codex);
        c.select_account(ProviderKind::Codex, None, "unused");
        assert_eq!(c.model, "gpt-6-luna");
        c.select_account(ProviderKind::Codex, id, "unused");
        assert_eq!(c.model, "gpt-6-astra");
        c.byok.openai_api_key = "default-only".into();
        c.add_account(ProviderKind::OpenAiByok, "Gateway", "custom").unwrap();
        let c: AppConfig = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(c.api().openai_api_key.is_empty());
        assert_eq!(c.account_id(&ProviderKind::Codex), id);
    }

    #[test]
    fn default_config_uses_helium_low_and_safe_hotkey() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.provider, ProviderKind::Antigravity);
        assert_eq!(cfg.model, "gemini-helium");
        assert_eq!(cfg.reasoning_effort, ReasoningEffort::Low);
        assert_eq!(cfg.hotkeys.toggle_notch, "Alt+Shift+Space");
        assert_eq!(cfg.hotkeys.dive_lens, "Alt+Shift+L");
        assert_eq!(cfg.voice.steer_word_stride, 3);
        assert!(cfg.voice.contextual_correction);
        assert!(!cfg.voice.speaker_filter_enabled);
        assert_eq!(cfg.voice.feedback_mode, VoiceFeedbackMode::Silent);
        assert!(cfg.streaming_execution);
        assert!(!cfg.pointer_independent_mode);
        assert!(cfg.network_health_monitoring);
        assert_eq!(cfg.notch_mode, NotchMode::Compact);
        assert_eq!(cfg.notch_mode.toggled(), NotchMode::Detailed);
        assert_eq!(cfg.readiness_ttl_secs, 120);
        cfg.model = "gemini-4-neon-high".into();
        cfg.normalize_model_variant();
        assert_eq!(cfg.model, "gemini-4-neon");
        assert_eq!(cfg.reasoning_effort, ReasoningEffort::High);
    }

    #[test]
    fn new_profiles_prefer_acceleration_and_keep_a_saved_cpu_preference() {
        let mut voice = VoiceConfig::default();
        assert!(voice.use_vulkan);
        voice.use_vulkan = false;
        let saved = serde_json::to_string(&voice).unwrap();
        assert!(!serde_json::from_str::<VoiceConfig>(&saved).unwrap().use_vulkan);
    }

    #[test]
    fn notch_and_tray_preferences_are_opt_in_and_survive_a_reload() {
        // Configs written before these settings existed must still load, with both off.
        let mut old = serde_json::to_value(AppConfig::default()).unwrap();
        let fields = old.as_object_mut().unwrap();
        assert!(fields.remove("hide_notch").is_some());
        assert!(fields.remove("close_to_tray").is_some());
        let mut cfg: AppConfig = serde_json::from_value(old).unwrap();
        assert!(!cfg.hide_notch);
        assert!(!cfg.close_to_tray);

        cfg.hide_notch = true;
        let cfg: AppConfig = serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert!(cfg.hide_notch);
        assert!(!cfg.close_to_tray, "the two settings are independent");
    }

    #[test]
    fn speech_model_follows_the_configured_file() {
        for model in SpeechModel::ALL {
            assert_eq!(SpeechModel::from_path(&format!(r"C:\gigaam\models\{}", model.file_name())), model);
        }
        assert_eq!(SpeechModel::from_path("nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf"), SpeechModel::Nemotron);
        assert_eq!(SpeechModel::from_path(r"C:\nemotron\GIGAAM-v4.gguf"), SpeechModel::GigaAm);
        assert_eq!(SpeechModel::from_path("models/NEMOTRON-SPEECH-STREAMING-EN-0.6B-Q8_0.GGUF"), SpeechModel::Nemotron);
        assert_eq!(SpeechModel::from_path("nemotron/other-moonshine.gguf"), SpeechModel::Moonshine);
    }

    #[test]
    fn explicit_speech_choices_survive_configuration_reload() {
        let mut voice = VoiceConfig::default();
        for model in SpeechModel::ALL {
            voice.stt_model_path = format!("my-models/{}", model.file_name());
            let saved = serde_json::to_string(&voice).unwrap();
            let mut reloaded: VoiceConfig = serde_json::from_str(&saved).unwrap();
            reloaded.recover_missing_legacy_model();
            assert_eq!(reloaded.stt_model_path, voice.stt_model_path);
        }
        let dir = std::env::temp_dir().join(format!("buadive-model-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("nemotron-3.5-asr-streaming-0.6b-Q8_0.gguf");
        std::fs::write(&file, b"placeholder").unwrap();
        voice.stt_model_path = file.to_string_lossy().into_owned();
        voice.recover_missing_legacy_model();
        assert_eq!(std::path::Path::new(&voice.stt_model_path), file);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn provider_roundtrip() {
        for p in ProviderKind::all() {
            assert_eq!(ProviderKind::from_id(p.id()), Some(p.clone()));
        }
    }
}
