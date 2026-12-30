# ADR-0019 — Temporal and serialization dependencies for PR #59

Date 2026-12-30

Status **Proposed for maintainer review**. This records the implementation on PR #59.
It does not confer independent qualification or release approval.

## Context

The locked dependency set fails the required Rust advisory gate. RustSec lists no
patched version for [chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
or [chrono-tz](https://rustsec.org/advisories/RUSTSEC-2026-0555.html). The original
JSON pin is affected by [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
[0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) and
[0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html). Keep the existing
audit policy, including denial of warnings.

## Proposed amendments

1. Change the package selection in [ADR-0003](ADR-0003-temporal.md) to
   [sad-chrono](https://github.com/sadco-io/sad-chrono) 0.5.2 and
   [sad-chrono-tz](https://github.com/sadco-io/sad-chrono-tz) 0.11.1 under the
   existing Rust import names. Keep the clock disabled, bundled IANA rules,
   UTC instants, half-open intervals and explicit ambiguity handling.
   The IANA data advances from 2025b to 2026f. Identical civil times can resolve
   differently where local rules changed. The Vancouver December 2026 regression
   expects UTC−07. Recompute affected future occurrences from their source rules.
   Consumers using upstream Chrono types directly must use the temporal crate's
   re-exports or align their dependencies. Rust type identity changes.
2. Change the exact runtime pin in [ADR-0015](ADR-0015-evaluation-contract-foundations.md)
   to serde_json 1.0.157. Keep the v0.1 metric token
   `RUST_SERDE_JSON_1_0_151_PLANNING_REQUEST_V0_1` as the identifier of the
   original reference encoding. The token describes a byte contract. The package
   version used to produce the bytes is recorded separately in Cargo.lock.
   Keep both [admission limits](ADR-0013-planner-resource-admission.md), the
   typed compact serializer and the shared planner and DecisionInput measurement.

## Compatibility evidence and alternatives

The old and new serializer sources have identical `src/ser.rs` bytes. The
[admission tests](../../../crates/cerebri-planner/tests/evaluation_admission_work.rs)
check lengths and SHA-256 against bytes captured **before** the update on
`175adbe`. They cover 13 typed CPIR requests and a separate case with nanoseconds,
floating-point confidence, Unicode and escaping. This is bounded evidence. If a
future change alters these bytes, investigate the encoding and version the
metric if necessary. Regenerating the expectations alone would hide drift.

Migrating to a different time API would also change public types and potentially
the representable date range. The compatible forks keep that surface small.
Changing the evaluation wire token would invalidate existing conformance vectors
without evidence of an encoding change. Neither change is part of this proposal.

## Execution and application boundaries

This dependency decision changes no execution permission. Under [ADR-0005](ADR-0005-execution.md)
the initial preflight still checks the full original context. It rejects a
destination that is occupied until a later action in the fixed order. The batch follow-up
in PR #59 compares the fresh context with the original plus exactly the completed
placements and their receipt revisions. Snapshot revision tokens are provider-owned.
Fresh authorization must match the new snapshot. A provider returning different
metadata, including a different capture instant, must expect the remaining batch
to stop for reconciliation. No durable provider, additional operation, automatic
retry or execution transport is introduced.

The [Master](../specifications/master-v0.4.md) retains its authority over time,
planning, permissions and execution. Software, CPIR, REST, ranking and evaluation
schema versions stay unchanged.
