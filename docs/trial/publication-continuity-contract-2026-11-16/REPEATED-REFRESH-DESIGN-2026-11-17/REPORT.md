# Repeated refresh generations — design report

Status: **docs-only design; no implementation, build, test run, benchmark, cleanup,
source edit, provider call, child, model, Arena call or review.** No source GO.
First actual UTC at launch: `2026-11-17T20:44:38Z`. Required dependent local root
`3a1d154ba24083c6f22f4f0e36b6abbafd749d05`. Governing plan:
[ROOT-REPEATED-REFRESH-DESIGN-PLAN.md](../ROOT-REPEATED-REFRESH-DESIGN-PLAN.md).

Protected source is exact accepted `fc4cfa5730a540d51a5e044aef74f7b57255d323`,
crates `34e9563d1e1cfae064061d9ffe2638d34ce18989`; accepted suite
823 passed / 0 failed / 66 ignored / schema 33. This packet did not rerun or
rehash that suite; it read the current source and the accepted evidence.

## Decision

Extend the accepted **disk, original-parent, `g0 -> g1`** staged refresh to a
**bounded linked-witness chain** for the same one opt-in Serial
Session/document/job. The minimum sound representation is:

- the immutable physical **original `SourceOpen` anchor** (seq, paths/origin,
  raw hash/len, xord, translated-line hash/count) remains the only source-open
  truth and is rechecked at **every** stage edge;
- each staged revision records its **immediate parent generation, parent raw
  hash/len, request epoch and admitted raw hash/len**, plus the unchanged
  original anchor;
- the live pool affinity carries the same **source-revision witness** for the
  generation it was promoted from;
- staging requires the branch's selected-parent witness to equal the live pool
  witness; promotion requires the staged parent witness to equal the live pool
  witness, plus the existing seal/owner/key/head/epoch/source/main/world/root
  checks.

This is **not** a new `SourceOpen`, not an `Original` relabel, not a guard waiver,
not removal of the `g0` check. The design requires that at `g0` every new check
reduces exactly to the accepted check, and the current `g0 -> g1` tests/negatives
must remain unchanged.

Do **not** retain the full edit-chain vector (unbounded), use a cumulative
digest as authority (no extra soundness without the per-edge checks), use a
parentless anchor+current flatten (loses the live-pool parent link), or take a
fresh Session per edit (safe but defeats the sustained-editing product goal and
cannot refresh again without the same gap).

## Why this slice

The accepted one-promotion refresh recovers late checkpoints after one early
edit. The measured/accepted follow-up is not micro-cadence: a **second early
edit safely commits but leaves later checkpoints obsolete again** (accepted
[ROOT-ASSESSMENT](../REFRESH-LATENCY-2026-11-17/ROOT-ASSESSMENT.md) decision).
The fallback is safe but is not a refresh; the sustained-editing gap is the
priority, not capture cadence. The accepted engine currently refuses the second
stage in three exact places:

- `snapshot_staged_replacement`: `generation != 0` -> `Unsupported("chained
  staged promotion is unsupported in this slice")`
  ([snapshot.rs:556](../../../../crates/lrs-vm/src/session/snapshot.rs#L556));
- `begin_staged`: `self.generation != 0` and owner `generation() != 0`
  ([retention.rs:386](../../../../crates/lrs-vm/src/session/retention.rs#L386),
  [retention.rs:422](../../../../crates/lrs-vm/src/session/retention.rs#L422));
- `capture_derived_edit_baseline`: the guard's parent baseline must equal the
  one original receipt's raw/line facts; after promotion the parent is the
  derived C1 baseline, so the receipt comparison fails
  ([edit.rs:1828](../../../../crates/lrs-vm/src/session/edit.rs#L1828)).

The existing green already demonstrates the second-edit fallback and the
refusal: after promotion 1, a late branch can select a promoted snapshot and
commit exactly, but `begin_staged` returns `StageError::Unsupported`
([refresh_tests.rs:1303](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L1303)).
That is the actual RED control; this design does not relabel it as a green.

## Source review performed (read-only)

Read in full: the governing plan; compact `docs/trial/MANAGER-NOTES.md`; accepted
refresh design `CONTRACT.md`/`SOURCE-MAP.md`/`PROOF-PLAN.md`; accepted final
HOLD/acceptance; focused lookup-repair report and patch; root measurements
assessment; and the current files `session/{edit,snapshot,continuity,retention,
io,mod}.rs` plus `refresh_tests.rs`, `retention_tests.rs`, `continuity_tests.rs`
where named. Protected source checked with
`git diff fc4cfa57 -- crates` (empty) and `git rev-parse HEAD:crates`
(`34e9563d...`). No source was modified.

## What is preserved exactly

- One current coordinator/owner/key/source/run; one active capacity `C` staged
  set plus the active pool capacity `C`; caller leases, extra coordinators and
  transient clones are outside the count cap; no global byte/RSS bound.
- Physical `SourceOpen` + admitted derivation/raw line bank/cursor/prefix; no
  fake open, no Original relabel, no owner reseed, no disk adoption.
- Full admission, runtime guard, commit preflight/receipts/head advance; changed
  semantic aux still needs a fresh pass/C2; no settling claim.
- Inherited late lookups keep the accepted strong entry spelling/symlink
  text/canonical id/inode/nlink validator at **both** readset admission and
  commit; late resources/scalars/phase/poison and resource-hash/byte/request
  budgets are **moved**, not reset; overflow refuses.
- Ordinary/disabled fast path allocates no owner/generation/staging state.
- Memory main sources, a second main open, raw utilities, imports/full `Stat`,
  date/scalar provenance, public API/editor/daemon/cadence/COW/fork/capsule/
  crash/race/performance scope remain unchanged/unsupported.

## Proof summary

Primary futureproof sequence, same production directory, no reset/delete/mtime
repair/extra clean pass: C0 original pool (preamble/10/20/25) -> early1 from
preamble, stage/promote C1 -> late1 -> early2 **from promoted preamble**,
stage/promote C2 -> late2 must select **new page25** at generation 2 and publish
exactly. Every production pass gets an independent ordinary clean oracle copied
from that pass's actual pre-attempt bytes/metadata; exact PDF/log/aux/named-output
union/terminal/status/pages/head/request/generation. Inherited external
same-canonical alias mutation is tested across **two** promotions before
admission, after admission before commit, and after C2 promotion; each refusal
must leave durables/head/generation uncompromised, with a stable neighbor exact.
A third-generation boundedness control proves the witness/pool/budget growth is
constant per generation. Detailed in [PROOF-PLAN.md](PROOF-PLAN.md).

## Estimate

Realistic future implementation: 11–14 h across two windows. Provenance/witness
and `g0` regression 2.5–3.5 h; staging/promotion generalization/retirement/
overflow 2–2.5 h; controlled green + alias matrix + negative invariants +
third-generation control 4–5 h; real 02010 control 1–1.5 h; pre-review/repair
1.5–2 h. First decisive controlled green about 4–5 h after the seams. No
implementation GO.

Review boundary: any future source implementation must stop for a coherent
focused pre-review of the provenance/parent/anchor and inherited-obligation
changes before root considers integration. This docs packet is not that review
and does not authorize source work.

## Risks / if the narrow witness is not safe

If the parent witness cannot be carried from the selected snapshot through the
branch admission/attempt and checked against the **live pool affinity** at stage
and promotion, then the narrow witness is not safe. In that case do not delete
the `g0` refusal: use the explicit fresh-Session/C2 fallback and defer repeated
generations to a separate provenance-retention design. The one-hop witness is
sound only with the anchor-receipt check, the live-pool parent equality, the
existing seal/head/epoch/source/world/root checks, and the moved late
obligations. A digest-only or self-asserted chain is not a substitute.

## Process, guard, storage, scope

- No source/API/CLI/editor/cadence/COW/fork/capsule/PR/main/trial/sibling push/
  manager plan/root plan edits. Own docs branch only; push origin and
  local-origin.
- Root pricing guard: same scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, same bound manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, enabled/bound, exact next
  `2026-11-18T00:55:00.000Z`, verified by root before launch. No paid provider
  bypass/fallback and no paid call in this slice.
- Storage at 20:54Z: ~3.71 GiB free (`df -B1` 3,712,987,136 B). No build, no
  cleanup; all source/history/proofs/helpers/formats preserved. Two Arena
  reserves remain unused/not routine.
- Corpus 106 + accepted 14505 bug (strict FAIL) / 08149 NOVERDICT / font-six
  deferral / schema 33 unchanged; no parity waiver.
- No public speed/editor/pdfTeX/parity claim. The accepted measurement is a
  docs fact for one paper/host/workload, not a general claim.
- Fresh packet archive:
  `/home/philip/.cache/latex-rs-tmp-archive-2026-11-14/opencode/repeated-refresh-design-2026-11-17`.
  The self-excluding `MANIFEST.sha256` is verified in the checkout and in that
  fresh archive; no source/target/canonical/format/helper was copied or changed.

## Open unknowns

Exact future source diff, final helper shape and any promotion-time extra check
the implementer discovers; whether a real second-edit pair can be chosen with
byte-identical aux without a settling pass (must be measured, not assumed);
whether a third promotion is in the first source GO or only in the boundedness
control. None authorizes implementation here.
