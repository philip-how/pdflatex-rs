# Font-expansion contract (preparation, 2026-11-12)

> **Implementation status:** the automatic Type 1 expansion slice described
> here is implemented on `t3/automatic-type1-expansion`; see
> [`M3-FONT-EXPANSION.md`](M3-FONT-EXPANSION.md) for the delivered source
> contract, evidence, schema/runtime split and remaining limits.  The study
> below is retained as the preparation record.  VF-local expansion was
> subsequently implemented together with packet execution; see
> [`M3-VIRTUAL-FONTS.md`](M3-VIRTUAL-FONTS.md).

Read-only study. Canonical WEB `.spec/pdftex.web` SHA
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`,
matching `/tmp/opencode/m3src`; oracle pdfTeX 1.40.29. No engine edit/build.
## Previous report: verified, not assumed

`MICROTYPE-NEXT-SLICE.md` is correct on registration (`pdftex.web:32312-32316`),
setter clamps (`17274-17292`), raw non-eqtb bases (`20599-20611`), global
persistence, and `copy_expand_params` aliasing (`17469-17481`). A grep confirms there is no `COPY_FONT`/`pdffontexpand`/`adjustspacing`
implementation in `lrs-vm`.
It did **not** cover `auto_expand_font`, PDF `Tm`/resource sharing, or the
dump/runtime split below. Two corrections to its proposed storage: `FontInfo`
is serialized in `FormatState` (`snapshot.rs:98`, `dump.rs:155-172`), so blindly
round-tripping code bindings there would preserve values pdfTeX resets; and `ASSIGN_FONT_INT`
currently handles only chr 0/1 (`assign.rs:806-819`, `scan.rs:621-634`), not
the lp/rp/ef codes 2/3/4 (`pdftex.web:3783-3785`, `32284-32296`).

## Exact source contract

Primitives/defaults. `\pdfadjustspacing`/`\pdfprotrudechars` are assign_int
codes +18/+19 (`5701-5702`, `6111-6113`); both int params start 0
(zeroed eqtb; native `eqtb.rs:1537`). `\pdffontexpand` is extension code
(`33797`, `33897`, `34000`), implemented by `read_expand_font`
(`17642-17710`, called `34115`). It scans a font identifier (null font is an
error), optional `=`, three integers, then optional keyword `autoexpand`
(`17649-17671`). Bounds: stretch `fix_int(0,1000)`; shrink `fix_int(0,500)`;
step `fix_int(0,100)`, step 0 fatal `"invalid step"`; limits rounded down to a
step multiple; both zero fatal `"invalid limit(s)"` (`17657-17675`). A font
already expanded by another font is rejected (`17678-17679`); re-declaration
must match step/limits/autoexpand exactly (`17680-17698`). Expanding a
non-new/non-VF font warns `"font should be expanded before its first use"`
(`17699-17705`).

State/lifetime. Per-font arrays `pdf_font_blink/elink/stretch/shrink/step/
expand_ratio/auto_expand` and the lp/rp/ef *base indices* are runtime arrays
(`20599-20611`), written directly by `set_expand_params` (`17612-17624`), not
eqtb; no group save/restore. `\efcode`, like lp/rp, is `assign_font_int`
chr 4: `scan_font_ident`, optional `=`, `scan_int`, then
`set_ef_code` clamps to `[0,1000]` (`32284-32296`, `17288-17292`); readback
defaults to 1000 via `getefcode` (`pdftex.h:39-40`, `pdftex.web:10084-10086`).
`pdf_mem` (including the 256-word blocks) is dumped (`33227-33243`), but the
base-index arrays are absent from the dump; font_info and per-font metadata
are dumped (`33088-33108`). So code *contents* are format bytes but their
per-font binding is runtime-only; practical formats have no codes at dump
time.

Expansion objects. `load_expand_font` first looks for a real TFM named
`base+e` (`17399-17408`, `17522-17535`); for automatic Type1 expansion it calls
`auto_expand_font`, which shares height/depth/lig-kern/exten/param bases,
allocates new width/italic/kern arrays, and scales only those three tables by
`(1000+e)/1000` (`17411-17463`). It does not scale heights/depths or quad.
`copy_expand_params` then sets `blink=f`, copies step/auto, and gives the
expanded font the *same* lp/rp/ef (and kn) base indices as the base
(`17469-17481`). Therefore **expanded-font code lookup aliases the base
font's table**: `\efcode` on either font changes the other; same for lp/rp.
`copy_font_info` (no `\pdfcopyfont` here) does not copy these bases
(`17867-17877`).

Consumers. `check_expand_pars` fixes paragraph-wide step and max ratios, with
fatal mismatches (`20664-20690`). `char_stretch/shrink` compute
`round_xn_over_d(dw, ef, 1000)` where `dw` is the difference between stretch
(or shrink) font width and base width, only when `ef>0` (`20692-20724`).
`do_subst_font` chooses `expand_font(f, ext_xn_over_d(...))` and rewrites
char/ligature fonts (`20835-20860`). Paragraph active widths 7/8 are updated
only when `pdf_adjustspacing>1` (`24375-24378`, init `24489-24498`), for
chars/ligatures/normal kerns/discs (`24962-25020`, `25554-25695`). Badness
uses `total_font_stretch/shrink` plus marginal-kern corrections only when
`pdfprotrudechars>1` (`25196-25220`). After breaking, `hpack(q,width,
cal_expand_ratio)` computes the ratio (`26044`); hpack clamps to `[-1000,1000]`
and re-packs with `subst_ex_font` (`20930-20957`, `21155-21160`, `21218-21223`).
Level 1 therefore expands after a line is packed; level 2 changes line
breaking.

PDF. `pdf_set_text_pos` emits `1000+auto_expand_ratio` as the `Tm` `a`
component, and resets it to 1 when leaving an expanded font
(`16066-16094`, `16255-16295`). `adv_char_width` divides by that same factor
before rounding TJ/`Td`, so source advances stay synchronized (`15901-15935`).
`pdf_init_font` treats auto-expanded fonts as sharing the *base* font's PDF
font object: it initializes the base, copies `pdf_font_map`, and accepts a
candidate whose `font_name` equals `font_name[blink]`
(`16126-16160`, `16097-16108`). Thus embedded program, `/BaseFont`,
`/Widths`, and resource identity are the base font's; only `Tm a` differs.
`/Widths` remain base widths. Scaling the PDF alone, or emitting expanded
Widths, double-scales.

## Native seams and gaps

Present: `FontInfo` (`fonts.rs:93-140`), font loading (`fonts.rs:755-850`),
format serialization (`snapshot.rs:98`, `dump.rs:155-172`), PDF font
resource cache keyed by canonical number/name (`pdf/mod.rs:236-273`),
widths (`pdf/mod.rs:497-516`), font dict/BaseFont (`pdf/mod.rs:466-488`),
content `Tm`/`Td` (`pdf/content.rs:370-451`), advances
(`pdf/content.rs:464-467`), shipout font use (`pdf/shipout.rs:540-558`),
font program/descriptor sharing (`pdf/font.rs:468-506`, `681-790`). Missing:
all expansion state, `\efcode`, `\pdffontexpand`, auto font creation, active
widths 7/8, hpack `cal_expand_ratio`/`subst_ex_font`, and content `Tm a`
(location `content.rs:308`, `487` are fixed `1 0 0 1`).

## Recommended single next slice (after sibling's font-code table lands)

Implement **automatic Type1 expansion only**, one coherent consumer chain:
efcode storage/readback (sibling-owned shared `ASSIGN_FONT_INT` hook) ->
`\pdffontexpand` -> auto-expanded font metrics -> paragraph active widths 7/8
+ `cal_expand_ratio` -> `subst_ex_font` -> PDF `Tm a` and base-resource
sharing. Defer VF-local expansion (`17627-17640`, `18317-18333`), PK advances,
and letterspacing. Keep expansion state in a runtime side table keyed by
`FontId`, not serialized `FontInfo`, unless a deliberate format deviation is
recorded. Consumers are real: microtype's `\pdffontexpand`/`\efcode` and
`\pdfadjustspacing` line breaking/PDF output. Protrusion dependency is narrow:
with `\pdfprotrudechars<=1`, no protrusion tables are needed; once the
sibling's margin-kern/total_pw lands, hpack's margin-kern branch
(`20979-20999`) and shortfall correction (`25196-25220`) must be integrated,
not duplicated.

## Oracle probes (inputs committed under `docs/trial/font-expansion-probes/`)

1. `e1.tex`: cmr10, `\pdffontexpand\x 20 20 5 autoexpand`,
   `\pdfadjustspacing=2`, `\hsize=80pt`. Box: first line chars `\x (-20)`,
   glue set `-0.80379`; last line `\x (+20)`. PDF: one
   `/BaseFont /IAFTOO+CMR10`, `/F1 9.9626 Tf`, and Tm `a` values `0.98` and
   `1.02`.
2. `e2.tex`: same with `\pdfadjustspacing=0`. No `Tm`; same single `/F1`.
3. `e3.tex`: step 0. Log: `! pdfTeX error (font expansion): invalid step.`,
   fatal.

## Unknowns / limits

Manager oracle follow-up: both actual INITEX dump and reload exit 0.
`lp/rp/ef` read `321/654/567` before dump, then `0/0/1000` after reload.
The input pair is `font-expansion-probes/fmt-init.tex` / `fmt-load.tex`;
run pinned `pdftex -ini -etex -jobname=codes fmt-init.tex`, then
`pdftex -fmt=./codes fmt-load.tex` in a scratch directory. Evidence:
`/tmp/lrs-fontcode-dump-oracle-5yo8pm47/`. The per-font bindings reset even
though `pdf_mem` is dumped. Group-global semantics remain distinct.
Alias behaviour after
expansion is source-defined, not separately probed. Exact rounding of
`divide_scaled`/`ext_xn_over_d` ratios and VF/PK paths remain unverified.
