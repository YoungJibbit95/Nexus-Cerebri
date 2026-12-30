//! Provenance of interpreted values.
//!
//! Drafts produced here are *interpretation evidence*. They are deliberately not expressed with
//! the CPIR [`cerebri_types::Provenance`] enumeration: `Provenance::UserExplicit` is a fact
//! source, and a value derived by a rule is not a stated fact. Keeping source and derivation
//! separate also prevents a later reader from mistaking a guess for an assertion.

use serde::{Deserialize, Serialize};

/// Stable identifier of one hand-written interpretation rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleId {
    /// A create-draft intent marker.
    IntentCreate,
    /// A find-slot intent marker.
    IntentFind,
    /// A guard for non-calendar domains.
    DomainGuard,
    /// A relative date phrase such as "morgen" or "tomorrow".
    DateRelative,
    /// A weekday phrase such as "Dienstag" or "next monday".
    DateWeekday,
    /// A time-of-day phrase.
    TimeOfDay,
    /// A duration phrase.
    Duration,
    /// A negation marker.
    Negation,
    /// A title marker.
    Title,
}

/// Where an interpreted expression came from.
///
/// The only value is untrusted user text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceOrigin {
    /// The value was read from user-authored text.
    UserText,
}

/// How a draft value was derived.
///
/// Kept separate from [`SourceOrigin`] so a derived value can never be mistaken for a stated
/// fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DerivationKind {
    /// Exactly one rule produced the value.
    DeterministicRule {
        /// The rule that produced it.
        rule_id: RuleId,
    },
    /// Several rules combined into one value, sorted and de-duplicated by [`RuleId`].
    DeterministicCombination {
        /// The contributing rules.
        rule_ids: Vec<RuleId>,
    },
}
