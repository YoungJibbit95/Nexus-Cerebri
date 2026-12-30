//! UTF-8 byte spans and their JavaScript/TypeScript presentation projection.
//!
//! Every offset in this module indexes the *original, un-normalized* interpretation text.
//! No offset is ever computed against a case-folded or normalized copy, so a span can always
//! be verified by slicing the source text directly.

use serde::{Deserialize, Serialize};

/// A half-open UTF-8 byte range `[start, end)` into the original interpretation text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    /// Inclusive UTF-8 byte offset.
    pub start: usize,
    /// Exclusive UTF-8 byte offset.
    pub end: usize,
}

/// A UTF-16 code-unit range, as used by JavaScript and TypeScript string indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Utf16Range {
    /// Inclusive UTF-16 code-unit index.
    pub start: usize,
    /// Exclusive UTF-16 code-unit index.
    pub end: usize,
}

/// Why a span cannot be used against a given text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanError {
    /// `start > end`, or `end` exceeds the text length.
    OutOfBounds,
    /// A boundary falls inside a multi-byte UTF-8 sequence.
    NotCharBoundary,
}

impl std::fmt::Display for SpanError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfBounds => formatter.write_str("span is out of bounds"),
            Self::NotCharBoundary => {
                formatter.write_str("span boundary is not a UTF-8 character boundary")
            }
        }
    }
}

impl std::error::Error for SpanError {}

impl Span {
    /// Construct a span, validating bounds and character boundaries against `text`.
    pub fn new(text: &str, start: usize, end: usize) -> Result<Self, SpanError> {
        let span = Self { start, end };
        span.validate(text)?;
        Ok(span)
    }

    /// Validate this span against `text` without allocating.
    pub fn validate(self, text: &str) -> Result<(), SpanError> {
        if self.start > self.end || self.end > text.len() {
            return Err(SpanError::OutOfBounds);
        }
        if !text.is_char_boundary(self.start) || !text.is_char_boundary(self.end) {
            return Err(SpanError::NotCharBoundary);
        }
        Ok(())
    }

    /// Slice the original text. Fails unless the span is valid for `text`.
    pub fn slice(self, text: &str) -> Result<&str, SpanError> {
        self.validate(text)?;
        Ok(&text[self.start..self.end])
    }

    /// Project the UTF-8 byte span onto UTF-16 code units.
    ///
    /// This is the single defined bridge to JavaScript/TypeScript presentation indices. A client
    /// must consume this projection instead of recomputing offsets from a string copy, so that
    /// non-BMP characters (four UTF-8 bytes, two UTF-16 code units) never shift a highlight.
    pub fn utf16_range(self, text: &str) -> Result<Utf16Range, SpanError> {
        self.validate(text)?;
        let start = text[..self.start].encode_utf16().count();
        let end = start + text[self.start..self.end].encode_utf16().count();
        Ok(Utf16Range { start, end })
    }
}
