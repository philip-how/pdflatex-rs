# One-page preview diagnostic — actual 2026-11-18

Status: **PASS for this bounded static preview artifact**. This is not source
GO, a public preview API/UI, a visible-page or latency claim, or evidence for
any next stage. Ordinary production source/config was restored to accepted
`41cc4554d22dbd793dc1fecab4f939ceb37da9df` before this docs-only commit.

Actual start `2026-11-18T04:40:00Z`; final test `04:53:45–04:54:02Z`; report
`~04:59Z`. Budget 50–55 min, cap 60, absolute STOP `05:40Z`; earlier cap wins.
Pricing guard was verified before launch: task
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, enabled, bound manager
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, exact next `2026-11-18T05:55:00Z`.
No paid checkpoint/bypass/fallback/poll.

## Verdict

The private diagnostic built an ordinary three-page article PDF, paused the
same ordinary attempt after 2 shipped pages, captured the complete typed
session snapshot, instantiated two fresh clones, selected the actual last
committed page (page 2, object `11`, parent `7`), retained only that
`CommittedPage` in the clone-local `PdfDocument`, cleared the clone's named
destinations, and ran the existing finalizer. It wrote two preview PDFs only to
`/var/tmp/.../preview`, outside the attempt/output root.

Both preview exports were byte-identical:

```
preview-a.pdf = preview-b.pdf
bytes=56206
sha256=661b5bafdb3698cd3aacfcaf5a6f617cfe242c643ae0945c5f5eed7dc6dd442d
```

The preview is exactly one page. Its page dictionary is byte-equal to the clean
control's selected page 2 dictionary:

```
<<
  /Type /Page
  /Contents 12 0 R
  /Resources 10 0 R
  /MediaBox [0 0 595.276 841.89]
  /Parent 7 0 R
>>
```

Decoded content stream and resources dictionary are also equal; parent `7` is a
`/Type /Pages` node with `/Count 1`, `/Kids [11 0 R]`, and the catalog is
`/Type /Catalog /Pages 7 0 R`. Trailer `/Size 38 /Root 37 0 R`; no `/Info`,
`/ID`, `/Outlines`, `/Names`, or `/OpenAction` in the preview.

The preview retains prefix objects/refs honestly: xref has 38 entries, 34 are
reachable from the catalog, and unreachable prefix objects `1,2,3` remain. This
is **not** a byte-minimal one-page object closure and makes no renumbering,
reachability-pruning, opaque-page/drawing-body rewrite, or new serializer claim.

## Fixture / predeclaration

`PREDECLARED.txt` records the exact source, input hashes, pause target and one
renderer/flags before the measured run. Inputs are local only; no network or
new asset capability was used.

- source `article.tex` sha256
  `918a8160327e2a94bbdc9788e8551986f12933209a578cb5114a5a0e9c5fba8d`
- one-page `embedded.pdf` sha256
  `806c35bed75029314f75d842f64aee9db1f81dd710aff2f6c8ee28bbf732b98e`
- existing PNG `legacy/examples/assets/loom.png` sha256
  `c0e573b822bbeb232abe60ecbc4b871a12fe4dc1a43bf65d9d76d67a9cdc2bed`
- genuine format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 bytes, sha256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`;
  never rebuilt or overwritten
- `\pdfcompresslevel=0`, `\pdfobjcompresslevel=0`, `\pdfgentounicode=1`,
  explicit `\pdfglyphtounicode` entries, explicit `ecrm1000` Type1 face
- page 2 text plus the PNG and imported PDF Form; no custom Pages attributes,
  no catalog OCG/color configuration, no forward/cross-page links or
  annotation promises at pause

The embedded one-pager was built first by an ordinary isolated helper. The
full clean oracle was run in a separate `clean/` directory copied from the same
source inputs with the same fixed-clock ordinary profile; it is not candidate
output used as its own oracle. The session profile was `BATCH_MODE`, e-TeX,
terminal captured, stdin closed, clock fixed at `946684800s/0us`, continuity
disabled, observation disabled; no shell DTO, startup replay or prefix replay
was used. No used-but-bodyless slot occurred and the existing finalizer
returned the one-page result; no slot was deleted or body synthesized.

## Ownership / original continuation

The measured attempt paused at `AfterShippedPages(2)` with actual
`status.pages=2`; no overshoot/re-label. Snapshot facts and owner facts were
recorded before preview. After both fresh-clone exports, the original owner and
snapshot owner/cache/object/image/import/pending-token signatures were
unchanged. A complete snapshot deliberately creates fresh `CharInfoStore`
owners per source identity; their process-local addresses differ by design,
while owner-side identities stayed unchanged. This is why clone/snapshot
identity equality is not asserted as if it were semantic equality.

The original owner then continued normally and committed. Its full output set,
log, aux, named published-file union, terminal, status and pages are exactly
the clean oracle's:

```
clean/main.pdf  = attempt/main.pdf  sha256 eea6bff4289c7a48a07415a43b6748494e93fe6ac0100a0e6d38d707d4f0890c
clean/main.log  = attempt/main.log  sha256 05da140b4b448c1b5e54cdf1eeaf8bb71263a54abf3c3f8e2177121e8aaca84f
clean/main.aux  = attempt/main.aux  sha256 14dbf1b6cdb13a4514d805bea3b4eb724d409da6bd79b899d2e1c18a66f76fa1
status=3 pages, exit_failure=false
```

No preview path/filename entered the commit set. Preview is outside the attempt
root and never called `publish_pdf`, a `FileLayer` entry, a ticket, or commit.

Source-graph safety is reasoned from the existing typed owners, not assumed
from snapshot existence alone: `deep_clone_vm` clones `PdfDocument`,
`ObjectStore`, `FontCache`, `FontAttrStore`, `ImageStore`/image bytes and
`SourceCache`; the preview consumes a fresh `snapshot.instantiate` clone and
only clone-local values. The clone-local `CharInfoStore` identities are fresh,
and the original owner's stores are unchanged. The fingerprint is diagnostic
only; the exact final PDF/log/aux/terminal agreement is the isolation evidence.

## Structure / actual resources

`render/verify.json` records the actual PyMuPDF object facts:

- 5 Type 1 fonts; all 5 have `/ToUnicode`; 3 have `/Encoding` with real
  `/Differences` objects
- PNG Image XObject object `8`, 480×260, 8 bpc, `/DeviceRGB`,
  `/FlateDecode`
- imported PDF Form XObject object `9`, `/Subtype /Form`,
  `/PTEX.FileName (./embedded.pdf)`, `/PTEX.PageNumber 1`, with resource fonts
- selected page/content/resources hashes from the owner:
  page `18015244…7b04`, content `1850fe14…bdcc`, resources `bcbaffa7…4256`
- `/Parent` tree valid; exactly one preview page; catalog/trailer valid and
  minimal; no optional Info/outline/name/open-action metadata

## Renderer comparison

One primary renderer only: `/usr/bin/pdftoppm` version 25.03.0. Same flags at
both densities; no antialias option change, no PDF normalization/recompression.

```
pdftoppm -png -r 150 -f 1 -l 1 -singlefile preview-a.pdf preview-150
pdftoppm -png -r 150 -f 2 -l 2 -singlefile clean/main.pdf clean-p2-150
pdftoppm -png -r 300 -f 1 -l 1 -singlefile preview-a.pdf preview-300
pdftoppm -png -r 300 -f 2 -l 2 -singlefile clean/main.pdf clean-p2-300
```

All four exits `0`; stdout/stderr retained. Decoded RGBA pixel bytes and
dimensions are exactly equal; PNG encoded hashes also happened to match:

| dpi | dimensions | decoded RGBA sha256 | differing pixels |
|---:|---|---|---:|
| 150 | 1241×1754 | `0e965dee195333b5ee56da9bffdc6571cedce2a38947362fd7cae9c46e5ba3dc` | 0 |
| 300 | 2481×3508 | `3338d39cb8cd9a82f6405ab3eb6f98cd47d48a3a63fe743331fa893440b02dc9` | 0 |

The PNG proof alone is not used: `verify.py` compares decoded RGBA bytes, and
would retain diff images/bbox/count on mismatch. No mismatch occurred.

## Scope / limits

- No public preview API, editor/UI, daemon, latency, copy-cost, visible-page,
  performance, parity or source-GO claim.
- No permanent production/API/CLI/ordinary-finish/guard/schema/capsule/cancel/
  COW/fork/cadence change retained. The temporary cfgtest patch is in
  `commands/temporary-cfgtest.patch`; protected source is restored EXACT.
- No new serializer, reachability pruning, renumbering, opaque page/drawing-body
  rewrite, slot deletion, synthetic body, fixture weakening, renderer weakening
  or normalization. Unreachable prefix objects and prefix-wide fonts/objects
  are reported honestly.
- No full suite/corpus/reference/format/timing campaign/children/models/Arena/
  reviews. The accepted 834-test suite was **not rerun**; this diagnostic ran
  one test: 1 passed / 0 failed / 540 filtered.
- Frozen release helper
  `/var/tmp/lrs-repeat-root-final-2026-11-17/helpers/lrs_vm-repeated-final-41cc4554`
  is 108,792,672 bytes, sha256
  `986bb74c542e379df6d2b7c5cb7cb796c330df13567deffab2fa38ef7e5794c9`;
  retained unchanged and not executed.
- Two Arena strategic reserves remain; corpus 106 + accepted 14505 reference
  bug / 08149 budget NOVERDICT / font-six ignored RED deferral / schema 33 are
  unchanged. No manager/root plan edits.

## Storage / process

The 26th cleanup ran with no writers and removed only inactive canonical-target
`debug/incremental` bytes (761,362,761 B), preserving source/history/proofs/
helpers/formats/old runs/executables. Free before cleanup
`4,818,038,784 B`; after `5,579,296,768 B`. The final build/test had
`5,575,483,392 B` free immediately before it and actual peak RSS 1,569,112 KB;
free after test `5,574,975,488 B`. Render/evidence stayed above the later
3 GiB + allowance gate and far above the 1.5 GiB hard stop. Sole canonical
target, `CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`, no competing writer.

The ACTUAL restore trap is recorded at the end of `commands/cargo-06-pass.log`;
the protected source was restored before this commit. Failed runs are retained
under `/var/tmp`:

- `lrs-page-preview-diagnostic-2026-11-18-0501-failed-charids`
- `...-0501b-failed-clonecharids`
- `...-0501c-failed-pathcheck`

The first two assertion failures compared process-local `CharInfoStore`
identities expectedly recreated by a snapshot clone; the third rejected an
over-broad substring check because the evidence root itself contains the word
"preview". A compile-only fix changed a test-only image-table signature. No
fixture, PDF content, renderer flag, finalizer or acceptance criterion was
weakened; all failed logs are in `commands/`.

## Raw evidence index

- `source/` exact `article.tex`, embedded source/PDF and existing PNG
- `clean/` independent full oracle PDF/log/aux
- `attempt/` same-owner committed PDF/log/aux
- `preview/` two fresh-clone preview PDFs
- `render/` PNGs, exits, stdout/stderr, renderer version, verifier and JSON
- `facts/` predeclaration, raw owner/snapshot facts, terminal bytes
- `commands/` test invocation, cargo logs, temporary patch, cleanup record
- `SOURCE-PINS.txt`, `STORAGE.txt`
