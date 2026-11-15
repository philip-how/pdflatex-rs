# Predeclaration — unread-suffix edit and nonempty image/import state

This file records the fixed sequence and gates that were executed. The cases,
boundaries, edit regions and gates below were fixed before the final campaign;
the file was checked in with the retained evidence after execution.

## Scope

Research only. The goal is an **actual post-capture edit of the unread main
source suffix** in two predeclared documents, starting from complete typed
in-memory snapshots captured by the reused, audited deep-copy prototype. The
capture must include real image and imported-PDF runtime state. No production
snapshot/edit API, no versioned capsule, no V12 import, no page-per-snapshot,
COW, fork, daemon or editor is in scope.

- Base: `90f32097e861b62d9a25d13afc437b7bc2ef669b` (`t3/snapshot-unread-suffix-proof`).
- Reviewed production accounting stays 628/0/66/schema33. This work changes no
  protected source or test file after restoration.
- Hard stop: 2026-11-16T00:55:00Z. Actual start 2026-11-15T21:04:52Z.
- Format: `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`,
  not rebuilt.

## Fixed cases

### A. `hyperref-image-import`

A genuine two-pass hyperref article, job `main`, two pages. Pass 1 compiles
`main.tex`, commits the pass-1 aux/out and is the exact pass-2 baseline. The
pass-2 attempt reads that pass-1 aux/out.

- Preamble loads and uses real assets before the measured edit:
  `gray8.png` (PNG, 71 B), `rgb.jpg` (JPEG, 660 B), `imported.pdf` (generated
  native 2-page PDF, 14,616 B), and a local `lrsproof.sty` package (357 B).
- The PNG is boxed in `\headbox` and used on page 1. The JPEG is boxed in
  `\tailbox` and used on page 2. `imported.pdf` is opened with `\pdfximage` in
  the preamble and referenced on page 1 with `\pdfrefximage`.
- Page 1 also has a `\section` label, a `\href` annotation and a `\ref`.
- Page 2 has a guard block, then `% LRS-UNREAD-EDIT-START`, then a section,
  subsection and paragraph. Edit 1 and edit 2 replace only the section
  title/subsection/paragraph after the marker. They create distinct labels and
  therefore distinct aux/out data and PDF destinations.
- The fixed-edited files are `main-edit1.tex` (SHA-256 `1e0e6d3b…`) and
  `main-edit2.tex` (SHA-256 `d033144c…`).

### B. `arxiv-2401.02010`

The retained prepared 2401.02010 source and retained warm-aux seed, job `main`,
27 pages. No generated or substituted resource. `main.aux` (9,160 B) is the
exact baseline input.

- One controlled unread-suffix text/label edit is inserted after line 1,027 of
  the 1,737-line source, after a blank line and before `%Sec3.4`:
  `\typeout{LRS-UNREAD-SUFFIX-EDIT-ONE}`,
  `\label{lrs:unread-suffix-one}`, and a visible one-line sentence.
- A second distinct edit uses the other label/marker/text and is used only for
  the same-snapshot reuse test.
- The edit position is far past page 1 and was not chosen from a result.

No case was substituted after seeing a result. If either case had been
infeasible, the refusal/first blocking owner would have been reported instead.

## Boundaries and schedules

Both boundaries are the same top-of-`main_control_loop` point as the retained
deep-copy prototype, after the loop's fetch/reswitch step and before dispatch.

- **end-preamble**: main aux read to EOF, no page shipped, current input is
  main `File(0)`.
- **after-first-shipout**: first loop top with `total_pages >= 1`; the page,
  object and page-2 unread source suffix are retained.

Every attempt starts from a fresh copy of the exact baseline directory. The
copy preserves bytes and file access/modification metadata. The template is
verified byte-and-metadata-identical before each run. No attempt is committed
unless an explicit commit trial requests it.

## Edit admission and execution

At capture the snapshot retains the exact consumed+current-buffer source
prefix, the pending fetched token, all input cursors and `\endlinechar`. The
original on-disk source is moved out of the run directory; only the edited
`main.tex` exists during resumed execution.

The test-only admission requires all of the following:

1. No whole/range/digest raw observation of the main file, and no second
   whole source open.
2. Every buffer-bearing input level has valid `loc`/`limit`/buffer bounds.
3. The original raw byte prefix through `FileData.next` lines is exactly
   reproduced in the edited source.
4. The captured split lines through `next` equal the original and edited
   prefix lines.
5. The suffix actually differs.
6. The declared fixture observations (image bytes, imported PDF, local
   package, pass-1 aux/out) still match length, mtime and SHA-256 before the
   branch resumes.

Only `FileData.lines[next..]` of the main file is replaced. The test asserts a
before/after digest of every other targeted owner is unchanged.

This admission is a **controlled fixture proof**, not a general dependency
validator. It conservatively freezes only observations under the case
directory; the system TeX distribution is outside the frozen fixture.

## Gates

For each case × boundary:

1. The armed run and an unarmed no-capture session run from identical inputs
   produce byte-identical full artifacts and terminal bytes (hook
   non-perturbation).
2. Original run artifacts, the clean edited full run from the same pass
   baseline, and the resumed edited branch are byte-identical over the full
   dirty output union (log, PDF and every named output) and terminal bytes.
3. The original and edited artifacts actually differ.
4. The retained snapshot is reused for a second distinct suffix edit; the
   second branch matches its clean edited oracle and the snapshot digest is
   unchanged.
5. Uncommitted branches leave the durable pass-baseline artifacts unchanged;
   one explicit commit publishes the exact clean edited bytes.
6. Captured log/aux/out prefixes are prefixes of the clean edited artifacts;
   no startup/everyjob/prefix marker is replayed.
7. Case A: captured state has nonempty PDF image state and an open imported
   PDF document at both boundaries; PDF semantic counts confirm pages, images,
   forms, annotations, destinations and outlines. A clean pass 3 shows the
   natural hyperref bookmark settling.
8. Case B: 27-page PDF and exact original/edited artifact comparison.
9. Refusals: prefix/current-buffer edit, mutated/removed image/import/package,
   main whole-file raw utility, malformed cursor and malformed buffer cursor.
10. Branch isolation: mutate actual nonempty image bytes, remove an imported
    PDF cache entry, mutate a real `CharInfoStore`; the retained snapshot and a
    later branch must stay exact. The explicit `shared()` alias relation is
    checked, and actual source alias-group counts are recorded honestly.

## Measurement

Release only, CPU 3, fixed environment. Two warmups then n=5 measured rows per
case × boundary. Capture, admission+edit, instantiate, continuation and a clean
edited session compile from the same baseline are separate columns.
`edit_ms` includes the test-only full-file split/prefix admission and is not a
production edit-cost claim. RSS with 1/2/3/4/5/8 retained copies and typed
owner counts are recorded; RSS marginal is allocator-reuse sensitive and is
not presented as a heap-byte attribution.

## Stop conditions

Stop and report the last successful row plus the first blocking owner if a
snapshot cannot be captured faithfully, an exactness mismatch is not a missing
observation class, or storage would fall below 1.5 GiB. Do not normalize
state, weaken the gates, substitute a case, or call a partial path complete.
