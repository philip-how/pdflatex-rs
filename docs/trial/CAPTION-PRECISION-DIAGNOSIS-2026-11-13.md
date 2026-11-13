# Caption precision diagnosis (2026-11-13)

Status: **read-only engine diagnosis complete; no engine, harness, golden,
normalizer or package change; no build and no format rebuild.**  The 14515
p15 Figure 7 caption failure is a real **1 sp** engine difference in the
natural size of an included PDF image, amplified to 0.001 bp by the
three-decimal PDF coordinate serialization at a rounding boundary.  The root
is source-backed in the pinned pdfTeX WEB/C sources and is **not** a MuPDF or
comparator float artifact.  The original strict 14515 gate/target failure is
preserved unchanged.

Actual UTC: checked before the run `2026-11-13T04:02:58Z`; diagnosis and the
fresh bounded checks were completed by about `04:26Z`, inside the 25-35 minute
budget and before the `05:40Z` checkpoint/`05:55Z` pricing stop.  Work stayed
on the own feature ref `t3/diagnose-caption-precision`; no PR, no
main/master/trial/sibling push, no new worktree, no agents or reviews, and no
inspection or polling of the sibling font-6 checkout.

## Result

| question | actual |
|---|---|
| 14515 p15 caption is a real internal difference? | yes: **1 sp** in the first caption baseline |
| is the gate's 0.001007 bp the internal difference? | no: 1 sp = 0.0000153 bp; 3-decimal serialization rounds the two sides to 0.001 bp apart |
| is MuPDF f32 serialization the root? | no: the PDF bytes differ at 333.978 vs 333.977; MuPDF is only displaying those decimals in its own f32 form |
| first internal cause | PDF page-box dimensions narrowed to C `float` in pdfTeX but kept `f64` in lrs-vm before `bp2int` |
| 14515 raster | exact (0 changed pixels), so the 1 sp shift is invisible at 144 dpi |
| 14333 p15 target byte 6203 | same 1 sp image-pagebox class; no counted gate difference because 1 sp is far below the gate tolerance |
| 14333 p8 line break | separate, not investigated; held fix not duplicated or assumed |
| engine fix implemented? | no; the exact source hook and minimal input are documented below |

The strict gate still fails on 14515 and must remain failed until a separately
reviewed engine decision/fix.  No tolerance, target key, golden, normalizer,
object alias or resource alias was changed.

## Runtime and source proof

- Worktree: `/home/philip/.t3/worktrees/latex-rs/t3-82dcf5e8`, branch
  `t3/diagnose-caption-precision`, HEAD
  `151ddb090ffe84e5c701b9e3ec02b1772df25943` at diagnosis start.
- Source: `cdad5a54c752d1cf81fc8f182e812652cd10e563` (production ObjStm/live
  compression fix, schema 32) is an ancestor of HEAD.  `git diff --stat
  cdad5a5..HEAD -- crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml
  Cargo.lock` is empty; only later `docs/trial` files changed.
- Runtime: retained reviewed debug binary
  `/home/philip/.t3/worktrees/latex-rs/t3-c5200d29/target/debug/lrs-vm`,
  **63,572,144 bytes**, SHA-256
  `6f9a79a9413be81d52dd5d26f8f95854c2b7cfe2169a8dc2911dadf81cc98811`.
  `/home/philip/.cache/latex-rs-build-tmp/objstm-compression-fix/fixed.json`
  records this path/hash; its 7 recorded cases are all `equal: true`.
- Format: genuine schema-32
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
- Oracle: `/home/philip/.TinyTeX/bin/x86_64-linux/pdflatex`,
  pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026).  Pinned source tree:
  `/home/philip/.cache/latex-rs-font6-ref/texlive-20260301-source/` (read-only;
  no archive modified).
- Supplied evidence was consumed first, not rerun: the immutable pilot PDFs,
  logs and compare reports under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/cases/arxiv-2611.14515/`
  and `.../arxiv-2611.14333/`, with reference PDFs under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/reference-work/`.
  The fresh runs below are diagnostic-only, labelled, and outside git.

## 14515 p15 first difference, decomposed

### Serialized PDF operator

The raw page-15 content stream has a single differing line; the first target
difference is at canonical-stream byte 1636 and it is the caption baseline:

```
reference:  BT /F70 9.9626 Tf 72 333.978 Td [(Figure)-302(7:)]TJ ...
candidate:  BT /F70 9.9626 Tf 72 333.977 Td [(Figure)-302(7:)]TJ ...
```

The next line's relative move differs in the compensating direction,
`0 -10.91 Td` (reference) vs `0 -10.909 Td` (candidate), because pdfTeX's
`pdf_set_origin` advances `pdf_origin_v` by the **printed/scaled-out** amount;
the absolute second baseline is unchanged.  This is serialization bookkeeping,
not a second root.

The comparator reports the first glyph origin as
`458.0220031738281` vs `458.02301025390625` (top-left MuPDF coordinates).  Those
are exactly `float32(792 - 333.978)` and `float32(792 - 333.977)`; the
difference is `0.001007080078125 bp`, i.e. the float32 display of a 0.001 bp
serialized difference.  All 111 first-line glyphs have the same y difference;
the raster is exactly equal (0 changed pixels).

### Exact internal values

A diagnostic `\pdfsavepos` at the caption start gives the internal scaled
points precisely, with the same source, page layout, aux/bbl and format:

| value | reference pdfTeX | candidate lrs-vm |
|---|---:|---:|
| caption first-line savepos y | **21,969,628 sp** | **21,969,627 sp** |
| converted to bp | 333.977503794 bp | 333.977488593 bp |
| 3-decimal output | **333.978** | **333.977** |

The 3-decimal rounding boundary is at `333.9775 bp =
21,969,627.75 sp`.  The reference is 0.25 sp above it, the candidate 0.75 sp
below it.  Thus a **1 sp** internal difference flips the printed value by
0.001 bp.  The gate's 0.001007 bp is a rounding-boundary amplification, but
the two engines genuinely do not have the same internal value; this is not a
pure comparator artifact and not a case for relaxing the 0.001 bp gate.

## Source-backed root

The included image is `fig/math_ratio.pdf`, whose page dictionary is
`/MediaBox [ 0 0 237.6 158.4 ]`.  Neither 237.6 nor 158.4 is exactly
representable in binary32.

Pinned pdfTeX path:

1. Poppler returns the selected page box as `PDFRectangle` doubles.
2. `pdftoepdf.cc` stores the box into C **`float`** globals:
   `float epdf_width; float epdf_height; float epdf_orig_x; float epdf_orig_y;`
   (`writeimg.c:34-38`), with assignments `epdf_width = pagebox->x2 -
   pagebox->x1` and `epdf_height = pagebox->y2 - pagebox->y1`
   (`pdftoepdf.cc:766-781`).
3. `bp2int` is `round(p*(onehundredbp/100.0))` (`writeimg.c:25`) and is
   applied to those float values (`writeimg.c:320-325`).  The float is
   promoted back to double for the multiply, but the values have already been
   narrowed to binary32.

lrs-vm path:

1. `read_box` yields `[f64; 4]` and `PageInfo.bbox` is `f64` (`pdf/import.rs:91`).
2. `bp2int(x2 - x1)` / `bp2int(y2 - y1)` are called directly on `f64` values
   (`pdf/import.rs:252-255`).
3. `bp2int(value: f64) = (value * 65_781.76).round()` (`pdf/import.rs:741-745`)
   has no binary32 intermediate.

Arithmetic for this page box:

| quantity | pdfTeX (via C float) | lrs-vm (f64) |
|---|---:|---:|
| width input | `f32(237.6)=237.60000610351562` | `237.6` |
| width `*65781.76` | 15,629,746.5775 | 15,629,746.176 |
| `bp2int(width)` | **15,629,747 sp** | **15,629,746 sp** |
| height input | `f32(158.4)=158.39999389648438` | `158.4` |
| height `*65781.76` | 10,419,830.3825 | 10,419,830.784 |
| `bp2int(height)` | **10,419,830 sp** | **10,419,831 sp** |

The resulting natural image sizes are:

```
reference  \showbox: 238.49101 pt x 158.99399 pt
candidate  \showbox: 238.491    pt x 158.994    pt
```

With `\includegraphics[width=0.6\figw]` (`\figw=5.5in`), the fixed requested
width is 238.49341 pt; the requested height becomes:

```
reference (pdftex.def): 238.49341pt x 158.99843pt
candidate (pdftex.def): 238.49341pt x 158.99844pt
```

The candidate's image box is 1 sp taller.  The caption sits below the image in
the same float, so its first baseline is 1 sp lower; the savepos values above
are exactly that.  The 1 sp shift is invisible in the 144 dpi raster and far
below the 0.001 bp gate tolerance, but the baseline is 0.25 sp (about 0.0000038 bp) above a
3-decimal boundary in the reference, so the printed bytes differ.

No f32 rounding was blamed without this source evidence.  The failure is a
**port fidelity gap in `read_pdf_info` page-box conversion**, not a general
floating-point or MuPDF-extraction problem.

## 14333 p15: same class, separate from p8

The p15 target difference at byte 6203 is:

```
reference:  /F78 9.9626 Tf 1.02 0 0 1 72 128.803 Tm ...
candidate:  /F78 9.9626 Tf 1.02 0 0 1 72 128.802 Tm ...
```

The page contains `figures/fig6_reanchor.pdf`, MediaBox
`[ 0 0 417.6 316.8 ]`.  The same source path gives:

- `f32(316.8) * 65781.76 = 20,839,660.765 -> 20,839,661 sp` (reference);
- `316.8 * 65781.76 = 20,839,661.568 -> 20,839,662 sp` (candidate).

The diagnostic `\showbox` for the float has inner height `285.10037 pt`
(reference) vs `285.10039 pt` (candidate), and requested height
`285.09966 pt` vs `285.09967 pt`.  A `\pdfsavepos` in the first discussion
paragraph after Figure 6 differs by exactly 1 sp (`9,544,375` vs `9,544,374`).
The p15 first target token is therefore the same 1 sp page-box shift crossing
a 3-decimal boundary.  There is no counted gate difference on p15 because
1 sp is much smaller than the 0.001 bp gate tolerance; the byte-exact target
still catches it.

This does **not** explain the 14333 p8 first line-break/font-expansion
difference (`1.01` vs `0.984` text matrix x-scale and changed line tokens).
That p8 issue is the held line-break/paragraph class, already fixed by held
`1eb8643`; it was not re-investigated, not assumed to share this root, and no
acceptance claim is made from unmerged code.

## Minimal standalone red reproduction

Committed diagnostic input:
`docs/trial/caption-precision-2026-11-13/`.

- `main.tex` — one page, standard LaTeX packages only, `capt-of` + `graphicx`.
- `fig/blank-237.6x158.4.pdf` — 435-byte content-free PDF with the same
  `MediaBox [0 0 237.6 158.4]` as `fig/math_ratio.pdf`; the page box alone is
  enough to exercise the bug.
- `make-blank-pdf.py` — deterministic generator for that PDF.
- `commands.sh` — exact environment, retained binary/format paths, both
  engines, savepos extraction and public `compare_pdfs`.
- `evidence.txt` — actual values and immutable 14515/14333 evidence.

The `\vspace*{187.76753bp}` is diagnostic alignment only: it places the
reference caption baseline on the same 3-decimal boundary as 14515 p15.  The
1 sp internal difference is present without it (as `\showbox` and savepos
show); the vspace only makes the strict target/gate difference visible in a
one-page input.  It is not part of the root, not an input fix, and not an
acceptance fixture.

Observed fresh result (actual UTC `2026-11-13T04:24Z`):

```
reference SAVEPOS 7427071 21969628
candidate SAVEPOS 7427071 21969627
reference Requested size: 238.49341pt x 158.99843pt.
candidate Requested size: 238.49341pt x 158.99844pt.
gate_passed False  target_passed False  near_passed True  raster_exact True
counts {"glyph_position": 111}
target {"page": 1, "identical": false, "reference_tokens": 149,
        "candidate_tokens": 149, "first_different_byte": 141}
```

This reproduces the 14515 p15 signature exactly: 111 glyph-position records,
origin `458.022003...` vs `458.023010...`, exact raster, one target token
coordinate flip.  It is a diagnostic red repro, not a 13th corpus case and not
a pass/fail claim for any other document.

## Exact hook for a later fix (not applied)

The minimal source hook is the page-box conversion in
`crates/lrs-vm/src/pdf/import.rs`.  pdfTeX's `epdf_width`, `epdf_height`,
`epdf_orig_x` and `epdf_orig_y` are `float`; lrs-vm's `PageInfo.bbox` is
`f64`.  A later reviewed fix should emulate the binary32 narrowing before
`bp2int` for those four values, for example:

```rust
pub fn bp2int(value: f64) -> i32 {
    ((value as f32) as f64 * 65_781.76).round() as i32
}
```

That is a hook, not a patch: a blanket change to `bp2int` must be reviewed
against every caller, and the `f64` `bbox` used by `write_epdf` transforms
should remain `f64`; only the values that pdfTeX stores in `epdf_*` should be
narrowed.  No Rust build, `cargo fmt`, engine edit or source edit was run in
this diagnosis.

## Not claimed / guardrails

- The original 14515 strict gate and target failures remain failures; no
  tolerance, epsilon, precision relaxation, target-key substitution, golden
  change, normalizer change, alias or input forcing was applied.
- No full 12-document or old 21-document rerun, no benchmark, no 100-corpus
  claim, no whole-PDF byte identity, no general image/font/TTF/ObjStm claim.
- The 14333 p8 line break is out of scope here and is not claimed fixed or
  explained by this root.
- No public gate/target/font/media/link/envelope semantics were changed.
- The comparison used the same public `texbench.compare.compare_pdfs` and the
  same external output/pass assumptions; every-pass aux evidence from the
  original pilot was not regenerated or reinterpreted.
- Raw output is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/caption-precision-2026-11-13/`;
  only the report and the small diagnostic inputs above are committed.

## Evidence hashes

```
runtime binary   6f9a79a9413be81d52dd5d26f8f95854c2b7cfe2169a8dc2911dadf81cc98811
format           32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d
fixed.json       fecac015ac5838fadd47469649073e87ff916cadcfe74b4e1d268ae2af3c8f07
pdftex.web       a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6
pdftoepdf.cc     f5f88cfbaa8ac00a505a1421d538350f62b4857c5842ac38351dd22a23aaee25
writeimg.c       b3f023fd322e35fb4d3e44b095d1a8c9dccea1ca3a5d4ce3706757e36841e820
14515 reference  692e80f2653983d6f56802cc9ae5ac4c5d8edb3736efdc357743f3a229a0642b
14515 candidate  0ff820856f6c1ecf3ecd4526fe50c4adafb5ac9633647fb1ca28a76f18bf12a6
```
