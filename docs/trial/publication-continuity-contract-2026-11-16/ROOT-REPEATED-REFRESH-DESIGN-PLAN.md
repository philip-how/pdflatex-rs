# Repeated refresh generations — design only

Required current source fc4cfa57 / crates34e9563d; accepted823/0/66/schema33.
Read compact manager notes and accepted refresh implementation/contract, full final
HOLD plus focused GO repair report, and REFRESH-LATENCY-2026-11-17/ROOT-ASSESSMENT.md.
No source edits, build, benchmarks, children, models, cleanup or review. Deliver
one coherent source-backed contract, seam table and decisive proof plan only.

## Product question

The first refresh recovers useful late checkpoints after an early edit. A second
early edit can fall back to the promoted preamble and commit exactly, but cannot
refresh again. Design the smallest safe bounded repeated-generation path for disk
main sources. Do not spend this slice on cadence tuning, editor API or micro-opts.
Existing source explicitly rejects chaining; leave that restriction untouched.

## Required reasoning

Trace actual SourceRevisionProvenance / DerivedSourceBaseline / SourceOpen / raw
line-bank/cursor/prefix relationships through C0 -> edit1 -> promoted C1 -> edit2
-> promoted C2. A promoted snapshot is not Original and never becomes one by
relabeling. Show precisely what is trusted, inherited and independently rechecked
at each edge. Compare a bounded composed/flattened witness with linked history and
explicit fresh-Session fallback; justify the minimum sound representation. Never
fabricate a new physical SourceOpen or use a caller generation/head as authority.

Inherited late lookups must preserve entry spelling, symlink text, canonical id,
inode/nlink as required by their existing strong validator, while scalars retain
only their exact selected-field semantics. Preserve transitive resource bytes and
hash/request budgets, lookup/scalar phase/provenance, poison, overflow refusal;
no budget reset, ledger dedup weakening, unbounded history or raw receipt loss.
Explain how proof size and validation time grow/bound across arbitrary generations.

One current coordinator/owner/key/source/run relationship, one staged set capacityC
plus activeC excluding caller leases as today. Explicit new parentage/generation
rules, staged-capture admission, exact branch commit seal and H->H+1, fresh roots/
world/request/source/main checks, offside build and checked generation advance.
Failed staging/promotion preserves previous pool and actual postcommit head/world;
no rollback/reseed/adoption. Old leases/admissions/tickets/direct snapshots stale
BEFORE cloning or publication as appropriate. Cover other pools on the same owner,
staged cancel/retry, stale commits, generation overflow, ordinary-disabled fastpath.
Count cap is not a byte/global RSS bound; no implicit automatic selection/cadence.

## Decisive future proof

One original pool; P0; early1 staged actual preamble/10/20/25 -> exact ordinary
prepass oracle + verified commit + promote g1; late1 exact; early2 from promoted
preamble -> stage replacement -> exact oracle+commit+promote g2; late2 must select
new page25 and publish exactly. No resets/deletes/mtime repair/extra production
clean pass. Third generation boundedness control and legal unchanged neighbors.
Include actual inherited external alias obligations across TWO promotions with
same-canonical symlink text changes before admission, runtime and commit; durable
outputs/head/gen remain unchanged on refusal. Changed semantic aux invalidates,
fresh Session/C2 recovery explicit; stable aux measured not assumed. Memory main,
second main open/raw utilities, imports/fullStat/date/scalar provenance remain
within existing supported/refused scope. Exhaustive negatives should be ranked
by new invariants, not blind suite repetition. Retain actual artifact/terminal/
status/head/request/generation/prefix/oracle facts with continuous timings only
when a separately authorized later measurement is run.

Report source-backed risks and alternatives. If the current ownership proof cannot
be extended safely with a narrow witness, say so and recommend a different bounded
mechanism rather than propose removing a guard. Give realistic staged implementation
estimate, first decisive red/green and review boundaries. No implementation GO.

## Process

Docs-only isolated branch from required root commit, protected source exactfc4.
Read current code, not just inherited prose. No provider/children/Arena calls.
Budget60–90min/cap100, absoluteSTOP22:45UTC2026-11-17 earlier cap wins. Root owns
pricing guard; enabled/bound next2026-11-18T00:55 verified before launch.
No build/cleanup needed; preserve all source/history/proofs/helpers/formats.
Compact contract/seam/proof packet with self-excluding fresh-archive-verified
manifest; ownbranch pushes origin/local-origin only, no PR/trial/main/manager/rootplan
edits. End with unknowns and exact code identities, not a source or speed claim.
