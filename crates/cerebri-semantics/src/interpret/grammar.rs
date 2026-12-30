//! The deterministic rule engine.
//!
//! The engine collects candidates, refuses to overwrite contradictory ones, and only then
//! assembles a draft. There is no scoring, no probability and no hidden default.

use std::collections::{BTreeMap, BTreeSet};

use cerebri_temporal::{LocalDate, LocalTime, ZonedDateTime};

use super::evidence::{DerivationKind, RuleId, SourceOrigin};
use super::explain::RuleApplication;
use super::locale::Locale;
use super::outcome::{
    DraftSlot, IntentDraft, IntentKind, InterpretOutcome, Interpretation, SlotKey, SlotValue,
    UnsupportedReason,
};
use super::request::{InterpretError, InterpretRequest, MAX_INPUT_BYTES};
use super::span::Span;
use super::temporal_phrase::{self, Lexicon};
use super::tokenize::FoldedText;

/// The bounded, hand-authored rule set for German and English.
pub struct RuleSet {
    german: Lexicon,
    english: Lexicon,
}

impl RuleSet {
    /// The built-in rule set.
    pub fn builtin() -> Self {
        Self {
            german: temporal_phrase::DE,
            english: temporal_phrase::EN,
        }
    }

    fn lexicon(&self, locale: Locale) -> &Lexicon {
        match locale {
            Locale::De => &self.german,
            Locale::En => &self.english,
        }
    }
}

/// Run the rule set over one request.
pub(crate) fn run(
    rule_set: &RuleSet,
    request: &InterpretRequest,
) -> Result<Interpretation, InterpretError> {
    if request.text.len() > MAX_INPUT_BYTES {
        return Err(InterpretError::InputTooLong {
            limit: MAX_INPUT_BYTES,
        });
    }

    let folded = FoldedText::new(&request.text);
    let lexicon = rule_set.lexicon(request.locale);
    let mut trace = Vec::new();

    if let Some(span) = first_marker(&folded, lexicon.non_calendar_markers) {
        trace.push(application(RuleId::DomainGuard, span, None));
        return Ok(finish(
            request,
            InterpretOutcome::Unsupported {
                reason: UnsupportedReason::NonCalendarDomain,
            },
            trace,
        ));
    }

    let create_span = first_marker(&folded, lexicon.create_markers);
    let find_span = first_marker(&folded, lexicon.find_markers);
    if let Some(span) = create_span {
        trace.push(application(RuleId::IntentCreate, span, None));
    }
    if let Some(span) = find_span {
        trace.push(application(RuleId::IntentFind, span, None));
    }

    let dates =
        temporal_phrase::find_dates(&folded, lexicon, request.reference_time, request.timezone)?;
    let times = temporal_phrase::find_times(&folded, lexicon);
    let durations = temporal_phrase::find_durations(&folded, lexicon);
    let negations = temporal_phrase::find_negations(&folded, lexicon);
    let titles = temporal_phrase::find_titles(&folded, lexicon);

    for candidate in &dates {
        trace.push(application(
            candidate.rule_id,
            candidate.span,
            Some(SlotKey::Start),
        ));
    }
    for candidate in &times {
        trace.push(application(
            RuleId::TimeOfDay,
            candidate.span,
            Some(SlotKey::Start),
        ));
    }
    for candidate in &durations {
        trace.push(application(
            RuleId::Duration,
            candidate.span,
            Some(SlotKey::Duration),
        ));
    }
    for span in &negations {
        trace.push(application(
            RuleId::Negation,
            *span,
            Some(SlotKey::Negation),
        ));
    }
    for candidate in &titles {
        trace.push(application(
            RuleId::Title,
            candidate.span,
            Some(SlotKey::Title),
        ));
    }

    let temporal_present = !dates.is_empty() || !times.is_empty() || !durations.is_empty();
    let intent = if find_span.is_some() {
        Some(IntentKind::FindSlot)
    } else if create_span.is_some() {
        Some(IntentKind::CreateEventDraft)
    } else {
        None
    };

    let Some(intent) = intent else {
        let outcome = if temporal_present {
            InterpretOutcome::Unsupported {
                reason: UnsupportedReason::NoIntent,
            }
        } else {
            InterpretOutcome::Unknown
        };
        return Ok(finish(request, outcome, trace));
    };

    let distinct_dates: BTreeSet<LocalDate> =
        dates.iter().map(|candidate| candidate.date).collect();
    if distinct_dates.len() > 1 {
        return Ok(finish(
            request,
            InterpretOutcome::Unsupported {
                reason: UnsupportedReason::MultipleEvents,
            },
            trace,
        ));
    }

    let distinct_times: BTreeSet<LocalTime> =
        times.iter().map(|candidate| candidate.time).collect();
    let distinct_durations: BTreeSet<i64> = durations
        .iter()
        .map(|candidate| candidate.duration.as_seconds())
        .collect();
    let distinct_titles: BTreeSet<&str> = titles
        .iter()
        .map(|candidate| candidate.title.as_str())
        .collect();

    let mut missing = Vec::new();
    let mut conflicting = Vec::new();
    let mut spans = Vec::new();

    if distinct_times.len() > 1 {
        conflicting.push(SlotKey::Start);
        spans.extend(times.iter().map(|candidate| candidate.span));
    }
    if distinct_durations.len() > 1 {
        conflicting.push(SlotKey::Duration);
        spans.extend(durations.iter().map(|candidate| candidate.span));
    }
    if distinct_titles.len() > 1 {
        conflicting.push(SlotKey::Title);
        spans.extend(titles.iter().map(|candidate| candidate.span));
    }

    let start = match (
        distinct_dates.iter().next().copied(),
        distinct_times.iter().next().copied(),
    ) {
        (Some(date), Some(time)) if distinct_times.len() == 1 => {
            match ZonedDateTime::from_local(date, time, request.timezone) {
                Ok(zoned) => Some(zoned.instant),
                Err(_) => {
                    // A DST gap or fold is never resolved by guessing an offset.
                    missing.push(SlotKey::Start);
                    spans.extend(dates.iter().map(|candidate| candidate.span));
                    spans.extend(times.iter().map(|candidate| candidate.span));
                    None
                }
            }
        }
        _ => None,
    };

    if start.is_none()
        && !missing.contains(&SlotKey::Start)
        && !conflicting.contains(&SlotKey::Start)
    {
        missing.push(SlotKey::Start);
        spans.extend(dates.iter().map(|candidate| candidate.span));
        spans.extend(times.iter().map(|candidate| candidate.span));
    }

    if !missing.is_empty() || !conflicting.is_empty() {
        return Ok(finish(
            request,
            InterpretOutcome::ClarificationNeeded {
                missing,
                conflicting,
                spans: dedup_spans(spans),
            },
            trace,
        ));
    }

    let Some(start_instant) = start else {
        return Ok(finish(
            request,
            InterpretOutcome::ClarificationNeeded {
                missing: vec![SlotKey::Start],
                conflicting: Vec::new(),
                spans: dedup_spans(spans),
            },
            trace,
        ));
    };

    let start_spans: Vec<Span> = dates
        .iter()
        .map(|candidate| candidate.span)
        .chain(times.iter().map(|candidate| candidate.span))
        .collect();
    let Some(start_span) = union(start_spans.iter().copied()) else {
        return Ok(finish(
            request,
            InterpretOutcome::ClarificationNeeded {
                missing: vec![SlotKey::Start],
                conflicting: Vec::new(),
                spans: dedup_spans(spans),
            },
            trace,
        ));
    };

    let mut slots = BTreeMap::new();
    slots.insert(
        SlotKey::Start,
        DraftSlot {
            key: SlotKey::Start,
            value: SlotValue::Start(start_instant),
            span: start_span,
            origin: SourceOrigin::UserText,
            derivation: DerivationKind::DeterministicCombination {
                rule_ids: combined_rules(&dates),
            },
        },
    );
    if let Some(seconds) = distinct_durations.iter().next().copied()
        && let Some(candidate) = durations.first()
        && candidate.duration.as_seconds() == seconds
    {
        slots.insert(
            SlotKey::Duration,
            DraftSlot {
                key: SlotKey::Duration,
                value: SlotValue::Duration(candidate.duration),
                span: candidate.span,
                origin: SourceOrigin::UserText,
                derivation: DerivationKind::DeterministicRule {
                    rule_id: RuleId::Duration,
                },
            },
        );
    }
    if let Some(candidate) = titles.first() {
        slots.insert(
            SlotKey::Title,
            DraftSlot {
                key: SlotKey::Title,
                value: SlotValue::Title(candidate.title.clone()),
                span: candidate.span,
                origin: SourceOrigin::UserText,
                derivation: DerivationKind::DeterministicRule {
                    rule_id: RuleId::Title,
                },
            },
        );
    }
    if let Some(span) = negations.first().copied() {
        slots.insert(
            SlotKey::Negation,
            DraftSlot {
                key: SlotKey::Negation,
                value: SlotValue::Negation(span),
                span,
                origin: SourceOrigin::UserText,
                derivation: DerivationKind::DeterministicRule {
                    rule_id: RuleId::Negation,
                },
            },
        );
    }

    let draft_span = union(slots.values().map(|slot| slot.span)).unwrap_or(start_span);
    let draft = IntentDraft {
        intent,
        slots,
        span: draft_span,
    };
    Ok(finish(request, InterpretOutcome::Draft(draft), trace))
}

/// All rules that contributed to a resolved start, sorted and de-duplicated.
fn combined_rules(dates: &[temporal_phrase::DateCandidate]) -> Vec<RuleId> {
    let mut rule_ids: Vec<RuleId> = dates
        .iter()
        .map(|candidate| candidate.rule_id)
        .chain(std::iter::once(RuleId::TimeOfDay))
        .collect();
    rule_ids.sort_unstable();
    rule_ids.dedup();
    rule_ids
}

fn application(rule_id: RuleId, span: Span, produced: Option<SlotKey>) -> RuleApplication {
    RuleApplication {
        rule_id,
        span,
        produced,
    }
}

fn first_marker(folded: &FoldedText<'_>, markers: &[&str]) -> Option<Span> {
    markers
        .iter()
        .filter_map(|marker| folded.find_word(marker))
        .min_by_key(|span| (span.start, span.end))
}

fn union(spans: impl Iterator<Item = Span>) -> Option<Span> {
    spans.reduce(|left, right| Span {
        start: left.start.min(right.start),
        end: left.end.max(right.end),
    })
}

fn dedup_spans(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| (span.start, span.end));
    spans.dedup();
    spans
}

fn finish(
    request: &InterpretRequest,
    outcome: InterpretOutcome,
    mut trace: Vec<RuleApplication>,
) -> Interpretation {
    trace.sort_by_key(|entry| (entry.span.start, entry.span.end, entry.rule_id));
    trace.dedup();
    Interpretation {
        source_text: request.text.clone(),
        outcome,
        trace,
    }
}
