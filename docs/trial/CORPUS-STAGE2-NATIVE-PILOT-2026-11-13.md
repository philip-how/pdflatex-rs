# Stage-2 native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for the 12 NEW
stage-2 reference-ready documents.**  All 12 engine runs and all 12
every-pass auxiliary comparisons completed; 11 of 12 PDFs received a
gate/target verdict.  **7/12 pass the strict gate, normalized target and
every-pass auxiliary check; 4/12 are genuine gate/target differences; 1/12 is
a public-comparer inspection-budget block, not a pass or a fail.**

This is a measurement pilot, not a fix, milestone-4 acceptance or a
100-document claim.  No engine, harness, Cargo, vendor, package, source,
golden, normalizer, PLAN or MANAGER-NOTES file was changed.  No build or
format rebuild was run.  The existing 21 accepted reference-ready cases and
the five smoke fixtures were not rerun.

Actual UTC: initial check `2026-11-12T22:57:10Z`; first pilot run about
`23:03Z`; the repeat determinism run was `23:07:53Z`-`23:09:50Z`; report and
checksums were written before `23:25Z`, well inside the `00:40Z` checkpoint
and `00:55Z` hard stop.  Campaign walltimes are not performance claims.

## Actual result

| scope | actual |
|---|---:|
| stage-2 reference-ready documents selected | **12** |
| native engine runs | **12** |
| candidate PDFs valid (PyMuPDF + pikepdf, page count) | **12** |
| every-pass auxiliary pass (SHA-256, all files) | **12 / 12 cases, 38 / 38 passes** |
| PDFs with a gate/target verdict | **11** |
| gate + target + aux pass | **7** |
| gate/target difference | **4** |
| comparer inspection-budget block | **1** |
| candidate errors/timeouts | **0** |
| candidate final-log error lines | **0** |
| byte-identical PDFs | **0 / 11 compared** |
| not run | **0** |
| pages locked / candidate pages emitted | **289 / 289** |
| pages with a gate/target verdict | **209** (289 minus the 80-page budget-blocked case) |

The stage-2 native actual pass count is **7/12** on these distinct new cases.
It is not the 33-document reference-ready total, not the old 13-case campaign
and not a claim about the five generated smoke fixtures.

## Runtime and source provenance

- Worktree: `/home/philip/.t3/worktrees/latex-rs/t3-7590a7dd`, branch
  `t3/stage2-native-pilot`, starting head
  `5f945e5124c210d6c396640600217c1c6692a3ec`; author Philip Howard
  `<161447541+philip-how@users.noreply.github.com>`.
- Runtime: **retained reviewed release**
  `/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-target/release/lrs-vm`,
  **4,029,680 bytes**, SHA-256
  `76fd59affe5dec18b4ab9b869dedb52084391b18dee8f3604c866353cc09a01a`.
- Format: **genuine retained schema-32 format**
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  **11,326,128 bytes**, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
- Source/runtime proof: `git diff c8e214e..5f945e5 -- crates/lrs-vm/src
  crates/lrs-kpse/src vendor Cargo.toml Cargo.lock` is empty (no output).
  The pilot added only `docs/trial/` report files; no crate, vendor, Cargo,
  script, harness or source file changed.
- Inputs: exactly the 12 pinned stage-2 `reference_ready` sources.  All 12
  archive SHA-256 values, source-tree hashes, prepared-tree hashes, reference
  PDF hashes and reference final auxiliary hashes were re-verified before and
  after the run.  Every prepared tree hash equals its pinned source tree hash
  (`variant = unmodified`; no lmodern injection, no `--prepared` variant, no
  compile fix, no EPS staging, no source edit).
- Reference artifacts are the immutable stage-2 intake
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/`:
  retained pass schedule, every-pass auxiliary hashes, external-tool outputs,
  PDF hashes and logs.  The 12 stage-2 reference cases were **not rerun**;
  only the separate minimal reproduction below was compiled with the same
  pinned pdflatex.  The reference intake hashes are the published ones:
  `source-lock.json 1ebae35c...`, `reference-results.json f691c42e...`,
  `reference_inventory.py 392b2c0a...`, `commands.sh 588d55d4...`.
- Reference protocol remains pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026),
  `-no-shell-escape -interaction=nonstopmode -halt-on-error -file-line-error
  -recorder -synctex=1`, 2-4 passes, `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`.

## Method

- Report-local driver:
  `docs/trial/corpus-stage2-native-pilot-2026-11-13/run_native_pilot.py`.
  It uses the public `texbench.build.build`, `texbench.prepare.prepare`
  (`variant="unmodified"`) and `texbench.compare.compare_pdfs` (strict gate,
  normalized target, 144 dpi, font outlines, media boxes, links, annotations,
  paths, images, document semantics).
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -interaction=nonstopmode {main}`.  No shell
  escape.  Serial cases, 120 s per engine pass.
- The reference pass count and external `.bbl` outputs were reused from the
  immutable reference results.  The candidate ran exactly the same pass count
  and received the same `.bbl` bytes after the same pass numbers.  No candidate
  external tool was run.
- Auxiliary comparison is the harness's every-pass snapshot check by exact
  SHA-256 over `.aux/.toc/.lof/.lot/.out/.bbl/.idx/.ind/.bcf/.nav/.snm`
  after every pass, not only the final pass.  Final auxiliary files were also
  byte-compared with the retained reference files.
- PDF validity was checked independently (PyMuPDF and pikepdf open, no
  password, no repair, nonempty, page count agreement) before comparison.
- Candidate warning and error lines were recorded separately.  A passing
  comparison does not hide warnings; a log error or invalid PDF is not a pass.
- Raw candidate work, every-pass logs, PDFs, full compare reports and aux
  evidence are outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/`.

## Per-case result

`ext` is the retained reference external bibliography: `bibtex` (six),
upstream `.bbl` (three), or none (three).  `aux` is every pass, every
auxiliary suffix.

| id (arXiv) | class | pages | passes | ext | gate | target | aux | status | first divergence |
|---|---|---:|---:|---|---|---|---|---|---|
| 2611.14517 | amsart | 80 | 3 | none | n/a | n/a | pass | **comparison_error** | public comparer semantic-graph budget; no gate/target verdict |
| 2611.14465 | article | 19 | 3 | upstream `.bbl` | pass | pass | pass | **passed** | none |
| 2611.14469 | article | 27 | 2 | upstream `.bbl` | pass | pass | pass | **passed** | none |
| 2611.14480 | article | 6 | 4 | bibtex | fail | fail | pass | **different** | p5 line break / hyphenation |
| 2611.14043 | article | 5 | 3 | bibtex | fail | fail | pass | **different** | p5 line break / hyphenation |
| 2611.14464 | amsart | 14 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.14333 | article | 23 | 4 | bibtex | fail | fail | pass | **different** | p8 line break / hyphenation |
| 2611.14123 | article | 24 | 3 | upstream `.bbl` | pass | pass | pass | **passed** | none |
| 2611.14248 | amsart | 30 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.14483 | article | 10 | 4 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14125 | article | 26 | 4 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14515 | article | 25 | 4 | bibtex | fail | fail | pass | **different** | p15 one-quantum vertical position |

All 12 candidate engine exits were 0 and all 12 candidate PDFs were valid.
Candidate final-log lines matching `!`, `file:line`, `Fatal error`,
`Emergency stop` or `Runaway argument` were zero in every case.  Candidate
warning counts (harness final-log extract) were 0-13; reference warning
counts were retained separately.  Warnings were not used as acceptance.

## First divergences (failing cases)

Only the first comparer-reported divergence is described.  It is **not**
claimed to explain every later difference, and no all-pages exactness is
claimed from one sample.  No gate normalization, object-number alias,
resource-name alias or compression exemption was applied.

1. **2611.14043, p5 (BibTeX, 3 passes).**  The first gate difference is the
   bibliography paragraph for `rix2001perceptual`.  Reference breaks before
   the quote: line 1 ends `... et al.,`; candidate line 1 ends
   `... et al., “Per-` and hyphenates the quotation.  Gate counts on p5:
   118 `glyph_style`, 2 `text`, 4 `glyph_position`, 1 raster-different page.
   The font outline inventory is the same (NimbusRomNo9L-Medi/Regu/ReguItal;
   no `fonts` count).  The glyph-size values are consistent with the two
   different microtype expansion/line sets (reference 9.0556 vs candidate
   8.8763 on the first affected glyphs); this is not a missing font and is not
   proven to be the sole cause of the line-break difference.  Raster changed
   fraction 0.0040, near-pass true.  Target p5: 4269 vs 4271 tokens, first
   differing byte 17857.  Aux: 3/3 pass, 0 differences.
2. **2611.14333, p8 (BibTeX, 4 passes).**  The first gate difference is a
   figure-caption line.  Reference ends the line `... the share`; candidate
   ends `... the share of` and moves `“both are bad” ...` to the next line.
   Gate counts on p8: 235 `glyph_style`, 2 `text`, 1 raster-different page
   (changed fraction 0.0086, near-pass true); no font-inventory difference.
   Target p8: 1542 vs 1548 tokens, first differing byte 480.  The target
   stream also differs later on p15 (1719 vs 1719 tokens, first byte 6203)
   although p15 has no counted gate difference; that later page is not
   interpreted.  Aux: 4/4 pass, 0 differences.
3. **2611.14480, p5 (BibTeX, 4 passes).**  The first gate difference is a
   bibliography line.  Reference line 2 ends `... 2025. Findings`; candidate
   line 2 ends `... 2025. Find-` and hyphenates `Findings`.  Gate counts on
   p5: 253 `glyph_style`, 11 `text`, 60 `glyph_position`, 1 `link`,
   1 `pdf_envelope`, 1 raster-different page (changed fraction 0.0120,
   near-pass true); no font-inventory difference.  The link and envelope
   details are beyond the comparer's 80-detail cap and are **not**
   interpreted; they remain part of the failed gate.  Target p5: 2662 vs
   2664 tokens, first byte 5790; target p6 also differs (1272 vs 1272 tokens,
   first byte 345) with no p6 gate count.  Aux: 4/4 pass, 0 differences.
4. **2611.14515, p15 (BibTeX, 4 passes).**  The first gate difference is
   111 `glyph_position` records on the Figure 7 caption first line, all
   `+0.001007080078125 bp` in y (reference `458.0220031738281`, candidate
   `458.02301025390625`).  The raster is exactly equal (0 changed pixels).
   Target p15: 1340 vs 1340 tokens, first differing byte 1636.  Gate fails
   only because the strict 0.001 bp tolerance is exceeded by about
   7e-6 bp; the pilot does not relax it and does not claim a proven formatting
   root.  Aux: 4/4 pass, 0 differences.
5. **2611.14517, 80 pages (no external tool, 3 passes).**  Candidate engine
   exit 0, PDF valid (80 pages, 2,132,996 bytes, SHA-256
   `9e0ef31e58196ebee76f4fa67fe050134029e767f3742e6a0f3c386e09c4af86`),
   aux 3/3 pass.  The public comparer then raised
   `ValueError: PDF semantic graph exceeds inspection budget` before returning
   gate/target.  This is a comparer inspection limit, not a native error and
   not a pass.  No weaker comparer, page-range substitution or budget change
   was used; the case has **no gate/target verdict** and no font/envelope
   claim.

## Minimal reproduction (diagnostic only, not a 13th case)

The 14043 line-break class reproduces cheaply in a 565-byte source using the
pinned document's `spconf.sty`, `microtype`, `\ninept` and `\sloppy`, with one
bibliography item:

- committed source:
  `docs/trial/corpus-stage2-native-pilot-2026-11-13/repro-linebreak-14043.tex`
- raw evidence:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/repro-linebreak-14043/`
- reference: line 1 `Antony W Rix, ... et al.,`; line 2
  `“Perceptual evaluation ...`; candidate: line 1
  `Antony W Rix, ... et al., “Per-`; line 2 `ceptual evaluation ...`.
- `gate_passed=false`, `target_passed=false`, `near_passed=true`; both PDFs
  valid, 1 page, 2 passes.  The same font outlines and the same microtype
  size difference appear.  This reproduces the 14043 first divergence, not
  automatically the 14333/14480 captions or the 14515 position quantum.

No fix was implemented.  The shared candidate root rank suggested by this
pilot (not proven for every case) is paragraph line breaking with
microtype/font-expansion/hyphenation inputs, with a separate one-quantum
vertical-coordinate case and a separate comparer-budget limitation.  The
pilot does not decide the root.

## Fonts, lmodern, TTF, object streams and compression

- **No font-inventory divergence was counted in the 11 PDFs that reached
  comparison.**  That includes the lmodern cases: 2611.14125 passed
  gate/target/aux with lmodern; 2611.14517 uses lmodern but its PDF
  comparison was budget-blocked, so there is **no lmodern font claim** for
  that case.
- The measured `times`/`inconsolata` cases had no counted font-inventory or
  outline-fingerprint difference in reference versus candidate.  This is not
  a general TTF support claim; no TTF-specific case was measured here.
- Letterspacing was not separately diagnosed.  The measured line-break cases
  include font-expansion size correlates, and no letterspacing root is
  claimed.  A separate letterspacing case would be required.
- Byte equality was 0/11.  All 11 compared candidate PDFs are larger than
  their reference PDFs, and reference PDFs use their own object/stream
  layout.  That is informational only under the PLAN; the strict gate and
  normalized target were still applied.
- No object-number/resource-name alias normalization was applied.  The
  14480 p5 `link` and `pdf_envelope` counts stay in the failed gate.  Nothing
  in this pilot is claimed to be explained by object streams, and the
  separate object-stream backend work was not polled, inspected or used.

## Verification and reproducibility

- 38/38 reference passes: candidate every-pass auxiliary SHA-256 maps equal
  the retained reference snapshots; final auxiliary bytes equal the retained
  reference final files.
- 12/12 source trees, prepared trees, source archives, reference PDFs and
  reference final auxiliaries re-hashed unchanged before and after the run.
  Post-run source hashes equal the input `filetree_sha256` values.
- Determinism check: the complete 12-case pilot was executed twice (the
  second run overwrote only candidate work, with the first run retained as
  `first-run-cases/`).  All 12 candidate PDF SHA-256 values and all final
  auxiliary hashes were identical across the two runs; all 12 statuses were
  identical.
- Binary and format hashes were re-checked before every case.  No sibling
  current build and no unreviewed output work was used.
- Source/runtime unchanged: `git diff c8e214e..5f945e5 -- crates/lrs-vm/src
  crates/lrs-kpse/src vendor Cargo.toml Cargo.lock` is empty.  The pilot
  branch adds only `docs/trial/` report files.
- Records: `verification.txt`, `engine.json`, `results.json`, per-case
  `case.json`, every-pass `engine-pass-*.txt`, `candidate/main.pdf`,
  `aux-diff/`, `diff/` and the repro are under the raw cache.  The raw
  evidence manifest (`raw-sha256.txt`, 867 files, excludes itself) has
  SHA-256 `89498176e1ff6c8d9df2e99d4a41b3f7d95e4c973c6731802511c6bef8fe6f85`;
  committed-artifact checksums are in `SHA256SUMS`.

## Not claimed

- Not all 12 PDFs got a gate/target verdict: 11 did; 2611.14517 was blocked
  by the public comparer's semantic-graph inspection budget.
- Not a 100-document milestone, not a 33-document native result, not the old
  13-case smoke/paper campaign, and not a pass-rate for other documents.
- Not a performance result: campaign walltimes and per-case times are not
  used as speed measurements.
- Not TRIP/e-TRIP, not whole-PDF byte identity, not a general font/TTF,
  object-stream or compression conclusion.
- No gate relaxation, normalization, alias, exemption, target-key
  substitution or document patch.  Failures remain failures.
- No engine/harness/Cargo/vendor/package/source/golden/normalizer/PLAN/
  MANAGER-NOTES change and no accepted old-21 case rerun.  No broad suite,
  benchmark, format rebuild or independent review launch was performed.
