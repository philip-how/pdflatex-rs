# Private pre-first-shipout PDF-shell checkpoint (V10)

Status: **crate-private prototype implementation and evidence only.**  No
source merge, public API, general PDF transaction, hyperref support,
suffix-edit reuse or performance/corpus claim.  This is one separate
loaded-format checkpoint family for the measured PDF-shell subset at a stable
positive outer-vertical, pre-first-shipout boundary with one created-new main
auxiliary.

- Actual first UTC: **2026-11-14T21:04:31Z** (Saturday, allowed).
- Base/trial: `75ec3df6`; engine `a3323011`; exact reviewed `503ffba2` /
  tested `9585e9cb`.  `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md`
  were read and not modified.
- Source/test commit: `1e7924e6` (`checkpoint: add private PDF-shell
  continuation profile`).  The later evidence commit contains docs/evidence
  only; the code tree must remain byte-identical to `1e7924e6`.
- Hard stop supplied by the manager: pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next `2026-11-16T00:55:00Z`.
- One own target `/var/tmp/v10-pdf-shell-target` with
  `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`.  No
  retained target/binary/format/evidence was overwritten or cleaned.

## 1. New family and exact boundary

New distinct, versioned, framed capsule family:

| item | value |
|---|---|
| capsule magic | `LRSCKPTA` |
| capsule version | 10 |
| profile | `loaded-format-stable-vmode-latex-article-pdf-shell-oneaux` |
| profile version | 1 |
| engine identity | `lrs-vm/0.1.0/schema-33/checkpoint-v10-loaded-format-pdf-shell-r1` |
| frame magic | `LRSCKFRA` |
| frame header | magic + payload length + SHA-256 (accidental-corruption check) |

The profile reuses the reviewed V6 exact source/file-history/format/
environment/dependency/positive-and-negative lookup/raw-receipt/log/aux
ownership/append/retry/rollback contract.  It does **not** add suffix edits,
the V8 existing-input second-pass baseline, a second `.out` output, hyperref
support, arbitrary HMODE or post-shipout scope.  V2/V3/V6/V7/V8/V9 and
schema 33 are unchanged.

Measured boundary in the proof run:

```
mode=1 input_levels=2 files=4 active_file=0 file_next=12 input_index=1
start=145 loc=146 limit=146 token_len=0 backed_up=false input_line=12
input_first=147 buffer_sha256=a8f4466c...
page_contents=2 page_head=true page_total=1441792 total_pages=0
clang=0 cond_depth=0 save_depth=0 group_level=1 interaction=3
one open output stream: created-new article.aux, id 1, register @mainaux
no article.pdf on disk; no pages shipped
```

New valid-action fixture: `fixtures/article-pdf-shell.tex` (539 B, SHA-256
`dc0d687f...`), also embedded as the test source.  It adds saved macro/register/prefix instrumentation to the historical
row-5 research fixture and deliberately corrects the
OpenAction payload: `openaction user{<</S/URI/URI(https://example.invalid/)>>}`
is a real action dictionary.  The link uses the appropriate inline annotation
fields.  The old fixture and all original research outputs remain untouched
at `docs/evidence/hyperref-pdf-runtime-2026-11-14/`.

## 2. Exhaustive accepted owner inventory

Captured beside the unchanged `FormatState`:

- `PdfDocument` shell: `output_name`, `output_mode`, `decimal_digits`,
  `compress_level`, `objcompress_level`, `major_version`, `minor_version`,
  `mag`, `digits_frozen`, `page_settings_frozen`; zero committed pages,
  zero Pages objects, no current Pages object, zero PDF fonts/font index.
- Object runtime: stream level/enable/compression; active object-stream
  container and exact member order; per-slot body / used / scheduled /
  rejected / object-stream membership `(container, index, debug prefix)`;
  empty named destinations, completed streams and write log.
- Metadata: the expanded `\pdfcatalog` token list in a capsule-owned
  `TokenTable` and `catalog_openaction`.
- `pdf_last_link` and all seven frozen `ImageConfig` fields.
- PDF whatsits already present in `FormatState`: `StartLink`, `Annot`,
  `Dest`, `EndLink`.  `StartLink`/`Annot` geometry must equal
  `(width,height,depth,0)`; `Dest`/`EndLink` have no separate runtime owner.

Everything else is an explicit refusal, including: Font/Form/XImage/Dest/
Thread/Outline object slots; any Page slot with live runtime; named
destinations, completed object streams, write-log records; info/names/
trailer/trailer-id/outlines/first/last/parent metadata; `pdf_last_annot`,
x/y positions, retval, last image page/depth, non-default `warn_pagebox`,
transparent page group/written flag, page group, shipping flag, current page
height, aborted flag; color/graphics/regex/mark stores; PDF font cache,
font attributes, font code bindings, expansion/VF runtime; image
entries/counters/bytes, imported-PDF cache, active form recursion, pending
page objects, leader traversal; all other PDF whatsit variants; and geometry
that no longer equals its scan-time dimensions (refused at capture).

## 3. Joint State/runtime validation

Capture revalidates the live State/runtime, and resume revalidates the State
actually restored from the capsule (never the fresh placeholder VM):

- persistent slot count/kind/identifier association (Raw/Other/Page only;
  Page has a numeric identifier and no live runtime); raw-definition and
  counter consistency (`user_count`, `last_obj`, zero form counters);
- used/body consistency, no standalone body without a write log, no reserved
  Page runtime;
- active container/member IDs in range, unique, not self, exact index/order,
  debug-prefix policy, no stale membership;
- `openaction` and `last_link` targets; a missing/empty action body or a
  mismatch with the last `StartLink` object refuses;
- catalog token-table ownership (exactly one list when present), resolvability
  and control-sequence identity against the restored eqtb;
- the actual page-list PDF whatsit kinds/object references/geometry;
- a canonical digest over document config, complete runtime bodies and order,
  active membership, catalog token bytes, openaction, `last_link` and image
  config.  Semantic checks run independently; a recomputed digest cannot
  replace them.

Forbidden serialized image tables/counters are rejected **before**
`FormatState::restore()` can reopen image files.  Runtime owners are built and
validated locally; the VM, format preparation, handlers, guard, log and aux
streams are published only after every validation and both append handles
succeed.  Same-VM acquisition failure leaves the fresh VM reusable.

## 4. Independently executable proof

Positive test: `loaded_pdf_shell_independent_process_resume`.  It runs an
uninterrupted native baseline, a separate capture OS process that exits with
no PDF, a fresh full-load resume, a second fresh prepared-format resume and
the retained V6 capture control.  All runs use the unchanged genuine format
`a527f09a...` and the same unchanged source path.

Exact outputs (all three complete files byte-equal across native/full/resume):

```
captured log prefix  2113 B  d341cf84b935c214ce52b27812ffedca4b4640c3d55de59715daeb62003cf93a
captured aux prefix     8 B  3345a075a22fb3bbc04567a1e5660ed0240d53f5881f458a2234dcd42a78d335
final log            2689 B  e065b2093d48732e73efb31355d0015adcfce1dd871f0775550ad209e99dfdab
final PDF           18662 B  91eb41adf2cb4c4870ea9db89c0e4e3b69a7d91624293bfbb4674cf41101b8da
final aux              32 B  fbabe80c887f95a1ede6847f22dd91b380bda9d17ae8bfaa72e1741b16aa41e9
capsule            8107424 B  53a79c35162779b6488afd8cca62eca08faa53d7a299d3f2bb91a4a69332f297
```

The resumed log keeps `PDF-SHELL-PREFIX-ONCE` and the startup banner exactly
once; saved macro `SAVED-MACRO` and register value `4242` appear in the
decompressed page content.  The actual PDF is parsed: the catalog
`/OpenAction` resolves to a `/S /URI` action with the fixture URI, the page
`/Annots` contains a `/Subtype /Link` annotation with a real URI action, and
a `/ObjStm` container is present.  This is a dictionary/link-semantic check,
not byte equality alone.  The retained V6 profile still refuses the same
runtime with `PDF document runtime already exists`.

Negative test: `loaded_pdf_shell_negatives_and_retry_are_fail_closed`.
It re-frames the actual captured capsule with a recomputed digest for each of
23 semantic mutations and requires refusal with unchanged log/aux and no PDF:
missing/ unused body, scheduled slot, Font kind, defined flag, live container,
duplicate/out-of-range/index membership, self container, completed streams,
write log, named destinations, openaction/last-link targets, output-name
binding, PDF version/freeze ordering, image table/counter, unknown CsId,
missing token table, and one stale-digest case.  It also refuses a live
`StartLink` geometry mutation at capture.  A same-VM injected aux-append
failure leaves the fresh VM/preparation/guard/owners/streams unchanged and
retries to native-exact outputs.  A post-resume unrecorded lookup restores the
new captured prefixes, removes only attempt outputs and preserves `keep.txt`.

The original research State-only contrast remains the retained red control:
its log `381c2023...` and PDF `6c6c70f8...` are unchanged in
`docs/evidence/hyperref-pdf-runtime-2026-11-14/results.json`.  V10 does not
inherit that State-only loss: a capsule missing the action body, image config,
catalog/openaction target or last-link association is refused before effects
rather than continuing with a plausible different PDF.  The new fixture has
no unresolved reference and needs only one pass; no second-pass baseline or
unresolved-reference workaround is present.

## 5. Tests, artifacts and limitations

Final native suite (one run, actual counts):

```
cargo test -j1 -p lrs-vm -p lrs-kpse
576 passed / 0 failed / 62 ignored, 24 sections
```

Two new non-ignored unit tests account for the increase from 574/0/60 to
576/0/62; the two new independent-process tests are ignored by default.  The
affected retained V6 and V9 positive controls were each run once and passed.
No full 108, format build, performance/release/benchmark or broad reference
campaign was run.

Retained genuine schema-33 format (unchanged):

```
/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
11326570 B  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
```

New test binary:

```
/var/tmp/v10-pdf-shell-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
85913800 B  bbf0fb2730c7e3aa560902807a7ff6d6bf28b3945fb31d183ac20492f6e181c2
```

Full-suite log: `raw/full-suite.log`, SHA-256
`aa7cbf87430256f4dbabd60f1fcc0d1d3b9e368ea4f0ce3b1c569635a897cded`.

Retained read-only V9 helper remains
`/var/tmp/v9-state-repair-target/debug/deps/lrs_vm-a7deaa6d1f4f3644`
SHA-256 `57e06c76df8e0f8e652e276456e58d1aea1e108b9a1630bd2c1ababb4766a412`.

Default-stack note: the 8.1 MB V10 capsule serializes/deserializes and
restores on the normal test-thread stack in fresh helper processes; no
`RUST_MIN_STACK` was set and no explicit stack contract/resource cost was
added.  The earlier research probe's 64 MiB harness setting was specific to
that test-only combined DTO and is **not** inherited or claimed as this
profile's proof.  No source boxing/data-layout workaround was required for
the V10 route.

Scope remains: prototype private unchanged-source first-pass, one created-new
aux, PDF-shell/pre-first-shipout only.  Hyperref `.out` stream, existing-input
/new-output dual-stream receipts/alias/append/rollback, suffix edits,
post-shipout/PDF transactions, public CLI/editor/API, corpus credit and
performance claims are all out of scope.  Corpus accounting remains 106
verified full passes plus the accepted 14505 compatibility and 08149
verification limitations; the font-six-only deferral is unchanged.

## Subsequent review disposition

Exact `c6f24c85` received HOLD for pending-State PDF tokens, object-stream
container ownership and non-page-root refusal coverage. See
`../pdf-shell-review-repair-2026-11-14/REPORT.md` for the separate manager repair
and new proof. Original raw evidence remains unchanged; this historical report
is not source approval or evidence for the repaired tree.
