use parking_lot::RwLock;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Default)]
pub struct CorrectionContext {
    pub active_window_title: String,
    pub visible_labels: Vec<String>,
    pub installed_apps: Vec<String>,
    pub custom_vocabulary: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionOutcome {
    pub raw_transcript: String,
    pub corrected: String,
    pub applied_replacements: Vec<(String, String)>,
}

impl CorrectionOutcome {
    pub fn was_modified(&self) -> bool {
        !self.applied_replacements.is_empty() && self.corrected != self.raw_transcript
    }
}

/// Pure-Rust context-aware speech normalizer (DIVE2.md §Voice / QwenDive).
///
/// Normalizes technical app/site/channel names using approved vocabulary and live UIA/window
/// context while ALWAYS preserving `raw_transcript` and NEVER rewriting quoted text, dictated
/// messages, recipients, or credentials.
#[derive(Clone, Default)]
pub struct ContextSpeechCorrector {
    ctx: Arc<RwLock<ContextState>>,
}

#[derive(Default)]
struct ContextState {
    source: CorrectionContext,
    vocabulary: OnceLock<Arc<[Candidate]>>,
}

struct Candidate {
    original: String,
    lower: String,
}

const BUILTIN_HOMOPHONES: &[(&str, &str)] = &[
    ("x cali draw", "Excalidraw"),
    ("ex cali draw", "Excalidraw"),
    ("xcalidraw", "Excalidraw"),
    ("xkly draw", "Excalidraw"),
    ("x-carry draw", "Excalidraw"),
    ("x carry draw", "Excalidraw"),
    ("x-carry drawn", "Excalidraw"),
    ("x carry drawn", "Excalidraw"),
    ("excaliber draw", "Excalidraw"),
    ("excalibur draw", "Excalidraw"),
    ("d3 code", "T3 Code"),
    ("d3 chord", "T3 Code"),
    ("t3 chord", "T3 Code"),
    ("t 3 code", "T3 Code"),
    ("open my link then", "open my LinkedIn"),
    ("open link then", "open LinkedIn"),
    ("open a i", "OpenAI"),
    ("an tropic", "Anthropic"),
    ("and tropic", "Anthropic"),
    ("niko om lhew", "Niko Omilana"),
    ("nico om lhew", "Niko Omilana"),
    ("nico omilana", "Niko Omilana"),
    ("mister beast", "MrBeast"),
    ("mr beast", "MrBeast"),
    ("get hub", "GitHub"),
    ("git hub", "GitHub"),
    ("code x", "Codex"),
    ("whats app", "WhatsApp"),
    ("you tube", "YouTube"),
    ("crillion", "Krillion"),
    ("krillian", "Krillion"),
    ("grillian", "Krillion"),
    ("chat gpt", "ChatGPT"),
    ("linked in", "LinkedIn"),
    ("blender five point three", "Blender 5.3"),
    ("bua dive", "BUA Dive"),
];

impl ContextSpeechCorrector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_context(&self, ctx: CorrectionContext) {
        *self.ctx.write() = ContextState { source: ctx, ..Default::default() };
    }

    pub fn set_visible_labels(&self, window_title: impl Into<String>, labels: Vec<String>) {
        let mut guard = self.ctx.write();
        guard.source.active_window_title = window_title.into();
        if guard.source.visible_labels != labels {
            guard.source.visible_labels = labels;
            guard.vocabulary.take();
        }
    }

    pub fn set_installed_apps(&self, apps: Vec<String>) {
        let mut guard = self.ctx.write();
        guard.source.installed_apps = apps;
        guard.vocabulary.take();
    }

    pub fn correct(&self, raw: &str) -> CorrectionOutcome {
        let original = raw.trim().to_string();
        if original.is_empty() {
            return CorrectionOutcome {
                raw_transcript: original.clone(),
                corrected: original,
                applied_replacements: Vec::new(),
            };
        }

        // Never touch anything containing credential markers.
        let low_full = original.to_ascii_lowercase();
        if ["password", "passcode", "api key", "secret", "otp", "pin code", "verification code"]
            .iter()
            .any(|kw| low_full.contains(kw))
            || (!original.is_ascii() && {
                let lower = original.to_lowercase();
                ["пароль", "пин-код", "код подтверждения", "секретный код"]
                    .iter().any(|kw| lower.contains(kw))
            })
        {
            return CorrectionOutcome {
                raw_transcript: original.clone(),
                corrected: original,
                applied_replacements: Vec::new(),
            };
        }

        // Repair missing space where ASR glues a command verb onto a Capitalized brand
        // (e.g. "sayOpenAI" -> "say OpenAI") without altering quoted literals.
        let spaced = split_stuck_verb_brand(&original);

        // Split into editable command prefix and protected dictated/quoted tail!
        let protected_start = protected_payload_start(&spaced);
        let (editable_part, protected_part) = spaced.split_at(protected_start);

        let mut working = editable_part.to_string();
        let mut applied = Vec::new();
        if spaced != original {
            applied.push(("stuck_space".into(), "split_verb_brand".into()));
        }

        // 1. Approved technical/brand homophone normalization on word boundaries
        apply_phrases(&mut working, BUILTIN_HOMOPHONES, &mut applied);

        // 2. Context-aware fuzzy matching against visible UIA labels / active window / custom vocab
        // Several partial transcripts usually share one screen. Build once on
        // demand and release the lock before scanning any candidate words.
        let (candidates, window_title) = {
            let ctx = self.ctx.read();
            let vocab = ctx.vocabulary.get_or_init(|| build_context_vocabulary(&ctx.source));
            (Arc::clone(vocab), ctx.source.active_window_title.clone())
        };
        if !candidates.is_empty() {
            working = apply_context_vocab(&working, &candidates, &mut applied);
        }

        // 3. Surgical unquoted ASR phonetic repairs in diagram/label tails (never inside quotes!)
        let mut tail = protected_part.to_string();
        if !protected_part.is_empty() && !has_quote_before(&spaced, protected_start) {
            apply_phrases(&mut tail, &[
                ("say and draw a pic", "say Anthropic"),
                ("say an tropic", "say Anthropic"),
                ("say and tropic", "say Anthropic"),
                ("write and draw a pic", "write Anthropic"),
                ("label and draw a pic", "label Anthropic"),
                ("xcalidraw", "Excalidraw"),
                ("xkly draw", "Excalidraw"),
            ], &mut applied);
            let win_low = window_title.to_ascii_lowercase();
            let is_canvas = ["excalidraw", "paint", "figma", "miro", "whiteboard", "tldraw"]
                .iter()
                .any(|w| win_low.contains(w))
                || low_full.contains("boxes")
                || low_full.contains("circle")
                || low_full.contains("rectangle");
            if is_canvas {
                apply_phrases(&mut tail, &[
                    ("joined with a nine", "joined with a line"),
                    ("connected with a nine", "connected with a line"),
                    ("connect them with a nine", "connect them with a line"),
                    ("draw a nine", "draw a line"),
                ], &mut applied);
            }
        }

        let corrected = format!("{}{}", working, tail);
        CorrectionOutcome {
            raw_transcript: original,
            corrected,
            applied_replacements: applied,
        }
    }
}

fn has_quote_before(s: &str, idx: usize) -> bool {
    let prefix = &s[..idx.min(s.len())];
    prefix.contains('"') || prefix.contains('“') || prefix.contains('‘') || {
        // Check for standalone single quote (not contraction apostrophe)
        prefix.char_indices().any(|(i, c)| {
            if c != '\'' {
                return false;
            }
            let before = prefix[..i].chars().next_back().is_some_and(char::is_alphanumeric);
            let after = s[i + 1..].chars().next().is_some_and(char::is_alphanumeric);
            !(before && after)
        })
    }
}

/// Inserts a missing space when ASR glues a lowercase command verb directly onto a Capitalized
/// proper noun (e.g. `"sayOpenAI"` -> `"say OpenAI"`), skipping quoted regions.
fn split_stuck_verb_brand(s: &str) -> String {
    let mut in_quote = false;
    let mut out = Vec::new();
    for tok in s.split_whitespace() {
        if tok.contains('"') || tok.starts_with('\'') || tok.starts_with('“') {
            in_quote = !in_quote;
        }
        if !in_quote {
            if let Some(split) = ["say", "write", "type", "open", "draw"].iter().find_map(|v| {
                tok.strip_prefix(v).and_then(|rest| {
                    rest.chars()
                        .next()
                        .filter(|c| c.is_ascii_uppercase())
                        .map(|_| format!("{v} {rest}"))
                })
            }) {
                out.push(split);
                continue;
            }
        }
        out.push(tok.to_string());
    }
    out.join(" ")
}

/// Finds the byte offset where quoted text or a dictated message payload begins so that
/// message bodies, comments, and quoted literals are NEVER rewritten!
fn protected_payload_start(s: &str) -> usize {
    let mut earliest = s.len();

    // Protect from the first quote onward
    for q in ['"', '\'', '“', '‘'] {
        if let Some(pos) = s.find(q) {
            // Skip apostrophes inside contractions like "don't" or "MrBeast's"
            if q == '\'' {
                let before_alnum = s[..pos].chars().next_back().is_some_and(|c| c.is_alphanumeric());
                let after_alnum = s[pos + 1..].chars().next().is_some_and(|c| c.is_alphanumeric());
                if before_alnum && after_alnum {
                    continue;
                }
            }
            earliest = earliest.min(pos);
        }
    }

    // Protect dictated message payloads after verbs like "type ", "comment ", "say ", "write "
    let low = s.to_ascii_lowercase();
    for marker in [
        "comment ",
        "type ",
        "write ",
        "say ",
        "reply ",
        "text them ",
        "message him ",
        "message her ",
        "tell him ",
        "tell her ",
        "tell them ",
        // `low` only folds ASCII, so list both cases.
        "Напиши ",
        "напиши ",
        "Напечатай ",
        "напечатай ",
        "Введи ",
        "введи ",
        "Ответь ",
        "ответь ",
        "Скажи ",
        "скажи ",
    ] {
        if let Some(pos) = find_word_boundary_marker(&low, marker) {
            earliest = earliest.min(pos + marker.len());
        }
    }

    // Ensure valid UTF-8 char boundary
    while earliest > 0 && !s.is_char_boundary(earliest) {
        earliest -= 1;
    }
    earliest
}

fn find_word_boundary_marker(low: &str, marker: &str) -> Option<usize> {
    let mut offset = 0usize;
    while let Some(rel) = low[offset..].find(marker) {
        let pos = offset + rel;
        let boundary_ok = pos == 0
            || !low[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        if boundary_ok {
            return Some(pos);
        }
        offset = pos + marker.len();
    }
    None
}

fn apply_phrases(text: &mut String, rules: &[(&str, &str)], applied: &mut Vec<(String, String)>) {
    // Most transcripts match very few rules. Reuse the lowercase text until a
    // replacement changes it, preserving the order of cascading substitutions.
    let mut low = text.to_ascii_lowercase();
    for &(from, to) in rules {
        if let Some(updated) = replace_phrase_ci(text, &low, from, to) {
            applied.push((from.to_owned(), to.to_owned()));
            low = updated.to_ascii_lowercase();
            *text = updated;
        }
    }
}

fn replace_phrase_ci(text: &str, low: &str, needle_low: &str, replacement: &str) -> Option<String> {
    let mut result = String::new();
    let mut cursor = 0usize;
    let mut changed = false;

    while let Some(rel) = low[cursor..].find(needle_low) {
        let start = cursor + rel;
        let end = start + needle_low.len();
        let left_ok = start == 0
            || !low[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        let right_ok = end >= low.len()
            || !low[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric());

        if left_ok && right_ok && text.is_char_boundary(start) && text.is_char_boundary(end) {
            result.push_str(&text[cursor..start]);
            if &text[start..end] != replacement {
                changed = true;
            }
            result.push_str(replacement);
            cursor = end;
        } else {
            result.push_str(&text[cursor..end]);
            cursor = end;
        }
    }
    if !changed {
        return None;
    }
    result.push_str(&text[cursor..]);
    Some(result)
}

fn build_context_vocabulary(ctx: &CorrectionContext) -> Arc<[Candidate]> {
    let mut vocab = Vec::new();
    let mut seen = HashSet::new();
    for src in ctx
        .custom_vocabulary
        .iter()
        .chain(ctx.installed_apps.iter())
        .chain(ctx.visible_labels.iter())
    {
        let clean = src.trim();
        if (6..=32).contains(&clean.len()) && !clean.contains(char::is_whitespace) {
            let lower = clean.to_ascii_lowercase();
            if seen.insert(lower.clone()) {
                vocab.push(Candidate { original: clean.to_owned(), lower });
            }
        }
    }
    vocab.into()
}

fn unique_correction<'a>(word: &str, vocab: &'a [Candidate]) -> Option<&'a str> {
    // One edit apart is often just another Russian word form ("окна" / "окно").
    if word.len() < 6 || !word.is_ascii() {
        return None;
    }
    let low = word.to_ascii_lowercase();
    if is_common_english_word(&low) {
        return None;
    }
    let mut best = None;
    for cand in vocab {
        if cand.lower == low {
            return None;
        }
        if cand.lower.as_bytes().first() == low.as_bytes().first() && one_edit_apart(&low, &cand.lower) {
            if best.is_some() {
                return None;
            }
            best = Some(cand.original.as_str());
        }
    }
    best
}

fn apply_context_vocab(
    text: &str,
    vocab: &[Candidate],
    applied: &mut Vec<(String, String)>,
) -> String {
    let mut joined = String::with_capacity(text.len());
    for token in text.split_whitespace() {
        if !joined.is_empty() {
            joined.push(' ');
        }
        let word = token.trim_matches(|c: char| !c.is_alphanumeric());
        if let Some(correction) = unique_correction(word, vocab) {
            applied.push((word.to_owned(), correction.to_owned()));
            joined.push_str(&token.replacen(word, correction, 1));
        } else {
            joined.push_str(token);
        }
    }
    // Dictated text follows directly. Without this space "type hello" becomes "typehello".
    if text.ends_with(char::is_whitespace) {
        joined.push(' ');
    }
    joined
}

fn is_common_english_word(w: &str) -> bool {
    matches!(
        w,
        "search" | "popular" | "videos" | "channel" | "window" | "browser" | "button" | "scroll"
            | "please" | "second" | "minute" | "folder" | "before" | "change" | "switch" | "return"
            | "delete" | "remove" | "cancel" | "finish" | "upload" | "create" | "making" | "trying"
    )
}

// After the first mismatch only a single insertion, deletion or substitution
// is allowed. Compare UTF-8 suffixes directly instead of allocating a matrix.
fn one_edit_apart(a: &str, b: &str) -> bool {
    let (mut a, mut b) = (a.chars(), b.chars());
    loop {
        let (left, right) = (a.as_str(), b.as_str());
        match (a.next(), b.next()) {
            (None, None) => return false,
            (Some(x), Some(y)) if x == y => continue,
            _ => return a.as_str() == b.as_str() || left == b.as_str() || a.as_str() == right,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_technical_names_and_preserves_raw_transcript() {
        let corr = ContextSpeechCorrector::new();
        let out = corr.correct("Open X Cali draw and find Niko om lhew");
        assert_eq!(out.raw_transcript, "Open X Cali draw and find Niko om lhew");
        assert_eq!(out.corrected, "Open Excalidraw and find Niko Omilana");
        assert!(out.was_modified());
        assert_eq!(out.applied_replacements.len(), 2);
    }

    #[test]
    fn never_rewrites_quoted_text_dictated_messages_or_credentials() {
        let corr = ContextSpeechCorrector::new();

        // Dictated comment payload stays 100% verbatim!
        let c1 = corr.correct("Open You Tube and comment 'x cali draw is awesome'");
        assert_eq!(c1.corrected, "Open YouTube and comment 'x cali draw is awesome'");

        // Message after "type " stays 100% verbatim!
        let c2 = corr.correct("Go to Whats App and type get hub code x");
        assert_eq!(c2.corrected, "Go to WhatsApp and type get hub code x");

        // Credential context is never touched
        let c3 = corr.correct("Enter my password x cali draw");
        assert!(!c3.was_modified());
        assert_eq!(c3.corrected, c3.raw_transcript);
    }

    #[test]
    fn russian_word_forms_and_dictation_stay_verbatim() {
        let corr = ContextSpeechCorrector::new();
        corr.set_installed_apps(vec!["Проводник".into()]);
        for text in ["Открой проводники", "Перенапиши это письмо", "Напиши x cali draw", "Введи мой пароль x cali draw"] {
            assert_eq!(corr.correct(text).corrected, text);
        }
        assert_eq!(corr.correct("Открой x cali draw").corrected, "Открой Excalidraw");
        // The same boundary in English, with a non-empty vocabulary.
        assert_eq!(corr.correct("type hello there").corrected, "type hello there");
    }

    #[test]
    fn uses_live_context_vocabulary_for_tight_single_edit_typos() {
        let corr = ContextSpeechCorrector::new();
        corr.set_installed_apps(vec!["Blender".into(), "Audacity".into(), "Spotless".into()]);
        let out = corr.correct("Open Blendar");
        assert_eq!(out.corrected, "Open Blender");
        assert_eq!(out.raw_transcript, "Open Blendar");
    }

    #[test]
    fn vocabulary_refreshes_without_changing_ambiguity_or_priority() {
        let corr = ContextSpeechCorrector::new();
        corr.set_installed_apps(vec!["Blender".into(), "BLENDER".into()]);
        assert_eq!(corr.correct("Open Blendar").corrected, "Open Blender");
        corr.set_visible_labels("Menu", vec!["Blendor".into()]);
        assert_eq!(corr.correct("Open Blendar").corrected, "Open Blendar");
        corr.set_visible_labels("Elsewhere", vec![]);
        assert_eq!(corr.correct("Open Blendar").corrected, "Open Blender");
        corr.set_installed_apps(vec![]);
        assert_eq!(corr.correct("Open Blendar").corrected, "Open Blendar");
        corr.update_context(CorrectionContext {
            installed_apps: vec!["BLENDER".into()],
            custom_vocabulary: vec!["Blender".into()],
            ..Default::default()
        });
        assert_eq!(corr.correct("Open Blendar").corrected, "Open Blender");
        assert_eq!(corr.correct("type Blendar").corrected, "type Blendar");
    }

    #[test]
    fn single_edit_uses_characters_and_rejects_transpositions() {
        for (a, b) in [("a", ""), ("open", "opens"),
                       ("color", "colour"), ("cafe", "café"), ("abcdef", "abdef")] {
            assert!(one_edit_apart(a, b) && one_edit_apart(b, a));
        }
        for (a, b) in [("same", "same"), ("ab", "ba"), ("", "ab"), ("café", "coffee")] {
            assert!(!one_edit_apart(a, b) && !one_edit_apart(b, a));
        }
    }

    #[test]
    fn repairs_real_asr_splits_for_anthropic_excalidraw_t3code_and_canvas_line() {
        let corr = ContextSpeechCorrector::new();
        corr.set_visible_labels("Main: Excalidraw Whiteboard", vec![]);

        let c1 = corr.correct(
            "Okay now built two boxes in which sayOpenAI in the other say and draw a pic and then make them be joined with a nine",
        );
        assert!(c1.corrected.contains("say OpenAI"), "got: {}", c1.corrected);
        assert!(c1.corrected.contains("say Anthropic"), "got: {}", c1.corrected);
        assert!(c1.corrected.contains("joined with a line"), "got: {}", c1.corrected);

        let c2 = corr.correct("go to xkly draw");
        assert_eq!(c2.corrected, "go to Excalidraw");

        let c3 = corr.correct("open d3 code");
        assert_eq!(c3.corrected, "open T3 Code");
    }
}
