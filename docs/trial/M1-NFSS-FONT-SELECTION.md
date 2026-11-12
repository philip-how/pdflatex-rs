# Ordinary TeX/NFSS font selection after the Type 1 grammar repair (2026-11-13)

Status: the late Higgs failure is a source-proven engine bug in the frozen
font-identifier table, not NFSS or a font-format limit.  It is fixed and
gated.  Actual Higgs now compiles all 41 pages in three passes with zero TeX
errors.  The strict PDF gate still reports unrelated, pre-existing differences
(pages 14 and 17-23, the page-38 raw UTF-8 non-breaking space, the Nimbus
roman outline fingerprint, and their auxiliary-file consequences); no paper
pass is claimed.

## First wrong state

After the Type 1 `/Encoding` correction, the engine shipped pages 1-39 and
then failed at `atlas_authlist.tex:3127`, immediately after
`\fontsize{9.79}{11.72}\selectfont`, in `\glb@settings`/`\math@fonts`:

```
LaTeX Font Info: Calculating math sizes for size <9.79> ...
! Missing font identifier.
<to be read again>
                   U/txsyc/m/n/4.89499
```

`scan_font_ident` (§575) was correct: the token was an undefined control
sequence.  The meaning had been corrupted earlier, while the same
`\getanddefine@fonts` call was defining the new 9.79/6.85295/4.89499 font
instances.  `\pickup@font`'s `\expandafter\ifx\font@name\relax` consequently
skipped definitions that had already been clobbered.

## Root cause

`eqtb.rs` stored every frozen font identifier at `FONT_ID_BASE + f`, but only
reserved 256 slots before `HASH_BASE`.  Font ids are not bounded by 256:
`FONT_MAX` is 9000, matching the pinned pdfTeX profile
(`font_max = 9000`).  TeX's `font_id_base` lies after the hash region
(`tex.web` §220); this engine interns names dynamically instead of using a
fixed `hash_size`, so for `f >= 256` the address `FONT_ID_BASE + f` fell
inside the multiletter-name region.

Installing the 259th and later fonts therefore overwrote interned control
sequences and their names.  NFSS had just created names such as
`U/txsyc/m/n/4.89499` with `\csname`; those entries were overwritten during
the same math-size setup.  This is why the first error appeared only in the
author list after 39 pages, and why different math fonts failed in different
runs.

Minimal ordinary-TeX repro (plain INITEX, no NFSS):

```
\def\foobar{STILLMACRO}
\font\zz=cmr10 at 1pt\relax
... one distinct size per font ...
\font\zz=cmr10 at 299pt\relax
\zz
\message{[\meaning\foobar]}              % old: \zz STILLMACRO
\message{[\fontname\font]}              % old: cmr10 at 1.0pt
```

The old engine corrupts the macro and cannot round-trip the high font id;
pdfTeX prints `macro:->STILLMACRO` and `cmr10 at 299.0pt`.

## Fix

- Font ids 0-255 keep their permanent `FONT_ID_BASE + f` slots and names, so
  retained formats and all existing identifiers are unchanged.
- Higher ids get a frozen slot appended to the cs table, deliberately kept
  out of its hash, and an `Eqtb::font_id_cs` map.  The slot is stable for the
  life of the state and can never alias an interned name.
- `\the<font>` (`the_toks`, §470) asks for that identifier instead of
  computing `FONT_ID_BASE + f`.
- The map is **not** serialized.  On format load it is rebuilt from the
  non-interned `SET_FONT` entries, so `FormatEqtb` and schema 31 are
  unchanged.

No font fallback, alias, null-font substitution, limit increase, paper edit,
source-package change, or Type 1 parser change is involved.  Stable `FontId`
values, the persistent parameter table and font-glue cache, runtime
expansion/code bindings, first-use maps, VF identity and resource identity are
untouched.

## Tests

- `crates/lrs-vm/src/eqtb.rs`: `high_font_identifiers_never_alias_interned_names`
  installs 300 fonts, checks low addresses, high-slot stability and
  non-interning, verifies an earlier macro meaning is unchanged, and checks
  that `rebuild_font_id_cs` recovers the mapping.
- `crates/lrs-vm/tests/pdf_shipout.rs`:
  `high_font_ids_do_not_shadow_interned_names` runs 299 distinct `\font`
  sizes in the ordinary INITEX harness, checks the macro meaning and the
  frozen `\the\font` round-trip.  It fails on the pre-fix binary
  (`\zz STILLMACRO`, wrong reselect) and passes here.
- Full suite command and result are recorded below.

## Actual Higgs status

Source: arXiv 1207.7214v2, unmodified with the recorded `preprintcover.sty`
compile fix and staged EPS-to-PDF conversions; the same prepared tree is used
for both engines.  Environment: `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, retained schema-31 format
`/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`.

Harness (`bench/texbench`, unmodified/default, three reference passes):

- candidate exits 0 in all three passes, 41 pages, 0 `!` errors;
- page count/media boxes match; glyph counts and 144 dpi rasters are exact on
  32 of 41 pages (including every author-list page except 38);
- page 38 is the input-byte track: `atlas_authlist.tex` lines 2987 and 3004
  contain literal UTF-8 `C2 A0` (NBSP) in `Kern- und` / `Astro- und`; the
  candidate renders mojibake there.  This is the active UTF-8 token/inputenc
  work, not font selection;
- pages 14 and 17-23 are a pre-existing float/figure placement difference.
  A control run with the **pre-fix** binary on the same tree with
  `\input{atlas_authlist}` removed (three passes) reproduces the same
  page-14 and 17-23 raster/glyph differences while pages 1-13, 15-16 and
  24-27 are pixel-exact.  The first divergence is a different figure caption
  placed at page 14 (`Figure 5`); it is not caused by this fix;
- the NimbusRomNo9L-Regu outline fingerprint differs on every page in both
  the fixed and pre-fix control runs; this is the existing Type 1 subset
  program boundary, outside font selection;
- the auxiliary difference begins at the same byte (36902) and is the same
  `\@LN@column`/`\bibcite` ordering as the pre-fix control; the named
  destination differences follow the same pages.

Evidence: `/home/philip/Developer/latex-rs-artifacts/type1-encoding-2026-11-13/raw/higgs-fixed/`
(`report.json`, `higgs/candidate/engine-pass-{1,2,3}.txt`,
`higgs/candidate/TheATLASJulyPaper.log`), the pre-fix failure
`.../raw/higgs-final/`, and the control comparison
`/home/philip/.cache/latex-rs-build-tmp/control-compare3/`.

## Final verification

Tested code `17546bc` on top of the merged Type 1 branch and latest
`origin/tex-engine-trial`:

```
TMPDIR=/home/philip/.cache/latex-rs-build-tmp \
  cargo test -j1 -p lrs-vm -p lrs-kpse
```

Result: **483 passed, 0 failed, 16 ignored** — 183 `lrs-vm` library tests
(182 + the new one), 253 PDF tests (252 + the new one), 24 format tests, 4
driver, 4 glyph-to-Unicode, 2 trace harness tests covering all 332 gated
traces, and 13 `lrs-kpse` tests.  The prior Type 1 `m316` fixture and the
`m311`/`m315` encoding/VF gates remain green.  Log:
`/home/philip/.cache/latex-rs-build-tmp/nfss-full-suite.log`.

Release binary `/home/philip/.cache/latex-rs-build-tmp/target-nfss/release/lrs-vm`
SHA-256 `2acac0743f4a797c1e942c196babe2f00aa8c6f4320e9472b45b91fb0e0bd87c`.
Retained genuine schema-31 format loads unchanged:
`/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`, 11,325,970 bytes,
SHA-256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769`.
No schema bump; `FormatEqtb` did not change.

## Limits

- No claim of a paper pass or whole-corpus parity: the remaining Higgs gate
  differences above are outside this font-selection slice.
- No TTF/OpenType/PFA/PK format work, no Type 1 subsetting change, no VF,
  scanner or paragraph change.
- No schema or format-layout change; the retained schema-31 format loads and
  the three Higgs passes use it.
