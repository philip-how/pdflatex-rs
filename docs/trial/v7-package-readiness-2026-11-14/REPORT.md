# V7 package-stack and second-pass readiness: diagnostic report

Status: **research/diagnostic only.**  No production profile, guard, schema,
format, API, editor or corpus acceptance change is proposed or committed.  The
only source delta was a temporary `#[cfg(test)]` observation hook; the final
tree restores `crates/`, `scripts/`, `bench/`, `Cargo*` and `vendor/` to the
prepared manager base.  The committed evidence is this report, the
predeclared matrix, fixtures, raw refusal/result files, the diagnostic patch
and a self-excluding manifest.

- First actual UTC: **2026-11-14T15:33:40Z**; final write **2026-11-14T16:10Z** (Saturday, allowed).
- Prepared manager base: `ba82c1cee5c80149c4ee422ebe85e0855f0dd762`
  (`ba82c1c`), containing reviewed restart optimization `bc72d81`, approved
  repair `dbb9212`, tested source `d2ad7e9`.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.
- Hard stop supplied by the manager: pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`,
  bound to manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next
  `2026-11-16T00:55:00Z`.  It was not independently polled here; it applies.
- Current merged native suite is `573 passed / 0 failed / 53 ignored`; it was
  **not** rerun.  No full 108, reference, performance or format build was run.

Retained artifacts, unchanged:

| artifact | bytes | SHA-256 |
|---|---:|---|
| genuine format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| exact-source CLI `/var/tmp/v7-f1-manager-target/debug/lrs-vm` | 64,687,648 | `7503fe99c6073dba7af99e5e2971ae69f6c0449ce458c2a27a6a30febc27ef8e` |
| exact-source test helper `/var/tmp/v7-f1-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644` | 81,906,336 | `894f8b1b0b689cd6a94a2284f08f5b3772a9319c309a25f7961e53f3cd34e3dc` |

## Matrix and native controls

The matrix is fixed in `PREDECLARED-MATRIX.md`.  All five fixtures were
confirmed to compile natively under the retained format before any checkpoint
conclusion.  Rows 1--4 are one pass; row 5 is a genuine normal two-pass
schedule using its own pass-1 native `.aux`.

| row | fixture | native exit/passes | log | PDF | aux |
|---|---|---|---|---|---|
| 1 | plain `article` | 0 / 1 | `48ab99bb…` 2,584 B | `c6648540…` 28,647 B | `b330e811…` 66 B |
| 2 | + geometry/amsmath/graphicx | 0 / 1 | `b9f9263e…` 7,832 B | `b1acda14…` 63,093 B | `fbabe80c…` 32 B |
| 3 | + hyperref | 0 / 1 | `3979d21f…` 8,887 B | `10f0c1af…` 47,096 B | `ccea0398…` 329 B |
| 4 | + microtype + hyperref | 0 / 1 | `53f644e4…` 10,999 B | `ffa407ac…` 38,677 B | `650da456…` 205 B |
| 5 | plain second pass | 0 / 2 | `92fb9539…` 2,371 B | `42d4c171…` 27,766 B | `b330e811…` 66 B |

Row 5 pass 1 produced the 66-byte aux
`b330e8117a80d4435e85d4984025467625fad3457603a9c930e771fadf73b184`:
`\relax `, `\newlabel{sec:first}{{}{1}{}{}{}}`, and
`\gdef \@abspage@last{1}`.  Pass 2 had zero undefined-reference warnings.  Full
per-file hashes and sizes are in `results.json`.

The marker copy adds two lines and no typeset material.  Removing the marker
block gives the same PDF and aux bytes for every row; row 2 also gives the same
log bytes.  Rows 1, 3 and 4 logs differ only in the undefined-reference line
number (10→8, 9→7, 9→7) because the marker adds two source lines.  Thus the
marker does not flush or change the paragraph/page output.  The natural
boundary measurements below use the unmodified first paragraph; the marker is
a separate diagnostic copy used for the V7 capture entry.

## Natural boundary actually reached

At a natural top-of-`main_control` boundary after the first real paragraph was
contributed and before `total_pages` left zero, every row had the same stable
shape:

- `mode=1` (positive outer vertical), `nest=0`, `cur_list` empty
  (`head=None tail=None delim_ptr=None`);
- input stack exactly 2 (terminal + main file), `in_open=1`, no live token
  list or backed-up token;
- `cond_depth=0`, `save_depth=0`, `group_level=1`,
  `cur_group=0`, `cur_boundary=0`, parameter/`pstack`/alignment/box/scanner
  state empty, `align_state=1000000`, `scanner_status=0`;
- `page_contents=2`, page head present, `total_pages=0`.

Measured State/Host/runtime values:

| row | files | first unread line | page_total | open output ids | PDF doc/objects | font runtime |
|---|---:|---:|---:|---|---|---|
| 1 | 4 | 8 | 1,441,792 | `[1]` aux | none / 0 | pristine |
| 2 | 21 | 12 | 4,302,454 | `[1]` aux | none / 0 | pristine |
| 3 | 29 | 7 | 2,877,211 | `[1,3]` aux,out | **Some / 4, active stream 1** | pristine |
| 4 | 33 | 7 | 2,822,224 | `[1,3]` aux,out | **Some / 3, active stream 1** | **codes 2/46/6; expand 46/6** |
| 5 | 5 | 8 | 1,441,792 | `[1]` aux, pre-existing | none / 0 | pristine |

The exact per-row natural report (including cursor, buffer hash, fonts,
metadata/marks and raw observations) is in `natural/row*-summary.txt`.  The
State boundary is reached in every row.  In particular, row 5's state
validation accepts; its refusal is later, in capture-time ownership.

`loaded::validate_loaded_capture` was invoked without effects at each natural
boundary:

- rows 1, 2 and 5: accepted;
- row 3: rejected with the six reasons below;
- row 4: rejected with the eight reasons below.

## Row results and all current refusals

### Row 1 — plain first pass (existing reviewed control)

Capture accepted: 8,107,595-byte capsule,
`1e8531fdb81c1e6818db233f5ca0e48da8d33993def1bd09d6d6b16ceffdf447`.
No refusal.  This is the existing reviewed positive, not new evidence for any
other shape.

### Row 2 — geometry + amsmath + graphicx (supported fixture)

Capture accepted: 8,770,703-byte capsule,
`5786ed9c4bc5baa4419f408cbd06c9ab5c0aa75e8a02843f174606b8ad126e09`.
State/Host/runtime are the clean values shown above; all 21 file records were
retained and all dependency/raw-receipt checks passed.

Because capture succeeded, one genuine fresh-process suffix edit was run.  The
edit changed only unread lines after the marker (changed text plus one inserted
line).  The fresh tracked process loaded the exact format ordinarily, restored
the capsule, replaced only the unread translated main lines and finished.

| artifact | resumed | clean edited pass | equal |
|---|---|---|---|
| log | `3f0519ac…` 7,954 B | `3f0519ac…` 7,954 B | yes |
| PDF | `94bae6f7…` 63,672 B | `94bae6f7…` 63,672 B | yes |
| aux | `fbabe80c…` 32 B | `fbabe80c…` 32 B | yes |

The captured log (7,377 B) and 8-byte aux prefix are exact prefixes of the
final files.  The final log contains the startup banner once; the prefix was
not replayed.  Only these three output files exist.  This is a real package
fixture result, **not** a broad geometry/amsmath/graphicx support claim.

### Row 3 — hyperref

`validate_loaded_capture` and `capture_loaded_edit` both reject.  All measured
reasons:

```
raw-file: pre-capture pdffilesize observation for "article.out" no longer
  matches the current file (path, bytes or metadata changed); the retained
  result cannot be bound to this disk state
raw-file: pre-capture pdfmdfivesum file observation for "article.out" no
  longer matches the current file (path, bytes or metadata changed); the
  retained result cannot be bound to this disk state
page: PDF document runtime already exists
pdf: PDF object runtime is not empty
pdf: PDF color/graphics/regex/mark/metadata runtime is not at its initial value
pdf: a PDF runtime scalar is not at its initial value
```

Measured stores: `vm.pdf_doc=Some`; object slots 4 with `active_stream=1`,
`dest_names=0`, completed streams 0, write log 0; `pdf_last_link=4`;
`pdf_image_config=Some`; metadata has `/Catalog` and open-action tokens set;
font caches/codes/expansion and marks are pristine.  Two Host outputs are open:
id 1 `article.aux` and id 3 `article.out`, both created-new, both durable
length 0 at the boundary because their `BufWriter`s have not flushed.  Raw
observations 34/35 recorded `article.out` as **Missing** before hyperref
created it; the current file exists, so the external raw receipt refuses.

Classification: genuinely uncaptured PDF runtime + a second Host output
stream + a dependency/provenance observation for `.out`.  The PDF-object part
is **not** conservatively captured State: `FormatState` does contain
`pdf_objects`, but `ObjectStore::capture_table` at `pdf/object.rs:404` copies
only persistent slots/counters, dropping bodies, `used`, `scheduled`, active
object stream and write log; `pdf_doc`, `pdf_meta`, `pdf_last_link` and
`pdf_image_config` are `Vm` fields (`lib.rs:611,650,654,686`) absent from the
DTO entirely.  Serde compiling for `pdf_objects` does not make the runtime
safe to widen.

The next capture gate, not reached because validation refuses first, would be
`capture_aux` refusing two open streams (`loaded.rs:1153`, stream-count check
at 1415).  This is code-path inferred, not measured.

### Row 4 — microtype + hyperref

Same six reasons as row 3 plus:

```
font: font code bindings are live
font: font expansion runtime state is live
```

Measured extras: object slots 3 with `active_stream=1`; `font_codes` has 2
tables, 46 bindings and 6 bound fonts; `font_expand` has 46 entries, 6 live;
`pdf_regex` is not pristine; `pdf_font_cache` is still pristine.  The live
font state is microtype's C-array-style `FontCodeStore`/`FontExpandStore`, not
the PDF face cache.  This is a second independent font-runtime gap in addition
to row 3's PDF and output gaps.

Classification: genuinely uncaptured PDF runtime, second Host output,
font-code/expansion runtime and `.out` receipt ownership.  No single small
slice unlocks this row; the font store alone would still leave every PDF and
`.out` refusal.

### Row 5 — genuine second pass (state boundary accepted, capture refused)

The natural boundary is accepted by `validate_loaded_capture`: 5 file records,
first unread line 8, page box present, `total_pages=0`.  This is the important
negative control against treating row 5 as a boundary-guard problem.

Measured ownership at that boundary:

- file record 4 is `./article.aux`, `next=3`, 3 translated lines,
  `lines_sha256=1b69f1ee1068bf152ac9fb91c6c4dc28a190ade9236839695652c8bc2f63f03b`
  (the pass-1 66-byte aux);
- disk `article.aux` is now **0 bytes**;
- Host output id 1 is `article.aux`, `created_new=false`;
- the pre-capture `pdffilesize article.aux` observation was **Present** with
  `result_len=2` (the pass-1 size `66`) and
  `result_sha=3ada92f28b4ceda38562ebf047c6ff05400d4c572352a1142eedfef67d21e662`.
  `validate_loaded_capture` accepts it without comparing the result bytes;
  the only role that can do that here is `OwnedAux`.  That classification is
  **inferred from the measured accept**, because an `External` observation
  with the same Present target but the current zero-byte file's size result
  would have refused.

`capture_loaded_edit` refuses exactly:

```
checkpoint source mismatch: file history record 4
  "<output>/article.aux" no longer translates to the lines actually read
```

`capture_file_history` (`loaded.rs:1106`) re-reads the current disk file and
compares it with the retained `FileData` lines.  The output `\openout` already
truncated that path to 0 bytes, so the comparison fails.  **The refusal does
not prevent the earlier TeX truncation**; it is after it.  This is the existing
post-`\openout` truncation limitation, not a new transaction guarantee.

A second, not-reached gate is `capture_aux`'s created-new rule
(`loaded.rs:1474`, “auxiliary … already existed before \openout; pre-existing
collision refused”).  Normal pass 2 always has a pre-existing aux, so the
current one-output ownership model cannot represent it even if the file-history
check were relaxed.  This second gate is code-path inferred; the measured
refusal is the file-history one.

Classification: one main-aux **input/effect ownership** gap.  The serialized
State boundary is already adequate.  The missing facts are:

1. the exact aux input baseline actually read on pass 2 (the retained
   `FileData` lines exist, but are not bound to an input receipt before the
   same path is truncated);
2. the distinction between that baseline input and the newly owned output
   prefix;
3. a raw-receipt/aux exemption strong enough to say “this is the same aux
   baseline”, instead of only “the spelling still resolves to the aux path”.

## Measured versus inferred

Measured in separate processes with the retained artifacts: all five native
fixtures; all natural boundary state/Host/runtime values; row 1/2 accepts; row
3/4 six/eight refusal reasons; row 5 State accept followed by the file-history
refusal; row 2's fresh edited resume and byte-equal clean comparison; the
0-byte aux and `created_new=false` at row 5.

Inferred from the actual next source gate, not observed because an earlier
refusal stops it: row 3/4 `capture_aux` two-open-streams refusal; row 5
pre-existing-aux refusal.  These are labelled `inferred` in `results.json` and
are not counted as measured refusals.

## Smallest useful next slice

**Recommended: a private V8 “main-aux input baseline” loaded-format profile
for a genuine normal second pass.**  This is the only row whose State boundary
is already accepted and whose refusal is one concrete ownership contract.  It
does not require a general PDF transaction, a full snapshot/allocation
rewrite, or a broad editor design.

Minimal contract:

1. At capture, identify the `FileData` record whose canonical path is the
   live main-aux output path.  Bind an `AuxInputIdentity` (path, translated
   line count/digest, and the exact input bytes or a read-time input receipt)
   **before** treating the same path as the owned output.  Do not re-read the
   truncated disk file as proof of the input.
2. In `capture_aux`, allow `created_new=false` only for that exact canonical
   main aux, and only when the input baseline is bound.  Keep the other
   checks: exactly one open output, `id == @mainaux`, canonical
   `$cwd/<job>.aux`, `position == durable_prefix_len`, no buffered tail.
3. On resume, validate the aux input baseline and the captured output prefix
   before State restore.  Validate the current aux output by append position
   and prefix, not by requiring current disk bytes to equal the old input
   bytes.  Do not reopen with truncation.
4. Keep the raw-receipt contract precise: an owned-aux exemption must be
   tied to the captured input baseline and output identity, not merely to a
   path that still resolves.  Reject changed pass-1 aux bytes, length or
   digest.
5. Use a new private frame/profile if the capsule grows; leave schema 33,
   the ordinary format, V2/V3/V6/V7 and all current guards unchanged.

Source seams to touch (or deliberately reuse):

- `capture_file_history` (`checkpoint/loaded.rs:1106`) — replace the
  unconditional current-disk equality for the one main-aux record;
- `capture_aux` (`checkpoint/loaded.rs:1153`; created-new rule at 1474) —
  represent pre-existing main aux without weakening the single-stream rules;
- `validate_raw_file_receipts` (`checkpoint/loaded.rs:822`) and
  `check_owned_aux_receipts_agree` (`checkpoint/loaded.rs:783`) — bind input
  baseline, not only path;
- `validate_non_main_history` / `validate_restored_edit_history`
  (`checkpoint/loaded_edit.rs:535`, `:592`) — same-path aux is input history,
  not a current dependency file;
- `resume_loaded_edit_body` (`checkpoint/loaded_edit.rs:711`) — pre-effect
  validation/order and original aux-prefix rollback.

Required fresh-process proof:

1. Native pass 1 creates the real `.aux`.
2. Capture pass 2 at the natural pre-first-shipout boundary; OS exit.
3. Change only the unread main suffix; remove any original-source backup.
4. Fresh tracked `Vm` loads the exact format ordinarily and resumes from
   capsule + current source, using the same pass-1 aux schedule.
5. Final log/PDF/all aux bytes must equal a clean edited pass 2 built with the
   same pass-1 aux; the original aux prefix is restored on late refusal; no
   startup banner or prefix replay.

Negative controls: changed pass-1 aux bytes/length/digest; aux
missing-to-present/present-to-missing; aux path alias/retarget; second open
output or second created output; changed output prefix/position; changed
suffix/non-main package/environment/format/raw receipt; late unknown lookup
with rollback preserving the original aux prefix.

Why not the other rows: row 3 needs at least PDF document/object runtime,
metadata/link/scalar state, the `.out` Host stream and `.out` receipt
ownership; row 4 adds font-code and font-expansion runtime and a dirty regex
store.  Those are several independent missing stores, not one small slice.
Row 2 already works for its exact fixture and remains the control.  No
allocator/snapshot rewrite is justified by this evidence.

## Limits

- Fixtures only; not new corpus documents and not a broad package support claim.
- One article, one auxiliary, pre-first-shipout, closed resources.  No
  after-shipout, general LaTeX, package matrix, editor/API or PDF transaction.
- Row 2's positive result is one fixture with geometry/amsmath/graphicx; it
  says nothing about other package combinations.
- Row 5 remains unsupported; its State validation passing is not support.
- No timing campaign, speed claim, full suite, full 108, reference or format
  rebuild.
- Corpus accounting remains **106 verified full passes + two accepted
  limitations**; font-six deferral unchanged.
- The diagnostic hook is `#[cfg(test)]` only and is not committed as
  production code.  The patch is evidence for reproduction, not a merge
  candidate.
