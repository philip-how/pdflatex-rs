# pdfTeX `cal_expand_ratio` early return — 14140/13962 spacing root (2026-11-13)

Status: **source rule proved and narrow engine fix verified.** The remaining
`arxiv-2611.14140` page-25 horizontal-spacing residual was traced to pdfTeX's
`hpack` font-expansion first pass returning before it assigns any glue field
when the integer expansion ratio rounds to zero. The candidate now passes the
unchanged strict gate and target on a fresh source-only four-pass paper build,
and the same-class `arxiv-2611.13962` residual also passes its locked
three-pass build. This report is not a broader corpus or parity claim.

Base head: `0def38456db46f6093b0569583e86a7e914deede` (schema 33, full 540).
This work only changes `crates/lrs-vm/src/nodes.rs` hpack and adds one test.

**Evidence qualification (2026-11-13, independent review and re-run):** the
paper runs recorded below are retained as **historic final-only evidence**, not
every-pass acceptance. The 14140 runs installed the generated `Main.bbl` before
pass 1, while the pinned reference pass 1 had no `Main.bbl` and ran BibTeX only
after pass 1; their pass-1 (and part of pass-2) `aux`/`out`/`toc` actually
differed, and only the final auxiliary files and PDF matched. 13962's
source-owned `ms.bbl` is legitimate, but its intermediate auxiliary equality was
not captured. The strict source approval is separate from that acceptance
protocol gap. Corrected fresh every-pass runs are recorded in
`HPACK-CURRENT-ENGINE-UNION-2026-11-13.md`; the old outputs below are not
rewritten and are not counted as full paper acceptance.

## Provenance / pinned artifacts

- Fixed binary (diagnostic build from this tree, jobs 1):
  `/home/philip/.cache/latex-rs-build-tmp/hpack-fix-target/debug/lrs-vm`,
  **63,821,552 B**, SHA-256
  `72514fc0a676c81a6e75f0b4ee2c171d0c210bcb18cd3ef35aee1597b50a3fdd`.
- Unchanged genuine schema-33 format: **11,326,404 B**, SHA-256
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`.
- Installed oracle `pdftex` 1.40.29 (TL 2026): SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Canonical WEB `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
  (immutable; read only). The scratch reference build used a copied source
  tree plus this exact file.
- 14140 reference PDF (immutable, oracle):
  **616,202 B**, SHA-256
  `710fea5706bcb35ecd400cdafe035e161a9c769f34a0db8443de5b610e2a23a1`;
  locked external `Main.bbl` **8,125 B**, SHA-256
  `f37fbbe2a38944f5b4c08d4c2ece522be3f012ca398d05e0966881cafb17b876`.
- 13962 reference PDF (stage-4 intake): **662,245 B**, SHA-256
  `d15668ffc94f6e56a79612677cf420caab9b52ea73030b8665c5cef57d1afd80`;
  locked external `ms.bbl` **5,342 B**, SHA-256
  `cafe1ab33c6a886e469e1ee803c0c7155441b2fa3b02aeaf3505865ac93b1137`.

## 1. First wrong scalar

The previously merged diagnosis proved that all glyph advances, font
dimensions, `\hsize`/skips, margin-kern widths, physical resources and
`/Widths` were identical, and that the 43–49 sp line drift on 14140 page 25
was entirely a smaller interword glue contribution. The first wrong scalar is
the **line box's glue sign/set**, not a character width or protrusion width.

For the exact failing line:

| quantity | matching pdfTeX | pre-fix lrs |
|---|---:|---:|
| natural `x` at `hpack(cal_expand_ratio)` | 30,785,920 sp | 30,785,920 sp |
| target `w` | 30,785,865 sp | 30,785,865 sp |
| `font_stretch` / `font_shrink` | 487,068 / 487,063 | 487,068 / 487,063 |
| integer expansion ratio | **0** | **0** |
| left margin kern | −18,658 sp | −18,658 sp |
| box glue sign / set (oracle `\showbox`) | **normal / 0** | **shrinking / 3.6953e-5** |
| `\showbox` line tail | *(no glue set printed)* | `glue set - 0.00003` |

The reference values were read with a bounded instrumented copy of the
matching pdfTeX build (scratch tree, canonical WEB, diagnostic only) on the
same paragraph: `m=2 x=30785920 w=30785865 … ratio=0
ts=2551528 th=1488382`. The oracle's own `\showbox` of that line prints no
glue set. The pre-fix engine prints `- 0.00003`; its 14 normal spaces each
round by −3 sp, giving the measured cumulative −43…−49 sp and the four
printed TJ quantum crossings.

## 2. Source rule

In `pdftex.web` §hpack:

- the stretch branch returns at 21157 when
  `(m=cal_expand_ratio) and (o=normal) and (font_stretch>0)` after computing
  `font_expand_ratio := divide_scaled(x, font_stretch, 3)`;
- the shrink branch does the same at 21220 with `font_shrink`;
- both return **before** `glue_order(r)`, `glue_sign(r)` and `glue_set(r)`
  are assigned, and before the underfull/overfull reporting;
- the `exit` label only frees and re-packs when `font_expand_ratio <> 0`.
  When the integer ratio is zero, the first box is used as packed, retaining
  its fresh zero initialisation: normal order/sign, zero ratio, natural glue.

`f604c63` implemented the ratio computation but let the zero-ratio case fall
through to the normal glue-setting code. That is the generic defect.

## 3. Fix

`crates/lrs-vm/src/nodes.rs`, `hpack_with_ratio`:

- when `m == CalExpandRatio`, compute the signed excess and the matching
  normal-order font stretch/shrink capacity;
- if the capacity is positive, compute `divide_scaled(excess, capacity, 3)`;
- a non-zero ratio re-packs with `SubstExFont` exactly as before;
- a zero ratio returns the fresh first box (`BoxNode::empty(w)` with list,
  height and depth) without setting glue fields or diagnostics;
- when the capacity is zero or the glue order is not normal, the existing
  ordinary pack path is unchanged.

No change to content writer, TFM parsing, `round_xn_over_d`, protrusion
widths, comparer, tolerance, keys or any golden.

Permanent red-to-green test:
`nodes::tests::cal_expand_ratio_zero_returns_natural_glue`. It builds a
two-percent-shrinkable font, a left margin kern and a normal-order glue; with
a one-scaled-point excess the ratio rounds to zero and the box must stay
normal/zero. Neighbours cover the stretch side, expansion off (ordinary pack
still shrinks), a non-zero ratio (font substitution and glue set still
happen), and an ordinary non-tie line.

## 4. Minimal near-tie reproduction

`docs/trial/hpack-expand-ratio-2026-11-13/run.sh` generates five small
11 pt `article` + microtype paragraphs with `stretch=20, shrink=20, step=1`.
The tie variants pin the line width to the engine's own natural width minus
55 sp with `\parshape`; two `\pdfsavepos` markers sit at word boundaries.
Controls disable protrusion, expansion, both, or use a non-tied line.

Measured marker comparison (oracle vs pre-fix retained binary and vs fixed
binary; marker `SP2` is the cumulative line position):

| variant | oracle SP2 | pre-fix lrs | fixed lrs |
|---|---:|---:|---:|
| tie, protrusion+expansion | 27,499,493 | 27,499,438 (**−55**) | 27,499,493 |
| tie, protrusion off | 27,518,151 | 27,518,096 (**−55**) | 27,518,151 |
| tie, expansion off | 27,499,438 | 27,499,438 | 27,499,438 |
| tie, both off | 27,518,096 | 27,518,096 | 27,518,096 |
| natural non-tie control | 31,868,190 | 31,868,190 | 31,868,190 |

`SP1` was identical in every variant. This is diagnostic evidence only.

## 5. Actual paper acceptance runs

### 14140, source-only locked four passes

Commands/env: pre-fix retained binary replaced only by the fixed binary;
`-no-shell-escape`, `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
`TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`; fresh copy of the pristine prepared
tree; no reference aux/PDF seed; locked external `Main.bbl` reinstalled
byte-identically before each pass.

| pass | wall ms | external bbl bytes / SHA-256 |
|---:|---:|---|
| 1 | 8,913 | 8,125 / `f37fbbe2…b876` |
| 2 | 7,715 | 8,125 / `f37fbbe2…b876` |
| 3 | 7,116 | 8,125 / `f37fbbe2…b876` |
| 4 | 8,215 | 8,125 / `f37fbbe2…b876` |

Candidate PDF: **616,773 B**, 52 pages, SHA-256
`4ec48f2e413c7d5f2bd19593d7f1ef635d9c0635c62aa0ed2b17a4bbcafe19de`.
The unchanged strict comparer (`dpi=144`, 0.001 bp tolerance) reports
**gate_passed=true, target_passed=true, near_passed=true, 0 issues**. Page 25
is exact; the four `-0.01092529296875 bp` entries and the 6,868-vs-6,866
token difference are gone. The PDF is not byte-equal to the oracle (first
different byte 10); no byte-parity claim is made.

Every `Main.*` suffix was captured after every pass (`snapshots.tsv`):
`Main.aux` 24,327 B, `Main.out` 3,823 B, `Main.toc` 2,477 B, `Main.tex`
2,073 B, `Main.pdf` 604,652 → 616,775 → 616,773 → 616,773 B; all present
each pass. Final aux/out/toc are byte-identical to the reference work files:

| file | bytes | SHA-256 |
|---|---:|---|
| `Main.aux` | 24,327 | `6e3cb5937d8a09a62cdf77fb9568ba989418b579a73bc29b3d70549e6653a5e9` |
| `Main.out` | 3,823 | `7ab0b4d18ff4bbba546f33afced0ba9c169c304a3c212d45a5cf212b8126216a` |
| `Main.toc` | 2,477 | `9de93f815ed90e2c602b3a4d1b296c896757a6a9b4ecec58998ad56eb1a4da7f` |

### 13962, same-class locked three passes

The symptom class matches (printed TJ boundary flips at 10.95 pt,
−0.010910 bp, old `(ab)-27(ou)-1(t)` vs `(ab)-28(out)`); this run establishes
only that the same generic rule applies, not a shared-root claim for the
pre-fix paper.

| pass | wall ms | external bbl bytes / SHA-256 |
|---:|---:|---|
| 1 | 5,013 | 5,342 / `cafe1ab3…1137` |
| 2 | 5,114 | 5,342 / `cafe1ab3…1137` |
| 3 | 5,113 | 5,342 / `cafe1ab3…1137` |

Candidate `ms.pdf`: **662,077 B**, 25 pages, SHA-256
`1830ab9a09544354c08478a78503af8666db02a24a4efa0c69aa799b5c511d95`.
Strict comparer: **gate_passed=true, target_passed=true, near_passed=true,
0 issues**. Final `ms.aux` (20,268 B,
`3645cb5a6d47d40ef3aba8443bb0c656d42226591ebfcd187a14d64200c09a06`) and
`ms.out` (3,601 B,
`db7d6e26ba536018c10ed732d087cfd6991303ce1417b56a895aea66b739163c`) are
byte-identical to the reference work files.

## 6. Suite

`cargo test -j1 -p lrs-vm -p lrs-kpse`:
**541 passed, 0 failed, 21 ignored** in the fixed tree (540 prior tests plus
the new hpack test), including the unchanged strict comparer and format
reload.

## Limits

- No font-ID-6 allocation gap change; the user-deferred font-6 case remains
  exactly as before.
- No content-writer, TFM rounding, protrusion-width, offset-calibration or
  tolerance change; no golden/prelude/normalizer/key weakening.
- No full 65-paper campaign, benchmark, source-package patch or final-aux
  seeding. Instrumented reference output is diagnostic, not a new oracle.
- No PR or independent review was launched from this implementation task.
