# Integration record: imported fonts/VF + math limits (2026-11-13)

Candidate branch `t3/integrate-engine-tracks`; no new feature scope.

## Ancestry

- Integration base: trial `558c9f1` (notes-only on top of `ac5efbc`).
- Font head: `16822db916bc0749518cbbe29c8a6c0cdd8bed4d`
  (`t3/fix-imported-font-encoding`; includes VF `34042c7`). Merge `2aee946`.
- Math head: `3303aace7bb2d0d622b53c9c09f72aaeb7e4a8f6`
  (`t3/operator-limits-dimensions`; includes quoted hyphenation `b8e71fe`
  and array rules `e58a716`). Merge `97f1a6d`.
- Both feature heads have latest-trial `ac5efbc` as merge base; `558c9f1`
  changes only `docs/trial/MANAGER-NOTES.md`, which is retained untouched.
  Both heads are clean `--no-ff` merges.
- Union vs `558c9f1`: 60 files, +4254/-60. Every union file equals a parent
  byte-for-byte except `crates/lrs-vm/tests/pdf_shipout.rs`, resolved
  additively (+222 font-track lines, +56 math-track lines, no parent edits).
  `PASSING` is exactly the old 329 entries plus the three math gates.

## Format and suite

- Schema remains 31 (`crates/lrs-vm/src/dump.rs`); no DTO/primitive change,
  no format rebuild or bump.
- Retained format `/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`,
  11325970 bytes, SHA256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769`,
  passes `actual_real_format_map_and_primitives` with the pinned map:
  5617 entries (5404 numeric, 213 raw, 0 undefined, 953 TFM keys). Log:
  `/tmp/opencode/integration-retained-format.log`.
- The same retained format passes
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime`
  (glyph map retained, per-document object runtime reset). Log:
  `/tmp/opencode/integration-retained-runtime-reset.log`.
- Full `cargo test -j1 -p lrs-vm -p lrs-kpse`: 477 passed, 0 failed,
  16 ignored; 180 lib, 250 PDF, 24 format tests, 332 gated traces.
  Log: `/tmp/opencode/integration-final-full.log`.
- Parent arithmetic: font 474/12/180/247/24/329 + math 3 new PDF fixtures
  = 477; math's `array_rules` (2) and `quoted_hyphenation` (2) are
  environment-gated ignored, giving 12+4=16 ignored; lib and format counts
  are covered by the font track; gates are 329+3=332. Old PDF/format/gate
  cases are all retained.

## Live checks

- Combined crosscase (5 pages): Times virtual fonts, display operator limits
  under `\left\vert`/`\right\vert`, nested limits/fractions, opening-quote
  punctuation hyphenation, math `\vrule`, and ruled `\halign`.
  `pdftex -ini -etex` and `lrs-vm` produce zero TeX errors; aux files are
  byte-identical. `scripts/pdf-verify.py` matches page count, MediaBox,
  normalized streams and 144 dpi rasters; `scripts/pdf-fonts.py` matches font
  identity/encoding/widths/ToUnicode; `texbench compare` passes gate and
  target (bytes remain informational). Artifacts:
  `/tmp/opencode/integration-engine-tracks-2026-11-13/crosscase/`.
- Live papers through `bench/texbench`, unmodified/default variant, frozen
  `SOURCE_DATE_EPOCH=946684800`, `TZ=UTC`, `LC_ALL=C`, reference pass count
  and external outputs replayed:
  - Adam: 15 pages, 2/2 passes, gate+target+per-pass aux, no external tools.
  - GAN: 9 pages, 2/2 passes, gate+target+per-pass aux, one recorded compile
    fix (`\providecommand{\theHalgorithm}`), no external tools.
  - Shor: 28 pages, 3/3 passes, gate+target+per-pass aux, no external tools.
  Reports: `/tmp/opencode/integration-engine-tracks-2026-11-13/{adam,gan,shor}/report.json`.
- Date-fix regression: layout and ricci strict gate+target+aux 2/2 on the
  combined candidate; `00df138` remains an ancestor. Artifacts:
  `/tmp/opencode/integration-engine-tracks-2026-11-13/date-cases/`.
- Release proof binary: `target/release/lrs-vm`, SHA256
  `7e40f934b23c5db0252935ebb342c7ae95f5e245d4e2e075b150b5be3c8943c8`.
  The paper reports reference this integration worktree binary.

## Limits

Bounded integration only: no whole 13-case campaign, benchmark, genuine
format rebuild or 100-document parity claim. Remaining corpus gaps stay
out of scope: attention margin converters, resnet alignment, higgs builtin
encoding variant, bert layout. No PLAN/MANAGER-NOTES edits, no normalizer,
prelude, existing-oracle or package-name changes.
