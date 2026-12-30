# Nexus Cerebri Roadmap

[Detailed development and learning roadmap](development-learning-roadmap.md).

The roadmap is target-based, not calendar-driven. Candidate software versions ship only when their acceptance criteria and Definition of Done are satisfied.

## Current status — 2026-09-26

Workspace/software version: **0.2.0**. **Unreleased; undergoing release qualification.**
Specification remains **0.4**. Current CPIR remains **0.2** with **0.1** retained as the
legacy compatibility schema. **Published release: none.** No version bump, tag or release is
created by this governance/documentation closure.

Ranking Feature Contract v0.1 / deterministic Intelligence Slice 1 is implemented and has
completed independent Math and Security qualification after the Slice-1 parity correction. This is
a qualification-status update only; the contract and ranking/planner semantics are unchanged.
Repository hardening is complete:
the retained Traffic Stats action is immutable-SHA pinned, workflow permissions are
least-privilege, `AGENTS.md` governance is hardened, and qualification runs as independent CI
gates. The hardening merge's CI gates and Documentation Pages were observed green.

Branch protection is active as of 2026-09-26 through repository ruleset
`main qualification`, targeting the default branch. It requires pull requests, zero approvals,
resolved review threads and strict successful status checks for all 15 qualification gates; branch
deletion and non-fast-forward updates are blocked. No bypass actors are configured, and the current
integration reports `current_user_can_bypass: never`. Documentation Pages and Traffic Stats are
not required qualification checks.

The current Intelligence increment completes Slice-2 Phase-A contract foundations;
see [the completion record](../progress/2026-09-27-evaluation-phase-a-completion.md).
Episode wire/domain types exist. The [partial Phase-B checkpoint](../progress/2026-09-27-evaluation-phase-b-checkpoint.md)
adds canonical value/rule grammars, candidate/hypothesis fingerprints and shared admission-work
measurement. The [B.1 graph checkpoint](../progress/2026-09-30-evaluation-phase-b1-graph.md)
adds bounded graph canonicalization and its payload-aware interface. The
[B.2 BaseScenario checkpoint](../progress/2026-09-30-evaluation-phase-b2-base-scenario.md)
adds complete BSF projection and identity/revision bindings; B.2 is independently qualified
as recorded by the maintainer's B.3 handoff. The
[B.3 checkpoint](../progress/2026-09-30-evaluation-phase-b3-decision-input.md) implements
DecisionInput/D1; B.3 is independently qualified per the maintainer's B.4 handoff.
The [B.4 checkpoint](../progress/2026-09-30-evaluation-phase-b4-decision-observation.md)
implements DecisionObservation/O1/O2 through deterministic display-policy L. This is the
final planned Phase-B implementation checkpoint; independent B.4 and full Phase-B
qualification remain pending. Phase C remains unstarted;
semantic lifecycle/collection validation, production observations and replay are unimplemented.
ML and learned ranking/search remain absent.
[The current Changelog header](../../../CHANGELOG.md) remains the release-status authority;
the dated entries below preserve earlier milestone context.

## 2026-10-19 deterministic interpretation baseline (Milestone B1)

The maintainer granted a **narrowly scoped amendment** to the ML restriction that opens exactly one
milestone: the deterministic, non-neural interpretation baseline (Milestone B1 of the
[development plan](neural-intelligence-development-plan.md); ADR-0017 Gate 1). The amendment covers
deterministic text interpretation, typed interpretation drafts, rule-based temporal resolution,
clarification cases, synthetic DE/EN fixtures and their verification — and nothing else.

The restriction remains fully in force for neural training, ML inference, learned ranking, provider
integration, execution and every milestone that is not explicitly approved. Opening any of those
still requires its own amendment, its own ADR and its own qualification. ADR-0017 remains
`Proposed`; B1 implements its Gate 1 without accepting it, and this milestone changes no accepted
decision, no CPIR schema, no planner or ranking behaviour and no release status.

The [bounded implementation](../progress/2026-10-19-deterministic-interpretation-baseline.md) adds
`cerebri-semantics::interpret`: injected reference instant and IANA zone (no clock), typed
interpretation drafts with UTF-8 source spans plus a defined UTF-16 presentation projection,
clarification on missing, conflicting or DST-ambiguous temporal values, and a byte-exact
synthetic DE/EN [fixture](../../../examples/interpret/manifest.json) with a drift test. See
[ADR-0018](../../architecture/decisions/ADR-0018-deterministic-interpretation-baseline.md) for the
contract, its disclosed deviations and its limitations.

## 2026-10-19 neural intelligence development plan (proposal)

The maintainer-directed Neural Intelligence assignment adds a versioned
[development plan](neural-intelligence-development-plan.md) that sequences the future
ML/NLP work into small, reviewable pull requests (Milestones A–H), maps them to the Cerebri
Lab learning experience and states a verification strategy. This is a **documentation-only
proposal**. It does not implement ML, does not change
[ADR-0017](../../architecture/decisions/ADR-0017-ml-nlp-architecture-proposal.md) (still
`Proposed`) and does **not** lift the ML restriction recorded in the current status above;
lifting it requires an explicit maintainer amendment. The plan instead *proposes* a narrow
amendment that would open only the deterministic interpretation baseline (Milestone B), while
model training, neural inference and learned ranking stay closed. See the
[progress record](../progress/2026-10-19-neural-intelligence-plan.md).

## 2026-09-30 application integration foundation

The maintainer-directed application slice adds the Integration 0.1 manifest and one
non-executing single-event suggestion profile over existing Rust planning, with REST and
bounded/cancellable Node transport. It introduces no Nexus-specific domain type, solver
change, execution, production collection or learned component. See
[ADR-0016](../../architecture/decisions/ADR-0016-application-suggestion-boundary.md),
[the reference](../../en/application-integration.md),
[implementation evidence](../progress/2026-09-30-application-integration.md) and
[the Nexus consumer prompt](../prompts/nexus-ecosystem-integration-foundation.md).
Independent Architecture/Security qualification is pending; existing evaluation work and
release qualification remain separate. The next consumer milestone is an offline Nexus
adapter and trusted host boundary demonstrated against synthetic Rust fixtures, not rollout.

## 2026-09-20 status

Foundation (internal 0.1.0) and the bounded Temporal Core milestone are implemented.
The first public release target is 0.2.0: daily/weekly recurrence, explicit gap/fold policies,
interval algebra, free/busy completeness, buffers/travel, typed REST diagnostics and Svelte Lab.
The Foundation had no prior tag; 0.2.0 reflects completed scope, not elapsed calendar time.
Release publication requires the exact pushed commit's CI success; see the dated progress log.

Scope boundaries: no general RRULE parser, monthly/yearly/exception rules, provider data,
prospective recurrence planning or continuous fuzzing campaign. The Lab renders real
core results; ML/training/dataset panes have no implemented inference or training backend.

## 2026-09-21 integration status

The bounded deterministic planner integration is implemented: explicit recurrence-to-snapshot
compilation, dependency graph/cycle diagnostics, composed hard constraints, explicit ordering
keys, independent golden/oracle tests and real API-to-Lab scenarios. CPIR 0.2 adds temporal
source state; legacy 0.1 without temporal input remains supported. See
[ADR-0012](../../architecture/decisions/ADR-0012-planner-snapshot-compilation.md).

Software remains unreleased 0.2.0; this session does not claim the full 0.3.0 release gate.
The [2026-09-21 verification campaign](../progress/2026-09-21-planner-verification.md) adds
512 deterministic schedule seeds, exhaustive three-node graph checks, generated recurrence,
malformed-input corpus/byte mutations and API/Lab parity. It fixes local-date overflow,
metadata amplification and incomplete presentation guards. ADR-0013 tightens resource admission.
This is bounded testing, not formal verification or a continuous fuzzing service.
Next bounded milestone: independent review and release qualification of the verified planner,
including the tightened admission contract and release artifacts. No automatic 0.3.0 release.
Do not begin ML, provider integration, advanced repair search or autonomous mutation.
The detailed roadmap's CPIR v1 remains a future target.
