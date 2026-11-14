# Aux-changing V8 edit and pending-paragraph State spike

Status: **bounded research/verification evidence.**  This feature adds only
docs, fixtures, raw evidence, a runnable Part A driver/commands and an
**unapplied** `#[cfg(test)]` diagnostic patch.  It adds no production source,
profile, guard, schema, API, corpus or performance change.  It is not a
self-GO, not a general horizontal-mode/LaTeX/editor support claim, not
hyperref/PDF-object support, and not a new pdfTeX parity certification.

- First actual UTC: **2026-11-14T17:59:41Z, Saturday, allowed**.  Final
  evidence UTC is recorded in `results.json`.
- Prepared checkout: `72f1bca6e88599a316b34508ccdb4fe4879a472f`
  (`t3/memoir-horizontal-state`), on top of reviewed V8r2
  `6cf9b50e`/approved `803b913e`/tested `4eb58758` and the docs-only package
  pilot `104c0712`.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.  The supplied pricing pause
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was verified before
  work: enabled, bound to manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next run
  `2026-11-16T00:55:00Z`.  That is the hard stop; weekday paid work remains
  forbidden `[01,04)` and `[06,10)` UTC plus five minutes early.
- Budget 30--45 min, cap 55, setup 5--10 min.  Disk 26 GiB free.  Part A used
  the retained helper with no build.  Part B used one own incremental-0,
  `-j1`, `TMPDIR=/var/tmp` target (`/var/tmp/horiz-state-target`, 1.5 min
  initial reuse build); no retained target, cache, lock, source or evidence
  tree was modified.  No full suite/108/reference/timing/format campaign.

## Exact identities

| item | bytes | SHA-256 |
|---|---:|---|
| retained V8 helper `/var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644` | 82,780,008 | `e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393` |
| retained format `.../etex-middle-delimiters-2026-11-13/pdflatex.lfmt` (schema 33) | 11,326,570 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pinned memoir source `.../ctan-memoir-trims/trims-example.tex` | 586 | `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df` |
| Part A base fixture `fixtures/case-a-base.tex` | 808 | `e8151516d78f2b08e8187012d39066fc8a4025dd92982314be2ce2df876632be` |
| Part A edit `fixtures/case-a-edit-second-label.tex` | 912 | `9712f8a2b7b365aa141c3f6aef27ed425526e1f7f743f2864bf7f139966ff83c` |
| Part B marked diagnostic copy `fixtures/case-b-trims-marked.tex` | 738 | `0880d5ba28b6e7aeb7cd6b9fe208400bd5a3497c6447263eb59e147c0ad0a4c3` |
| diagnostic patch `diagnostic.patch` (unapplied) | -- | `9a65a94e71215fcd49cb1962a4b20a8e450adb7ec047239efe8e269750f59ae9` |
| patched test binary `/var/tmp/horiz-state-target/debug/deps/lrs_vm-a7deaa6d1f4f3644` | 83,509,000 | `8779c2a86abf8a487b085fa62a2310f4a1d48d00a6f37a61f8e604ff2bdfd98f` |

The Part A helper is the unchanged V8 test driver:
`--exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture
--test-threads=1`, `LRS_LOADED_ROLE`, `LRS_LOADED_SOURCE`,
`LRS_LOADED_FORMAT`, optional `LRS_LOADED_CAPSULE`,
`SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`,
`LANG=C`.  No build and no source edit for Part A.

## Part A: one real aux-changing unread-suffix edit

The generated fixture keeps the reviewed geometry/amsmath/graphicx shape,
the genuine `\section{Opening}\label{sec:first}`/`\ref{sec:first}`, saved
macro/register, once-marker, `\everyjob`, active-character boundary marker
and the blank line that actually ends the first paragraph.  A fresh scratch
was used:

1. Native pass 1 created a genuine 171 B auxiliary with
   `\newlabel{sec:first}` (`c6f2955d…`).
2. Original pass 2 and capture pass 2 started from the **same copy2** pass-1
   auxiliary (mtime preserved) in separate directories, with the same
   canonical source path and log environment.
3. Capture accepted the natural returned-main / positive-vertical /
   pre-first-shipout boundary and exited the OS process once.  The boundary
   was `mode=1`, `nest=0`, `total_pages=0`, `page_contents=2`,
   `page_total=5,737,873`, `input_levels=2`, `input_line=20` (the marker),
   `clang=0`, `save_depth=0`, `group_level=1`.  22 historical FileData records were retained (one active file);
   the first paragraph's material was already in the page builder.  The
   capsule is 8,779,966 B `1eb44a86…`; the captured log prefix is 7,430 B
   `83b252ac…`; the captured new aux output prefix is 8 B `\relax\n`,
   `3345a075…`.
4. The source was then really edited on disk: the unread suffix adds
   `\label{sec:second}` and a real `\ref{sec:first}` reference in the second
   paragraph.  No prefix byte, marker line or first paragraph changed.  The
   edit's complete aux is 216 B and contains `\newlabel{sec:second}`; the
   original pass-2 aux is still 171 B without it.
5. Before resume, the caller (outside the engine) restored the captured NEW
   log/aux output prefixes byte-exactly and removed only known attempt
   outputs.  No source copy, pass-1 auxiliary or original-aux baseline was
   present in the resume directory.  Resume used the same capsule in a
   separate fresh OS process (`resume-aux-loaded-fresh`); its auxiliary input
   baseline came only from the capsule.  The capsule hash was constant before
   and after.
6. A clean edited pass 2 started from the same pass-1 auxiliary copy and the
   same edited source bytes in a separate directory.

| run | log bytes / SHA-256 | PDF bytes / SHA-256 | aux bytes / SHA-256 |
|---|---|---|---|
| native pass 1 | 8,169 / `03011102…` | 82,004 / `b2e8ab1d…` | 171 / `c6f2955d…` |
| original pass 2 | 8,042 / `28d3577c…` | 72,353 / `d71fdfd8…` | 171 / `c6f2955d…` |
| clean edited pass 2 | 8,124 / `9b328525…` | 72,564 / `951625e2…` | 216 / `94b5ca5f…` |
| fresh edit resume | 8,124 / `9b328525…` | 72,564 / `951625e2…` | 216 / `94b5ca5f…` |

For the single edit, the complete resumed log/PDF/aux are byte-equal to the
clean edited pass 2, and every `.aux` filename is equal
(`article.aux`).  The edited aux differs from original pass 2 and contains
the new `\newlabel{sec:second}` record.  The resumed log contains
`PREFIX-MARKER-ONCE` exactly once, `REPLAYED-EVERYJOB` zero times, one
startup banner, `REF-BEFORE: FOUND` once, and
`AFTER-CHECKPOINT: PREFIX-MACRO/42/1`, so the saved resolved reference,
macro, register and page state were used without prefix replay.  This is a
native clean-edited comparison, not a new pdfTeX parity proof or a
performance/amortization claim.

**Honest first-attempt refusal.**  The first generated edit made the suffix
`\ref` point at the brand-new `sec:second` label.  On pass 2 that label is
undefined, LaTeX's fallback prints bold `??`, and `cmbx10` is loaded *after*
the checkpoint.  The V8 resume correctly refused:

```
RESUME-LOADED-AUX-FRESH-REJECT: ContinuationLookup { format: "continuation",
name: "article", detail: "unrecorded continuation lookup for tfm `cmbx10.tfm`" }
```

The exact refusal is preserved in
[`raw/case-a/self-reference-refusal.txt`](raw/case-a/self-reference-refusal.txt).
No guard or dependency ledger was widened; the final edit references the
already-defined `sec:first` and still adds the new label.  In this fixture, that brand-new-label reference requires an undeclared font,
so that particular edit remains outside the captured dependency contract.
This is not a general prohibition on new labels or references.

## Part B: measured pending-horizontal-paragraph State spike

The pinned official memoir example was copied only; the marked diagnostic
copy adds one `\typeout` and the active-character marker after the FIRST
`\blindtext`, before its first `\newpage`.  No text was shortened, no
paragraph break was added and no package was removed to force the current
V8.  Ordinary marked native pass 2 produced the same 29,876 B PDF
`e0c33e3e…` and 245 B aux `80901671…` as the unmarked copy; the aux matches
the prior verified reference.  Their logs differ only by the labelled
diagnostic line and shifted line numbers, as before.

At the marker the measured live boundary is:

```
mode=102 nest=1 cur_list_mode=102 cur_head=true cur_tail=true
cur_head_id=Some(NodeId(2)) cur_tail_id=Some(NodeId(669))
prev_graf=8585216 (high16=131, low16 language=0)
prev_depth=-65536000 space_factor=3000 clang=0 delim=None mode_line=18
incompleat_noad=None math_target=None
nest0_mode=Some(1) nest0_head=None nest0_tail=None
nest0_prev_graf=Some(0) nest0_prev_depth=Some(0) nest0_space_factor=Some(1000)
page_contents=0 page_head=true page_tail=Some(NodeId(5)) page_total=589824
total_pages=0 output_active=false
input_levels=2 frames=[Terminal:idx0:1-64[0]@0, File(0):idx1:65-66[0]@20]
input_line=20 input_token_len=0 backed_up=false files=31 in_open=1
cond=0 save=0 group=1 param=0 pstack=0 nodes=669 fonts=43
page_ins=0 marks=0 hold=(None,None) insert_stack=0 box_specs=0
```

So the paragraph is still an open horizontal list in `cur_list`, preceded by
one saved VMODE level with an empty contribution list, and the page builder
holds only an empty/topskip page: `page_contents=0`, `page_total=589824`,
`total_pages=0`.  There is no positive vertical list contribution, no
shipped page and no PDF document.  The earlier "a page already shipped"
idea remains disproved.

### Roundtrip result

A `#[cfg(test)]`-only hook at the real `main_control` token boundary took the
live `State`, ran `FormatState::capture` -> bincode -> restore **without
`load_format`'s scrub**, installed it back into the same `Vm`/`Host`/runtime
and continued the same job.  Two modes were run from fresh invocations:

| mode | FormatState bytes | skipped live | skipped restored | scalar diffs | log/PDF/aux vs uninterrupted |
|---|---:|---|---|---|---|
| unaugmented | 10,114,113 | `cur_clang=0 cur_delim=None nest0_clang=0 nest0_delim=None` | same | none | **all equal** |
| augmented explicit restore | 10,114,107 | same | same | none | **all equal** |

The unaugmented roundtrip already reproduces the complete uninterrupted
native log, PDF and `trims-example.aux` byte-for-byte.  The augmented run
puts back the two `#[serde(skip)]` fields explicitly and is equally exact,
but it changes nothing here because both were at their serde defaults.  No
first-wrong-field RED was observed; the scalar comparison reported no
differences.  The six-byte capsule-size difference between the two
invocations is consistent with the different absolute source-root path
lengths embedded in the input/file records, not with different restored
scalar state; both runs report no scalar diff and identical outputs.  The
full logs/PDFs/aux and `probe.txt` for both modes are in
`raw/case-b/{unaugmented,augmented}/`; the unchanged baseline copies are
kept independently.

### Audit: what actually roundtrips, and what is skipped

`FormatState` represents every `State` field except the two deliberately
runtime-only PDF byte caches:

| item | actual boundary value | consequence |
|---|---|---|
| `State::pdf_image_data` (PNG/JPEG bytes) | empty | not serialized; fresh resume must reopen/validate if ever allowed |
| `State::pdf_imports` (`SourceCache`) | empty; no included PDFs | not serialized; fresh resume must reopen/validate |
| `SemanticNest::clang` (current + saved) | `0` and `0` | `#[serde(skip)]`; this boundary does not exercise nested language loss |
| `SemanticNest::delim_ptr` (current + saved) | `None`, `None` | `#[serde(skip)]`; open math-group state would be silently lost |
| `InputState::backed_up_token` | `false` | capture materialises a one-token list; not lost, but not exercised |
| `PdfWhatsit::Annot/StartLink/Dest.geometry` | 0 PDF whatsits | capture drops these geometry fields; a hyperref pending-paragraph boundary would need a reject or serialize rule |
| `State` scalar fields (mode, cursors, page, grouping, fonts, `last_*`, …) | as above | all equal after restore; `scalar_diffs=[]` |
| `Vm` font/PDF/color/graphics/marks/meta/regex stores | all pristine/empty; `pdf_doc` absent | untouched by the same-Vm roundtrip; a fresh VM needs deterministic rebuild or explicit pristine assertions |
| `Host` streams/log | one pre-existing aux output (stream 1, `created_new=false`, `created_out_files=1`), log open, no input | same-Vm untouched; fresh resume still needs V8-style aux input baseline, owned output prefix and log append |
| input/grouping | terminal+main, line 20, no backed-up token, 31 file records, save depth 0, group 1, cond 0 | all captured and restored; independent resume must hash/revalidate non-main files |

The important separation is: **the DTO/restore path is exact at this
boundary; the production V8 capture guard is what rejects it.**  Ordinary
`load_format` calls `scrub_loaded_state`, which clears input, `nest`,
`cur_list`, page and related runtime, but `restore_loaded_state` deliberately
bypasses that scrub for a checkpoint.  Its only skipped-field compensation is
`restored.cur_list.clang = boundary.clang` and
`restored.cur_list.delim_ptr = None`; saved nest levels would not be
compensated if they were non-default.

### Answer and smallest next profile

**Can the already-executed pending paragraph plus saved parent vertical
context survive the existing `FormatState` roundtrip?**  Yes at this measured
boundary: the same-Vm/same-Host/same-runtime roundtrip is byte-exact for log,
PDF and all aux, with no scalar difference.  This proves State ownership and
continuation, not fresh-process restart, edit reuse or Host/IO closure.

**What extra state would a separate narrow horizontal checkpoint require?**
For the first slice, only an explicit contract and side fields, not a new
runtime representation:

- carry per-level `clang` (current + every saved nest) and either serialize
  per-level `delim_ptr` or fail closed when any is `Some`;
- add explicit predicates/fields for `pdf_whatsit_geometry_present=false`,
  `pdf_image_data` empty, `pdf_imports` empty, and every `Vm` pristine store;
- keep the V8 aux input baseline, owned output prefix, log prefix, source
  prefix and non-main file hashes;
- keep the exact boundary shape above: HMODE paragraph open, one saved VMODE
  parent with empty head/tail, no positive page contribution, no shipout, no
  PDF document, no save/group/conditional/parameter/box/alignment, one aux
  output, identity xord/no TCX.

The smallest proposed profile is a private
`loaded-format-open-paragraph-pre-first-shipout` profile with exactly those
checks.  It is **not** approval for arbitrary horizontal mode.  Unsupported:
non-zero `clang`, non-`None` `delim_ptr`, open math groups, hyperref
annot/link/dest geometry, images/included PDFs, any shipout or non-pristine
PDF/font/color/graphics runtime, save/group/conditional/alignment/insertion
state, `\read`/pseudo/token-list/backed-up input, multiple aux files, and
after-shipout resumes.  Hyperref still needs a PDF document/object, a second
stream and receipt ownership; this spike does not fix it.

A future independent fresh-VM+Host proof must revalidate: source prefix and
all non-main `FileData` hashes; the exact boundary report and page/input/
group shape; pristine runtime or deterministic rebuild; format/engine
identity; aux input baseline and owned output prefix; log append and caller
prefix reset; no source/aux backup used by resume; no `\everyjob` replay;
prefix marker once; and complete log/PDF/all-aux equality with a clean native
pass from the same pass-1 aux.  None of that is claimed here.

## Verification and scope

- `git diff 72f1bca6 -- crates scripts bench Cargo.toml Cargo.lock vendor
  .cargo docs/trial/MANAGER-NOTES.md docs/trial/PLAN.md` is empty.  Only this
  docs/evidence directory is added; `diagnostic.patch` is stored as an
  artifact and is **not applied** to the committed tree.
- The Part A helper and format hashes were checked before and after; the
  pinned memoir source hash is unchanged.  Retained targets, caches, locks
  and prior raw evidence were not cleaned or overwritten.
- Part B used one own build target; the retained helper target and format
  were only read.  The test binary hash and patch hash are above.
- Current merged engine accounting is supplied, not rerun: 573 passed / 0
  failed / 58 ignored, schema 33, Python 71 pass / 1 skip, 106 verified full
  passes + two accepted limitations (14505, 08149), font-six deferral
  unchanged.  No full suite, 108, reference, timing or format campaign.
- This is not a support, performance, corpus-acceptance, general
  LaTeX/editor/API, arbitrary-horizontal-mode or after-shipout claim.

## Deliverables and commands

Part A (retained helper, no build):

```sh
cd "$(git rev-parse --show-toplevel)/docs/trial/memoir-horizontal-state-2026-11-14"
TMPDIR=/var/tmp python3 driver.py --part-a
```

Part B (unapplied test-only patch; one own target, no retained target write):

```sh
cd "$(git rev-parse --show-toplevel)"
git apply docs/trial/memoir-horizontal-state-2026-11-14/diagnostic.patch
export PATH=$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/horiz-state-target TMPDIR=/var/tmp \
  cargo test -p lrs-vm --lib --no-run -j1
BIN=/var/tmp/horiz-state-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
for m in 0 1; do
  SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
  TMPDIR=/var/tmp LRS_HORIZONTAL_AUGMENTED=$m \
  LRS_HORIZONTAL_ROOT=/var/tmp/horiz-state-evidence \
  "$BIN" --exact snapshot::pending_para_tests::native_pending_horizontal_paragraph_state_roundtrip \
    --nocapture --test-threads=1
done
git checkout -- crates/lrs-vm/src/dispatch.rs crates/lrs-vm/src/fonts.rs crates/lrs-vm/src/snapshot.rs
```

`commands.sh` wraps the same commands.  `sha256sum -c MANIFEST.sha256`
verifies the committed evidence directory; the manifest is additionally
verified against a fresh `git archive` of the pushed feature as the final
step outside the manifest itself.
