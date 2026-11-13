# Approved incremental merge: ligature correction with a known gap

Status: user approved the incremental merge on 2026-11-13 at approximately
10:54 UTC. Verified integration `503a774` was merged to `tex-engine-trial` at
`ab32622`: 511 passed / 0 failed / 21 ignored, with all four affected papers
passing strict gate, target and every-pass auxiliary checks. The valid
font-ID-6 compatibility gap remains open.

Explicit approval: “Oh sure then you can implement the partial fix and fix
the remaining stuff later that’s fine lol who cares”.

## Concrete candidate

`t3/ligature-fix-known-font6-gap` at `1acef17` contains tested feature
`1eb8643` plus comments/documentation corrections only. Runtime is unchanged
from the supplied 509-passed / 0-failed / 20-ignored suite. The unsupported
claim that font ID 6 is invalid has been removed.

Independent HIGH review confirms the normal-font reasoning and fresh
crosscases. The candidate fixes real documents 2611.14043 and 2611.14480
at strict gate, target and every-pass auxiliary level. The 2611.14333
caption layout is fixed; its later page-15 target residual remains.

## Remaining blocker

The review remains HOLD/P2 for a valid font-ID-6 input. Both current main
and the candidate fail that input; this is a pre-existing compatibility
gap, with 3,550 changed pixels in the review reproduction. It is not
malformed input and is not excused by calling it a memory-layout accident.

A matching, instrumented pdfTeX proves that the source reads the first word
of an adjacent live ligature as font/character data. Another edge reads a
glue-node word. Exact behaviour therefore needs additional physical-layout
state beyond current logical node links. Safe Rust can represent such
state, but the extent and cost of the general implementation are not yet
established. No constant or neighboring-list shortcut is justified.

## Proposed decision

Recommended: permit this incremental merge while tracking the font-ID-6
case as an explicit unresolved compatibility gap. Keep all strict gates,
retain the reproduction and evidence, and do not count its failed output
as a pass. No blanket exception for other memory-layout behaviour and no
full-parity or milestone-completion claim would follow. Work can continue
on the remaining real-document differences.

Alternative: retain the review hold and implement/verify enough physical
allocation state to reproduce this case and perturbations before merging
the normal-font correction. The required engineering scope is uncertain.

This decision concerns deferral and merge scope, not a weakened PDF gate.
PLAN.md's pinned-observable goal remains unchanged. The explicit user approval above defers this specific review blocker for
this incremental merge; it does not mark that failed case as passing.

## Evidence

- FONT6-REFERENCE-DEBUG-2026-11-13.md and its pinned patch/hash manifest.
- /home/philip/.cache/latex-rs-review-1eb8643/REVIEW.md
- /home/philip/.cache/latex-rs-review-1eb8643/font6-min/ref/main.tex
- /home/philip/.cache/latex-rs-font6-ref/ (matching build and measured words)

## Integration status (appended 2026-11-13)

The approved incremental merge was integrated with `--no-ff` on feature
`t3/integrate-approved-ligature-fix` as merge commit `6ad1952`, preserving
`paragraph.rs` byte-identically from `1acef17`.  Full suite actual was
511 passed / 0 failed / 21 ignored, and the four affected stage-2 documents
(14043, 14480, 14333, 14515) passed strict gate, target and every-pass
auxiliary checks.  The permanent ignored font-six oracle is deliberately red
(`b=3323` reference versus `b=10000` current) and remains the open, deferred
P2.  See `APPROVED-LIGATURE-INTEGRATION-2026-11-13.md`.  No font-six
allocator/adjacency model, guessed constant or neighbour shortcut was added.
