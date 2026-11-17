# Predeclaration — actual refresh overhead and next-edit recovery

Actual UTC 2026-11-17T20:24Z. Written BEFORE any timed production run, any
select, stage, publication or promotion in this slice. This file and `edits.tsv`
are frozen before execution. No substitution, expectation, order or threshold
below may be changed after a refusal, mismatch or unfavourable measurement.

Governing document: `../ROOT-REFRESH-LATENCY-PLAN.md` (124 lines, read in full).
This slice is docs/evidence only; it does not change production source, API,
policy or guard.

## Accepted input identities

- Durable base `68f853c14af1651d9c2d177084ce83ed2267d883` (dependent local base).
- Accepted protected source `fc4cfa5730a540d51a5e044aef74f7b57255d323`;
  crates tree `34e9563d1e1cfae064061d9ffe2638d34ce18989`.
- Accepted suite facts (not rerun here): 823 passed / 0 failed / 66 ignored /
  25 sections / schema 33.
- Genuine format, never rebuilt:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  11326570 B SHA256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Frozen accepted helper (unchanged, not used for this run):
  `/var/tmp/lrs-refresh-inherited-lookup-repair-2026-11-17/helpers/lrs_vm-refresh-repaired-fc4cfa57`
  SHA256 `d05407f2a903cb897e0e1e9f8b637802268bd4ae7ff3bce046aff2a10e68270e`.

## Fixture (actual, not printed page labels)

- Baseline pinned real paper:
  `/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate`
- `main.tex` 101568 B, 1737 lines, SHA256
  `8ecf590fbc2a202da305f93a9a7ccf9a6157493095ef45a68764929fb46e4375`
- Warm `main.aux` 9160 B SHA256
  `d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca`
- Expected original capture prefixes (from the accepted selector-workload
  probe, re-verified in this run, not assumed): preamble 4462 B / next line 130
  / 0 pages; page10 46359 B / 708 / 10; page20 75306 B / 1227 / 20; page25
  92553 B / 1510 / 25.

## Two contexts

Two independently initialized persistent `Session` contexts (A and B), each
copied once from the same baseline directory under the same fixed-clock
FieldSensitive + continuity profile. Each context:

1. starts one original progressive owner and one capacity-4
   `SnapshotRetention`;
2. manually captures EndPreamble/10/20/25 and publishes P0 (head 1);
3. receives the early edit (sequence 1) and then nine successive late edits
   (sequence 2), with no production reset, deletion, output-mtime rewrite,
   reseed, retry or threshold rescue.

A is the no-refresh control: the early edit selects the old preamble, pauses at
requested page 1, finishes and commits; no stage or promote.
B is the refresh path: the early edit selects the old preamble, and while the
initial edited branch is paused, immediately stages the derived EndPreamble;
then the common requested-page-1 pause; then continues 10/20/25 staging each
(4 staged total, cap 4); finishes, commits and promotes the exact seal. If the
initial staged preamble legitimately refuses, B stops and reports; no source or
API change and no workload adjustment.

No extra strong old-snapshot lease is retained for diagnostics through
promotion. Only scalar metadata is copied out of a selected snapshot; the
selected lease is consumed by `instantiate`.

## Frozen edit declaration

Every edit replaces the whole selected source line with the same line
containing exactly one same-length word substitution. The full old line occurs
exactly once in the actual pre-pass source. Offsets are byte offsets in the
actual source.

Sequence 1 (one early edit per context):
line 178, offset 7179, length 163, `classical` → `classic01`, in
`In view of Hilbert-Mumford criterion in classical GIT, it is essential to study semistability when a reductive algebraic group is isomorphic to an algebraic torus `
(line SHA256 `3ae677a2290793fa5f9a63daec1b2ace026b6e1cbcc8c6324e81b8e8d3be29af`;
edited SHA256 `726a032ce9d3e556827b32d42992871e520555f65899dbca83d556921d52e4e4`).

Sequence 2 (2 warmups + 7 measured, same late line each context):
line 1520, offset 92725, length 63, `variety` → `varie01` … `varie09`, in
`Next we consider Chow stability for a polarized toric variety. `
(line SHA256 `d8d88ca18fc7f0217232bcd2ca73cd2bd10116cb36d346a4c9ef4f2f36dc6bcd`).
Exact edited-line hashes and order are in `edits.tsv`.

Order: edit 1 and every odd edit run A then B; edit 2 and every even edit run B
then A. Each context's sequence is independent; every pass is retained,
including warmups and any outlier/refusal.

Expected selection, computed from the declared prefixes:
- early (line 178 is after the 4462 B preamble prefix): preamble for both A
  and B.
- A late (early edit at 7179 invalidates the 10/20/25 old prefixes): preamble
  for all nine late passes.
- B late (promotion installs derived EndPreamble/10/20/25 at generation 1):
  page25 for all nine late passes.

Optional descriptive second early edit in B only, after the timed late series:
same line 178, `classic01` → `classic02`; expected selected capture is the
derived staged preamble at generation 1; `begin_staged` must refuse
`chained staged promotion is unsupported`; the branch may still finish and
commit normally. No chaining is implemented.

## Timing and oracle order (frozen)

Before each pass, copy the actual production PREPASS filesystem state (bytes +
metadata) to a separate oracle staging directory. Do NOT compile the oracle
yet. Then start ONE continuous wall timer and perform only:
source write → explicit request → select (including every attempted admission)
→ instantiate → continue/progress/capture (B early) → artifact getter flush and
terminal snapshot → commit → promotion (B early). Inclusion of the artifact and
terminal getter cost in both the wall total and the separate diagnostic phase is
mandatory. No inventory, hash dump, evidence write, oracle compile or
diagnostic pause occurs inside this interval.

After the timer: copy ONLY the actual admitted current `main.tex` bytes and
metadata into the saved prepass oracle inputs; every other oracle file remains
at its PREpublication bytes/metadata. Then compile the ordinary clean oracle in
that directory and compare candidate artifacts/terminal/status/pages, the full
actual published union/bytes and the oracle committed outputs.

Phase sums are not wall latency. The requested page-1 pause offset is
"page1 shipped in VM", not rendered preview, affected-page or editor latency.
The ordinary oracle is a same-process fresh `Session`, not pdfTeX and not a
fresh CLI.

## Stop rules

Stop a context at the first unexpected refusal or exactness mismatch (including
a missing stable aux, a repeated PDF, an inode/head/request/generation/world
mismatch or an oracle difference). Preserve the exact error, durables, head and
snapshots; do not retry, reseed, settle aux, repair mtimes, delete outputs or
weaken a guard. The other independent context may continue. The optional
second-early chained-staging refusal is expected and is not a stop.

## Frozen hashes before execution

- `edits.tsv` SHA256: recorded in `MANIFEST.sha256` at packet assembly, after
  this file was written but before timed execution; the copy under
  `/var/tmp/lrs-refresh-latency-2026-11-17/predeclared/` is immutable and
  hash-pinned by `predeclared.txt`.
