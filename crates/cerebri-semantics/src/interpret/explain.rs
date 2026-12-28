//! The deterministic rule trace.

use serde::{Deserialize, Serialize};

use super::evidence::RuleId;
use super::outcome::SlotKey;
use super::span::Span;

/// One rule application.
///
/// The trace is ordered by `(span.start, span.end, rule_id)` and de-duplicated, so it is a
/// stable replay source for the Lab. It records *what matched*, never a score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleApplication {
    /// The rule that fired.
    pub rule_id: RuleId,
    /// The original-text span the rule consumed.
    pub span: Span,
    /// The slot this application contributed to, when it contributed one.
    pub produced: Option<SlotKey>,
}
