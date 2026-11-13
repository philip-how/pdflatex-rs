# 14140 p25 four-glyph origin diagnosis (2026-11-13)

Status: **bounded diagnosis, not a repair and not acceptance.** The four
remaining `arxiv-2611.14140` page-25 glyph-origin failures were reproduced on
the current `f604c63` engine (post-TJ-boundary merge) and traced to a
paragraph line-setting difference of a few scaled points. The exact generic
source rule was **not proved** inside the time box, so no engine, format,
fixture, golden, normalizer, tolerance or source file was changed. This report
preserves the measured signal and the exact next step. No root, parity or
corpus claim is made beyond the measurements below.

Actual UTC at start of this investigation: `2026-11-13T15:03:10Z` (Friday,
inside the allowed paid window). The one-time pause
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` remains the future
Monday boundary recorded in MANAGER-NOTES; no paid child was launched by this
task.

## Provenance

- Trial head (and tested engine source): `f604c6373f1183ccf31d9565e32c28b2440bb3d7`
  (`t3/investigate-arxiv-p25-glyph-origins`; parent `b7a3036`/`f604c63`).
- Current binary (not overwritten):
  `/home/philip/.t3/worktrees/latex-rs/t3-4570e39a/target/debug/lrs-vm`,
  **63,820,880 B**, SHA-256
  `5b9982ef420c0ee0c5b089c7605b5c88998bbdfa31f7b9aee4c9ff57af65d692`.
- Genuine schema-33 format (not overwritten):
  `/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`,
  **11,326,404 B**, SHA-256
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`,
  `LRSFMT01`, schema 33.
- Immutable stage-3 reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13/`.
  The pinned pristine 14140 source tree is
  `c028c56eecf052058918a7b9b450fb01b29ad22c4b48df0548557a5bbefc72ff`;
  the locked external `Main.bbl` is 8,125 B, SHA-256
  `f37fbbe2a38944f5b4c08d4c2ece522be3f012ca398d05e0966881cafb17b876`;
  the immutable reference PDF SHA-256 is
  `710fea5706bcb35ecd400cdafe035e161a9c769f34a0db8443de5b610e2a23a1`.
- Diagnostic raw evidence (NOT acceptance):
  `/home/philip/.cache/latex-rs-build-tmp/diag-14140-p25-2026-11-13/`
  (24 files, manifest SHA-256
  `6c29333c259cd8249e9c5cd0326a254bf779fef3f298532726d973e1dcbb0410`,
  manifest excludes itself).

## 1. Residual is unchanged on the current binary

A fresh source-only 4-pass build of the pristine prepared tree was run with
the exact locked external `.bbl` bytes re-installed after each pass
(`SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
TMPDIR=/var/tmp`, 120 s/pass, `-no-shell-escape`). No reference auxiliary or
PDF was seeded.

- Candidate PDF: **616,777 B**, SHA-256
  `905f1faba4fa117240706a1c8db8a6277be8771bd4a0d8dc8c4a2ad7dba25954`
  — byte-identical to the retained recheck PDF. The TJ-boundary merge did
  **not** change 14140.
- 52 pages, 2,714 page-25 glyphs on both sides.
- Strict gate: **fail**, only page 25, four `glyph_position` entries:
  `a`, `d`, `d`, `e`, each `dx = -0.01092529296875 bp`, `dy = 0`.
- Target: **fail** (unchanged page-25 6,866 reference tokens vs 6,868
  candidate tokens, first different byte 26,400); 144 dpi raster is exact.
  The retained locked recheck reported 4/4 every-pass auxiliary passes; this
  bounded diagnostic did not re-snapshot auxiliaries.

The differing page-25 content operators are exactly:

- reference: `... -334 (columns.) -444 (By) -334 (add) 1 (ing) -334 (further) -333 (original) -333 (columns) ] TJ`
- candidate: `... -334 (columns.) -444 (By) -333 (adding) -334 (furth) 1 (e) -1 (r) -333 (original) -333 (columns) ] TJ`

The font is base CMR10 at `10.9091 Tf` (internal 10.95 pt), with **no Tm
horizontal scaling** on this line: the line anchor is `1 0 0 1 71.716
141.753 Tm`. There is no d→i, h→e or e→r kern in `cmr10.tfm` (all three
characters have lig/kern tag 0), so the `±1` TJ numbers are output-cursor
quantization corrections, not font kerns.

## 2. The real divergence is in line setting, not glyph metrics

Six `\pdfsavepos` markers were inserted into a **clearly labelled diagnostic
copy** of the pristine source at the same sentence; both engines ran the same
4-pass schedule and external `.bbl`. Marker positions (sp) on page 25:

| marker | pdfTeX | current lrs | delta |
|---|---:|---:|---:|
| after `By` | 25,365,889 | 25,365,846 | **−43** |
| before `adding` | 25,605,095 | 25,605,049 | **−46** |
| between `add` and `ing` | 26,761,261 | 26,761,215 | **−46** |
| before `further` | 28,176,567 | 28,176,518 | **−49** |
| between `furth` and `e` | 29,534,066 | 29,534,017 | **−49** |
| between `e` and `r` | 29,853,008 | 29,852,959 | **−49** |

Interval analysis (identical y = 9,324,750 throughout):

- `By → adding` interword gap: pdfTeX **239,206 sp**, lrs **239,203 sp**
  (−3 sp; this is exactly `\fontdimen2`).
- `add → ing`: **1,156,166 sp both** (glyph advance identical).
- `ing → further` interword gap: pdfTeX **1,415,306 sp**, lrs **1,415,303 sp**
  (−3 sp).
- `furt → e` and `e → r`: **1,357,499 sp** and **318,942 sp**, identical.

The in-context parameters measured identically in both engines:
`\fontdimen2=239206`, `\fontdimen3=119603`, `\fontdimen4=79735`,
`\spaceskip=0.0pt`, `\hsize=30785865`, `\rightskip=0.0pt`,
`\parfillskip=0pt plus 1.0fil`. Direct `\fontcharwd` probes for every letter
in the line are integer-identical between the two engines at 10.95 pt.

So the cumulative 43–49 sp drift is entirely interword-space width: each
space on this line is 3 sp narrower in lrs. Glyph advances, font dimensions,
`\hsize`, skips, font resource, `/Widths` bytes and raster are identical.

## 3. The difference needs microtype protrusion **and** expansion

The same marked paragraph was rebuilt with the two microtype features
separated (diagnostic copies only):

| microtype configuration | page-25 content stream | savepos |
|---|---|---|
| protrusion on + expansion on (original) | **different** (four TJ boundary flips) | pdfTeX ≠ lrs by 43–49 sp |
| `protrusion=false`, expansion on | **byte-identical** | identical |
| `expansion=false`, protrusion on | **byte-identical** | identical |
| both disabled | **byte-identical** | identical |

With either feature disabled the line content itself changes (for example
`0.999 ... Tm [ ... ]` or `fur)1(ther)`), and then the two engines agree
exactly. The failure therefore tracks the **interaction** of protrusion and
automatic font expansion in lrs's paragraph line setting; it is not a
`divide_scaled`, `round_xn_over_d`, `format_bp`, TFM-width, `/Widths` or
content-writer arithmetic difference. The failing line itself uses expansion
ratio 0 (`Tm a = 1`), which is why the effect stayed invisible in 14140's
glyph positions apart from the four T J rounding boundaries.

This is an **interpretation/output-state effect of different line setting**,
not a 716-sp engine position error: the true word-position difference is
roughly 45 sp (0.00068 bp); the 0.010925 bp glyph-origin delta is one printed
TJ quantum crossing after the reader replays the candidate's `-333`/`+1`
grouping. The earlier 13962 p2 observation (old schema-33 binary) is the same
*symptom class* (`±1` TJ boundary flips at 10.95 pt, `-0.010910 bp`), but no
same-root claim is made; it was not re-measured here.

## 4. Exact next step (not a guess fix)

Do not relax the 0.001 bp check or calibrate an offset. The bounded next
investigation is:

1. In `crates/lrs-vm/src/paragraph.rs`, compare the **final hpack line
   packing** against `pdftex.web`'s `hpack` under
   `pdf_adjust_spacing > 1` and `pdf_protrude_chars > 1`: the order of
   `do_subst_font`/`subst_ex_font`, `new_margin_kern` insertion at both
   margins, and `char_pw` width computation. The 45 sp difference is of the
   right size for one margin-kern width computed from a different font quad
   or protrusion code.
2. Instrument the diagnostic copy only: log each line's recorded
   `shortfall`, chosen expansion ratio, margin-kern widths on both edges, total
   natural width and final glue set. Compare against pdfTeX's final hbox for
   the exact same line (a `\showbox` of the paragraph, or the PDF TJ/PyMuPDF
   positions) to identify which term differs by 45 sp.
3. Build the minimal valid input: an 11 pt `article` paragraph with a
   near-tie justified line, microtype `protrusion=true, expansion=true`,
   `stretch=20, shrink=20, step=1`, and `\pdfsavepos` at two word boundaries.
   Require: pre-fix lrs spaces 3 sp narrower than pdfTeX on the near-tie line
   while glyphs/fontdimens/hsize match; post-fix exact savepos and exact line
   content; neighbor controls with each microtype feature off and with an
   ordinary non-tie line must remain byte-identical.
4. Only if the source rule is proved, port it with that red-to-green fixture
   and run the one-paper 14140 4-pass locked schedule plus strict gate. No
   change to the strict comparer, tolerance, keys or reference schedule.

## Limits

This report does not claim the source-level cause, does not change any
production artifact, and does not re-establish acceptance. It does not rerun
the full 540-test suite, the 49/65 corpus, any other paper, or the 13962
case. The 14140 every-pass auxiliary status is quoted from the retained locked
recheck, not re-measured here. Raw diagnostic PDFs/streams under the HOME
cache are instrumented or variant builds and are **NOT acceptance evidence**.
