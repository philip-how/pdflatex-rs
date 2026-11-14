# Predeclared: aux-changing V8 edit and pending-paragraph State spike

First actual UTC read: **2026-11-14T17:59:41Z, Saturday, allowed**.
`docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and are
**read-only**.  Supplied hard stop: pause
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` is enabled, bound to
manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next run
`2026-11-16T00:55:00Z`; weekday paid work is forbidden `[01,04)` and
`[06,10)` UTC plus five minutes early.  This task stops at that hard stop.
Budget 30--45 min, cap 55, setup 5--10 min.

This is bounded research/verification.  It is **not** a support, speed,
general-LaTeX, editor, API, corpus or pdfTeX-parity claim.  It writes one
feature branch containing docs, fixtures, evidence, a reproducible
diagnostic patch and a driver only; no production source, profile, guard,
schema or API is changed in the committed tree.  Manager notes/PLAN are not
edited.  No benchmark, full suite, 108/reference/timing/format campaign.
Current merged accounting is supplied and not rerun: 106 verified full passes
+ two accepted limitations, font-six deferral unchanged.

## Identities checked before the runs

| item | value |
|---|---|
| prepared checkout HEAD | `72f1bca6e88599a316b34508ccdb4fe4879a472f` (`t3/memoir-horizontal-state`) |
| reviewed V8r2 source | approved `803b913e`, tested code `4eb58758`, merged `6cf9b50e` |
| retained exact-source helper | `/var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644`, 82,780,008 B, SHA-256 `e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393` |
| genuine format | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pinned memoir source | `/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13/sources/cases/ctan-memoir-trims/trims-example.tex`, 586 B, SHA-256 `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df` |

The helper is driven as an independent process with the unchanged test role
`--exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture
--test-threads=1`, `LRS_LOADED_ROLE`, `LRS_LOADED_SOURCE`,
`LRS_LOADED_FORMAT`, optional `LRS_LOADED_CAPSULE`, `SOURCE_DATE_EPOCH=1763000000`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`.  No build and no
source edit for Part A.

## Part A: one real aux-changing unread-suffix edit

**Fixture.**  A fresh scratch copy of the corrected generated package
fixture from the reviewed V8 pilot (`geometry`, `amsmath`, `graphicx`; no
image, hyperref, microtype or PDF object runtime).  It has a genuine first
`\section{Opening}\label{sec:first}` and `\ref{sec:first}`, saved
macro/register, the once-marker, `\everyjob`, the active-character boundary
marker and a blank line ending the first paragraph.  The generated base
fixture is byte-identical to
`docs/trial/v8-package-memoir-verification-2026-11-14/fixtures/case-a-package.tex`
(808 B, SHA-256
`e8151516d78f2b08e8187012d39066fc8a4025dd92982314be2ce2df876632be`).

**ONE edit, declared before the outcome:** in the unread suffix after the
marker, add `\label{sec:second}` to the second paragraph and a real `\ref`
reference.  No prefix byte, marker line or first paragraph changes.  The new
label must make the edited complete `.aux` differ from the original pass-2
`.aux`; the current V8 pilot only proved text-only edits with an unchanged
171 B aux.

**Pre-outcome fixture correction (honest first attempt).**  The first
generated edit made the suffix reference point at the new `sec:second`
label.  On pass 2 from the genuine pass-1 aux that label is still undefined,
so LaTeX's fallback prints bold `??` and loads `cmbx10` *after* the
checkpoint.  The V8 resume correctly refused with
`ContinuationLookup ... unrecorded continuation lookup for tfm cmbx10.tfm`;
that refusal is preserved, not widened.  The final declared edit therefore
adds the second `\label{sec:second}` and a real reference to the already
defined `sec:first` (which resolves from the pass-1 aux), so the edit is
purely an unread-suffix change inside the existing dependency ledger.  A
reference to the brand-new label remains an explicitly unsupported case for
this profile.

**Procedure, all under a new `/var/tmp` scratch:**

1. Fresh native pass 1 of the base fixture creates a genuine auxiliary with
   the `\newlabel{sec:first}` record.  Bytes/SHA-256 and metadata recorded.
2. Original native pass 2 and capture pass 2 start from the SAME pass-1
   auxiliary copied with `copy2` (mtime preserved) into separate directories,
   with the same canonical source path and log environment.
3. The capture pass uses the V8 role `capture-aux-loaded`, must accept the
   natural returned-main / positive-vertical / pre-first-shipout boundary,
   and exits the OS process once.  The true disk edit is applied only after
   the capture returns.  The capsule bytes/SHA-256 and captured log/aux
   prefix are recorded.
4. The caller, outside the engine, restores the captured NEW log/aux output
   prefix byte-exactly and removes only known attempt outputs; no source copy,
   no pass-1 auxiliary and no original-aux baseline is present in the resume
   directory.  Resume reuses the SAME capsule in a separate fresh OS process
   (`resume-aux-loaded-fresh`).  Its input baseline comes only from the
   capsule, not from a disk backup.
5. A clean edited pass 2 starts from the same pass-1 auxiliary copy (copy2
   metadata) and the same edited source bytes in a separate directory.
6. Required acceptance: complete resumed log, PDF and every `.aux` filename
   and byte content equal the clean edited pass 2; the edited aux differs
   from the original no-second-label pass-2 aux and contains the new
   `\newlabel{sec:second}` record; `PREFIX-MARKER-ONCE` occurs once,
   `REPLAYED-EVERYJOB` zero times, and the saved macro/register/page marker
   proves saved state was used.
7. Every compared PDF, log and aux is preserved as separately named evidence
   (or an independently recoverable copy); no reuse of one capture directory
   for two resumed runs, which overwrote the first resumed PDF in the prior
   pilot.

This is a native clean-edited comparison, not a new pdfTeX parity proof.
It does not rerun the old text-only edits, plain cases or all 108.

## Part B: measured pending-horizontal-paragraph State spike

**Pinned source (read-only):** the one official `ctan-memoir-trims` example
above, unmarked copy and the existing diagnostic marked copy
(`0880d5ba28b6e7aeb7cd6b9fe208400bd5a3497c6447263eb59e147c0ad0a4c3`)
whose only source change is one `\typeout` plus the active-character marker
after the FIRST `\blindtext` and before its first `\newpage`.  No text is
shortened, no paragraph break or package change is added to force the current
V8.  The prior measured result stands: zero shipouts, `mode=102` (positive
horizontal), `nest=1`, paragraph still open, no positive vertical/page box;
the earlier "a page already shipped" idea is disproved.

**Declared checks:**

1. Re-run the ordinary marked native baseline and confirm its PDF and aux are
   byte-equal to the unmarked original native pass-2 outputs before any
   roundtrip diagnostic.  This is the unchanged-typesetting check.
2. Audit `FormatState`, `SemanticNest`, `State`, `Vm` and `Host` sources for
   serde-skipped, load-scrubbed and runtime-only fields.  Report actual values
   and owners at the pending-paragraph boundary, not an assumption that
   "serde" means complete.
3. If a small `#[cfg(test)]`-only diagnostic hook can be built within the
   remaining budget, take the live `State` at the real main-control boundary,
   `FormatState::capture` -> bincode -> restore, continue the SAME `Vm`/`Host`
   runtime, and compare the complete final log/PDF/all aux with an
   uninterrupted native run.  The hook is a scratch instrument, not a
   supported capsule: it must not bypass production capture guards and must
   not be labelled a fresh-process restart or edit-reuse proof.
4. First try the unaugmented roundtrip.  If it fails, retain the RED state and
   the first wrong field.  Only then may a small test-only explicit
   restoration of a truly serde-skipped field, backed by source, be used to
   diagnose.  Never silently default missing data.
5. If the roundtrip is exact, specify the SMALLest separate private
   horizontal-profile boundary and serialized side fields, the unsupported
   matrix, and the independent fresh-VM+Host proof obligations.  This is not
   approval to support arbitrary horizontal mode, groups, PDF transactions or
   after-shipout resumes.

If runtime stores are not pristine or required state cannot roundtrip, the
actual blocker is the result.  No production horizontal profile is added.

## Deliverables

`PREDECLARED.md`, `REPORT.md`, machine-readable `results.json`, fixtures,
bounded raw logs/aux/PDFs/prefixes, the exact test-only diagnostic patch
(not applied to the committed production tree), runnable `driver.py` and
`commands.sh`, source/patch/binary/format hashes, and a self-excluding
`MANIFEST.sha256` verified against a fresh `git archive` of the pushed
feature.  Instrumentation is restored before the docs-only push; the final
tree has no `crates`/`scripts`/`bench`/`Cargo`/`vendor`/`.cargo` delta.
