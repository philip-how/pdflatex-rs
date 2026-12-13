# texbench: PLAN compatibility-profile harness

Differential PDF tests for pdflatex-rs against the pinned pdfLaTeX oracle.  The
binding contract is `docs/trial/PLAN.md` ("Compatibility profile" and "Oracle
and tests"), not this README.

## Provenance

This directory was vendored from `/tmp/texbench/test-latex` (the transfer
bundle, source revision `a7bcfe512b3c1718288ceeb598a243ed127cfc75`).  The
transfer bundle's `.cache/` is kept so the eight pinned papers can be rebuilt
offline.  `.venv/`, `results*`, `*.egg-info` and `__pycache__` are excluded.

Two patches in the old `benchmarks/` directory were applied to that working
copy before it was vendored:

- `benchmarks/compare-tolerances.patch` was already applied in the transfer
  bundle.  Applying it to the bundle's pre-patch `compare.py` reproduced the
  snapshot at vendoring time (verified during the move).  The final
  `compare.py` then replaced those tolerances with the stricter two-level
  contract below, as required by the plan.
- `benchmarks/v2-provenance.patch` targets `texbench/semantics.py` from the
  later v2 harness tree (revision `6ccc2dab...`), which is not part of the
  transfer bundle.  The post-patch `semantics.py` was vendored from that tree;
  the patch reverse-applies cleanly.  Its provenance rule (ignore
  `/Producer`, `/Creator`, `/PTEX.*`) is implemented in `compare.py`, with
  the PLAN's exact exemption list.

Both patch files were then removed from `benchmarks/`.  Nothing else from the
old benchmark directory is used.

## Equality levels

Every case reports three independent results plus byte information.

### Gate (PLAN item 1)

Pass requires all of:

- valid unencrypted PDFs with the same page count and media/crop boxes,
  rotation and page rectangle;
- the same glyph sequence; for each glyph the same normalised font name,
  4-decimal size, flags, colour, direction, and origin within one pdfTeX
  output quantum;
- the same embedded font outlines/advances (subset prefixes and resource
  aliases are ignored; an unparsed program is compared by raw hash);
- the same vector paths/rules (coordinates within one output quantum), image
  digests/transforms, links, annotations, widgets, form/image resources, page
  labels, outlines (full destinations and styles), catalog semantics, and
  document Info except `/Producer`, `/Creator`, `/ID` and `/PTEX.*`;
- identical RGB rasters at 144 dpi: same pixel dimensions and zero changed
  pixels (maximum channel difference, so a one-level blue-only change fails).
  The gate always renders at 144 dpi; `--dpi` is retained as a requested
  diagnostic value and cannot weaken the gate.

**Position tolerance.** The pinned pdfTeX is 3.141592653-2.6-1.40.29, whose
default `\pdfdecimaldigits` is **3** (measured with
`\typeout{\the\pdfdecimaldigits}`).  pdfTeX truncates written coordinates to
0.001 bp.  An engine that keeps exact scaled points therefore differs from the
written oracle by less than one quantum per axis.  We allow **0.001 bp per
axis** (one output quantum); 0.01 bp fails.  Font sizes are compared at the
4 decimals pdfTeX writes.  Glyph positions are *not* compared to the internal
scaled-point value: that value is not recoverable from the PDF.

### Target (PLAN item 2)

Decompressed page content streams must be identical after whitespace
normalisation.  Strings and inline-image data are opaque; comments and
inter-token whitespace are removed; tokens are joined by one space.  This is
stricter than the gate (it includes PDF operator grouping and exact numeric
tokens) and is reported separately.  It never weakens the gate.

### Near (reported only)

The old raster allowance is retained only as a `near` metric: same raster size,
mean channel error <= 3/255 and changed-pixel fraction <= 5 %.  It is **never**
part of the gate.  It answers "how far from a visual match?" not "did it pass".

MuPDF's image `size` is stored/compressed byte usage, not pixel dimensions.
It is excluded from semantic image equality, like stream `/Length` and
compression filters. Pixel digest, width/height, transforms, color space,
image resources and the exact 144-dpi raster remain gated. A regression
compares identical pixels stored with different Flate compression levels;
the existing one-channel/one-level pixel-change test still fails the gate.

### Bytes (information only)

Whole-file byte equality, SHA-256, size and first differing byte are recorded.
Object numbering, compression, subset tags and trailer IDs are not part of
either level.

### Auxiliary files (gate)

After every pass the reference and candidate `.aux`, `.toc`, `.out`, `.lof`,
`.lot`, `.bbl`, `.idx`, `.ind`, `.bcf`, `.nav` and `.snm` files are compared
byte for byte.  A missing file versus an empty file is a difference.  Evidence
for each differing pass is written under `results/<case>/aux-diff/`.

## Source variants

The default is **unmodified**: the pinned source tree is copied and compiled
as-is, after applying only the per-paper compile fixes recorded in
`corpus/compile-fixes.json`.  A compile fix is the smallest source edit that
makes a pristine paper compile under the pinned pdfLaTeX (for example
`\newcommand` to `\providecommand` for an already-defined hyperlink counter);
it may also stage the EPS-to-PDF conversions that pdfLaTeX cannot perform with
`-no-shell-escape`.  The staged tree is compiled identically by both engines,
and affected cases record `variant: unmodified+compile-fix` together with the
applied edits in `preparation.compile_fixes`, so they are never confused with
pristine `unmodified` cases or with the `--prepared` variant.

`--prepared` is an explicitly labelled old recipe that applies the edits in
`corpus/preparations.json`, injects `\usepackage{lmodern}`, and converts EPS
figures with `epstopdf`.  Every case and report records its variant, and
`run.sh` passes the flag through.  Results from different variants are never
combined.

## Pass and external-tool policy

1. The reference (`pdflatex`) runs until its auxiliary files stabilise, at most
   four passes (minimum two).  BibTeX, Biber and makeindex run from
   `~/.TinyTeX` whenever the reference needs them.
2. The candidate runs **exactly the reference's pass count**.  No candidate
   convergence shortcut is allowed.
3. After every reference pass, generated `.bbl`/`.ind` files are captured.
   The candidate receives those exact bytes before the corresponding next
   pass, so both engines consume identical bibliography/index output.
4. Candidate/reference auxiliary output is compared after each pass.

## Candidate engines

Build the selected candidate first: `cargo build --release -p pdflatex-rs` for the
native format engine, or `cargo build --release -p lrs-cli` for the legacy
pipeline.  Both binaries land in the workspace `target/release/`.

- `--candidate old` (default): `target/release/lrs build {main} -o {pdf}`
- `--candidate vm`: `target/release/pdflatex-rs -fmt=<format> -interaction=nonstopmode {main}`
- `--candidate vm-pgo` selects the same native engine command with the PGO
  binary from `scripts/build-pgo.sh`. It reads `pgo/pdflatex-rs` under
  `CARGO_TARGET_DIR`, which defaults to the workspace `target/`.

`--format` overrides `LRS_REAL_FORMAT` and the default
`~/.cache/latex-rs-build-tmp/schema34/pdflatex.lfmt`. Build the current
schema-34 format using the [root quickstart](../../README.md#2-dump-a-pdflatex-format).
A missing binary or format fails every case with `candidate missing: ...`.
`--engine` remains
available for adapter experiments and tests (JSON argv with `{main}`, `{pdf}`,
`{jobname}`, `{work}`).

## Usage

```sh
cd bench/texbench
./run.sh run --candidate old --suite smoke --output results/smoke
./run.sh run --candidate old --suite all --output results/all
./run.sh run --candidate vm --suite smoke --output results/vm
./run.sh run --candidate old --prepared --suite papers --output results/papers-prepared
./run.sh compare reference.pdf candidate.pdf --output results/pair
```

`run.sh` creates/uses `.venv` and installs the pins in `requirements.txt`
(PyMuPDF 1.26.7, Pillow 12.0.0, pikepdf 10.0.0, fonttools 4.60.1).  TeX tools
must be on `PATH`; the script prepends `~/.TinyTeX/bin/x86_64-linux`.

Reports are `report.json`, `junit.xml` and `report.html` under the output
directory.  A run that does not finish keeps an `INCOMPLETE` marker and
`complete: false`.

## Corpus

Five smoke fixtures cover text/ligatures, math, layout/floats, graphics/links
and BibTeX.  Eight pinned arXiv papers cover real classes, two-column layout,
large math, figures, tables and bibliographies.  Source archives, extracted
trees and SHA-256 locks live in `corpus/` and `.cache/`; `texbench fetch`
verifies them.  The largest vendored file is 1.9 MB (ATLAS author list); no
file exceeds 5 MB.

## Tests

```sh
cd bench/texbench
.venv/bin/python -m unittest discover -s tests -v
```

The suite covers false passes and false negatives: one-quantum versus larger
shifts, glyph/font/colour changes, metadata provenance, links, annotations,
outlines, images, vectors, rasters, content-stream whitespace, serialization,
corrupt/encrypted PDFs, timeouts, forced pass counts, external-output replay,
missing sources, and prepared-variant labelling.

`BASELINE.md` records the first unmodified-mode run with the old engine.

## Limits

Finite PDF inspection cannot prove arbitrary-viewer equality.  The inspector is
deliberately conservative; unknown structures are compared or rejected, never
silently ignored.  Raster equality at 144 dpi catches visible differences but
is not a proof.  The harness is not a security sandbox.
