# Bounded diagnosis: 14043 bibliography line break (2026-11-13)

Status: **root proved from `pdftex.web`; generic margin-kern fix applied and
validated.**  See "Decisive source path" and "Fix and results" below.  The
earlier text is retained as the diagnosis that led to the final audit.

## Decisive source path (audited 2026-11-13)

The extra term is **not** a doubled `total_pw`; it comes from
`cal_margin_kern_var` (`pdftex.web:20623-20644`) and the raw edge-pointer
identity recorded by `char_pw` (`pdftex.web:20866-20896`).

`total_pw` calls `left_pw(l)` on the ligature **node** `l`
(`pdftex.web:24702`).  `char_pw` rewrites that argument with
`p := lig_char(p)` before reading font/code, then records
`last_leftmost_char := p` (`pdftex.web:20874-20890`).  `lig_char(p)` is the
second memory word of the ligature node, not a one-word `char_node`.

`@<Calculate variations of marginal kerns@>` then calls
`cal_margin_kern_var(last_leftmost_char)`.  The macro copies the stored
font/character into the scratch **char** node `cp`, substitutes an expanded
font in `cp`, and compares:

```
margin_kern_stretch += left_pw(#) - left_pw(cp);
margin_kern_shrink  += left_pw(cp) - left_pw(#);
```

For `# = lig_char(p)`, `char_pw(#)` finds `is_char_node(#) = false`, reads
`type(#)` (the font number, not `ligature_node`), and returns **zero**.
`left_pw(cp)` on the scratch char is the normal live protrusion.  Thus a
ligature left edge contributes its base `left_pw` as margin-kern shrink
capacity; a plain char edge has `left_pw(#) = left_pw(cp)` and contributes
zero.  `cal_margin_kern_var(rp)` uses `left_pw` too; the right edge `r` here
has `\lpcode` 0, so that side contributes zero.  This explains every earlier
counterfactual generically: the quote ligature adds one base `left_pw`,
`\char16` removes it, changing `\lpcode` scales it, and changing `\rpcode`
only moves the single `total_pw` right term.

The candidate's `total_pw` and `char_pw` already matched the source, but the
two `last_*` globals stored only `(FontId, u8)`.  The `subst_font_for`
shortcut correctly preserves the scratch-`cp` font substitution; what it
lost was the pointer kind needed by `left_pw(#)` on the ligature interior.
The source's `font(interior)`-as-`type` collision with node type 6 is an
reachable on valid input. Independent review and an instrumented matching
reference prove a further physical-word read for font ID 6. This remains
an unresolved compatibility gap; the earlier exclusion from valid input
was incorrect. See FONT6-REFERENCE-DEBUG-2026-11-13.md in current main.
This candidate remains held pending an explicit merge-scope decision.

## Fix and results

`crates/lrs-vm/src/paragraph.rs` now records `EdgeChar::Char` versus
`EdgeChar::LigatureInterior` in `last_leftmost_char`/`last_rightmost_char`
and uses the source's zero `left_pw` for the interior word in
`margin_kern_variations`.  Margin-kern nodes still store font/character, so
shipout is unchanged.  No character/font/package/paper branch, epsilon,
calibration or hyphenation change; parameter pool, font-glue cache, code
aliases, reset and VF expansion paths are untouched.

- Ignored `linebreak_14043` oracle: **green** on the retained schema-32
  format (first pass has `for @ via @@1 b=88`; no hyphenating pass; exact
  reference line set).  It was red at that assertion on the baseline.
- Minimized PDF: candidate page content stream decompresses **byte-identical**
  to the pinned pdfLaTeX reference (856 bytes); public `compare_pdfs` reports
  gate/target/visual/structure pass, 302/302 glyphs, 144 dpi raster exact
  with 0 changed pixels, no font divergence, same 1 page/A4 media box;
  `main.aux` SHA-256 `181551fc...` equal; only compression/object-container
  bytes differ.  Overfull box `1.02324pt` is identical.
- Final release engine built from this head:
  `/home/philip/.cache/latex-rs-build-tmp/linebreak-14043-target/release/lrs-vm`
  SHA-256 `eeb56c902d70cfd392d1330ab8fb35a7ec6871ac9201031a93dc04f6569f9644`;
  it reproduces `b=88`, the byte-identical minimized content stream and the
  actual 14043 gate/target/aux pass.  The retained baseline
  `pdf-infodict-target/release/lrs-vm` and schema-32 format are untouched.
- Actual `arxiv-2611.14043` prepared source on the retained format, all three
  passes with the same external `.bbl` schedule: gate, target and every-pass
  auxiliary **all pass** (5/5 pages, 144 dpi, zero raster difference).
- `arxiv-2611.14480` bibliography: gate, target and aux **pass** (6 pages).
- `arxiv-2611.14333` caption: gate and aux **pass**; target still differs on
  page 15 (same token count, first differing byte 6203).  This residual is
  not claimed as fixed; it is reported separately.
- Control counterfactuals all match pinned pdfLaTeX exactly: base
  `b=88`/`b=88`, `\lpcode` 266 `b=7`/`b=7`, `\rpcode` 100
  `b=49`/`b=49`; plain `\char16` chooses the same (no-`for`) line set in
  both; `expansion=false` chooses the same fallback set in both.  Page
  content streams are byte-identical for base, plain `\char16`, `\lpcode`
  266, `\rpcode` 100 and `expansion=false` (860/859/856/780-byte controls);
  every control's `main.aux` equals `181551fc...`.
- A focused unit test builds a font with quad 1000sp, `lp16=133`,
  `ef16=1000`, and checks that `EdgeChar::LigatureInterior` yields
  `(-133, +133)` margin variation while a plain char yields `(0, 0)`.
- Full `cargo test -j1 -p lrs-vm -p lrs-kpse`: **509 passed, 0 failed,
  20 ignored**, including the format reload gate.  Log:
  `/home/philip/.cache/latex-rs-build-tmp/diag-14043/full-fixed2.log`.
- Not run: benchmark, broad corpus, 14515/14517, sibling features.  Raw
  evidence stays under
  `/home/philip/.cache/latex-rs-build-tmp/diag-14043/` outside git.

Historical diagnosis below (its "UNVERIFIED" status is superseded by the
source proof and results above).  Engine work was committed after the source
audit; the retained format and baseline binaries were not modified.
The retained runtime reproduces the pilot failure exactly, and the first
semantic divergence is traced to pdfTeX's margin-kern variation at a
**ligature left edge**, not to badness, hyphenation, glue, font choice or
protrusion-code input.  A local diagnostic patch gives the exact reference
line set, but it is a character-specific shortcut and is deliberately **not**
committed.  This work is UNVERIFIED as a fix and does not claim completion.

No engine, harness, format, vendor, Cargo, package, source document, golden,
normalizer, PLAN or MANAGER-NOTES file was changed.  The only committed
artifact is this report.  Schema 32, the retained format and the retained
baseline binary were not modified.

Actual UTC: baseline reproduction `23:21Z`; paragraph traces and
counterfactual experiments `23:27Z`-`00:18Z`; report/commit before the
`00:40Z` checkpoint.  Work stayed inside the paid window.

## Retained inputs verified

- Worktree `/home/philip/.t3/worktrees/latex-rs/t3-b80c3b1f`, branch
  `t3/paragraph-expansion-root`, start `6be0699`.
- Baseline `/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-target/release/lrs-vm`
  SHA-256 `76fd59affe5dec18b4ab9b869dedb52084391b18dee8f3604c866353cc09a01a`.
- Format `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`
  SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
- Reference `pdflatex`: pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026).
- Committed source
  `docs/trial/corpus-stage2-native-pilot-2026-11-13/repro-linebreak-14043.tex`
  with its `spconf.sty`; environment `SOURCE_DATE_EPOCH=946684800
  FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp`,
  `-no-shell-escape -interaction=nonstopmode`.

A fresh one-page, two-pass run of the pinned build produced exactly the raw
pilot files:

| file | SHA-256 | raw pilot |
|---|---|---|
| candidate `main.pdf` | `879aca46c683a7a79b5479c49ccbee04073b558bfb24c51a36d0f0b27693ff2f` | identical |
| candidate `main.aux` | `181551fc86e7b88257baec200c27e41cb706d33eeae4342a780235cd466a6dc0` | identical |
| reference `main.pdf` | `4db486e9bf91b0b0131deb03defb8aa7c2d6a9e3a76f5893554effe0e947260c` | identical |

So the retained binary/format reproduces the pilot; this is not a new
toolchain observation.

## First semantic divergence

The bibliography paragraph is identical as input.  Natural widths measured
through TeX itself are identical in both engines:

```
line2 natural width 235.76157pt, line1 211.73207pt, line3 225.97856pt
```

and the first two passes produce the same aux (`181551fc...`).  The first
divergence is in the **first** line-breaking pass (pretolerance 100) at the
second bibliography line.

Reference `\tracingparagraphs=1` first pass:

```
Antony W Rix, ... et al.,
@ via @@0 b=36 -> @@1: line 1.1
 ``Perceptual evaluation of speech quality (pesq)-a new method
@ via @@1 b=0  -> @@2: line 2.2
for
@ via @@1 b=88 -> @@3: line 2.3
speech quality assessment ... codecs,''
@ via @@3 b=0  -> @@4: line 3.2
```

Candidate first pass, same source and same two breakpoints (`b=36`, `b=0`),
has **no feasible break after `for`**.  It therefore falls through to the
second (hyphenating) pass and chooses line 1 `... et al., “Per-`, line 2
`ceptual ... for`, exactly the pilot divergence.  Candidate first-pass state
at the rejected `for` breakpoint:

```
cur=space-after-for  line=2  line_width=14725924 (224.69995pt)
active_width = [15450870, 707784, 0,0,0, 283104, 285424, 285424]
shortfall = -351048  -> badness 10001 (rejected; threshold 100)
```

where `active_width[0]` is the verified natural width, `[5]` the glue
shrink (8 spaces x `minus 0.53998pt = 283104`), and `[7]` the automatic font
shrink at -20/1000.  The line's edge protrusion is `total_pw = 88474`:
left `“` ligature code 133 -> `78447`, right `r` code 17 -> `10027`.
Reference `b=88` requires an additional shrink capacity of about
`79700sp = 1.216pt`; the resulting box is overfull by `1.02324pt` in both
the reference log and the reference PDF, which is the expected
pdfTeX estimate/realization gap.

## What is ruled out

- **Inputs are identical.**  `\lpcode`, `\rpcode`, `\efcode`, font names,
  sizes and `\fontdimen6` agree for every character; base quote code is 133,
  `r` right code 17, all ef codes 1000, quad 9pt.
- **Natural width/glue are identical.**  Candidate `active_width[0]`
  equals the TeX-measured `235.76157pt`; reference `\showbox` shows the same
  `\glue 2.25 plus 1.34999 minus 0.53998` spaces and the same implicit
  `e-v`/`e-w` kerns `-0.225`.
- **Fonts/outlines and selected sizes are not the first difference.**
  Both PDFs select the same NimbusRomNo9L typefaces; the candidate already
  selects 0.98 for its (different) second line, so expansion is active.
- **Protrusion codes are not the first difference.**  Changing the quote
  `lpcode` in the reference moves the `for` badness exactly as the
  source's `total_pw` plus one extra `left_pw` does (lp 133 -> b=88,
  lp 266 -> b=7, lp 400 -> b=0).  Changing `rpcode` of `r` (17 -> 100 ->
  300) gives b=88 -> 49 -> 5, matching one `total_pw` term only, not a
  doubled right term.  Plain-character `\char16` (same glyph, no ligature)
  removes the extra term entirely.
- **Hyphenation is downstream.**  The divergence occurs in pretolerance
  pass 1 before any discretionary is inserted; the candidate's later
  `Per-` break belongs to the second pass and is a consequence, not the
  root.

## Root

The missing term is pdfTeX's margin-kern shrink variation at a **ligature
left edge**.  `cal_margin_kern_var` (`pdftex.web:20623-20644`) compares
`left_pw` before and after `do_subst_font(cp, +/-1000)`, and `char_pw`
(`pdftex.web:20866-20896`) uses the font's quad and lp/rp code.  In this
document, the line begins with the T1 `“` **ligature** node whose
`lig_char` is code 16; the same glyph as a plain char does not reproduce
the reference result.

Candidate runtime facts from the instrumented local build:

```
ligature node: font=42, character=16
base lp16=133  quad=589824 (9pt)
expanded font=43  lp16=133  quad=589824 (9pt)
margin_kern_variations = 0
```

The reference behaves as if the margin-kern shrink for that edge is
`+left_pw = 78447sp` (and its `lp`/`rp` counterfactual scalings match this
exactly).  Candidate's live code-table alias (`font_codes.bind`) therefore
returns 133 for the expanded ligature edge where the reference's
`cal_margin_kern_var` path effectively contributes the base `left_pw`.  A
local, uncommitted diagnostic (add base `left_pw` to shrink only for the
code-16 ligature edge) reproduces the reference **content stream exactly**:
line 1 ends `et al.,`, line 2 ends `for`, all Tm/TJ words and positions
match, and the first-pass trace shows `for @ via @@1 b=88`; only the
independent PDF writer/object bytes differ (36889 vs 34754 bytes).  That
patch is not a valid generic fix and is not in the tree.

This is the first root boundary and is **font-expansion/paragraph** scope,
not PDF writer, object streams, hyphenation patterns, badness limits or
source normalization.  It is not the already-merged emergency-background
fix (`5d8a69c`) or quoted-word/negative-divisor hyphenation work.

## Exact next step (not done here)

The remaining ambiguity is whether the reference adds the extra `left_pw`
through `total_pw` (`pdftex.web:24664-24706`) or through
`cal_margin_kern_var` (`pdftex.web:20623-20644`); the two are numerically
identical for one base `left_pw`.  The next step is to build the matching
pdfTeX from `/tmp/opencode/m3src` with temporary prints in both procedures
(edge node type, `character`/`font`, `get_lp_code`, `quad`, and `char_pw`
before/after `do_subst_font`) and run this exact source.  Then implement the
generic rule in the candidate:

- port `cal_margin_kern_var` literally with a scratch character node and the
  same node-level `do_subst_font`/`char_pw` path;
- if the reference doubles the left `total_pw`, audit `find_protchar_left`
  and `char_pw` for `Ligature` vs plain `Char` edges and remove the
  candidate-only shortcut in `total_pw`;
- preserve the merged persistent parameter-pool, per-font glue-cache and
  font-code reset semantics while checking the VF/local-font expansion path.

Gate the red case on the actual reference first-pass trace (b=88 at `for`)
plus exact line set, then rerun this retained minimal case and the real
2611.14043 case; only if the same generic correction also fixes 2611.14333
caption and 2611.14480 bibliography should it be described as shared.

## Red oracle

`crates/lrs-vm/tests/linebreak_14043.rs` contains an ignored real-format
oracle.  It embeds the committed minimal source, requires
`LRS_REAL_FORMAT` and `LRS_LINEBREAK_14043_SPCONF`, and asserts the
reference first-pass break after `for` (`b=88`) and the absence of the
candidate's hyphenating-pass header.  On the retained baseline it is red at
exactly that assertion (0 passed, 1 failed); it is ignored in normal runs
and is not a claimed fix.

## Limits

- No fix, no red-green engine test, no retained full suite, no real 14043
  rerun, no broad corpus/benchmark, no 12-case or accepted-21 rerun.
- No PDF writer/object/content/shipout changes; no schema change.
- 2611.14480 link/envelope residuals remain unproven; 2611.14515
  one-quantum caption position and 2611.14517 comparer budget remain out of
  scope.
- The diagnostic local patch and all trace logs live outside git under
  `/home/philip/.cache/latex-rs-build-tmp/diag-14043/`.

## Proposed narrowed merge scope (not approved)

The normal-font correction has focused independent positive verification.
The valid font-ID-6 memory-layout path remains a tracked pre-existing gap;
no exact-parity claim is made for it. A proposed incremental merge would
retain that failure and all current strict gates, without counting the
failed case as a pass or declaring full parity. No merge approval has been
received. Parent preparation changes comments/documentation only relative
to tested candidate `1eb8643`; runtime behaviour is unchanged.
