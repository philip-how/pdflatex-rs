# 14505 nested destination: source-proved reference allocator artifact (2026-11-13)

Status: **bounded diagnosis of the remaining stage-5 14505 gate-only
difference. The source path is proved, but it proves an uninitialized
reference-node read rather than an engine arithmetic defect. No engine,
schema, format, harness, comparer, gate, package or source change is made.**
The red reduced repro and measured scalars are retained below. Independent
audit corrections are incorporated; the original engineering report remains
available at commit `96d978c`. `docs/trial/MANAGER-NOTES.md` and `PLAN.md` were not edited.

Actual UTC at start `2026-11-13T18:44:23Z`; report closed `2026-11-13T19:17Z`
(Friday, outside the blocked weekday windows). The one-time paid pause
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was re-read through the
T3 tool at start: `enabled=true`, `boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
`nextRunAt=2026-11-16T00:55:00.000Z`. Work stayed far before that hard stop.

## What changed in the diagnosis

The earlier stage-5 report said the basic single-`\rotatebox` destination
matched and pointed at nested rotation/scale, the caption anchor, or
save/restore matrix lifetime. That control still matches for its exact input,
but the match is **allocation-history luck**, not proof that basic rotation is
safe. This task reproduced the failing class without adjustbox and without
nesting, then isolated the real first wrong scalar:

- pdfTeX's `\pdfdest ... xyz` whatsit stores `width`, `height`, `depth` in
  live node words. `new_whatsit`/`get_node` do not initialize those words and
  the `\pdfdest` scanner writes them only for `fitr` (`pdftex.web:34047`,
  `:3207`, `:35061-35124`; generated C `pdftex0.c` case 19, `newwhatsit(19,7)`,
  only the `fitr` branch writes `tail+1..3`).
- `do_dest` passes those three words to `set_rect_dimens` whenever the matrix
  stack is non-empty, for `xyz`, `fith/fitbh`, and `fitv/fitbv`
  (`pdftex.web:36704-36758`). `set_rect_dimens` turns them into the four
  rectangle corners before `matrixtransformrect` (`pdftex.web:36434-36462`,
  `utils.c:1500-1524`). For a point destination the intended dimensions are
  zero, but the reference binary reads whatever the node allocator left there.
- The native engine deliberately stores `NULL_FLAG` for non-`fitr`
  destinations (`crates/lrs-vm/src/pdfext.rs:1663-1668`) and substitutes
  `(0,0,0)` at shipout (`crates/lrs-vm/src/pdf/shipout.rs:3654-3658`), i.e. it
  applies its explicit zero-size point policy. This is not a normative
  compatibility exemption. An explicit `fitr` control matches in the tested
  matrix path; broader matrix correctness is not established by that alone.

For the original `table.8` this explains the exact oracle scalar. Under the
pure rotation matrix active at the caption anchor (`a=0,b=1,c=-1,d=0`), the
bounding box of the destination rectangle is

- `X = -max(y_top) + e`, so `ΔX = -max(height, -depth)`;
- `Y = max(x_right) + f`, so `ΔY = +max(width, 0)`.

The reference-native deltas are `ΔX=-1.327 bp`, `ΔY=+4080.697 bp`. They are
consistent with a positive width near `2^28 sp`, subject to PDF rounding. They
do not identify exact full-paper words or uniquely identify height without
depth. The independent reduced measurement below found positive
`268435455 = max_halfword/empty_flag`, not pointer `null = -268435455` or
running `null_flag = -1073741824`. Its historical producer is untraced.

## Decisive probes (red, current 548 runtime)

All probes start with an empty directory, use
`SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`,
`TMPDIR=/var/tmp`, `-no-shell-escape`, and compare the first-pass PDFs. The original twin probe exits 1 on both
sides when its final aux is reread because `\spsave` is undefined; the page
has already shipped. The committed fixture is now corrected to define that
three-argument callback immediately before `\end{document}`. The auditor
ran this corrected input successfully on both engines (exit 0), preserving
the exact mismatch and savepos. Historical raw runs are not rewritten. The
oracle is the installed pdfTeX 1.40.29; the native side is the retained
reviewed 548 debug binary with the genuine schema-33 format.

| probe | oracle named destination | native named destination | verdict |
|---|---|---|---|
| `plain-rotatebox-1pt.tex` (prior fixture) | `x (149.709, 657.235)` | `x (149.709, 657.235)` | match (stale words zero) |
| `plain-rotatebox-hyperref.tex` (same rotation) | `x (-29550.340, 28827.991)` | `x (149.709, 657.235)` | differ; an unrelated earlier destination changes the reference |
| `sideways-min.tex` (no adjustbox) | `table.1 (311.461, 4445.315)` | `table.1 (311.474, 364.617)` | differ by `-0.013` / `+4080.698` |
| `sideways-adjustbox.tex` (actual class) | `table.1 (304.958, 4445.315)` | `table.1 (304.979, 364.617)` | differ by `-0.021` / `+4080.698` |
| `sideways-twin-fitr.tex` | `p1 (321.779,119.261)`, `p2 (325.365,122.242)`, `fr (305.440,119.253)`, `table.1 (311.461,4445.315)` | `p1 (325.365,119.253)`, `p2 (325.365,119.253)`, `fr (305.440,119.253)`, `table.1 (311.474,364.617)` | **p1≠p2 in the reference at one cursor; explicit `fitr` matches exactly; only `xyz` differs** |

`sideways-twin-fitr.tex` places `p1`, `p2`, and `fr` consecutively at the same
caption-anchor cursor, so the page content stream and cursor are identical.
`\pdfsavepos` gives `20104478, 6546025` on both engines. `p1` and `p2` differ
from each other in the reference (`ΔX=-3.586`, `ΔY=+0.008` versus
`ΔX=0`, `ΔY=+2.989`), which is impossible for defined geometry at one cursor
and supports per-node raw-state dependence. The original probe helper reads
only the first two FITR coordinates; the independent audit compared complete
arrays. Fresh nested rotation/scaling controls at 0, 30, 90 and -90 degrees
match all four FITR coordinates, zero-size FITR points, post-restore XYZ and
page streams. This is bounded support for those matrix paths, not universal
transform/lifetime correctness. Coordinate-derived word estimates are not
observations; the direct reduced measurements below supersede them.

The reduced `sideways-min` case also shows the nested `sidewaystable` +
`adjustbox`/scale/caption-anchor hypothesis is not causal: rotation alone,
where the whole float (caption and label) is rotated at shipout, reproduces
the same `2^28 sp` class of failure. The 1pt control matches only because
that allocation history leaves the stale words zero; adding hyperref changes
the earlier destination allocations and the same control fails.

## Current 548 baseline / actual paper

Locked source-only baseline of the real 14505 case on the retained reviewed
548 runtime (`fc0d8bba…`, 64,309,568 B) and genuine schema-33 format
(`a14707ec…`, 11,326,528 B): pristine source, source-owned `main.bbl`
37,797 B present before pass 1, three serial passes, all eleven auxiliary
suffixes captured after each pass.

- Page count 51/51; page content streams equal **51/51**; named destinations
  `335/335`; **only one** differs, exactly `table.8`: reference
  `[page 34 /XYZ 471.572 4179.468 null]`, native
  `[page 34 /XYZ 472.899 98.771 null]`.
- Pass PDF SHA-256: pass 1 `b52969f2…` (first-pass layout), passes 2 and 3
  `5c1db8809ef1452ca6e1db6741bb98806e84de123194db2c77cda343f98ccdd9`,
  exactly the retained pilot candidate PDF. The failure is unchanged on the
  current 548 runtime; it is not stale 541 evidence.
- Auxiliary snapshots are exact for all passes: pass 1 `main.aux`
  `ccfc4265…`, passes 2/3 `272aeab9…`; `main.bbl` `afdc45d5…`; `main.out`
  `2167c930…`; the eleven-suffix presence vector is
  `aux,bbl,out` present and `bcf,idx,ind,lof,lot,nav,snm,toc` absent for every
  pass, matching the reference snapshots in `case.json`.

No final “fixed-source” run is claimed because there is no engine change. The
run above is explicitly the baseline (the brief allowed a separate baseline);
it is not a new acceptance claim.

## Why there is no source-proved engine fix

The oracle value is not dismissed as off-page: it is exactly the transformed
corner selected by the reference's stale live `width/height` words, and the
source lines that consume them are pinned above. The `4179.468` scalar is
retained as the exact behavior of this pdfTeX build for this pair; it is not
a reusable coordinate contract. But the source does not *define* those words.
They are whatever `get_node` returns from the variable-size node free list
after the loaded format and all preceding node allocations; `free_node` does
not clear them. Exact compatibility needs investigation of the relevant physical allocator,
copying and format state. A full allocator reconstruction is an unproved upper
bound, not an established requirement. A bounded safe-Rust physical-state
shadow experiment may establish a smaller necessary model; no such
implementation or scope exception is approved here.

Native's zero-size XYZ policy is explicit in its source, but no normative
specification was supplied that permits deviation from this observable oracle
behavior. The inputs remain valid. The independent audit confirms a missing
node-semantic initialization, not a dereference of an already-freed node or a
blanket claim about C-language indeterminate storage.

Two tempting changes were rejected:

- passing the native sentinel (`NULL_FLAG`) through `dest_rect` for non-`fitr`
  types, as the C source literally does, would make an `xyz` destination in a
  matrix use the *parent box* rectangle when the sentinel is “running”. It
  would still not match the reference's arbitrary stale words, and it would
  turn a defined point destination into a bogus rectangle.
- hardcoding `2^28 sp`/`87,292 sp`, a package/name/nested-count branch, or a
  tolerance would be coordinate calibration and would depend on this exact
  document's allocator history. It is explicitly out of scope and would not
  hold for the `p1`/`p2` twin.

The reduced mismatch is causally confirmed as a stale dimension-field read.
The full-paper values remain inferred, not directly measured. The strict
named-destination gate stays **RED** and the paper is **NOT ACCEPTED**. No
manager-only report disposition grants a scope exception; no comparer,
normalizer or gate change was made.

## Repros, evidence and immutability

Committed report-local directory
`docs/trial/nested-transform-destination-2026-11-13/`:
`plain-rotatebox-1pt.tex`, `plain-rotatebox-hyperref.tex`, `sideways-min.tex`,
`sideways-adjustbox.tex`, `sideways-twin-fitr.tex`,
`probe_dest_matrix.py`, `commands.sh`, and a self-excluding `SHA256SUMS`.

Raw outputs are outside git under
`/home/philip/.cache/latex-rs-build-tmp/nested-transform-destination-2026-11-13/`
(reduced pairs, logs, aux, paper baseline, exploratory probes) with a
self-excluding `raw-sha256.txt` at its root, 386 entries, SHA-256
`fb2d01a99aca49a29d16d6fc4b939ac215bb2100bfb9264c1953bdb7ae24ddc7`.
The report-local self-excluded `SHA256SUMS` is
`44c285fd4e2b11503b1d1acbb1cbe84ef9abf6765f599eeebc59374e0ebfce38`.

Verified unchanged: stage-5 source tree digest
`a0021ece75ceeaabf368c2947bfea8eef6c1f42fa95d9761f8356c37c0d1afdf`
(and the identical prepared-tree digest), archive
`1216bc67f44047a30e6f777c7c47ca61862dfdeb99a08fdf82be7f2140d00a3f`,
reference PDF
`db8cdaf87143f7dd6cbe70d5f61ca885226d9b49c222d9a2bc510f81895697a3`,
reference aux `272aeab9…`, bbl `afdc45d5…`, out `2167c930…`, the complete
1,576-entry stage-5 raw manifest (`sha256sum -c`), and both retained
binary/format hashes. No retained binary or format was overwritten and no
format rebuild was needed.

## Not claimed / hand-off

- No source, schema, format, comparer, gate, package, paper or harness change;
  no full suite rerun (the exact retained 548/0/21 baseline is unchanged), no
  full 76/100/paper-byte/performance claim.
- 14505 remains gate-only RED (named destination `table.8`), with target,
  raster and all auxiliary snapshots exact.
- Next measurement: capture constructor/copy and do_dest raw words, cursor,
  parent bounds and effective matrix for full-paper table.8 if exact provenance
  is needed. A reduced watchpoint/allocation trace can identify the historical
  producer of positive max_halfword. No constant or gate weakening; a bounded
  physical-state model may be scoped without assuming a whole allocator rewrite.
- Branch `t3/fix-nested-destination-transform`; author
  `Philip Howard <161447541+philip-how@users.noreply.github.com>`.

## Independent audit: direct reduced measurement and counterfactual

Audit `/var/tmp/nested-dest-audit-96d978c/AUDIT.md` confirmed the source hole,
searched constructor/copy/flush paths, and checked live pointer lifetime through
pending destination serialization. Copies preserve the raw dimensions. It used
the existing pristine debug pdfTeX binary (no new build), whose reduced outputs
match the installed oracle; names below are inferred from order/coordinates.

| reduced node | p | width | height | depth |
|---|---:|---:|---:|---:|
| table.1 | 2135 | 268435455 | 842 | 268435455 |
| p1 | 2112 | 567 | 235932 | 550500 |
| p2 | 2105 | 196608 | 0 | 268435455 |
| explicit fr | 2098 | 655360 | 1310720 | 327680 |

In a separate scratch debug process, zeroing only the three raw dimensions
before matrix-active XYZ processing makes all reduced destinations match native,
with page streams unchanged. This is a causal diagnostic, not an engine patch.
No direct full-paper table.8 memory capture or internal measurement in the
stripped installed oracle was performed. Audit evidence, failed setup attempts,
complete rectangle comparisons and corrected valid twin are retained outside
Git in that directory. Rust548/Python71+1/schema33 and all gates are unchanged.
