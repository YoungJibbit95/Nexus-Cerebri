# 2026-10-19 — Deterministic interpretation baseline (Milestone B1)

## What was added

The first bounded implementation slice of the Neural Intelligence work: a deterministic,
non-neural text interpretation baseline in `cerebri-semantics::interpret`, with no model, no
training and no execution.

- New module `crates/cerebri-semantics/src/interpret/` (`mod`, `request`, `locale`, `span`,
  `tokenize`, `temporal_phrase`, `grammar`, `evidence`, `outcome`, `explain`).
- Typed contracts: `InterpretRequest`, `Interpretation`, `IntentKind`, `SlotKey`, `SlotValue`,
  `DraftSlot`, `IntentDraft`, `InterpretOutcome`, `UnsupportedReason`, `RuleId`, `RuleApplication`,
  `SourceOrigin`, `DerivationKind`, `Span`, `Utf16Range`, `InterpretError`.
- Synthetic DE/EN fixture at `examples/interpret/manifest.json` with a byte-exact drift test, plus
  the generator `cargo run -p cerebri-semantics --example interpret -- --write`.
- Behavioural and boundary tests in `crates/cerebri-semantics/tests/`.
- [ADR-0018](../../architecture/decisions/ADR-0018-deterministic-interpretation-baseline.md), an
  [ADR index](../../architecture/decisions/README.md) entry, a dated
  [roadmap amendment](../roadmap/README.md) and updates to the
  [development plan](../roadmap/neural-intelligence-development-plan.md).

## Decisions recorded (maintainer, 2026-10-19)

- **Approved (scope):** Milestone B1 only — deterministic, non-neural interpretation, typed
  interpretation drafts, rule-based temporal resolution, clarification cases, synthetic DE/EN
  fixtures and their verification. Base commit `f5a6d5aceb19347457978b916bb741c861b1321f`.
- **Approved (documentation):** the narrow roadmap amendment and the creation of ADR-0018.
  Acceptance of the normative ADR text is explicitly separate and still pending review of the
  concrete result.
- **Approved (implementation invariants):** conflicting candidate values for one slot must never be
  silently overwritten; the source-span contract must define how JavaScript/TypeScript derives safe
  UTF-16 presentation indices from UTF-8 byte spans.
- **Still closed:** neural training, ML inference, learned ranking, provider integration, execution,
  a second TypeScript parser, auto-merge and any release or tag. B2 (interactive Lab replay
  explorer) remains a separately gated follow-up milestone.

## Implementation summary

- The reference instant and the IANA zone are injected; the module reads no clock, performs no I/O
  and imports no `cerebri-core`, `cerebri-planner`, CPIR fact type or `Confidence`.
- Case-insensitive matching uses a folded character view that preserves the original character index
  space; every reported span is a UTF-8 byte range into the verbatim source text.
- `Span::utf16_range` counts UTF-16 code units and is the single defined projection for
  presentation layers. The fixture records `span`, `utf16` and the exact original substring for
  every span it uses, so no TypeScript parser is required.
- Candidate values are collected per rule and assembled afterwards. Distinct times, durations or
  titles produce `ClarificationNeeded { conflicting, .. }`; distinct dates produce
  `Unsupported { reason: MultipleEvents }`. Nothing is overwritten, summed or defaulted.
- A missing date or time, and a DST gap or fold reported by
  `cerebri_temporal::ZonedDateTime::from_local`, produce a clarification instead of a guessed
  instant.
- No new dependency and no dependency-allowlist change; `cerebri-semantics` still depends on
  `cerebri-types`, `cerebri-temporal` and `serde`, with `serde_json` as a dev-dependency only. The
  fixture generator therefore lives in an example plus a test-support module rather than in the
  library.

## Disclosed deviations from the approved proposal

Recorded in full in [ADR-0018](../../architecture/decisions/ADR-0018-deterministic-interpretation-baseline.md):

- `IntentDraft.text_sha256` became `Interpretation.source_text` (verbatim text), because a SHA-256
  would have required a new direct dependency that the approved slice forbids.
- `ClarificationNeeded` gained a `conflicting` field (additive) as the concrete realization of the
  maintainer's conflict invariant; `missing` and `spans` are unchanged.
- `DerivationKind` gained `DeterministicCombination { rule_ids }` because a resolved `Start` combines
  a date rule with the time-of-day rule; `InterpretError` gained `ReferenceTimeOutOfRange`; `RuleId`
  gained `DomainGuard`.

## Verification

Required checks: `repository_policy`, `documentation`, `rust_workspace`. Measured results are
recorded on the pull request and in the LittleDevTeam state for the exact commit.

Local results observed:

- `cargo test -p cerebri-semantics --locked` — 20 tests pass (1 unit, 4 fixture-contract,
  15 interpretation-contract), including UTF-8 boundary and non-BMP UTF-16 projection, DST gap and
  fold clarification with a resolving control day, conflicting time and conflicting duration
  detection, multiple events, non-calendar domain, missing-time clarification, oversize input,
  determinism and the fixture drift test.
- `cargo clippy -p cerebri-semantics --all-targets --all-features --locked -- -D warnings` — clean.
- `cargo fmt -p cerebri-semantics -- --check` — clean.
- `cargo build --workspace --locked` — successful.

## Limitations

- No confidence, calibration or abstention value; not evaluated against any dataset.
- The lexicon is a closed, literal list: no morphology, synonyms or composed duration phrases.
  `"1 Stunde 30 Minuten"` is reported as a conflict rather than composed.
- Spans are guaranteed to be on UTF-8 character boundaries, not on grapheme-cluster boundaries.
- This record describes implementation evidence only. It is not independent Architecture, Math or
  Security qualification, and no such claim is made.

## Next action

Maintainer review of the B1 pull request and of the ADR-0018 normative text. After merge, request the
separate iteration approval for B2 (interactive Lab replay explorer over the real Rust fixture).
