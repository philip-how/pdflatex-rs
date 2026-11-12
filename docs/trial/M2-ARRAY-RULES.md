# M2 array/rule correction (2026-11-12)

Status: the ordinary LaTeX `array` failure exposed by `shor` is repaired at
the dispatcher, not by a package/name special case.  The exact extracted
array passage exits cleanly and matches pdfLaTeX at the strict PDF gate,
content-stream target, font/ToUnicode and auxiliary-file levels.  The actual
`shor` 3-pass run now finishes with **no TeX errors** and a 28-page PDF, but
the paper is still `different`: four pages expose two independent,
pre-existing layout defects described below.  This is not a paper gate pass
and not a corpus/benchmark claim.

## Source identity

| Item | Value |
| --- | --- |
| branch/ref | `t3/fix-math-array-rules` |
| source fix | `5c6e7b6` (`fix(vm): allow \vrule in math mode`) |
| regression tests | `d00cf4b` (`test(vm): gate math rules and ordinary array row endings`) |
| merged trial parent | `00df138af530574b67e3241965bab261a09df143` (`origin/tex-engine-trial`; ancestor, 0 behind at fetch) |
| parent before work | `00df138` |
| schema | **31**, unchanged; no serialized layout or primitive changed |
| retained format | `/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`, 11,325,970 bytes, SHA-256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769` (reused; no fresh format needed) |
| release binary | `target/release/lrs-vm`, 3,977,240 bytes, SHA-256 `5628d61b0c38a19ca92d168bca066d56d3574aa702181ee5042bcad73ff2e9e0` |
| oracle | pinned pdfTeX 3.141592653-2.6-1.40.29 (TinyTeX, TeX Live 2026) |
| canonical WEB | `.spec/pdftex.web` SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` |

## Root cause and source contract

`tex.web` §1074 puts all ordinary rule building in one main-control case:

```text
vmode+hrule,hmode+vrule,mmode+vrule: tail_append(scan_rule_spec);
```

Only `vmode+vrule` is in the `back_input; new_graf(true)` list (§1074 and the
`Cases of |main_control| that build` paragraph preamble); `mmode+vrule` is
legal and appends the rule directly to the current math list.
`scan_rule_spec` (§645) fills `width=default_rule, height/depth=null_flag`
for `\vrule`; running dimensions are then resolved by packing exactly as for
any other rule.

Our `dispatch.rs` sent `VRULE` in `MMODE` to `illegal_case()`, producing
`! You can't use \vrule in math mode.`  The ordinary array path reaches that
branch through `array.sty`:

```text
\@xargarraycr#1{...\gdef\do@row@strut{\@tempdima#1...\vrule...}...
  \ifnum\@multicnt>\z@ \do@row@strut\fi\cr}
```

The `\\*[.5ex]` row ending executes `\do@row@strut` while the last cell is
still in math mode, so the requested `\vrule` is a math-list rule.  Rejecting
it also injected TeX's recovery tokens, which caused the following repeated
`Missing number` / `Illegal unit of measure` diagnostics at `main.tex:473`.

The fix is the narrow source-faithful branch: `vmode` keeps the existing
paragraph-start recovery; `hmode` and `mmode` both call `append_rule()`.
`append_rule` already had the correct `prev_depth`/`space_factor` side
effects (none in math mode) and `scan_rule_spec` already matched §645.
No alignment, array, package or PDF code was special-cased.

## Regression coverage added

- `crates/lrs-vm/tests/trace/13-math-vrule.tex` + live-normalized `.log`:
  inline and display math with default, width-only and explicit
  height/depth rules, plus a `\showlists` of a rule inside display math.
  Passes `scripts/vm-diff.sh` against pinned pdfTeX and is in `PASSING`
  (330 gated trace names, up from 329).
- `crates/lrs-vm/tests/pdf/s3-math-rules.tex` + committed oracle
  `tests/pdf/oracle/s3-math-rules.pdf`: one page covering inline/display
  rules and a restricted display `\halign` whose math cells contain rules
  and whose `\noalign` contains `\vskip`/`\hrule`.  New normal-suite test
  `math_mode_rules_inline_display_and_restricted_halign_match_pdftex` checks
  page count, media, normalized streams, 144 dpi raster and fonts/ToUnicode.
- `crates/lrs-vm/tests/array_rules.rs` (ignored, real format): the exact
  extracted `shor` array source, plus a neighbouring document with inline
  and display rules, restricted `array`, tabular, `\multicolumn{1}{c}{}` and
  `\\*[.5ex]` / `\\[2pt]` row spacing.  Both probes pass against live pinned
  pdfLaTeX oracle PDFs under `LRS_REAL_FORMAT` and the existing
  `scripts/pdf-verify.py` / `scripts/pdf-fonts.py` gates.

## Exact extracted-array acceptance

Source: `docs/trial/CORPUS-READINESS-2026-11-12/03-shor-array/array.tex`
(exact `main.tex:471-480` passage).

Before the fix, current native source plus retained schema-31 format
reproduced the report: candidate exit 1, first error
`! You can't use \vrule in math mode.` at the `\\*[.5ex]` row, followed by
`Missing number` / `Illegal unit of measure` repeats
(`/tmp/opencode/array-repro/pass1.log`).

After the fix:

- candidate exits 0 and writes 1 page; zero `^!` diagnostics;
- `texbench compare` gate **pass**, target **pass**, near pass,
  `visual_exact=true`, `structure_exact=true` at 144 dpi;
- `scripts/pdf-verify.py`: 1 page, media, normalized streams, 144 dpi raster
  match; `scripts/pdf-fonts.py`: identity/encoding/widths/ToUnicode match;
- `.aux` is byte-identical (`\relax` and `\gdef \@abspage@last{1}`);
- reference PDF SHA-256 `856e3aa7...`, candidate `6987ff56...`; byte
  difference is only PDF container/object numbering, not gate content.

## Actual `shor` 3-pass status

Command: unmodified `texbench run --candidate vm --suite all --cases shor`,
frozen `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, 3 passes,
retained format above.

- Candidate exit 0 on all 3 passes; reference 3 passes; both **28 pages**.
- Candidate error count: **0** in every pass (previously the first array
  error at `main.tex:473`).  Final `main.aux` SHA-256 matches the reference
  (`3fb89421...`), so the paper's reference/label data converges.
- Strict gate still **fails** (0/1), target differs on pages **2, 3, 17, 20**;
  the other 24/28 page content streams are token-identical.  Pass 1 `.aux`
  differs only because `\newlabel{logintegral1}` lands on page 21 instead of
  22 (`first_different_byte=2852`); passes 2–3 converge.
- Page 3's only content difference is the paragraph tail carried over from
  page 2; the target-identical pages include the array displays at
  `main.tex:471` and `:998/:1009`.  This is evidence the array/rule/row path
  itself is no longer the blocker, not a whole-paper raster claim.

### Smallest remaining blockers (independent of array/rules)

1. **Opening-quote word hyphenation in ordinary prose (pages 2–3).**
   The candidate breaks before the word at
   `main.tex:174-176` (`not ``physical,''`) instead of taking the valid
   `phys-` hyphenation point that pdfLaTeX chooses.  Minimal live repro
   `/tmp/opencode/shor-linebreak/para.tex` reproduces the exact page-2
   paragraph with no math or alignment; replacing the quoted occurrence by
   plain `physical` makes the two engines match line for line.  Hyphenation
   points themselves agree (`\showhyphens` output is identical).  Next
   slice: paragraph line breaking across an opening-quote ligature / word
   start; this is hyphenation scope, not align/math/rule scope.
2. **Display-math vertical metrics and large delimiters (pages 17, 20).**
   Page 17 shows a uniform `+0.835 pt` vertical displacement of the
   equation (5.5) group together with text/path differences; page 20 shows a
   missing vertical-delimiter glyph (`U+20D3` combining vertical line
   overlay in extracted text), a `-8.966 pt` vertical shift and a
   glyph-style difference.  This is display math/delimiter construction,
   not array rows or `\vrule` scanning.  Next slice: display math
   delimiter construction and the abovedisplay/belowdisplay vertical
   accounting for these displays.

No page-specific fix, no golden normalization, and no fake gate pass was
introduced.  The full paper remains `different`; the extracted array and the
ordinary array/tabular/rule neighbours are exact.

## Independent date-fix validation

The small `00df138` date reload correction was rechecked on the final
binary/retained format with the harness's frozen environment (not a new
source implementation):

```text
texbench run --candidate vm --suite all --cases layout ricci \
  --format=/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt
```

Result: **2/2 gate passes, 2/2 target matches, 2/2 auxiliary passes**,
`perfect=true`.  `layout` 2 passes, `ricci` 2 passes; per-case aux SHA-256
pairs are equal (`layout.aux d4c2db48...`, `ricci main.aux 071e9517...`).
This closes both strict failures recorded in
`CORPUS-READINESS-2026-11-12.md` for the date defect.

## Tests and bounds

Full VM/kpse suite once after source completion, `cargo test -j1 -p lrs-vm
-p lrs-kpse`: **460 passed, 0 failed, 14 ignored** — 173 lib, 241 PDF, 330
gated traces, 23 format passed (+1 ignored), plus driver/kpse/doc tests.
The 14 ignored tests are the existing external-oracle/real-format families
plus the two new `array_rules` probes.  New trace and PDF fixture pass in
normal runs; the two real-format probes were also run explicitly with live
oracles and pass.  Schema 31 layout and retained format are unchanged.

Bounds: this change is limited to the `\vrule` mode dispatch and its
regressions.  No VF/font-path, `fonts.rs`, `pdf/`, shipout, CMaps, package
sources, goldens, normalizers, `PLAN.md` or `MANAGER-NOTES.md` changes.  No
new format was built because the serialized layout and primitive set are
unchanged.  The remaining `shor` mismatches are reported above; no broad
corpus/benchmark or 28-page raster claim is made.

## Evidence paths

- failing repro log: `/tmp/opencode/array-repro/pass1.log`
- fixed array pair: `/tmp/opencode/array-repro/{ref,cand}/`,
  compare `/tmp/opencode/array-compare2/report.json`,
  gates `/tmp/opencode/array-pdf-verify.log`,
  `/tmp/opencode/array-pdf-fonts.log`
- trace oracle diff: `/tmp/opencode/vrule-diff.log`
- real-format probes: `/tmp/opencode/array-rules-real-test.log`
- new PDF fixture test: `/tmp/opencode/math-rules-pdf-test.log`
- full suite: `/tmp/opencode/array-rules-full-suite.log`
- final release build: `/tmp/opencode/array-rules-final-build.log`
- `shor` 3-pass raw: `/home/philip/Developer/latex-rs-artifacts/array-rules-2026-11-12/shor/`
  (`report.json`, `report.html`, `shor/{reference,candidate,diff,aux-diff}/`)
- date cases raw: `/home/philip/Developer/latex-rs-artifacts/array-rules-2026-11-12/date-cases/`
- prose line-break minimal repro: `/tmp/opencode/shor-linebreak/`
