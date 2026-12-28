//! Typed interpretation outcomes.
//!
//! Everything here is a *draft*: it can inform a later, explicit step, but it carries no
//! planning authority, no feasibility decision and no permission.

use std::collections::BTreeMap;

use cerebri_temporal::{Duration, Instant};
use serde::{Deserialize, Serialize};

use super::evidence::{DerivationKind, SourceOrigin};
use super::explain::RuleApplication;
use super::span::Span;

/// The intent a draft expresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IntentKind {
    /// The user appears to want a new calendar draft.
    CreateEventDraft,
    /// The user appears to ask about availability.
    FindSlot,
}

/// The minimal slot vocabulary of this baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SlotKey {
    /// A draft title.
    Title,
    /// A draft start instant.
    Start,
    /// A draft duration.
    Duration,
    /// An explicit negation attached to the draft.
    Negation,
}

/// A typed draft value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SlotValue {
    /// A verbatim draft title.
    Title(String),
    /// A fully resolved start instant.
    Start(Instant),
    /// A positive duration.
    Duration(Duration),
    /// The original span of the negated phrase.
    Negation(Span),
}

/// One derived slot, with its original-text evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSlot {
    /// Which slot this is.
    pub key: SlotKey,
    /// The derived value.
    pub value: SlotValue,
    /// Original-text span the value was derived from.
    pub span: Span,
    /// Where the expression came from.
    pub origin: SourceOrigin,
    /// How the value was derived.
    pub derivation: DerivationKind,
}

/// A complete draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentDraft {
    /// The expressed intent.
    pub intent: IntentKind,
    /// Derived slots, ordered by [`SlotKey`].
    pub slots: BTreeMap<SlotKey, DraftSlot>,
    /// Union span of all contributing slot spans.
    pub span: Span,
}

/// Why no draft could be produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UnsupportedReason {
    /// Calendar-like text without a recognised intent marker.
    NoIntent,
    /// More than one distinct event was expressed.
    MultipleEvents,
    /// The text belongs to a domain this baseline explicitly does not interpret.
    NonCalendarDomain,
}

/// The result of one interpretation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InterpretOutcome {
    /// A complete draft.
    Draft(IntentDraft),
    /// The text is calendar-like but incomplete or contradictory.
    ClarificationNeeded {
        /// Required slots that could not be resolved.
        missing: Vec<SlotKey>,
        /// Slots with more than one distinct candidate value. Never silently resolved.
        conflicting: Vec<SlotKey>,
        /// Original-text spans that motivated the request.
        spans: Vec<Span>,
    },
    /// The text is outside the supported contract.
    Unsupported {
        /// Why it is unsupported.
        reason: UnsupportedReason,
    },
    /// No intent and no calendar expression was recognised.
    Unknown,
}

/// One complete interpretation, including the text its spans index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interpretation {
    /// The verbatim text every span indexes.
    ///
    /// Carrying the text itself (rather than a digest) makes span validity checkable without
    /// any additional artefact and keeps this crate free of a hard cryptographic dependency.
    pub source_text: String,
    /// The outcome.
    pub outcome: InterpretOutcome,
    /// Deterministic rule trace.
    pub trace: Vec<RuleApplication>,
}
