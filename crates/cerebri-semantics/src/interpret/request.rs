//! One bounded interpretation request.

use cerebri_temporal::{Instant, TimeZoneId};

use super::locale::Locale;

/// Maximum admitted input size in UTF-8 bytes.
pub const MAX_INPUT_BYTES: usize = 4096;

/// One interpretation request.
///
/// The host supplies `timezone` and `reference_time`. The module never reads a clock, never
/// consults a network and never assumes a local zone, so the same request always produces the
/// same interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpretRequest {
    /// The verbatim text to interpret. Spans index this text.
    pub text: String,
    /// Locale selecting the bounded lexicon.
    pub locale: Locale,
    /// Injected IANA zone used to resolve local dates and times.
    pub timezone: TimeZoneId,
    /// Injected reference instant. Never read from a clock.
    pub reference_time: Instant,
}

/// A request-level failure. Interpretation problems are outcomes, not errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpretError {
    /// The input exceeds [`MAX_INPUT_BYTES`].
    InputTooLong {
        /// The configured limit.
        limit: usize,
    },
    /// The supplied reference instant cannot be projected to a local date, or a relative date
    /// overflows the representable calendar.
    ReferenceTimeOutOfRange,
}

impl std::fmt::Display for InterpretError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InputTooLong { limit } => {
                write!(formatter, "input exceeds the {limit} byte limit")
            }
            Self::ReferenceTimeOutOfRange => {
                formatter.write_str("reference time is outside the representable calendar")
            }
        }
    }
}

impl std::error::Error for InterpretError {}
