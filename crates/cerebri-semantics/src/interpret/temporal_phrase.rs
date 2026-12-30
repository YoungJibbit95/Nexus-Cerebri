//! Bounded German/English temporal phrase scanning.
//!
//! The scanner is deliberately small: a closed lexicon, no morphology, no stemming and no
//! inference beyond the literal expressions it knows. Anything it cannot resolve becomes a
//! clarification request instead of a default.

use cerebri_temporal::{
    Duration, Instant, LocalDate, LocalTime, TimeDelta, TimeZoneId, ZonedDateTime,
};

use super::evidence::RuleId;
use super::request::InterpretError;
use super::span::Span;
use super::tokenize::FoldedText;

/// One locale's closed vocabulary.
pub(crate) struct Lexicon {
    pub(crate) relative_dates: &'static [(&'static str, i64)],
    pub(crate) weekdays: &'static [(&'static str, u8)],
    pub(crate) weekday_prefixes: &'static [&'static str],
    pub(crate) time_anchors: &'static [&'static str],
    pub(crate) hour_words: &'static [&'static str],
    pub(crate) meridiem_am: &'static [&'static str],
    pub(crate) meridiem_pm: &'static [&'static str],
    pub(crate) minute_units: &'static [&'static str],
    pub(crate) hour_units: &'static [&'static str],
    pub(crate) negations: &'static [&'static str],
    pub(crate) title_markers: &'static [&'static str],
    pub(crate) create_markers: &'static [&'static str],
    pub(crate) find_markers: &'static [&'static str],
    pub(crate) non_calendar_markers: &'static [&'static str],
}

/// German lexicon.
pub(crate) const DE: Lexicon = Lexicon {
    relative_dates: &[("heute", 0), ("morgen", 1), ("übermorgen", 2)],
    weekdays: &[
        ("montag", 0),
        ("dienstag", 1),
        ("mittwoch", 2),
        ("donnerstag", 3),
        ("freitag", 4),
        ("samstag", 5),
        ("sonntag", 6),
    ],
    weekday_prefixes: &["nächsten", "nächste", "nächster", "kommenden", "kommende"],
    time_anchors: &["um"],
    hour_words: &["uhr"],
    meridiem_am: &[],
    meridiem_pm: &[],
    minute_units: &["minute", "minuten", "min"],
    hour_units: &["stunde", "stunden", "std"],
    negations: &["nicht", "kein", "keine", "keinen"],
    title_markers: &["namens"],
    create_markers: &[
        "erstelle",
        "erstellen",
        "plane",
        "planen",
        "termin",
        "trage",
        "eintragen",
        "vereinbare",
        "anlegen",
    ],
    find_markers: &["wann", "frei", "freie", "freien", "suche", "finde", "lücke"],
    non_calendar_markers: &["wetter", "rezept", "aktienkurs", "urlaubsziel"],
};

/// English lexicon.
pub(crate) const EN: Lexicon = Lexicon {
    relative_dates: &[("today", 0), ("tomorrow", 1), ("day after tomorrow", 2)],
    weekdays: &[
        ("monday", 0),
        ("tuesday", 1),
        ("wednesday", 2),
        ("thursday", 3),
        ("friday", 4),
        ("saturday", 5),
        ("sunday", 6),
    ],
    weekday_prefixes: &["next", "coming"],
    time_anchors: &["at"],
    hour_words: &["o'clock", "oclock"],
    meridiem_am: &["am"],
    meridiem_pm: &["pm"],
    minute_units: &["minute", "minutes", "min", "mins"],
    hour_units: &["hour", "hours", "h", "hr", "hrs"],
    negations: &["not", "no", "without"],
    title_markers: &["called", "titled"],
    create_markers: &[
        "schedule",
        "create",
        "add",
        "book",
        "meeting",
        "event",
        "call",
        "appointment",
    ],
    find_markers: &["when", "free", "find", "available", "slot", "opening"],
    non_calendar_markers: &["weather", "recipe", "stock price", "forecast"],
};

/// One date candidate.
pub(crate) struct DateCandidate {
    pub(crate) date: LocalDate,
    pub(crate) span: Span,
    pub(crate) rule_id: RuleId,
}

/// One time-of-day candidate.
pub(crate) struct TimeCandidate {
    pub(crate) time: LocalTime,
    pub(crate) span: Span,
}

/// One duration candidate.
pub(crate) struct DurationCandidate {
    pub(crate) duration: Duration,
    pub(crate) span: Span,
}

/// One title candidate.
pub(crate) struct TitleCandidate {
    pub(crate) title: String,
    pub(crate) span: Span,
}

/// Resolve relative date and weekday phrases against the injected reference instant.
pub(crate) fn find_dates(
    folded: &FoldedText<'_>,
    lexicon: &Lexicon,
    reference_time: Instant,
    timezone: TimeZoneId,
) -> Result<Vec<DateCandidate>, InterpretError> {
    let today = ZonedDateTime {
        instant: reference_time,
        timezone,
    }
    .local_date()
    .map_err(|_| InterpretError::ReferenceTimeOutOfRange)?;
    let mut candidates = Vec::new();

    for (phrase, offset_days) in lexicon.relative_dates {
        for span in folded.find_all_words(phrase) {
            let date = today
                .checked_add_signed(TimeDelta::days(*offset_days))
                .ok_or(InterpretError::ReferenceTimeOutOfRange)?;
            candidates.push(DateCandidate {
                date,
                span,
                rule_id: RuleId::DateRelative,
            });
        }
    }

    for (phrase, weekday) in lexicon.weekdays {
        for span in folded.find_all_words(phrase) {
            let current = weekday_index(today);
            let mut delta = (weekday + 7 - current) % 7;
            if delta == 0 && folded.previous_word_is(span, lexicon.weekday_prefixes) {
                delta = 7;
            }
            let date = today
                .checked_add_signed(TimeDelta::days(i64::from(delta)))
                .ok_or(InterpretError::ReferenceTimeOutOfRange)?;
            candidates.push(DateCandidate {
                date,
                span,
                rule_id: RuleId::DateWeekday,
            });
        }
    }

    // Keep "day after tomorrow" as one date without swallowing a separate "tomorrow".
    candidates
        .sort_by_key(|candidate| (candidate.span.start, std::cmp::Reverse(candidate.span.end)));
    candidates.dedup_by(|later, earlier| {
        later.span != earlier.span && later.span.end <= earlier.span.end
    });
    Ok(candidates)
}

/// Scan time-of-day expressions.
pub(crate) fn find_times(folded: &FoldedText<'_>, lexicon: &Lexicon) -> Vec<TimeCandidate> {
    let chars = &folded.chars;
    let mut candidates = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if !chars[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        if index > 0 && (chars[index - 1].is_alphanumeric() || chars[index - 1] == ':') {
            index += 1;
            continue;
        }
        match parse_time(folded, index, lexicon) {
            Some(candidate) => {
                index = folded.char_index(candidate.span.end);
                // Dotted meridiems are unsupported. Never drop one and assume a 24-hour time.
                let tail = skip_spaces(chars, index);
                if !matches!(&chars[tail..], ['a' | 'p', '.', 'm', ..]) {
                    candidates.push(candidate);
                }
            }
            None => index += 1,
        }
    }
    candidates
}

fn parse_time(folded: &FoldedText<'_>, start: usize, lexicon: &Lexicon) -> Option<TimeCandidate> {
    let chars = &folded.chars;
    let (digits, after_digits) = read_digits(chars, start);
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    let hour: u32 = digits.parse().ok()?;
    let after_digits_span = folded.span(start, after_digits);
    let spaced = skip_spaces(chars, after_digits);

    if spaced < chars.len() && chars[spaced] == ':' {
        let (minute_digits, after_minutes) = read_digits(chars, spaced + 1);
        if minute_digits.is_empty() || minute_digits.len() > 2 {
            return None;
        }
        let minute: u32 = minute_digits.parse().ok()?;
        let mut end = after_minutes;
        let mut meridiem = None;
        let tail = skip_spaces(chars, end);
        if let Some((word, word_end)) = read_word(chars, tail) {
            if lexicon.hour_words.iter().any(|known| word == *known) {
                end = word_end;
            } else if lexicon.meridiem_am.iter().any(|known| word == *known) {
                meridiem = Some(true);
                end = word_end;
            } else if lexicon.meridiem_pm.iter().any(|known| word == *known) {
                meridiem = Some(false);
                end = word_end;
            }
        }
        let time = build_time(hour, minute, meridiem)?;
        return Some(TimeCandidate {
            time,
            span: folded.span(start, end),
        });
    }

    let meridiem = read_word(chars, spaced).and_then(|(word, word_end)| {
        if lexicon.meridiem_am.iter().any(|known| word == *known) {
            Some((true, word_end))
        } else if lexicon.meridiem_pm.iter().any(|known| word == *known) {
            Some((false, word_end))
        } else {
            None
        }
    });

    let (meridiem, end) = match meridiem {
        Some((is_am, word_end)) => (Some(is_am), word_end),
        None => {
            let hour_word = match read_word(chars, spaced) {
                Some((word, word_end)) if lexicon.hour_words.iter().any(|known| word == *known) => {
                    Some(word_end)
                }
                _ => None,
            };
            match hour_word {
                Some(word_end) => (None, word_end),
                None => {
                    if folded.previous_word_is(after_digits_span, lexicon.time_anchors) {
                        (None, after_digits)
                    } else {
                        return None;
                    }
                }
            }
        }
    };

    let time = build_time(hour, 0, meridiem)?;
    Some(TimeCandidate {
        time,
        span: folded.span(start, end),
    })
}

fn build_time(hour: u32, minute: u32, meridiem: Option<bool>) -> Option<LocalTime> {
    let hour = match meridiem {
        None => {
            if hour > 23 {
                return None;
            }
            hour
        }
        Some(true) => {
            if !(1..=12).contains(&hour) {
                return None;
            }
            if hour == 12 { 0 } else { hour }
        }
        Some(false) => {
            if !(1..=12).contains(&hour) {
                return None;
            }
            if hour == 12 { 12 } else { hour + 12 }
        }
    };
    LocalTime::from_hms_opt(hour, minute, 0)
}

/// Scan duration expressions.
pub(crate) fn find_durations(folded: &FoldedText<'_>, lexicon: &Lexicon) -> Vec<DurationCandidate> {
    let chars = &folded.chars;
    let mut candidates = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if !chars[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        // A decimal suffix is not a duration. Keep punctuation after words ("Uhr,30").
        let fraction = index > 0
            && matches!(chars[index - 1], '.' | ',')
            && (index < 2 || !chars[index - 2].is_alphabetic());
        if fraction || (index > 0 && chars[index - 1].is_alphanumeric()) {
            index += 1;
            continue;
        }
        let (digits, after_digits) = read_digits(chars, index);
        if digits.is_empty() || digits.len() > 4 {
            index = after_digits.max(index + 1);
            continue;
        }
        let value: i64 = digits.parse().unwrap_or(0);
        let spaced = skip_spaces(chars, after_digits);
        let Some((word, word_end)) = read_word(chars, spaced) else {
            index = after_digits;
            continue;
        };
        let seconds = if lexicon.minute_units.iter().any(|known| word == *known) {
            Some(value * 60)
        } else if lexicon.hour_units.iter().any(|known| word == *known) {
            Some(value * 3600)
        } else {
            None
        };
        match seconds.and_then(|seconds| Duration::seconds(seconds).ok()) {
            Some(duration) => {
                candidates.push(DurationCandidate {
                    duration,
                    span: folded.span(index, word_end),
                });
                index = word_end;
            }
            None => index = after_digits,
        }
    }
    candidates
}

/// Scan negation markers.
pub(crate) fn find_negations(folded: &FoldedText<'_>, lexicon: &Lexicon) -> Vec<Span> {
    let mut spans = Vec::new();
    for marker in lexicon.negations {
        spans.extend(folded.find_all_words(marker));
    }
    spans.sort_by_key(|span| (span.start, span.end));
    spans.dedup();
    spans
}

/// Scan title markers; the title is the verbatim remainder of the text.
pub(crate) fn find_titles(folded: &FoldedText<'_>, lexicon: &Lexicon) -> Vec<TitleCandidate> {
    let mut candidates = Vec::new();
    for marker in lexicon.title_markers {
        for span in folded.find_all_words(marker) {
            let mut index = folded.char_index(span.end);
            while index < folded.char_len() && folded.chars[index].is_whitespace() {
                index += 1;
            }
            if index >= folded.char_len() {
                continue;
            }
            let start = folded.starts[index];
            let raw = &folded.text[start..];
            let trimmed = raw.trim_end();
            if trimmed.is_empty() {
                continue;
            }
            candidates.push(TitleCandidate {
                title: trimmed.to_string(),
                span: Span {
                    start,
                    end: start + trimmed.len(),
                },
            });
        }
    }
    candidates.sort_by_key(|candidate| (candidate.span.start, candidate.span.end));
    candidates
}

/// Monday-based weekday index of `date`.
///
/// Computed arithmetically from a fixed epoch so this crate needs no direct calendar-trait
/// dependency.
fn weekday_index(date: LocalDate) -> u8 {
    let anchor =
        LocalDate::from_ymd_opt(1970, 1, 1).expect("1970-01-01 is a representable calendar date");
    let days = (date - anchor).num_days();
    (((days + 3) % 7 + 7) % 7) as u8
}

fn read_digits(chars: &[char], start: usize) -> (String, usize) {
    let mut digits = String::new();
    let mut index = start;
    while index < chars.len() && chars[index].is_ascii_digit() {
        digits.push(chars[index]);
        index += 1;
    }
    (digits, index)
}

fn skip_spaces(chars: &[char], start: usize) -> usize {
    let mut index = start;
    while index < chars.len() && chars[index].is_whitespace() {
        index += 1;
    }
    index
}

fn read_word(chars: &[char], start: usize) -> Option<(String, usize)> {
    if start >= chars.len() || !chars[start].is_alphabetic() {
        return None;
    }
    let mut word = String::new();
    let mut index = start;
    while index < chars.len() && (chars[index].is_alphabetic() || chars[index] == '\'') {
        word.push(chars[index]);
        index += 1;
    }
    Some((word, index))
}
