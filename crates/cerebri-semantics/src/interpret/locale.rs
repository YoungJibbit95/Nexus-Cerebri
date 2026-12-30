//! A closed set of interpretation languages.

use serde::{Deserialize, Serialize};

/// The languages this baseline understands.
///
/// This is deliberately not a general internationalization authority: it selects the bounded
/// lexicon used by the rule set and is recorded with every interpretation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Locale {
    /// German.
    De,
    /// English.
    En,
}
