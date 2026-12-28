//! A case-folded matching view that preserves original byte offsets.
//!
//! Matching is case-insensitive, but every reported span is mapped back to the *original*
//! text. The folded view exists only so the lexicon can be matched without normalizing the
//! source: no offset is ever produced from a transformed string.

use super::span::Span;

/// Folds one character for matching.
///
/// The fold is intentionally one-to-one in characters so that the folded view and the original
/// text share a character index space. It is not a full Unicode casefold and is not a
/// normalization authority.
pub(crate) fn fold_char(value: char) -> char {
    value.to_lowercase().next().unwrap_or(value)
}

/// A lower-cased character view of the original text.
pub(crate) struct FoldedText<'a> {
    /// The original text.
    pub(crate) text: &'a str,
    /// Folded characters, one per original character.
    pub(crate) chars: Vec<char>,
    /// UTF-8 byte offset of each character, plus the text length as a sentinel.
    pub(crate) starts: Vec<usize>,
}

impl<'a> FoldedText<'a> {
    /// Build the folded view of `text`.
    pub(crate) fn new(text: &'a str) -> Self {
        let mut chars = Vec::new();
        let mut starts = Vec::new();
        for (offset, value) in text.char_indices() {
            chars.push(fold_char(value));
            starts.push(offset);
        }
        starts.push(text.len());
        Self {
            text,
            chars,
            starts,
        }
    }

    /// Character count of the original text.
    pub(crate) fn char_len(&self) -> usize {
        self.chars.len()
    }

    /// Map a character range to a byte span in the original text.
    pub(crate) fn span(&self, start: usize, end: usize) -> Span {
        Span {
            start: self.starts[start],
            end: self.starts[end],
        }
    }

    /// Convert a byte offset to a character index.
    pub(crate) fn char_index(&self, byte: usize) -> usize {
        self.starts.partition_point(|start| *start < byte)
    }

    /// All non-overlapping occurrences of `needle`, left to right.
    pub(crate) fn find_all(&self, needle: &str) -> Vec<Span> {
        let needle: Vec<char> = needle.chars().map(fold_char).collect();
        let mut found = Vec::new();
        if needle.is_empty() || needle.len() > self.chars.len() {
            return found;
        }
        let mut index = 0;
        while index + needle.len() <= self.chars.len() {
            if self.chars[index..index + needle.len()] == needle[..] {
                found.push(self.span(index, index + needle.len()));
                index += needle.len();
            } else {
                index += 1;
            }
        }
        found
    }

    /// All occurrences of `needle` that are delimited by non-alphanumeric characters.
    pub(crate) fn find_all_words(&self, needle: &str) -> Vec<Span> {
        self.find_all(needle)
            .into_iter()
            .filter(|span| self.is_word_span(*span))
            .collect()
    }

    /// The first word-delimited occurrence of `needle`.
    pub(crate) fn find_word(&self, needle: &str) -> Option<Span> {
        self.find_all_words(needle).into_iter().next()
    }

    fn is_word_span(&self, span: Span) -> bool {
        let start = self.char_index(span.start);
        let end = self.char_index(span.end);
        let left_ok = start == 0 || !self.chars[start - 1].is_alphanumeric();
        let right_ok = end >= self.chars.len() || !self.chars[end].is_alphanumeric();
        left_ok && right_ok
    }

    /// The word immediately before `span`, if any.
    pub(crate) fn previous_word(&self, span: Span) -> Option<Span> {
        let mut index = self.char_index(span.start);
        while index > 0 && !self.chars[index - 1].is_alphanumeric() {
            index -= 1;
        }
        if index == 0 {
            return None;
        }
        let end = index;
        while index > 0 && self.chars[index - 1].is_alphanumeric() {
            index -= 1;
        }
        Some(self.span(index, end))
    }

    /// Whether the word immediately before `span` is one of `words` (folded comparison).
    pub(crate) fn previous_word_is(&self, span: Span, words: &[&str]) -> bool {
        self.previous_word(span)
            .is_some_and(|previous| self.matches_folded(previous, words))
    }

    /// Whether the folded content of `span` equals one of `words`.
    pub(crate) fn matches_folded(&self, span: Span, words: &[&str]) -> bool {
        let start = self.char_index(span.start);
        let end = self.char_index(span.end);
        words.iter().any(|word| {
            word.chars()
                .map(fold_char)
                .eq(self.chars[start..end].iter().copied())
        })
    }
}
