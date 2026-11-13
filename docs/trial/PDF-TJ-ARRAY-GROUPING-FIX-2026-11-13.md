# PDF TJ-array grouping fix (2026-11-13)

Status: **the remaining TJ-array grouping target differences in 2611.14492,
2611.14514 and 2611.14032 are fixed.** All three now pass the unchanged
public strict PDF gate, the unchanged target (canonical page content) and the
complete every-pass auxiliary check on fresh source-only replays.

Actual UTC read first: `2026-11-13T14:07:19Z`. The locked campaign ran
`2026-11-13T14:07:19Z`-`14:10:09Z` serially (3 cases, 10 passes, 121
candidate pages). Campaign walltimes are not performance claims.

This is a three-case targeted replay, not a fresh 49/11/100 combined result
and not a reacceptance of any old passing paper. No engine format rebuild was
needed: this is a runtime PDF-writer state correction and schema 32 is
unchanged. No comparer, tolerance, golden, normalizer, prelude, source,
package, reference artifact, PLAN or MANAGER-NOTES file was changed.

## Exact source rule

`pdf_begin_string` switches on the **internal font number**:

```pascal
if (not gen_faked_interword_space and pdf_f <> f) ... then begin
    pdf_end_string;
    pdf_set_font(f);
end;
```

(`.spec/pdftex.web:16255-16260`; canonical WEB SHA-256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.)

`pdf_f` and the internal `f` are TeX font numbers. They are not the PDF
resource number: `pdf_init_font` deliberately shares one PDF font object
between TFM names at different sizes and between a base font and its
automatically expanded variants (`pdftex.web:16115-16160`). `pdf_set_font`
prints `Tf` only if the shared resource `k` and raw `font_size[f]` changed
(`pdftex.web:16172-16197`). Therefore two distinct internal fonts can share
`/F<resource>` and the same raw size, and their junction must still close the
current TJ array **without printing `Tf`**.

The engine's `ContentBuilder` was given only the canonical PDF resource
number, so it treated such a junction as the same font and kept one array.
That is the complete first observed difference in all three papers: the
glyph stream, positions, fonts, page count, raster and every auxiliary byte
were already correct; only the array boundary was missing.

TeX itself keeps `\font` definitions with the same TFM name and size but
different areas distinct, because `new_font` compares both name and area
(`tex.web:23408-23418`). This is the mechanism reproduced by the permanent
fixture.

## Minimal engine fix

Commit `64c97fbb3768dd169adfd7a7dad1e26446eebd0a`:

- `ContentBuilder` now tracks the source's internal font identity (`pdf_f`)
  separately from the canonical `/F<resource>` and raw size.
- `pdf_begin_string` closes the TJ array on any internal-font change, then
  calls the resource/size `Tf` emitter, matching `pdf_end_string;
  pdf_set_font(f)`.
- The source's third text-position condition,
  `get_font_auto_expand_ratio(f) <> get_font_auto_expand_ratio(pdf_f)`
  (`pdftex.web:16293`), is now represented explicitly. The existing octal
  `32768` TJ threshold, current-font-relative `divide_scaled`, `s_out`
  rounding, `adv_char_width` and automatic-expansion `Tm a` paths are
  unchanged.
- Callers pass the internal `FontId`; the emitted `Tf` operand still uses
  the canonical resource, so font objects, subset tags and resources are
  untouched.

No case, word, font-name, filename or paper special case was added; no
comparison normalization, forced compression or target rewriting was used.

### Permanent live-oracle fixture

`crates/lrs-vm/tests/pdf/m3-tj-internal-font.tex` defines `cmr10` twice at
10pt, once in the normal area and once as `./cmr10` with the committed
`m3-tj-internal-font.d/cmr10.tfm`. The two are distinct internal fonts but
share `/F1`, same size and same ratio. The fixture also covers the
neighbours: the same pair at 20pt, a real 10pt/20pt size change that still
prints `Tf`, and a repeated single internal font that must stay in one
array.

Committed oracle `m3-tj-internal-font.pdf` (pinned pdfTeX 1.40.29) contains:

```text
[(AB)]TJ [(CD)]TJ [(EF)]TJ ... [(AB)]TJ [(CD)]TJ/F1 19.9253 Tf [(EF)]TJ
... [(AB)]TJ [(CD)]TJ [(EF)]TJ/F1 9.9626 Tf ... [(ABCD)]TJ
```

The retained pre-fix baseline binary emits `[(ABCDEF)]TJ` on the first line
instead. The new integration test is green on the fixed code. Test suite on
the final source, `cargo test -j1 -p lrs-vm -p lrs-kpse`:
**525 passed, 0 failed, 21 ignored** (the prior count was 523/0/21; the two
new tests are the unit regression and the live-oracle fixture).

## Source-only replay

- Engine commit: `64c97fbb3768dd169adfd7a7dad1e26446eebd0a`.
- Retained debug binary: `/var/tmp/lrs-tj-build/debug/lrs-vm`, 63,541,296
  bytes, SHA-256
  `b49e8e86b8ef8403f6cfc97bd8cf0c1d23958720ed39f69064291ce336b0fcff`.
- Genuine schema-32 format:
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`,
  header `LRSFMT01`, schema 32.
- Frozen environment: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`; 120 s per
  pass; serial cases.
- Candidate argv, unchanged through `texbench.runner.resolve_candidate`
  (label `vm`): `lrs-vm -no-shell-escape -fmt=... -interaction=nonstopmode
  {main}`. Candidate external-tool runs: 0.
- Fresh public `texbench.prepare` trees; each prepared tree hash equalled the
  pinned pristine source. `compile_fixes=[]`, `replacements=[]`,
  `converted_eps=[]`, `latin_modern_injected=false`. Candidate initial
  auxiliary files equalled source-owned files; no output PDF was seeded.

Reference side: immutable stage-3 arXiv intake, verified before and after,
never recompiled (`source-lock.json` `cc331f38...`, `reference-results.json`
`f3c9011d...`, stage-3 commands `6e214bb6...`, inventory
`f04ceb8f...`, raw manifest `b6445cdb...`). Locked passes/pages:
14492=4/27, 14514=3/55, 14032=3/39 (total 10/121).

## Actual results

| id | pages | passes | gatePDF | target | every-pass aux | full pass | candidate PDF SHA-256 | bytes (ref) | pass walltimes (s) |
|---|---:|---:|---|---|---|---|---|---:|---|
| 2611.14492 | 27 | 4 | pass | pass | pass (4/4) | pass | `8b73306bc142dd113df0a230a7766d97036da7643e0d87db2373f77f9b3c5fc9` | 1,036,424 (1,036,446) | 13.713/14.049/15.936/15.235 |
| 2611.14514 | 55 | 3 | pass | pass | pass (3/3) | pass | `a8e0f5caf818dc9639aa99b7c4a1631050f38850b63b387588817b5148823f52` | 1,403,555 (1,403,540) | 18.187/19.939/18.841 |
| 2611.14032 | 39 | 3 | pass | pass | pass (3/3) | pass | `514b075bbb80cf458e7994aece17f508d7d929c2b44f53b2d2cf04cd3d965567` | 306,649 (306,564) | 6.161/6.176/6.178 |

Counts: 3 selected / 3 measured; 10 candidate passes / 121 candidate pages;
0 engine failures/timeouts; 0 candidate TeX error lines; 3 valid PDFs with
the locked page counts; **3/3 strict-gate passes; 3/3 target passes; 3/3
every-pass auxiliary passes; 3/3 full passes**; 0/3 byte-identical PDFs
(informational only). Every target page is canonical-content identical.

Every locked external `.bbl` was installed after its pass and before that
pass's auxiliary snapshot through the public `texbench.build` path
(`run_tools=False`). The exact bytes are present in the same-pass snapshot:

| id | bbl bytes | bbl SHA-256 | install passes |
|---|---:|---|---|
| 2611.14492 | 10,731 | `95e6e0d7f637bd18cfa759278c98a5cbe7bf0c10b3cdeeef42d0f4304d31241f` | 1-4 |
| 2611.14514 | 28,978 | `32d0a224487f55d60891a4af84fdbe0d45748398d5495677f8810476d8ee2c6c` | 1-3 |
| 2611.14032 | 12,323 | `0cd337c9adaa443eac1a828bf2971f495006c097824c20a4dd5de7a6472701c0` | 1-3 |

All 30 per-pass candidate auxiliary files (3 suffixes x 10 passes) are exact
in presence, bytes and SHA-256 against the immutable reference snapshots.
Final auxiliaries are also byte-equal. No candidate pass was skipped or
synthesized.

### Per-pass auxiliary hashes

`2611.14492` (`main.aux`; `.bbl` and `.out` are the same bytes at every pass,
listed above / below):

| pass | `main.aux` bytes | `main.aux` SHA-256 | `main.out` SHA-256 |
|---:|---:|---|---|
| 1 | 31,442 | `81dcfcf75991afd353b716f8aa7f55fcc20de55b94da4ecd251661b8f6d744c7` | `a3a76df2e56353ffdd1b6dff7a4bcfe7fb509d9e6a57201000f56c22f97b76ef` |
| 2 | 34,319 | `c0ef5c8460313fe121e11ecd367a1923cfe3fae16b4704e7952b8d4af7163cc9` | `a3a76df2e56353ffdd1b6dff7a4bcfe7fb509d9e6a57201000f56c22f97b76ef` |
| 3 | 34,319 | `7b2a908aa568c9637aa90bc8875cabd0c7e9a3c0c5e25ec3b14edc21ed9590d5` | `a3a76df2e56353ffdd1b6dff7a4bcfe7fb509d9e6a57201000f56c22f97b76ef` |
| 4 | 34,319 | `7b2a908aa568c9637aa90bc8875cabd0c7e9a3c0c5e25ec3b14edc21ed9590d5` | `a3a76df2e56353ffdd1b6dff7a4bcfe7fb509d9e6a57201000f56c22f97b76ef` |

`2611.14514`:

| pass | `main.aux` bytes | `main.aux` SHA-256 | `main.out` bytes / SHA-256 |
|---:|---:|---|---|
| 1 | 68,721 | `8ad2ef00a5cd1f0db1fba0809f52a00945eae7b04afc48896d42638b5bf7162d` | 9,007 / `4fe52367201ba74aa8aaa1d16b441644ad4563da11af278d6a254619be1c5491` |
| 2 | 76,545 | `26d534b27c5214f2aa3f967502d6c35f1fafc376dd26d3d58d77c563f883796f` | 9,007 / `4fe52367201ba74aa8aaa1d16b441644ad4563da11af278d6a254619be1c5491` |
| 3 | 76,545 | `26d534b27c5214f2aa3f967502d6c35f1fafc376dd26d3d58d77c563f883796f` | 9,007 / `4fe52367201ba74aa8aaa1d16b441644ad4563da11af278d6a254619be1c5491` |

`2611.14032` (source-owned `.bbl` is the installed external bytes):

| pass | `leonelli-weightlifting.aux` bytes | `leonelli-weightlifting.aux` SHA-256 | `.out` bytes / SHA-256 |
|---:|---:|---|---|
| 1 | 37,211 | `b3376feaf33c0a7451ba5ba53f965010c48f1aaed93fac8bcfae967825d0dbc6` | 7,340 / `5b31da01b5bf56c25dcacbe9191da819f2c35cef495ae92385602dd88b30d671` |
| 2 | 37,212 | `34b63497b1a47baa2296601b74857e0099bb9d9244a9186392f551eacef3172d` | 7,340 / `5b31da01b5bf56c25dcacbe9191da819f2c35cef495ae92385602dd88b30d671` |
| 3 | 37,212 | `34b63497b1a47baa2296601b74857e0099bb9d9244a9186392f551eacef3172d` | 7,340 / `5b31da01b5bf56c25dcacbe9191da819f2c35cef495ae92385602dd88b30d671` |

## First-difference before/after

- 14492 p4: reference `-307 (On)] TJ [-271 (I)] TJ /F101 7.9701 Tf` vs old
  candidate `-307 (On) -271 (I)] TJ /F101 7.9701 Tf`. The new candidate has
  the reference boundary.
- 14514 p2: reference `(same) -247 (evidence.)] TJ [-332 (C)] TJ /F152
  7.1731 Tf` vs old candidate `(evidence.) -332 (C)] TJ`. The new candidate
  has the reference boundary.
- 14032 p1: reference `(to) -289 (the)] TJ [-288 (117)] TJ ... Tm [(,)]` vs
  old candidate `(the) -288 (117)] TJ`. The new candidate has the reference
  boundary and the entire page 1 canonical content is now identical.

All three first differences are the same source rule; the glyph identity and
positions were already equal, as the strict gate and 144 dpi rasters
confirmed.

## Artifacts

Committed (this directory): `run_tj_recheck.py`, `engine.json`,
`run-lock.json`, `results.json`, `SHA256SUMS` (excludes itself).

Raw evidence outside git
(`/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-tj-recheck-2026-11-13/`):
per-case fresh prepared/candidate trees, PDFs, per-pass logs, every-pass
candidate and reference auxiliary bytes, `aux-index.json`, `case.json`,
`diff/`, `engine.json`, `run-lock.json`, `results.json`, `raw-sha256.txt`.
Raw manifest: **291 files, 0 self-entries**, SHA-256
`f01754a7da90ab6a94791eec6c8111cc81621e66ff2f06a33ae2eb98a711db93`.

## Not claimed

- Not a fresh 49/11/100 combined corpus result; only the three affected
  papers were rerun. Old passing papers and the other stage-3 residuals were
  not rerun.
- Not byte-identical PDFs; `byte_equal` is informational. No schema, format
  or golden change was needed.
- No review has yet judged this delta. It is one coherent feature commit on
  `t3/pdf-tj-array-grouping`, with the permanent RED-to-green live-oracle
  fixture described above.
- No PR, new worktree, main/trial/master/sibling push, or import of the
  unmerged letterspacing/schema-33 work.
- Campaign walltimes are debug-binary measurements, not performance data.
