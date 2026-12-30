//! Deterministic, non-neural text interpretation (ADR-0017 Gate 1).
//!
//! This module produces *interpretation evidence* only: typed drafts with UTF-8 spans into the
//! verbatim source text and a deterministic rule trace. It never produces a fact, a permission,
//! a planning request or an action. It reads no clock, performs no I/O and depends on no learned
//! component, so the same [`InterpretRequest`] always yields the same [`Interpretation`].
//!
//! Two properties are structural rather than advisory:
//!
//! - Contradictory candidates for one slot are never overwritten. They produce
//!   [`InterpretOutcome::ClarificationNeeded`] with a `conflicting` key.
//! - Every span is a UTF-8 byte range into [`Interpretation::source_text`], and
//!   [`Span::utf16_range`] is the single defined projection to JavaScript/TypeScript
//!   presentation indices.

mod evidence;
mod explain;
mod grammar;
mod locale;
mod outcome;
mod request;
mod span;
mod temporal_phrase;
mod tokenize;

pub use evidence::{DerivationKind, RuleId, SourceOrigin};
pub use explain::RuleApplication;
pub use grammar::RuleSet;
pub use locale::Locale;
pub use outcome::{
    DraftSlot, IntentDraft, IntentKind, InterpretOutcome, Interpretation, SlotKey, SlotValue,
    UnsupportedReason,
};
pub use request::{InterpretError, InterpretRequest, MAX_INPUT_BYTES};
pub use span::{Span, SpanError, Utf16Range};

/// Interpret one bounded text with the built-in rule set.
///
/// # Errors
///
/// Returns [`InterpretError::InputTooLong`] when `request.text` exceeds [`MAX_INPUT_BYTES`],
/// and [`InterpretError::ReferenceTimeOutOfRange`] when the injected reference instant cannot
/// be projected onto the calendar.
pub fn interpret(request: &InterpretRequest) -> Result<Interpretation, InterpretError> {
    interpret_with(&RuleSet::builtin(), request)
}

/// Interpret with an explicitly supplied rule set.
///
/// This is the deterministic injection point for tests and for replaying historical rule sets.
///
/// # Errors
///
/// Same as [`interpret`].
pub fn interpret_with(
    rule_set: &RuleSet,
    request: &InterpretRequest,
) -> Result<Interpretation, InterpretError> {
    grammar::run(rule_set, request)
}
