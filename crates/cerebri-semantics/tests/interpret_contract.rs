//! Behavioural contract of the deterministic interpretation baseline.

use cerebri_semantics::interpret::{
    IntentDraft, IntentKind, InterpretError, InterpretOutcome, InterpretRequest, Interpretation,
    Locale, MAX_INPUT_BYTES, SlotKey, SlotValue, Span, UnsupportedReason, Utf16Range, interpret,
};
use cerebri_temporal::{Instant, TimeZoneId};

const BERLIN: &str = "Europe/Berlin";
const REFERENCE: &str = "2026-03-25T09:00:00Z";

fn request(text: &str, locale: Locale, zone: &str, reference: &str) -> InterpretRequest {
    InterpretRequest {
        text: text.to_string(),
        locale,
        timezone: zone.parse::<TimeZoneId>().expect("known IANA zone"),
        reference_time: reference.parse::<Instant>().expect("RFC 3339 instant"),
    }
}

fn interpretation(text: &str, locale: Locale, zone: &str, reference: &str) -> Interpretation {
    interpret(&request(text, locale, zone, reference)).expect("request is valid")
}

fn outcome(text: &str, locale: Locale, zone: &str, reference: &str) -> InterpretOutcome {
    interpretation(text, locale, zone, reference).outcome
}

fn draft(outcome: InterpretOutcome) -> IntentDraft {
    match outcome {
        InterpretOutcome::Draft(draft) => draft,
        other => panic!("expected a draft, got {other:?}"),
    }
}

fn start(draft: &IntentDraft) -> Instant {
    match &draft.slots[&SlotKey::Start].value {
        SlotValue::Start(instant) => *instant,
        other => panic!("expected a start slot, got {other:?}"),
    }
}

#[test]
fn resolves_local_time_in_the_injected_zone() {
    let draft = draft(outcome(
        "Erstelle einen Termin morgen um 9 Uhr für 60 Minuten.",
        Locale::De,
        BERLIN,
        REFERENCE,
    ));
    assert_eq!(draft.intent, IntentKind::CreateEventDraft);
    assert_eq!(start(&draft).to_rfc3339(), "2026-03-26T08:00:00+00:00");
    match &draft.slots[&SlotKey::Duration].value {
        SlotValue::Duration(duration) => assert_eq!(duration.as_seconds(), 3600),
        other => panic!("expected a duration slot, got {other:?}"),
    }
}

#[test]
fn resolves_weekday_phrases_in_both_locales() {
    let german = draft(outcome(
        "Plane nächsten Dienstag um 14:30 Uhr.",
        Locale::De,
        BERLIN,
        REFERENCE,
    ));
    assert_eq!(start(&german).to_rfc3339(), "2026-03-31T12:30:00+00:00");

    let english = draft(outcome(
        "Schedule a meeting next Monday at 9am for 45 minutes.",
        Locale::En,
        BERLIN,
        REFERENCE,
    ));
    assert_eq!(start(&english).to_rfc3339(), "2026-03-30T07:00:00+00:00");
}

#[test]
fn nested_relative_date_is_one_phrase_but_separate_dates_still_conflict() {
    let text = "Schedule day after tomorrow at 9 am.";
    let result = draft(outcome(text, Locale::En, BERLIN, REFERENCE));
    assert_eq!(start(&result).to_rfc3339(), "2026-03-27T08:00:00+00:00");
    assert_eq!(
        result.slots[&SlotKey::Start].span.slice(text),
        Ok("day after tomorrow at 9 am")
    );
    assert!(matches!(
        outcome(
            "Schedule tomorrow and day after tomorrow at 9 am.",
            Locale::En,
            BERLIN,
            REFERENCE
        ),
        InterpretOutcome::Unsupported {
            reason: UnsupportedReason::MultipleEvents
        }
    ));
}

#[test]
fn dotted_meridiem_never_falls_back_to_a_bare_hour() {
    for text in [
        "Schedule tomorrow at 3 p.m.",
        "Schedule tomorrow at 3:15 P.M.",
        "Schedule tomorrow at 12a.m.",
    ] {
        assert!(matches!(
            outcome(text, Locale::En, BERLIN, REFERENCE),
            InterpretOutcome::ClarificationNeeded { missing, .. }
                if missing == [SlotKey::Start]
        ));
    }
    let valid = draft(outcome(
        "Schedule tomorrow at 3 pm.",
        Locale::En,
        BERLIN,
        REFERENCE,
    ));
    assert_eq!(start(&valid).to_rfc3339(), "2026-03-26T14:00:00+00:00");
}

#[test]
fn fractional_duration_never_yields_an_integer_suffix() {
    for (text, locale) in [
        ("Schedule tomorrow at 9 am for 1.5 hours.", Locale::En),
        ("Schedule tomorrow at 9 am for .5 hours.", Locale::En),
        ("Plane morgen um 9 Uhr für 1,25 Stunden.", Locale::De),
    ] {
        let result = draft(outcome(text, locale, BERLIN, REFERENCE));
        assert!(!result.slots.contains_key(&SlotKey::Duration));
    }
    let text = "Plane morgen um 9 Uhr,30 Minuten.";
    let result = draft(outcome(text, Locale::De, BERLIN, REFERENCE));
    assert_eq!(
        result.slots[&SlotKey::Duration].span.slice(text),
        Ok("30 Minuten")
    );
}

#[test]
fn dst_gap_is_a_clarification_not_a_guess() {
    // 2026-03-29 02:30 does not exist in Europe/Berlin.
    let outcome = outcome(
        "Erstelle einen Termin morgen um 2:30 Uhr.",
        Locale::De,
        BERLIN,
        "2026-03-28T09:00:00Z",
    );
    match outcome {
        InterpretOutcome::ClarificationNeeded {
            missing,
            conflicting,
            spans,
        } => {
            assert_eq!(missing, vec![SlotKey::Start]);
            assert!(conflicting.is_empty());
            assert!(!spans.is_empty());
        }
        other => panic!("expected a clarification, got {other:?}"),
    }
}

#[test]
fn dst_fold_is_a_clarification_not_a_guess() {
    // 2026-10-25 02:30 exists twice in Europe/Berlin.
    let outcome = outcome(
        "Erstelle einen Termin morgen um 2:30 Uhr.",
        Locale::De,
        BERLIN,
        "2026-10-24T09:00:00Z",
    );
    match outcome {
        InterpretOutcome::ClarificationNeeded { missing, .. } => {
            assert_eq!(missing, vec![SlotKey::Start]);
        }
        other => panic!("expected a clarification, got {other:?}"),
    }
}

#[test]
fn the_day_before_the_fold_still_resolves() {
    let draft = draft(outcome(
        "Erstelle einen Termin morgen um 2:30 Uhr.",
        Locale::De,
        BERLIN,
        "2026-10-23T09:00:00Z",
    ));
    assert_eq!(start(&draft).to_rfc3339(), "2026-10-24T00:30:00+00:00");
}

#[test]
fn unicode_spans_stay_on_original_bytes() {
    let text = "📅 Erstelle einen Termin übermorgen um 9 Uhr – bitte pünktlich.";
    let interpretation = interpretation(text, Locale::De, BERLIN, REFERENCE);

    for entry in &interpretation.trace {
        let sliced = entry.span.slice(text).expect("trace span is valid");
        assert!(!sliced.is_empty());
        assert!(entry.span.utf16_range(text).expect("utf16").end <= text.encode_utf16().count());
    }

    // The emoji is four UTF-8 bytes but two UTF-16 code units.
    let emoji = Span::new(text, 0, 4).expect("emoji span");
    assert_eq!(
        emoji.utf16_range(text).expect("utf16"),
        Utf16Range { start: 0, end: 2 }
    );

    // A span may not split a multi-byte sequence.
    assert!(Span::new(text, 1, 4).is_err());
    assert!(Span::new(text, 0, 3).is_err());
    assert_eq!(
        Span::new(text, 5, 13).expect("marker").slice(text),
        Ok("Erstelle")
    );

    let draft = draft(interpretation.outcome);
    assert_eq!(start(&draft).to_rfc3339(), "2026-03-27T08:00:00+00:00");
    let start_span = draft.slots[&SlotKey::Start].span;
    assert_eq!(start_span.slice(text), Ok("übermorgen um 9 Uhr"));
    assert_eq!(
        start_span.utf16_range(text).expect("utf16"),
        Utf16Range { start: 25, end: 44 }
    );
}

#[test]
fn conflicting_values_are_never_overwritten() {
    let outcome = outcome(
        "Erstelle einen Termin morgen um 9 Uhr oder um 10 Uhr.",
        Locale::De,
        BERLIN,
        REFERENCE,
    );
    match outcome {
        InterpretOutcome::ClarificationNeeded {
            missing,
            conflicting,
            spans,
        } => {
            assert!(
                missing.is_empty(),
                "nothing is missing, the value conflicts"
            );
            assert_eq!(conflicting, vec![SlotKey::Start]);
            assert_eq!(spans.len(), 2, "both candidate spans are reported");
        }
        other => panic!("expected a clarification, got {other:?}"),
    }
}

#[test]
fn conflicting_durations_are_never_summed() {
    let outcome = outcome(
        "Erstelle einen Termin morgen um 9 Uhr für 1 Stunde oder 2 Stunden.",
        Locale::De,
        BERLIN,
        REFERENCE,
    );
    match outcome {
        InterpretOutcome::ClarificationNeeded {
            conflicting,
            missing,
            ..
        } => {
            assert!(missing.is_empty());
            assert_eq!(conflicting, vec![SlotKey::Duration]);
        }
        other => panic!("expected a clarification, got {other:?}"),
    }
}

#[test]
fn multiple_events_are_unsupported() {
    let outcome = outcome(
        "Erstelle einen Termin morgen und übermorgen um 9 Uhr.",
        Locale::De,
        BERLIN,
        REFERENCE,
    );
    assert!(matches!(
        outcome,
        InterpretOutcome::Unsupported {
            reason: UnsupportedReason::MultipleEvents
        }
    ));
}

#[test]
fn negation_and_title_are_preserved() {
    let draft = draft(outcome(
        "Erstelle keinen Termin morgen um 9 Uhr namens Zahnarzt.",
        Locale::De,
        BERLIN,
        REFERENCE,
    ));
    assert_eq!(
        draft.slots[&SlotKey::Negation]
            .span
            .slice("Erstelle keinen Termin morgen um 9 Uhr namens Zahnarzt."),
        Ok("keinen")
    );
    match &draft.slots[&SlotKey::Title].value {
        SlotValue::Title(title) => assert_eq!(title, "Zahnarzt."),
        other => panic!("expected a title slot, got {other:?}"),
    }
}

#[test]
fn distinguishes_unknown_from_unsupported() {
    assert_eq!(
        outcome("Hello there.", Locale::En, BERLIN, REFERENCE),
        InterpretOutcome::Unknown
    );
    assert!(matches!(
        outcome("Wie ist das Wetter morgen?", Locale::De, BERLIN, REFERENCE),
        InterpretOutcome::Unsupported {
            reason: UnsupportedReason::NonCalendarDomain
        }
    ));
    assert!(matches!(
        outcome("morgen um 9 Uhr", Locale::De, BERLIN, REFERENCE),
        InterpretOutcome::Unsupported {
            reason: UnsupportedReason::NoIntent
        }
    ));
}

#[test]
fn a_missing_time_never_defaults_to_midnight() {
    let outcome = outcome(
        "Erstelle einen Termin morgen.",
        Locale::De,
        BERLIN,
        REFERENCE,
    );
    match outcome {
        InterpretOutcome::ClarificationNeeded { missing, spans, .. } => {
            assert_eq!(missing, vec![SlotKey::Start]);
            assert_eq!(spans.len(), 1);
        }
        other => panic!("expected a clarification, got {other:?}"),
    }
}

#[test]
fn rejects_oversized_input() {
    let request = request(
        &"a".repeat(MAX_INPUT_BYTES + 1),
        Locale::De,
        BERLIN,
        REFERENCE,
    );
    assert!(matches!(
        interpret(&request),
        Err(InterpretError::InputTooLong {
            limit: MAX_INPUT_BYTES
        })
    ));
}

#[test]
fn interpretation_is_deterministic() {
    let request = request(
        "Erstelle einen Termin morgen um 9 Uhr für 60 Minuten.",
        Locale::De,
        BERLIN,
        REFERENCE,
    );
    assert_eq!(
        interpret(&request).expect("valid"),
        interpret(&request).expect("valid")
    );
}

/// The interpretation layer must never reach into fact or planning types.
const MODULE_SOURCES: &[(&str, &str)] = &[
    ("evidence.rs", include_str!("../src/interpret/evidence.rs")),
    ("explain.rs", include_str!("../src/interpret/explain.rs")),
    ("grammar.rs", include_str!("../src/interpret/grammar.rs")),
    ("locale.rs", include_str!("../src/interpret/locale.rs")),
    ("mod.rs", include_str!("../src/interpret/mod.rs")),
    ("outcome.rs", include_str!("../src/interpret/outcome.rs")),
    ("request.rs", include_str!("../src/interpret/request.rs")),
    ("span.rs", include_str!("../src/interpret/span.rs")),
    (
        "temporal_phrase.rs",
        include_str!("../src/interpret/temporal_phrase.rs"),
    ),
    ("tokenize.rs", include_str!("../src/interpret/tokenize.rs")),
];

#[test]
fn interpretation_never_touches_fact_or_planning_types() {
    for (name, source) in MODULE_SOURCES {
        // Prose may explain the distinction; only code is constrained.
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for forbidden in [
            "cerebri_core",
            "cerebri_planner",
            "EvidenceField",
            "Confidence",
            "Provenance::",
            "Utc::now",
            "SystemTime",
            "unsafe",
        ] {
            assert!(
                !code.contains(forbidden),
                "{name} must not reference {forbidden}"
            );
        }
    }
}
