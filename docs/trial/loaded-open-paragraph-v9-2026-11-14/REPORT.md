# V9 private loaded-format open-paragraph checkpoint

Status: **original candidate HOLD for restored PDF-State validation**; see
`../v9-restored-pdf-state-repair-2026-11-14/REPORT.md`. This historical report
records the private narrow profile and continuation evidence on the measured
memoir boundary. It is not a public checkpoint API,
not a relaxation/widening of V2/V3/V6/V7/V8, not a general horizontal-mode or
memoir/LaTeX support claim, and not a PDF/filesystem transaction.  Existing
capsule families continue to refuse this shape; the ordinary `.lfmt`/CLI path
and schema 33 are unchanged.

- First actual UTC: **2026-11-14T18:30:04Z, Saturday, allowed**.  Final evidence
  UTC is in `results.json`.
- Prepared checkout `42c77632` on branch
  `t3/loaded-open-paragraph-checkpoint`; reviewed V8r2 source `6cf9b50e` /
  approved `803b913e` / tested `4eb58758` and research `ea6cbf01` are inherited.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.  Pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was accepted as
  verified enabled/bound to `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47` with next
  run `2026-11-16T00:55:00Z`; that is the hard stop.  Weekday paid windows
  remain forbidden.
- Budget 55--75 min, cap 90, setup 5--10 min.  One own `CARGO_INCREMENTAL=0`,
  `-j1`, `TMPDIR=/var/tmp` target: `/var/tmp/v9-para-target`.  No retained
  target/format/evidence tree was written or cleaned.  Disk was above the
  25 GiB floor at start.  No performance/release build, no 108/reference/format
  campaign.

## Exact identities

| item | bytes | SHA-256 |
|---|---:|---|
| code/test commit under test | -- | `9665a9152d9a390dc1ff9f53a441009d7e18ec23` |
| code diff `42c77632..9665a915` (crates) | 92,432 | `7cff60a0bbf6d5719d4c01644f2c604b24ef1d20d29e77ecb47ee602be03b3b3` |
| built test binary `/var/tmp/v9-para-target/debug/deps/lrs_vm-a7deaa6d1f4f3644` | 83,778,792 | `77676ac8e2ce21286a91ac26eac564f743a13a8f59e98282c3842151da809fac` |
| retained format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` (schema 33) | 11,326,570 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pinned memoir source (read-only) | 586 | `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df` |
| fixture `case-v9-unmarked.tex` (exact pinned copy) | 586 | `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df` |
| fixture `case-v9-marked.tex` | 832 | `b53d31bd0f9801d64e240bd37e25e9ab26f90a5fe6d57d98717f84e1982421ad` |
| fixture `case-v9-edited.tex` | 902 | `1bca7779a9a5f5774b2fd000a603e47366395c7101355a3c787214f2edae8fe2` |
| primary capsule (same directory path as fresh run) | 10,151,342 | `b2d8f34dbfadd1c49ee8617ef9d010b76b98c06af53d83112f7fa2ed36045139` |
| generated pass-1 auxiliary | 245 | `80901671ae61663890ba721f30c98d8fecbc804d5d1e175093f93e32fcd6dc28` |
| captured NEW output prefix | 142 | `98750f35c62014a698b51e32955d97a0581fc99e956b49836c0c5a6e0fd6a004` |
| captured log prefix | 15,629 | `c4d9a87edd6c2f4a73c945e34ca9d94f960c91ef27d1fcf5ca5bc89d12bfbdb9` |

The primary capsule hash depends on the absolute evidence-directory path encoded
in input/file records. The table identifies the actual retained primary run.  The full capsule bytes are required at runtime for resume; they need not be
committed to Git as evidence. The retained primary capsule is
`/var/tmp/v9-para-evidence-primary/loaded-para-open-paragraph/pass2-capture/loaded-para.cap`.
Its hash above agrees with `raw/primary/RESULTS.txt` and `capsule.sha256`.

## Boundary and profile contract

`crates/lrs-vm/src/checkpoint/loaded_para.rs` adds a distinct V9 family:
`LRSCKPT9`, profile `loaded-format-open-paragraph-pre-first-shipout` v1, engine
identity `.../checkpoint-v9-loaded-format-open-paragraph-r1`.

Capture accepts exactly:

- positive horizontal current list (`mode=102`) with non-empty head/tail;
- one saved positive-vertical parent (`nest=1`), empty head/tail;
- no current or saved `clang`/`delim_ptr`, no incompleat noad or math target;
- one terminal + one main-file input frame, no token list/backed-up token;
- no parameter/pstack/box/alignment/group/conditional/scanner state;
- no output routine/inserts/marks/page insertions, no shipped page;
- empty page builder (`page_contents=0`, initialized page head, no material
  contribution; `page_total` is either zero or the live `\topskip`, never a
  hardcoded amount), `total_pages=0`;
- no PDF whatsit node anywhere in the live arena (Annot/StartLink/Dest geometry
  is not serialized by the schema-33 payload);
- pristine PDF object/image/import/font-code/expansion/VF/color/graphics/regex/
  marks/meta/scalar runtime;
- one non-created-new main auxiliary with a genuine read-before-open V8 input
  baseline; identity xord/no TCX; V7 raw-prefix edit contract and V8 receipt
  phase validation, dependencies, environment, log and owned output prefix.

The capsule carries its own `OpenParagraphBoundaryReport`, including one
per-level context record (mode, `clang`, `delim_ptr` presence, head/tail
presence, `prev_graf`, `space_factor`, `prev_depth`) for the current list and
every saved level, plus a digest of the complete open-paragraph node graph.
Restore associates the context with the same restored level count, rechecks
the graph and every boundary field, and only then publishes VM/Host state.
`clang`/`delim_ptr` are not represented by the DTO; this first slice
deliberately fails closed on non-zero/`Some` values rather than pretending the
DTO proves support.  Common V8/V7 helpers gained `pub(super)` visibility, and loaded-format
identity validation was extracted into a shared helper. The prior checks and
ordering are preserved; the old callers are not byte-for-byte identical.

## Primary actual proof

The pinned official memoir source was copied without editing to
`fixtures/case-v9-unmarked.tex` (hash above).  The diagnostic copy adds only a
post-`\blindtext` `\typeout`, a once prefix marker, a neutral font preload, an
appended `\everyjob` replay probe, and the active-character marker before the first `\newpage`.  No paragraph/blank
line was added or removed, no text shortened, no package changed.

The **neutral font preload** `\font\vninecmtt=cmtt8\relax` is required by the
closed continuation contract: memoir's later `\quarkmarks` selects
`\ttfamily` at 8pt.  Without the preload the fresh resume correctly refuses
`unrecorded continuation lookup for tfm 'cmtt8.tfm'` (then `nullfont.tfm`).
Loading that font before the checkpoint changes no typeset material; the marked
and unmarked PDF/aux are verified byte-equal.  The preload is **not** a
widening of the declared dependency set at resume time, and it is disclosed
here rather than hidden by adding a post-capture font exemption.

Measured live boundary at the marker:

```
mode=102 nest_levels=1 paragraph_nodes=666
page_contents=0 page_head=true page_total=589824 total_pages=0
input_levels=2 file_records=31 active_file=0 input_line=23
cond_depth=0 save_depth=0 group_level=1
current clang=0 delim=None; saved[0] mode=1 clang=0 delim=None empty
```

Native pass 1 produced the genuine 245 B auxiliary.  Clean marked pass 2 and
the unmarked control matched PDF/aux.  Capture pass 2 read the same pass-1
auxiliary, recorded the read-time baseline and the NEW output prefix, then
exited the OS process at the marker with no PDF.  A fresh tracked `Vm`/`Host`
that had never loaded a format prepared the exact full-file format identity and
resumed from the capsule plus the current source.  It reproduced the clean
original pass 2 completely:

| run | log bytes / SHA-256 | PDF bytes / SHA-256 | aux bytes / SHA-256 |
|---|---|---|---|
| original clean pass 2 | 17,651 / `d866a3a7…` | 29,876 / `8bdc817a…` | 245 / `80901671…` |
| fresh V9 resume | 17,651 / `d866a3a7…` | 29,876 / `8bdc817a…` | 245 / `80901671…` |
| clean edited pass 2 | 17,655 / `8d5f61bb…` | 30,428 / `afb9aa4a…` | 245 / `3685dfd0…` |
| fresh edited resume | 17,655 / `8d5f61bb…` | 30,428 / `afb9aa4a…` | 245 / `3685dfd0…` |

The single unread-suffix edit appends plain current-font text after the marker
line and before the implicit `\par` in `\newpage`:

```
 This appended sentence is typeset in the still-open first paragraph.
```

Every consumed/buffered byte is unchanged (`prefix.len=655`, `next_line=23`,
`line_count=38`, prefix SHA-256 `744b182f…`).  The clean edited pass starts from
the **same** 245 B pass-1 auxiliary.  The edit resume starts in a separate
capture directory from the captured 142 B NEW output prefix, not from the pass-1
input; no source or aux backup exists in the resume directory.  The edited PDF
and aux differ from the original; the complete edited log/PDF/aux are exactly
the clean edited pass 2.  `PENDING-PREFIX-ONCE` occurs once, the startup banner
once, and the appended `PENDING-REPLAYED-EVERYJOB` probe occurs zero times, so the
saved `\everyjob` token list was not replayed by resume.  The pending paragraph was actually used: appending text after the
captured line changes only the resumed paragraph/page output and still matches
the clean edited rebuild byte-for-byte.

Same-VM injected aux append failure left format preparation, handlers, buffer,
meanings, receipts, host streams and captured log/aux unchanged with no PDF,
then the identical capsule retried successfully.  A late unrecorded
`late-unknown-lookup.tex` lookup rolled back to the captured NEW log/aux prefix,
removed only attempt outputs, and left an unrelated file unchanged.

All compared logs/PDFs/aux are preserved under `raw/primary/`; no first sample
was overwritten.

## Controls and regressions

`loaded_para_negatives_are_fail_closed` runs 16 fresh refusals:

- live vertical mode is refused by V9; unchanged V8 still refuses the
  positive-horizontal boundary (`not positive vertical`);
- non-zero current/saved `clang`, live current/saved `delim_ptr`, wrong saved
  level count, non-empty parent head, missing paragraph head, changed graph
  digest, changed page contents/total pages, changed aux input bytes, missing
  receipt phase, wrong format SHA and changed raw prefix all reach typed
  intentional errors before log/aux/PDF effects;
- capture/restore corruptions are re-encoded with valid frame digests, so the
  semantic checks—not accidental decode failure—do the refusing.

The unchanged V8 first-positive/aux-changing control independently reran and
still matches its clean edited rebuild with V7 still refusing the second-pass
shape (`raw/checks/v8-control.log`).  Full native suite:
**573 passed / 0 failed / 60 ignored** (baseline 573/0/58; the two new tests are
intentionally ignored and require the retained format).  This was one actual
`cargo test -j1 -p lrs-vm -p lrs-kpse`; it is not a new corpus, reference,
performance or format-build campaign.  Schema 33 and the 11,326,570 B format
are unchanged.

## Limits

- Supported: exactly the private article/memoir-shaped, one-main-auxiliary,
  pre-first-shipout, one-empty-vertical-parent, open-paragraph boundary above,
  with identity xord, closed dependencies and pristine PDF runtime.
- Not supported: non-zero per-level `clang`, any `delim_ptr`, open math,
  groups/conditionals/alignment/inserts/marks, token-list/backup input, images
  or included PDFs, PDF whatsits, any shipout/PDF document, multiple streams,
  after-shipout resumes, or a general memoir/arbitrary-horizontal-mode claim.
- The diagnostic preload is a measured dependency declaration, not proof that
  arbitrary future fonts are discovered; unknown future lookups still refuse.
- This is one narrow boundary contract, not a general PDF/filesystem
  transaction.  Corpus accounting remains 106 verified full passes + two
  accepted limitations; the font-six deferral is unchanged.  No self-GO and no
  review was launched; one coherent Sol HIGH review is still required after
  the actual delta.

## Commands

```sh
# build (one own target, no retained target write)
export PATH=$HOME/.cargo/bin:$PATH
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/v9-para-target TMPDIR=/var/tmp \
  cargo test -p lrs-vm --lib --no-run -j1

# focused primary + negatives (retained genuine format)
SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
TMPDIR=/var/tmp \
LRS_CHECKPOINT_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v9-para-evidence-primary \
/var/tmp/v9-para-target/debug/deps/lrs_vm-a7deaa6d1f4f3644 \
  --exact checkpoint::tests::loaded_para_open_paragraph_second_pass_edit \
  --ignored --nocapture --test-threads=1
# ... same binary, checkpoint::tests::loaded_para_negatives_are_fail_closed

# full native suite actually run
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/v9-para-target TMPDIR=/var/tmp \
SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
  cargo test -j1 -p lrs-vm -p lrs-kpse
```

`sha256sum -c MANIFEST.sha256` verifies the committed evidence directory; the
manifest is self-excluding and is additionally verified against a fresh
`git archive` of the pushed feature as the final step outside the manifest.

## Review qualification (2026-11-14)

Independent review of exact `fc2b56bb` is HOLD for accepting nonempty PDF object
State from a correctly reframed capsule. The subsequent repair retains these
original outputs rather than treating them as evidence for the repaired source.
The original primary test captured its edited input after the edit had already
been written, so that committed sample alone proves continuation on edited input.
The reviewer independently captured the original source, then edited its unread
suffix and resumed the identical capsule successfully. The repair corrects the
permanent test ordering and records fresh proof separately. Historical fixture
sizes/capsule metadata above were corrected to the actual retained artifacts;
all historical raw files are unchanged.
