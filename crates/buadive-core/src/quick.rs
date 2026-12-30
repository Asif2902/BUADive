//! Small, complete requests that can be recognized without a planning turn.
//! The recognizer and executor share this grammar so a provisional transcript
//! cannot race its own final command to the planner.

use crate::SteerEvent;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Checks {
    pub screen: bool,
    pub hearing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickRequest {
    Greeting,
    Presence,
    Check(Checks),
    Window {
        verb: &'static str,
        companion_only: bool,
        checks: Checks,
    },
    ClarifyWindow,
    LeaveWindowAlone,
}

fn polite(mut s: &str) -> &str {
    while let Some(tail) = [
        "please",
        "can you",
        "could you",
        "would you",
        "will you",
        "hello",
        "hi",
        "hey",
        "okay",
        "ok",
        "actually",
        "uh",
        "um",
        "just",
    ]
    .iter()
    .find_map(|prefix| {
        s.strip_prefix(prefix).filter(|tail| {
            tail.starts_with([' ', ','])
                || (matches!(*prefix, "hello" | "hi" | "hey")
                    && (tail.starts_with("! ") || tail.starts_with(". ")))
        })
    }) {
        s = tail.trim_start_matches([' ', ',', '!', '.']);
    }
    s.strip_suffix(", please")
        .or_else(|| s.strip_suffix(" please"))
        .unwrap_or(s)
}

fn window(s: &str) -> Option<(&'static str, bool)> {
    let (verb, object) = s.split_once(' ').unwrap_or((s, ""));
    let verb = match verb {
        "close" => "close",
        "minimize" | "minimise" => "minimize",
        "maximize" | "maximise" => "maximize",
        "restore" => "restore",
        _ => return None,
    };
    let object = if verb == "close" {
        object.strip_prefix("down ").unwrap_or(object)
    } else {
        object
    };
    if matches!(
        object,
        "bua dive" | "buadive" | "the bua dive window" | "the bua dive app"
    ) {
        return Some((verb, true));
    }
    // Bare minimize/maximize are reversible. A close always needs an object.
    if verb != "close" && matches!(object, "" | "this" | "window" | "it") {
        return Some((verb, false));
    }
    let object = [
        "this ",
        "the current ",
        "the active ",
        "the ",
        "current ",
        "active ",
    ]
    .iter()
    .find_map(|lead| object.strip_prefix(lead))?;
    matches!(object, "app" | "application" | "window").then_some((verb, false))
}

fn check(s: &str, checks: &mut Checks) -> bool {
    match polite(s.trim_end_matches([',', '?'])) {
        "see my screen"
        | "see the screen"
        | "see my desktop"
        | "see this window"
        | "see the current window" => checks.screen = true,
        "hear me" | "hear me now" | "hear my voice" => checks.hearing = true,
        _ => return false,
    }
    true
}

pub fn recognize(raw: &str) -> Option<QuickRequest> {
    let normalized = raw
        .trim()
        .trim_end_matches(['.', '!', '?', ','])
        .to_ascii_lowercase()
        .replace('’', "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let text = polite(&normalized);
    if matches!(
        text,
        "hello" | "hi" | "hey" | "there" | "what's up" | "whats up" | "how are you" | "how's it going"
    ) && (text != "there" || matches!(normalized.as_str(), "hi there" | "hello there" | "hey there"))
    {
        return Some(QuickRequest::Greeting);
    }
    if matches!(
        text,
        "are you here" | "are you there" | "are you listening" | "are you still there"
    ) {
        return Some(QuickRequest::Presence);
    }
    if matches!(
        text,
        "what app is active"
            | "what application is active"
            | "what window is active"
            | "what app am i using"
            | "which app am i using"
            | "what's the active window"
            | "what is the active window"
    ) {
        return Some(QuickRequest::Check(Checks {
            screen: true,
            hearing: false,
        }));
    }
    let mut checks = Checks::default();
    let mut rest = text;
    // Permit only an explicit screen/audio check as a prefix. Keep every
    // other compound instruction (including "after saving") intact.
    while let Some((head, tail)) = rest.split_once(" and ") {
        if !check(head, &mut checks) {
            return None;
        }
        rest = polite(tail);
    }
    if check(rest, &mut checks) {
        return Some(QuickRequest::Check(checks));
    }
    if matches!(
        rest,
        "close" | "close down" | "close this" | "close it" | "close that"
    ) {
        return Some(QuickRequest::ClarifyWindow);
    }
    // "No" can introduce a retraction. Never remove it when matching an
    // affirmative command, where doing so could reverse the user's intent.
    let retraction = rest
        .strip_prefix("no, ")
        .or_else(|| rest.strip_prefix("no "))
        .unwrap_or(rest);
    if let Some(negative) = ["don't ", "do not ", "never "]
        .iter()
        .find_map(|prefix| retraction.strip_prefix(prefix))
    {
        return (window(negative).is_some()
            || matches!(
                negative,
                "close" | "close down" | "close this" | "close it" | "close that"
            ))
        .then_some(QuickRequest::LeaveWindowAlone);
    }
    let (verb, companion_only) = window(rest)?;
    Some(QuickRequest::Window {
        verb,
        companion_only,
        checks,
    })
}

/// Fail closed if contextual spelling correction changed an action, or its target.
pub fn finalized(input: &SteerEvent) -> Option<QuickRequest> {
    if !input.is_final
        || !input.is_user_intent()
        || matches!(
            input.signal,
            crate::SteerSignal::Stop | crate::SteerSignal::Hold | crate::SteerSignal::PrepareSession
        )
    {
        return None;
    }
    let parsed = recognize(&input.text);
    if let Some(raw) = input.raw_transcript.as_deref().filter(|raw| *raw != input.text) {
        let original = recognize(raw);
        if original != parsed
            && (matches!(original, Some(QuickRequest::Window { .. }))
                || matches!(parsed, Some(QuickRequest::Window { .. })))
        {
            return Some(QuickRequest::ClarifyWindow);
        }
    }
    parsed
}

/// Common short recognizer fragments. Match the entire fragment, never the
/// prefix of a longer sentence or quoted dictation.
pub fn speech_fragment(raw: &str) -> bool {
    matches!(
        raw.trim()
            .trim_end_matches(['.', ',', '!', '?'])
            .to_ascii_lowercase()
            .as_str(),
        "can use" | "could use" | "can you me" | "can you meet" | "could you me" | "can you may"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retractions_and_held_requests_cannot_be_window_actions() {
        for text in [
            "Don't close it",
            "Actually, do not close this window",
            "No, don't minimize it",
            "Never close down",
        ] {
            assert_eq!(recognize(text), Some(QuickRequest::LeaveWindowAlone), "{text}");
        }
        assert_eq!(recognize("No, close this window"), None);
        let ev = SteerEvent::voice_final("Actually, minimize this window", 4);
        assert!(matches!(
            finalized(&ev),
            Some(QuickRequest::Window { verb: "minimize", .. })
        ));
        for signal in [
            crate::SteerSignal::Stop,
            crate::SteerSignal::Hold,
            crate::SteerSignal::PrepareSession,
        ] {
            assert_eq!(finalized(&ev.clone().with_signal(signal)), None);
        }
    }

    #[test]
    fn exact_user_requests_only() {
        for s in [
            "Can you minimize",
            "Minimize the application",
            "Please minimise this window.",
            "Can you see my screen and can you Minimize the application",
        ] {
            assert!(
                matches!(
                    recognize(s),
                    Some(QuickRequest::Window {
                        verb: "minimize",
                        companion_only: false,
                        ..
                    })
                ),
                "{s}"
            );
        }
        assert!(matches!(
            recognize("Minimize BUA Dive"),
            Some(QuickRequest::Window {
                companion_only: true,
                ..
            })
        ));
        assert!(matches!(
            recognize("Could you close down this app?"),
            Some(QuickRequest::Window { verb: "close", .. })
        ));
        assert_eq!(recognize("Close down"), Some(QuickRequest::ClarifyWindow));
        assert_eq!(
            recognize("Do not close this app"),
            Some(QuickRequest::LeaveWindowAlone)
        );
        assert_eq!(recognize("Hello, what's up?"), Some(QuickRequest::Greeting));
        assert_eq!(recognize("Hello! What's up?"), Some(QuickRequest::Greeting));
        assert_eq!(recognize("Hey. What's up?"), Some(QuickRequest::Greeting));
        assert_eq!(recognize("Are you here?"), Some(QuickRequest::Presence));
        assert_eq!(
            recognize("Can you see my screen and can you hear me?"),
            Some(QuickRequest::Check(Checks {
                screen: true,
                hearing: true
            }))
        );
        for s in [
            "Can you see my screen and describe it",
            "Minimize all windows",
            "Open the app and close it",
            "Close this window after saving",
            "Close this app, but wait",
            "If I close this app",
            "Can you meet me tomorrow?",
            "Type hello what's up",
            "Don't ever minimize this window",
            "Can you see my screen and delete this file",
        ] {
            assert_eq!(recognize(s), None, "{s}");
            assert!(!speech_fragment(s));
        }
        let partial = SteerEvent::voice_partial("minimize this window", "minimize this window", 3);
        assert_eq!(finalized(&partial), None);
        let corrected =
            SteerEvent::voice_final("close this app", 3).with_raw_transcript("don't close this app");
        assert_eq!(finalized(&corrected), Some(QuickRequest::ClarifyWindow));
    }
}
