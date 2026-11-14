# Predeclared V8 package/memoir verification cases

First actual UTC read: **2026-11-14T17:33:03Z, Saturday, allowed**.
`docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and are
**read-only** for this task.  Supplied hard stop: pause
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be` is enabled/bound to manager
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next run
`2026-11-16T00:55:00Z`; weekday paid work is forbidden `[01,04)` and
`[06,10)` UTC plus five minutes early.  This pilot stops at that hard stop.
Budget 20--30 min, cap 40; setup 5--10 min.

Status: **predeclaration written before any case A/B outcome was produced.**
This is verification only: docs/evidence feature bytes, no production
source/profile/schema/API/guard change, no manager-notes/PLAN edit, no build,
no full suite/108/reference/timing/format campaign, no self-GO, no support or
performance claim.  The checkout is clean apart from this new docs directory
at predeclaration time.

## Identities (verified before the cases)

| item | value |
|---|---|
| merged reviewed V8 head | `6cf9b50e` (approved source `803b913e`, tested code `4eb58758`) |
| retained exact-source helper | `/var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644`, 82,780,008 B, SHA-256 `e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393` |
| genuine format | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pinned memoir source | `/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13/sources/cases/ctan-memoir-trims/trims-example.tex`, 586 B, SHA-256 `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df` |
| corpus accounting | 106 verified full passes + 2 accepted limitations, font-six deferral unchanged; not rerun |

The helper is driven as an independent process with
`--exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture
--test-threads=1`, `LRS_LOADED_ROLE`, `LRS_LOADED_SOURCE`,
`LRS_LOADED_FORMAT`, optional `LRS_LOADED_CAPSULE`,
`SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
`LC_ALL=C`, `LANG=C`.  Roles: `run`, `capture-aux-loaded`,
`resume-aux-loaded-fresh`.  No build and no source edit.

## Case A (expected genuine acceptance)

**Fixture**: generated package fixture derived from
`docs/trial/v7-package-readiness-2026-11-14/fixtures/row2-packages.tex`
(geometry, amsmath, graphicx; no images/PDF objects/hyperref/microtype).
It adds `\section{Opening}\label{sec:first}` and `\ref{sec:first}` in the
first paragraph, `\savedmacro`/`\savedcount=42`, `REF-BEFORE`,
`PREFIX-MARKER-ONCE`, `\everyjob{REPLAYED-EVERYJOB}` and the active-character
capture marker.  It is a generated package fixture, **not** a corpus document
and **not** broad package coverage.

- `fixtures/case-a-package.tex`, 808 B, SHA-256
  `e8151516d78f2b08e8187012d39066fc8a4025dd92982314be2ce2df876632be`
- marker-neutral copy `fixtures/case-a-package-unmarked.tex`, 778 B, SHA-256
  `6791527692a9cf1fe7b48685d5dc8d2abb004fd12248fc25de929a4bfd33c191`
- edit 1 (insert/change) `fixtures/case-a-edit1.tex`, 875 B, SHA-256
  `46f39a041815554b63985e9b5b34745b983f16c0bcb0727fa1fa87d282b43605`
- edit 2 (net delete/alternate) `fixtures/case-a-edit2.tex`, 799 B, SHA-256
  `4be9029dc94175e38ed8d60949d9919d80c7b73495f772aa3827c21cd38ea44a`

**Fixture correction before any acceptance outcome.**  The first generated
drafts had no blank line between the first paragraph's typeout block and the
marker.  The first capture attempt therefore reached the marker inside the
first paragraph and the producer correctly refused with exit 20:
`mode 102 is not positive vertical; nest has 1 saved levels; current list
mode 102 is not vertical; current vertical contribution list is mid-append`.
That refusal is preserved under `raw/precorrection-*`.  It was a
fixture-authoring error against the predeclared "returned main / positive
vertical" boundary, not a legitimate profile refusal and not a reason to
widen any guard.  Only a blank line was added so the paragraph actually ends
before the marker; no engine or guard changed.  The corrected fixture hashes
above are the predeclared inputs for the acceptance run.

**Predeclared acceptance checks** (all must pass for a positive):

1. Native pass 1 genuinely creates an auxiliary containing the
   `\newlabel{sec:first}` entry; bytes/metadata recorded.
2. Ordinary original pass 2 and capture pass 2 start from the SAME pass-1
   auxiliary copied with `copy2` (mtime preserved), with the same canonical
   source path and log environment.  The boundary is a natural
   returned-main, positive vertical, pre-first-shipout boundary:
   `total_pages=0`, `mode=1`, `page_contents>0`, `page_total>0`,
   `input_levels=2`, `input_line` at the marker.  The first paragraph's real
   text/math must already contribute; it is not an empty box.  Capture runs
   once and exits the OS process at the boundary, recording pass-1 input
   bytes versus the NEW durable output prefix.
3. Two distinct real unread-suffix edits reuse the SAME immutable capsule in
   separate fresh VM/Host processes.  The capsule SHA-256 and captured
   log/aux prefix SHA-256 values remain constant.  Resume consumes neither a
   source backup nor the pass-1 aux.
4. Before each resume, the caller (outside the engine) restores the captured
   log/aux prefix byte-exactly and removes only known attempt outputs (PDF
   and any known run output).  This is described as explicit caller
   preparation, not a new filesystem transaction guarantee and not a
   performance measurement.  A clean edited aux is never the resume baseline
   and pass-1 bytes are never seeded into resume output.
5. For EACH edit, the resumed complete log/PDF/aux equal a separate clean
   edited pass 2 started from the same pass-1 aux.  Prefix marker once,
   `REPLAYED-EVERYJOB` zero, one startup banner, `REF-BEFORE: FOUND`, and the
   saved macro/register/page marker are all present.  Original pass-2
   outputs differ where expected.  This is a multi-edit proof, not an
   amortization claim.  No timing measurement.
6. One optional ordinary edit-1 pass 3 may be run for convergence only; it
   is clearly separate from capture acceptance and uses the clean edit-1
   pass-2 aux as its input.

Comparison is against the native clean edited build, **not** a new pdfTeX
parity certification.  If a legitimate refusal occurs, the exact producer
refusal is preserved instead of widening a guard.

## Case B (expected honest boundary refusal)

**Source**: the one pinned official `ctan-memoir-trims` example above
(memoir 3.8.4b, babel, blindtext; A6, showtrims, three explicit `\newpage`s
and four `\blindtext` calls).  The original source, lock and reference are
immutable; only a copy is used.

- `fixtures/case-b-trims-unmarked.tex`, 586 B, SHA-256
  `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df`
  (byte-identical copy of the pinned source)
- `fixtures/case-b-trims-marked.tex`, 738 B, SHA-256
  `0880d5ba28b6e7aeb7cd6b9fe208400bd5a3497c6447263eb59e147c0ad0a4c3`
  (diagnostic copy; one `\typeout` plus the active-character marker after
  the FIRST `\blindtext`, before its first explicit `\newpage`; no text
  shortened, no package deleted, no boundary moved to an empty class box)

Predeclared procedure:

1. Ordinary native pass 1 on the unmarked copy must work; then native
   unmarked and marked pass 2 both start from the same pass-1 aux.  Marked
   PDF and aux must be byte-equal to unmarked; logs may differ only by the
   labelled diagnostic line and shifted line numbers.
2. Attempt one exact V8 capture at the marked point.  If `\blindtext` has
   already shipped the first page, there is NO eligible pre-first-shipout
   returned-file boundary; record the exact refusal, exit code, absent
   capsule and actual artifacts.  This is an honest boundary refusal, not a
   candidate compiler failure.  If it unexpectedly accepts, report that
   deviation honestly.
3. Track the actual first shipped page, input frame, mode and runtime from
   the ordinary native log and diagnostic line.  Capturing after the first
   shipout remains unsupported; no PDF transaction is implemented.

No new corpus acceptance credit and no general LaTeX/memoir claim follows
from Case B either way.

## Deliverables and command

`driver.py` (runnable, no build), `commands.sh`, fixtures, actual captured
prefixes, complete output hashes, small log/aux evidence, `results.json`, this
predeclaration, `REPORT.md`, and a self-excluding `MANIFEST.sha256` verified
against a fresh `git archive` of the pushed feature.  Raw evidence is bounded;
original archive/source hashes are recorded unchanged before and after.

Run:

```sh
cd "$(git rev-parse --show-toplevel)/docs/trial/v8-package-memoir-verification-2026-11-14"
python3 driver.py
```
