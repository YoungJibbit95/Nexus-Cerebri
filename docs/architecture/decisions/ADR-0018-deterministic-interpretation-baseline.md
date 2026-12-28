# ADR-0018: Deterministic text interpretation baseline

Date: 2026-10-19

Status: **Proposed — bounded B1 implementation delivered for review; the normative text below is not
yet accepted**

## Context

The [Master v0.4](../specifications/master-v0.4.md) governing principle is *neural intuition +
symbolic verification*: a learned component may propose interpretation evidence, but it never
becomes authority for facts, permissions, hard constraints, CPIR admission, feasibility, ordering
or execution. [ADR-0017](ADR-0017-ml-nlp-architecture-proposal.md) describes that architecture and
is still `Proposed`.

ADR-0017 **Gate 1** requires a deterministic text-interpretation baseline *before* any model is
fitted. That baseline is the honest denominator for later evaluation: exact dates, durations and
negation, clarifications instead of fabrication, synthetic DE/EN fixtures and typed negative
tests, with no model and no execution.

The [Neural Intelligence development plan](../../development/roadmap/neural-intelligence-development-plan.md)
sequences that work as Milestone B. On 2026-10-19 the maintainer granted a **narrowly bounded
amendment** to the roadmap restriction that opens *only* this milestone, authorized the creation of
this ADR, and added two implementation invariants: conflicting candidate values for one slot must
never be silently overwritten, and the source-span contract must define how JavaScript/TypeScript
derives safe presentation indices.

This decision records the deterministic baseline as implemented in
`cerebri-semantics::interpret`. It does not amend ADR-0017, does not accept ADR-0017, and does not
touch any accepted authority.

## Decision

A bounded, deterministic, non-neural text interpretation baseline lives in the new module
`cerebri-semantics::interpret` ([source](../../../crates/cerebri-semantics/src/interpret/mod.rs)).

1. **Interpretation evidence only.** The module produces typed drafts with source spans and a rule
   trace. It produces no fact, no permission, no planning request and no action. A draft can only
   inform a later, explicit step.
2. **No clock, no I/O, no learned component.** The host injects the reference instant and the IANA
   time zone. The module reads no clock, performs no network or filesystem access and depends on no
   model. The same request always yields the same interpretation.
3. **No new dependency and no dependency-allowlist change.** `cerebri-semantics` still depends only
   on `cerebri-types`, `cerebri-temporal` and `serde` (plus `serde_json` as a dev-dependency). The
   module imports no `cerebri-core`, no `cerebri-planner` and no CPIR fact type.
4. **Derived values never use CPIR provenance.** `Provenance::UserExplicit` is a *fact source*
   (`Provenance::is_fact_source()` is `true` for it). A rule-derived value is not a stated fact, so
   the module does not use `EvidenceField`, `Provenance` or `Confidence` at all. Source and
   derivation are modelled separately.
5. **Bounded input.** `MAX_INPUT_BYTES` (4096 UTF-8 bytes) is enforced before any scanning.
6. **Outcomes are total and explicit.** `Draft`, `ClarificationNeeded`, `Unsupported` and
   `Unknown` cover every input; nothing falls through silently.

### Typed contract

- `InterpretRequest { text, locale, timezone, reference_time }` — the whole injectable context.
- `Interpretation { source_text, outcome, trace }` — `source_text` is the verbatim text every span
  indexes.
- `IntentKind` = `CreateEventDraft | FindSlot`; `SlotKey` = `Title | Start | Duration | Negation`;
  `SlotValue` = `Title(String) | Start(Instant) | Duration(Duration) | Negation(Span)`.
- `DraftSlot { key, value, span, origin, derivation }` with `SourceOrigin::UserText` and
  `DerivationKind::DeterministicRule { rule_id }` or
  `DerivationKind::DeterministicCombination { rule_ids }`. A `Start` is a combination of a date rule
  and the time-of-day rule; the contributing rule ids are sorted and de-duplicated.
- `RuleId` = `IntentCreate | IntentFind | DomainGuard | DateRelative | DateWeekday | TimeOfDay |
  Duration | Negation | Title`.
- `RuleApplication { rule_id, span, produced }`, ordered by `(span.start, span.end, rule_id)` and
  de-duplicated — the deterministic replay source for the Lab.
- `InterpretError` = `InputTooLong { limit } | ReferenceTimeOutOfRange`.

`Start` is the only required slot: a date without a time, a time without a date, or an unresolvable
local time yields `ClarificationNeeded { missing: [Start], .. }` instead of a default. `Title`,
`Duration` and `Negation` are optional and are only emitted when the text states them.

### Source spans and the UTF-8 to UTF-16 projection

- Every span is a half-open **UTF-8 byte range in the original, un-normalized text**. No offset is
  ever computed against a case-folded or normalized copy. Case-insensitive matching uses a folded
  character view that shares the original character index space and maps every match back to
  original byte offsets.
- `Span::validate`/`Span::slice` reject out-of-bounds offsets and offsets that are not UTF-8
  character boundaries.
- `Span::utf16_range(&str) -> Utf16Range` is **the** defined bridge to JavaScript/TypeScript
  presentation indices. It counts UTF-16 code units of the prefix and of the slice, so non-BMP
  characters (four UTF-8 bytes, two UTF-16 code units) cannot shift a highlight.
- Presentation layers must **consume** `utf16`, not recompute offsets from a string copy. The
  committed fixture records `span`, `utf16` and the exact original `text` for every span it uses, so
  a TypeScript client can highlight without any parser of its own. No additional parser logic may be
  added in TypeScript.

### Ambiguity, conflict and clarification

- Candidate values are collected per rule and then assembled. Two *distinct* values for one slot are
  **never** overwritten by map insertion.
- Distinct start times, durations or titles produce
  `ClarificationNeeded { conflicting: [..], .. }` with the candidate spans. Distinct dates produce
  `Unsupported { reason: MultipleEvents }`.
- A DST gap (`NonexistentLocalTime`) or fold (`AmbiguousLocalTime`) from
  `cerebri_temporal::ZonedDateTime::from_local` is reported as a clarification. An offset is never
  guessed.
- Identical duplicate matches are de-duplicated, not treated as conflicts.
- Calendar-like text without an intent marker is `Unsupported { reason: NoIntent }`; text in an
  explicitly non-calendar domain is `Unsupported { reason: NonCalendarDomain }`; text with neither
  is `Unknown`.
- Intent-marker precedence is fixed and documented: `FindSlot` wins over `CreateEventDraft`.

### Determinism and the fixture contract

- Reference instant and time zone are fixed constants in the fixture
  ([manifest](../../../examples/interpret/manifest.json)); no sample uses the current time.
- The fixture is a synthetic DE/EN set with a stable order, one contract case per sample, and no
  personal data. Every span, its UTF-16 projection and its exact original substring are recorded.
- A single generator produces the bytes: the library API for the content, the example
  `cargo run -p cerebri-semantics --example interpret -- --write` for the file. The drift test
  regenerates the manifest and compares it byte-for-byte with the committed file, so a rule change
  that is not reflected in the fixture fails the build.

### Verification

Required checks for this milestone: `repository_policy`, `documentation`, `rust_workspace`. In
addition, the module ships targeted negative and boundary tests, including:

- UTF-8 character-boundary rejection and non-BMP UTF-16 projection;
- DST gap and DST fold clarification, plus a control day that still resolves;
- conflicting time and conflicting duration detection (no silent overwrite, no summing);
- multiple events, non-calendar domain, no-intent and unknown;
- a missing time never defaulting to midnight;
- oversize input rejection;
- determinism of both the outcome and the serialized fixture;
- a source-level guard that the module references no fact, planning or clock type.

## Alternatives

- **Reuse CPIR `EvidenceField`/`Provenance` for drafts.** Rejected: `UserExplicit` is a fact source,
  so a derived value would be indistinguishable from a stated fact.
- **Emit a confidence score per slot.** Rejected for this baseline: no honest calibration exists
  before evaluation (Milestone C), and an invented number would be a fabricated measurement.
- **Default a missing time-of-day to midnight and a missing date to today.** Rejected: it fabricates
  a commitment the user did not make; clarification is the honest answer.
- **Sum multiple durations or pick the first of several times.** Rejected: it silently discards user
  content and violates the conflict invariant.
- **Store a SHA-256 of the source text instead of the text.** Rejected here only because it would
  require a new direct dependency in an approved slice that forbids one; the verbatim text binds
  spans strictly more strongly.
- **Implement the baseline in a new crate.** Rejected: `cerebri-semantics` already owns
  interpretation evidence, and a new crate would add a dependency-allowlist change.
- **Parse in TypeScript for Lab presentation.** Rejected: a second parser would drift from the Rust
  contract; the fixture carries the projections instead.

## Consequences

- Later milestones (dataset/evaluation, model training, local inference, Lab neural flow) now have a
  deterministic, reproducible denominator and a typed draft contract to compare against.
- The span contract is executable: validity, original substring and the UTF-16 projection are all
  asserted, so a Lab highlight cannot silently drift.
- Conflicts and ambiguity are first-class outcomes rather than silent choices, which raises the
  number of `ClarificationNeeded` results on ambiguous input by design.
- The rule set is a closed, hand-written lexicon. Recall is intentionally low; every improvement
  must extend the lexicon, the fixture and the tests together.

## Migration / Compatibility

- No wire format, REST API, CPIR schema, planner, ranking, execution or lifecycle contract changes.
  The module is a library surface inside `cerebri-semantics`; ADR-0016 explicitly excludes a
  local-time interpretation API, and this decision keeps that boundary.
- No software version, tag or release is changed by this decision.
- `TextInterpretation` schema ownership and versioning remain open (ADR-0017, open decision 5); the
  fixture schema string `cerebri.interpret.fixture/v1` is a fixture-local identifier, not a wire
  contract.
- A rejected or revised proposal deletes the module without migration, because nothing else depends
  on it.

## Limitations and known gaps

- No confidence, calibration or abstention score. Only `Unknown`, `Unsupported` and
  `ClarificationNeeded` are expressed.
- No provider availability, permissions, CPIR construction, feasibility, ranking or execution.
- The lexicon is narrow and literal: no morphology, no stemming, no synonyms. `"1 Stunde und 30
  Minuten"` is reported as a conflicting duration rather than composed. Multiple events are
  unsupported, not split.
- Spans are guaranteed to be on UTF-8 character boundaries. They are not guaranteed to align with
  grapheme clusters; a boundary could in principle split a combining sequence, although every
  current rule emits whole-phrase spans.
- The English lexicon deliberately omits `a.m.`/`p.m.` spellings with periods; only `am`/`pm` are
  recognized.
- This document records an implementation and its tests. It is **not** independent Architecture,
  Math or Security qualification, and no such claim is made here.

## Deviations from the approved proposal

The B1 architecture proposal approved on 2026-10-19 described the same contract; the delivered
implementation differs in these concrete, disclosed details:

| Item | Approved proposal | Delivered | Reason |
| --- | --- | --- | --- |
| Source binding | `IntentDraft.text_sha256` | `Interpretation.source_text` (verbatim text) | A SHA-256 would have required a new direct dependency, which the approved slice forbids; verbatim text binds spans strictly more strongly |
| Clarification payload | `missing`, `spans` | `missing`, `conflicting`, `spans` | Additive realization of maintainer invariant A (detect conflicting values, never overwrite) |
| Derivation | `DeterministicRule { rule_id }` | plus `DeterministicCombination { rule_ids }` | A resolved `Start` is a date rule combined with the time-of-day rule |
| Errors | `InputTooLong` | plus `ReferenceTimeOutOfRange` | Total error handling for an out-of-range injected reference instant |
| Rules | listed rule families | plus `DomainGuard` | Trace entry for the non-calendar domain guard |
| Fixture generator | example-driven script | library content plus `examples/interpret.rs` and test-support module | The library must not depend on `serde_json`; the drift test and the generator still share one code path |

## Open questions for the maintainer

1. Accept this normative text as written, or request changes (acceptance is separate from the
   implementation authorization).
2. Own the future `TextInterpretation` schema and its versioning separately from Integration 0.1.
3. Decide whether a later milestone should add a confidence/abstention field — only with a real
   calibration measurement, not before.
4. Decide whether combined duration phrases (`"1 Stunde 30 Minuten"`) should be composed rather than
   reported as a conflict.

## References

[ADR-0017](ADR-0017-ml-nlp-architecture-proposal.md) ·
[ADR-0016](ADR-0016-application-suggestion-boundary.md) ·
[ADR-0003](ADR-0003-temporal.md) ·
[Master v0.4](../specifications/master-v0.4.md) ·
[development plan](../../development/roadmap/neural-intelligence-development-plan.md) ·
[roadmap](../../development/roadmap/README.md) ·
[module source](../../../crates/cerebri-semantics/src/interpret/mod.rs) ·
[fixture](../../../examples/interpret/manifest.json) ·
[progress record](../../development/progress/2026-10-19-deterministic-interpretation-baseline.md)
