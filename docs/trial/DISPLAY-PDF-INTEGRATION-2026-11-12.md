# Display-math alignment + PDF TJ threshold integration (2026-11-12)

Combined integration record for the two completed tracks on the explicit
feature ref `t3/integrate-display-math-pdf-text`.  This ref only was
pushed; `tex-engine-trial` and `master` were not changed.

## Exact refs and ancestry

| role | ref | commit |
| --- | --- | --- |
| prepared base | `origin/tex-engine-trial` | `b7abc453dc547f5dc81948b2b49ebff3585fe110` |
| merged main | `origin/master` | `73345a05680e4d737fde4e3abdbe963b4cbc49fc` (ancestor of the base; no extra merge content) |
| display alignment parent | `origin/t3/display-math-alignment` | `c23107e9457d8782f646ce4f9355a9f60e41cd42` |
| PDF text-position parent | `origin/t3/pdf-text-position-correction` | `4a6281f17180ede25dc0c933b4dd9f8812daf697` |
| combined source head | `t3/integrate-display-math-pdf-text` | `8761494407628f922dfda159d5c5adee8de9973b` |

The parents were merged with `--no-ff` (`8fa2b46`, `8761494`); both are
ancestors of the combined head.  `pdf_shipout.rs` auto-merged additively;
there were no conflict resolutions or manual source edits.

## Final delta: additive union only

Against `b7abc45`: 22 files, +1312/-38.  The source delta is exactly the
union of the two parents:

- `crates/lrs-vm/src/align.rs`, `crates/lrs-vm/src/mathmode.rs`:
  display-math alignment, runtime only.
- `crates/lrs-vm/src/pdf/content.rs`: TJ flush threshold only.

No file is deleted relative to either parent.  Fixture/oracle/trace files
present in a parent are byte-identical in the merged tree.  The only shared
test-file changes are additive, proven by `git diff --numstat`:

- relative to `c23107e`, tests: **+79/-0** (the PDF threshold test/fixture);
- relative to `4a6281f`, tests: **+990/-0** (the alignment tests/fixtures).

`trace/PASSING` grows 309 -> 313 (the four display-halign traces) and
`pdf_shipout.rs` grows 225 -> 228 tests; no other gate fixture changed.
No output-class special cases, placeholder math or error-status masking
were added; the three source files contain no document/class names.

Schema stays 27 (`dump.rs` `VERSION: u32 = 27`).  The retained actual
format is byte-identical to both tracks:
`/tmp/lrs-vm-latex-fmt.dtYYSY/ours/pdflatex.lfmt`, 11,325,103 bytes,
SHA-256 `0b64d3b23217efb780d3a17fcae93acc424efd841aa354abc24d8e54b34ead64`.
The earlier root overline/underline meaning fix `ee330ac` is an ancestor and
`print.rs` is unchanged.

## Verification at the combined source head

- Full suite `cargo test -j1 -p lrs-vm -p lrs-kpse`: **424 passed, 0
  failed, 12 ignored**, exit 0; **160** lib tests, **228** PDF tests,
  **313** gated traces.  Log:
  `/tmp/opencode/integration-display-pdf-20261112/full-suite.log`.
- Retained real-format map gate
  (`format actual_real_format_map_and_primitives --ignored`): pass; 5,617
  unique entries (5,404 numeric, 213 raw, 0 undefined, 953 `tfm:` keys),
  schema 27.  Log:
  `/tmp/opencode/integration-display-pdf-20261112/ignored-format-map.log`.
- Ignored real display-alignment probes (`display_align --ignored`):
  2 passed, 0 failed; plain `eqnarray` and amsmath
  `align`/`gather`/`cases`/`matrix` match live pdfLaTeX oracles at the
  media/stream/raster and font/CMap gates.  Log:
  `/tmp/opencode/integration-display-pdf-20261112/ignored-display-align.log`.

### Live cross-track cases (fresh reference and native runs)

Every source was copied byte-identically to the reference and native
directories; the reference is pinned pdfLaTeX 1.40.29 and both engines used
the retained format.  All native and reference exits are 0, no log has a
leading `! ` TeX error, and every produced aux/toc file is byte-identical
(neither engine emits `.out` for these sources):

| case | pages | aux/toc | strict gates | evidence |
| --- | --- | --- | --- | --- |
| `diag-eqnarray` (plain `eqnarray`) | 1 | aux | media/stream/raster + fonts/CMap | `native/diag-eqnarray`, `ref/diag-eqnarray` |
| `min-align` (amsmath `align`) | 1 | aux | media/stream/raster + fonts/CMap | `native/min-align`, `ref/min-align` |
| `case02-report-twocol` | 3 | aux | media/stream/raster + fonts/CMap | `native/case02-report-twocol`, `ref/...` |
| `case03-amsmath` | 1 | aux | media/stream/raster + fonts/CMap | `native/case03-amsmath`, `ref/...` |
| `case06-layout` (geometry/fancyhdr/multicol) | 1 | aux | media/stream/raster + fonts/CMap | `native/case06-layout`, `ref/...` |
| `case10-scrbook` (KOMA + TOC, 2 passes) | 5 | aux + toc | media/stream/raster + fonts/CMap | `native/case10-scrbook`, `ref/...` |
| `combined-display-wide` (KOMA + geometry + fancyhdr + align/gather/eqnarray/cases/matrix + 13/15/18 cm output, 2 passes) | 5 | aux + toc | media/stream/raster + fonts/CMap | `native/combined-display-wide`, `ref/...` |

The combined document's decompressed streams agree on 30 `Td` and 67 `TJ`
operators and on the three large threshold resets
`419.742`, `447.543`, `504.782`; this exercises both tracks in one valid
document.  Summary and exact exits:
`/tmp/opencode/integration-display-pdf-20261112/cross-summary.txt` and
`cross-exit-proof.txt`; the combined source is
`combined/combined-display-wide.tex`.

Source/package inputs were unmodified.  Input hashes and package file
hashes are recorded in
`/tmp/opencode/integration-display-pdf-20261112/input-hashes.txt`.

## Source contract and boundaries

- Alignment follows `tex.web` §768 `init_align`/`fin_align` and
  `<Finish an alignment in a display>`; contract checked against
  `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`
  SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
- TJ threshold follows `pdftex.web` §16291 `abs(s) >= @'100000`; WEB `@'`
  is octal, so the threshold is 32768 thousandths of the current font em,
  matching canonical `WEB:16291`.
- Alignment boundaries preserved: default left-to-right direction profile
  only; the pdfTeX `LR_box` display prototype is not represented; arbitrary
  alignment error recovery remains out of scope.  Native ordinary display,
  `\eqno`, paragraph, group, prev-depth and page-builder behaviour is
  retained by the parent's unchanged traces/oracles.
- PDF boundaries preserved: only the TJ-to-Td flush decision changed; no
  other content, font, object, image or serialized-state behaviour changed.
- The package-probe RESULTS matrix is preserved; a combined status note is
  appended, not a rewrite.  Remaining rows such as `\special` and
  microtype/`\pdfmatch` stay open; the measured wide TJ-vs-Td threshold row
  is corrected by this slice.

## Handoff

Integration is verified at source head `8761494`; this record is a docs-only
follow-up commit.  Awaiting ONE manager-batched Sol HIGH review of the final
candidate before any merge to `tex-engine-trial`.  No trial/main push, no
new worktree, no sibling core changes.
