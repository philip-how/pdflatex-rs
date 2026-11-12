# Integration record: core PDF precision + ResNet/NFSS/Type1 (2026-11-13)

Candidate branch `t3/trial-core-pdf-integration`; routine coherent integration
and verification, no new feature scope. Actual UTC at start
2026-11-12T19:23:30Z; hard stop 2026-11-13T00:55:00Z.

## Ancestry and union

- Integration base: `02dda58d46105b70133f14316e91623cd1dee441`
  (`origin/tex-engine-trial`, latest at start and again before hand-off).
  It contains main harness `d6eecf9` (MuPDF `image.size` exclusion).
- PDF head: `5911884bd48f4deaffd13ea900c095283aa0252d`
  (`t3/preserve-pdf-real-precision`, includes UTF-8 `443bfc3`, margin
  queries `b8660ac` and the `f64` vendor patch). Merge
  `71d64f8b7a506be7eae5909ecd17b8d9d35f0ed2`.
- ResNet head: `efa4cd70fdd80ebbd67f0d385f93e83e6c41dec0`
  (`t3/fix-resnet-alignment`, includes UTF-8 `443bfc3`, NFSS `80a9476`,
  Type1 grammar `515f1d6` and template debt `3462f54`). Merge
  `d6cad5214d7ccc7f4fdd5310936433201968c9dd`.
- Both heads branch from `8aa3eeb`; both merges are clean `--no-ff`
  (no textual conflict). `pdf_shipout.rs` auto-merged additively.
- Exact union: shared UTF-8/margin files (`dispatch`, `nodes`, `paragraph`,
  `pdfext`, `print`, test helpers, three traces, `PASSING`, docs) equal
  either head byte-for-byte. `dump.rs` differs from the PDF head only by
  `self.u_template_debt = 0;` on load; `pdf_shipout.rs` is the old file plus
  44 PDF-real test lines and 80 NFSS/Type1 test lines. `PASSING` is exactly
  the old 332 gates plus three margin-query gates = 335.
- Tested code tree: commit `d6cad52`, tree `77fb03cb4fe8d5d1252f044c91193444e3cbff38`.
  This record is the only later change.
- Source ownership: parent `02dda58` owns the texbench contract and existing
  fixtures; PDF head owns `Cargo.toml`/`Cargo.lock`, `vendor/lopdf`,
  `pdf/import.rs`, `m311-pdf-real-precision`, UTF-8/margin code and docs;
  ResNet head owns `eqtb.rs` high-font-ID mapping, `pdf/font.rs` Type1
  grammar, `input.rs`/`lib.rs`/`dump.rs` template debt, `m316-type1-builtin-dup`
  and docs. No integration-only source edits.
- Parent retention: `bench/texbench` (including `d6eecf9`), `PLAN.md`,
  `MANAGER-NOTES.md`, `prelude.tex`, the existing trace logs, PDF oracles
  and fixtures are byte-identical to `02dda58`. No old gate/oracle was
  modified or deleted; all new fixtures/tests are additive.

## Schema, format and dependency

- Schema 32 unchanged: unchanged bincode payload plus an explicit 256-bit
  printable footer; schema 31 still loads with ASCII defaults. No header
  bump, no rebuild for this integration.
- Existing fresh schema-32 format
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  11,326,128 B, SHA256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
- Retained schema-31 format
  `/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`, 11,325,970 B,
  SHA256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769`.
- Fresh 32 map/runtime gate: 5,617 entries (5,404 numeric, 213 raw,
  0 undefined, 953 TFM keys); object/image runtime starts empty.
  The same gate passes on retained 31. No persistent font-glue/cache or
  font-ID mapping dropped; existing `font_glue_cache_*`,
  `format_load_keeps_pdfmatch_alias_*` and virtual-font reload tests pass.
- High-font-ID dump/reload check: built a schema-32 format with 299
  `cmr10` sizes, `\edef\savedident{\the\font}`, dumped 1,205,846 B
  (SHA256
  `8012814f38612f067bcaee802f505773142859eabf1cea748918b13144266baf`),
  then reloaded it. Exit 0 and the log shows
  `LOAD-MEANING [macro:->STILLMACRO]` and
  `LOAD-RESELECT [cmr10 at 299.0pt]`; the existing
  `high_font_ids_do_not_shadow_interned_names` and `eqtb` rebuild test pass.
- Vendored dependency: MIT `lopdf 0.38.0`, crates.io checksum
  `c7184fdea2bc3cd272a1acec4030c321a8f9875e877b3f92a53f2f6033fdc289`,
  selected only by `[patch.crates-io]`. The lockfile has no registry
  source/checksum for it. Diff against the local crates.io 0.38.0 source is
  limited to `src/parser/mod.rs`, `src/object.rs`, `src/xobject.rs`;
  `LICENSE`, upstream version and all other files are unchanged. The source
  `copy_real` formatter is unchanged; only the `Object::Real` call sites stop
  narrowing to `f32`. No version bump or dependency-feature change.

## Tests and logs

- Final full `cargo test -j1 -p lrs-vm -p lrs-kpse`: **490 passed, 0 failed,
  17 ignored**; 188 library, 254 PDF shipout, 25 format (+2 ignored), 12
  kpse + 1 kpse oracle, 4 driver, 4 glyph (+1 ignored), 2 trace; all **335**
  committed gates and format-reload equivalence.
  Log: `/home/philip/Developer/latex-rs-artifacts/core-pdf-integration-2026-11-13/logs/cargo-test-full.log`.
- Targeted, fresh 32: `actual_real_format_map_and_primitives`,
  `real_format_writes_raw_utf8_bytes` (raw and escaped UTF-8, byte file
  exact), `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime`;
  retained 31: map and runtime-reset tests. All pass; logs in the same
  directory as `targeted-*.log`. The retained 31 write probe emits legacy
  ASCII `T^^c3^^a4ckstr^^c3^^b6m`, while fresh 32 emits the source UTF-8
  bytes, confirming the footer contract is fresh-only.
- Included and passing in the full suite: `loaded_format_runs_everyjob_before_main_input`,
  margin-query/protrusion unit and three gated traces,
  `m316-type1-builtin-dup` positive Type1 grammar, and
  `pdf_copied_real_precision_matches_pinned_pdftex`.
- `cargo test -j1 --workspace --no-run`: all native and legacy crates compile
  with the vendored `f64` lopdf. No duplicate full legacy campaign was run;
  the parent legacy tests already passed this dependency.
- `bench/texbench` tests: **63 OK, 1 skip** (pinned PyMuPDF/Pillow/pikepdf/
  fonttools). The compression-only change passes gate+target; the
  one-pixel/one-level negative control still fails the gate. Log:
  `.../logs/texbench-tests.log`.
- PRIMITIVES render-only regeneration produced no diff. The status line
  remains 511 implemented / 43 missing; the raw `--list-primitives` list also
  contains the control-space name, which the current status generator's
  whitespace filter excludes. No primitive status change was forced.
- Build/test TMPDIR was `/home/philip/.cache/latex-rs-build-tmp`; release
  proof binary `target/release/lrs-vm` (4,029,408 B, SHA256
  `456a7953c542e7e6f0c487874729845a090c0e1ab6dc02b994a599ed66394e68`).

## Selected real papers

Run once through the existing texbench harness, unmodified/default variant,
shared compile fixes, frozen `SOURCE_DATE_EPOCH=946684800`, `TZ=UTC`,
`LC_ALL=C`, 120 s process timeout, fresh schema-32 format, reference pass
count and external outputs replayed. Report:
`/home/philip/Developer/latex-rs-artifacts/core-pdf-integration-2026-11-13/papers/attention-higgs-resnet/report.json`.

- **Attention** (`1706.03762v7`, tree `9a6277...`): 15 pages, 2/2 passes,
  **gate + target + every-pass aux pass**; all 15 rasters exact at 144 dpi
  (0 changed pixels); no compile fixes or external tools. Whole-file bytes
  remain informational.
- **ResNet** (`1512.03385v1`, tree `3d6427...`): 12 pages, 3/3 passes,
  exit 0 and no `!` diagnostics; per-pass aux equal. Gate/target still fail
  on pages 1 and 11 from line breaking: page 1 keeps `and` plus `http:` on
  the footnote line (13.68 bp displacement), page 11 hyphenates `submitted`
  where the reference keeps it whole (227.08 bp). No paper acceptance claim.
- **Higgs** (`1207.7214v2`, tree `a2e530...`): 41 pages, 3/3 passes, exit 0
  and no `!` diagnostics; no NBSP/old-format or font-namespace/parser error
  appears in the candidate logs. Gate/target/near and aux still fail: pages 14 and 17--23 have
  float/figure text/glyph/raster differences, several pages have link
  destination differences, and the `.aux` differs only at byte 36,902
  (ordering of `\def\@LN@column` against `\bibcite{paper2012prd}`). One
  recorded compile fix plus 15 staged EPS-to-PDF conversions; no external
  tools. Not forced to a gate pass.

## Limits and review notes

- Bounded integration only: no BERT/all-13/100-document campaign, broad
  fuzz/malformed/adversarial corpus, benchmark, or genuine format rebuild.
  Remaining ResNet line-break and Higgs float/figure/aux gaps are genuine.
- The ResNet template-debt change is **unreviewed**. Canonical tex.web §768
  zeroes `align_state` when an `<u_j>` template ends; this branch retains the
  entry brace debt instead. Passing ResNet or the unit test does not prove
  the general state is correct. The parent's skeptical Sol review must trace
  the first divergence, nested templates and argument braces. This
  integration did not alter the fix because it merged without conflict.
- No PLAN/MANAGER-NOTES, normalizer, prelude, package, paper, calibration or
  stub changes. No PR, no main/trial merge. Raw evidence stays on the home
  filesystem under
  `/home/philip/Developer/latex-rs-artifacts/core-pdf-integration-2026-11-13/`.
