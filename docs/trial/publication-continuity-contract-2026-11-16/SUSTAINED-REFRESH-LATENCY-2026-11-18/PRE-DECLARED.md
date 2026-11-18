# Predeclaration — sustained repeated-generation refresh latency

Actual UTC 2026-11-18T04:17Z. Written BEFORE any build, timed production run,
select, stage, publication or promotion in this slice. `edits.tsv` and this file
are frozen before execution; no substitution, order, expected selection or
threshold may change after a refusal, mismatch or unfavourable measurement.

Governing document read in full:
`../ROOT-SUSTAINED-REFRESH-LATENCY-PLAN.md` (94 lines). This slice is
measurement/docs/evidence only from the accepted repeated-refresh source; it
changes no production API, policy, guard, cadence or selector.

## Accepted inputs

- Accepted source/tests `41cc4554d22dbd793dc1fecab4f939ceb37da9df`;
  crates tree `475c6a7c95fa465717e14f961f71ddf933defe3e`.
- Accepted suite facts supplied, not rerun: 834 passed / 0 failed / 66 ignored
  / 25 sections / schema 33.
- Genuine format, never rebuilt:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  11326570 B SHA256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Frozen accepted helper (retained unchanged, not used here):
  `/var/tmp/lrs-repeat-root-final-2026-11-17/helpers/lrs_vm-repeated-final-41cc4554`
  108792672 B SHA256 `986bb74c542e379df6d2b7c5cb7cb796c330df13567deffab2fa38ef7e5794c9`.

## Fixture

- Retained real paper
  `/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate`.
- `main.tex` 101568 B, 1738 lines, SHA256
  `8ecf590fbc2a202da305f93a9a7ccf9a6157493095ef45a68764929fb46e4375`.
- Warm `main.aux` 9160 B SHA256
  `d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca`;
  expected actual before/after bytes and hash on every pass.
- Original capture prefixes, re-verified here and not assumed: preamble 4462 B
  / next line 130 / 0 pages; page10 46359 B / 708 / 10; page20 75306 B / 1227
  / 20; page25 92553 B / 1510 / 25.

## Two contexts and nine cycles

Two independently initialized persistent `Session`s A and B, each copied once
from the pinned baseline, fixed-clock FieldSensitive + continuity, same format
and resolver. Each starts one original owner and a capacity-4 retention pool,
captures EndPreamble/10/20/25 and publishes P0 (head 1).

Cycle `i` = one early line-178 edit then one late line-1520 edit. Cycles 1–2
are warmups, cycles 3–9 measured. Exact substitutions and full-source hashes
are frozen in `edits.tsv` (early `classical→classic01` then
`classic01→classic02`…`classic08→classic09`; late `variety→varie01` then
`varie01→varie02`…`varie08→varie09`; all same length, one occurrence per
line).

Both contexts perform the first early refresh and promote generation 1. From
cycle 2 A never refreshes again (control policy only; the API still permits
it), while B refreshes at every early pass and promotes g2…g9. Every B staged
set captures the derived preamble immediately while the branch is still
paused, then actual page 10/20/25 (4 staged, cap 4). No reset, deletion,
output-mtime repair, reseed, aux settling, retry or threshold rescue.

Counterbalance: on odd cycles the early pass runs A then B, then the late pass
A then B; on even cycles B then A for each pass. Both contexts apply the same
source sequence.

## Expected selection (from the declared prefixes; actual is recorded)

| cycle | context | early selection | late selection |
|---:|---|---|---|
| 1 | A, B | original g0 preamble: 4462/130, head 0, epoch 1, gen 0 | new g1 page25: 92553/1510, head 1, epoch 2, gen 1 |
| 2–9 | A | promoted g1 preamble: 4462/130, head 1, epoch 2, gen 1 | g1 preamble fallback: 4462/130, head 1, epoch 2, gen 1 |
| 2–9 | B | current promoted g(i−1) preamble: 4462/130, head 2i−3, epoch 2i−2, gen i−1 | new gi page25: 92553/1510, head 2i−1, epoch 2i, gen i |

Heads/requests: P0 head 1; cycle i early head/request epoch 2i; cycle i late
head/request epoch 2i+1; final head 19. Generations: A 1 throughout after
cycle 1; B i after cycle i; final B generation 9. Pool length 4 after each
promotion; staged set consumed.

## Timing and oracle order (frozen)

Before each pass, copy the actual production PREPASS filesystem bytes +
metadata to a separate oracle directory; do NOT compile it. Prepare the edit
bytes outside the timer (their construction is included in source-write or
reported separately only if it becomes a phase). One continuous wall timer then
covers only: source write → explicit request → select (including every
admission attempt) → instantiate → continue/stage captures → artifact getter +
terminal snapshot → scalar diagnostics → commit (including VM drop) →
promotion (including old-pool drop). No oracle compile, inventory, hash dump,
evidence write, wait or diagnostic pause is inside this interval. The
artifact/terminal getter is included in the wall and reported separately. All
timings are nanoseconds in raw TSV/JSONL and milliseconds in the report, with
units stated.

After the timer: copy ONLY the actual admitted current `main.tex` bytes and
metadata into the saved prepass oracle inputs; every other oracle file stays at
PREpublication bytes/metadata; assert the other inputs unchanged; compile the
ordinary clean oracle in that directory (same-process fresh ordinary
`Session`, never pdfTeX or a fresh CLI); compare full candidate/oracle
artifacts, terminal, status/pages, complete published union/bytes, committed
bytes, source hash and inodes. No oracle normalization or output adoption.

No strong old snapshot lease is retained for statistics. Selected facts are
scalars copied before the lease is consumed. Staged-capture cost is the actual
production capture (late closure/source proof/full line bank/hash and deep
clone), not copy-only; the report will label it as such.

## Correctness stop rules

Stop a context at the first unexpected refusal or exactness mismatch: missing
or changed aux bytes/hash, repeated PDF, changed published inode/dir/main
identity, head/request/generation/ticket/prefix/cursor mismatch, oracle
difference, or wall-accounting violation. Preserve the exact error and state;
do not retry, reseed, settle aux, repair mtimes, delete outputs or weaken a
guard. The other independent context may continue. Any budget/refusal is a
result, not a limit adjustment.

## Controls and scope

One external same-canonical symlink alias mutation refusal control and one
taps-on/off artifact-neutrality pair are included; no new full negative suite,
corpus, reference, format or full-suite campaign. Accepted 834 is supplied, not
rerun.

No public speed/editor/parity/corpus/pdfTeX/source-GO claim. Cycles are
sequential different generations, not independent repeats. One descriptive
paper/host/workload.

## Frozen identities at predeclaration

- `edits.tsv` SHA256 recorded in the packet manifest after this file, before
  execution; the external archive copy is hash-pinned by its evidence manifest.
- Actual free space before build: recorded in the run log and storage table;
  no cleanup by this slice.
