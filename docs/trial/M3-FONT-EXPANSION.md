# Automatic Type 1 font expansion (M3)

Status: implemented on `t3/automatic-type1-expansion` from the reviewed
protrusion source `80f9e19`; persistent `param_base` identity repaired on
`t3/persist-font-parameter-identity` after the scoped review reproduced two
parameter-identity P2s.  This is the genuine pdfTeX automatic-expansion
slice, not a package stub.  Canonical WEB `.spec/pdftex.web` SHA
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
(matching `/tmp/opencode/m3src`), oracle pdfTeX
3.141592653-2.6-1.40.29.

## Source contract implemented

- `\pdffontexpand` extension primitive (source code `pdftex_first_extension_code
  + 27`), including `scan_font_ident`, optional `=`, the three integer limits,
  `autoexpand`, and the exact `fix_int` clamps (`pdftex.web:17642-17710`).
  Stretch `[0,1000]`, shrink `[0,500]`, step `[0,100]`; step zero is fatal
  `invalid step`; limits round down to a step multiple; two zero limits are
  fatal `invalid limit(s)`.  A null font, an already-expanded base, and every
  re-declaration mismatch use the source diagnostics verbatim.  A declaration
  after the font was first shipped is the source warning
  `font should be expanded before its first use`.
- Runtime state lives in `FontExpandStore` beside `FontCodeStore`, outside
  `State`: `blink`, `elink`, `stretch`, `shrink`, `step`, `expand_ratio`,
  `auto_expand`.  These are the C arrays at `pdftex.web:20599-20611` that
  `store_fmt_file` does not dump.  `load_format` clears them; expanded
  `FontInfo` metrics, which pdfTeX does dump, remain serialized.
- `auto_expand_font` (`17411-17463`) allocates a new internal font and scales
  only the width, italic and kern tables by `round_xn_over_d(value,
  1000+e, 1000)`; height, depth, lig-kern, extensible, parameter and
  character-info relationships stay shared.  The parameter relationship is
  represented by a typed persistent `FontParamTableId` stored in
  `FontInfo.param_table`: this is the source's dumped `param_base`, not the
  runtime `pdf_font_blink`/`auto_expand` flag.  Only `auto_expand_font`
  aliases its base's table.  A real TFM (including a real `cmr10+20.tfm`)
  always owns an independent table, and `tfm_lookup` reuse keeps whatever
  table the reused font already has.  `copy_expand_params` never copies or
  re-syncs parameter or immutable metric tables; it only binds the runtime
  expansion ratio/blink and the lp/rp/ef code tables.  Consequently
  `\fontdimen` writes in either direction are visible through every alias,
  are lost by no real font, and survive format dump/load even though the
  expansion runtime arrays reset.  `words` charges only `nw+ni+nk`, matching
  `fmem_ptr`.  The `font_max`/`font_mem_size` checks keep the source's
  stricter `>=` test for automatic expansion and the pinned 9000/8000000
  configuration.
- `load_expand_font` (`17522`) prefers an already loaded or real TFM named
  `base+e` and only synthesizes metrics when `autoexpand` was declared.
  `copy_expand_params` (`17469`) aliases the base font's lp/rp/ef code
  tables through one typed `FontCodeId`; `\efcode` assignments on either
  font are visible from the other.  `pdftex.ch`'s `pdf_font_step<>0` rule
  is implemented too: re-declaring a TFM after expansion loads a fresh
  unexpanded internal font.
- Level 1: `justify_line` calls `hpack(..., cal_expand_ratio)` whenever
  `\pdfadjustspacing>0`.  The first pass computes
  `divide_scaled(excess, font_stretch_or_shrink, 3)`, clamps to
  `[-1000,1000]`, and re-packs with `subst_ex_font` (`20930-21237`).
- Level 2 (`\pdfadjustspacing>1`): active widths 7/8 are maintained for
  characters, ligatures, normal kerns, discretionaries and their
  replacement/post text.  `check_expand_pars` enforces one step and one
  stretch/shrink limit per paragraph with the source fatal errors.  The
  `try_break` shortfall correction includes font stretch/shrink, and with
  `\pdfprotrudechars>1` the source's marginal-kern variation as well
  (`24375-25220`).
- `do_subst_font` uses each character's ef code, including `0` and partial
  weights, and `ext_xn_over_d` to choose a step-rounded variant.  Explicit
  and implicit kern alternatives are recomputed in the substituted font;
  ligature component fonts, discretionary pre/post text and margin-kern
  nodes are updated too (`20812-20860`).
- PDF: `adv_char_width` divides TJ/Td advances by `1000+pdf_cur_Tm_a`
  before rounding, `pdf_begin_string` compensates the TJ value and its
  cursor projection, and `pdf_set_text_pos` emits
  `(1000+ratio) 0 0 1 x y Tm` and resets to `1 0 0 1` when leaving an
  expanded font (`15901-15935`, `16066-16094`, `16255-16295`).
  Automatically expanded fonts share the base font's program, descriptor,
  `/BaseFont`, `/Widths` and resource object via `pdf_init_font`'s
  `pdf_font_map`/`font_name[blink]` rule (`16126-16160`); only `Tm a` is
  different.  Non-automatic fonts loaded from a real expanded TFM keep their
  own resource and identity.

Schema 30 is required.  The new per-font expansion configuration remains
runtime-only, exactly like the source C arrays, but the persistent
parameter-table pool is *dumped* state: pdfTeX writes `param_base[k]` for
every font (`pdftex.web:33127`).  There is no faithful schema-29 migration:
every legal old format stores copied parameter vectors without alias
identity, and equal values do not prove that the source shared a table.
`load_format` therefore rejects every header 0..=29, including an actual
old schema-29 feature format, and a fresh schema-30 format must contain the
new `\pdffontexpand` primitive meaning and the parameter pool.  A loaded
format still starts its runtime lp/rp/ef bindings at defaults 0/0/1000 and
its expansion configuration empty; only the persistent table aliases
survive.  Typed load validation rejects an out-of-range table handle or a
parameter count that exceeds its table without panicking.

## Evidence

- Focused PDF oracles (all pass page count, media, normalized content
  streams, 144 dpi raster, font/ToUnicode and base-resource identity):
  - `m314-expand-levels`: identical paragraph at level 0/1/2; level 2's
    width integration selects a different break; `Tm` 0.98/1.02.
  - `m314-expand-metrics`: base+expanded resource sharing, 23/17/5 limits
    rounded to 20/15, clamped ±20/±15 `Tm`, efcode 0/500 glyphs, implicit
    A-V/A-T kerns, a fresh font after re-declaration.
  - `m314-expand-protrusion`: protrusion off/1/2 with expansion levels 0/1/2
    and expanded marginal kerns.
  - `m314-expand-edges`: ligatures, explicit and automatic kerns,
    discretionaries, math adjacency, nested boxes, mixed sizes, a form whose
    stream carries `Tm`, and leaders.
  - `m314-expand-manual`: real (non-synthesized) expanded TFMs are loaded
    from the fixture and keep the identity text matrix.
- Trace oracles (`pdftex -ini -etex`, normalized): `14-font-expand-scan`
  (primitive printing, grouped declaration, limit rounding, code readback,
  level 1/2 box dumps) and the fatal/re-declaration cases
  `14-font-expand-invalid-step`, `-invalid-limits`, `-null-font`,
  `-different-step`, `-different-stretch`, `-different-shrink`,
  `-different-auto`, `-paragraph-mismatch`.
- Format: a format dumped with expansion state reloads with the public
  `\efcode` defaults 0/0/1000, no expansion `Tm`, and a working
  re-declaration; see `tests/format.rs`.
- Persistent parameter identity (`tests/format.rs`, retained ordinary
  repros from `/tmp/type1-scoped-review`):
  - `preloaded_real_expanded_tfm_keeps_independent_parameters`: with the
    committed real `cmr10+20.tfm`, pdfTeX's exact
    `QUAD-BEFORE a=10.00002pt, ex=17.0pt`, `QUAD-BASE a=13.0pt, ex=17.0pt`
    and both-direction/non-quad `SPACE-BASE`, `STRETCH-EX`, `QUAD-EX`,
    `SHRINK-BASE` values are reproduced.  The real TFM never joins the
    base's table.
  - `dumped_auto_expansion_parameter_alias_survives_load`: the `dump-alias`
    build/load sequence yields `START a=12.0pt, ex=12.0pt`, then
    `END a=13.0pt, ex=13.0pt`; `W0=14.10005pt`, `SPACEW=17.76672pt` and
    `STRETCHW=40.0pt` prove the spacing/box-layout consumers see the shared
    values, not just `\the\fontdimen`.
  - `reused_dumped_auto_expansion_keeps_original_parameter_owner`: the
    `rebind` sequence yields `START a=11.0pt, b=10.00002pt, ex=11.0pt`,
    `AFTER-A ... ex=13.0pt`, `AFTER-B ... b=15.0pt, ex=13.0pt`; the runtime
    blink rebind to the fresh base does not reparent the reused variant.
  - `fontdimen_extension_bounds_and_grouping_match_source` pins the
    last-font extension, per-font bounds and group-independent writes.
- Unit tests cover half-away-from-zero metric rounding, step quantization,
  the source split in word accounting, lp/rp/ef aliasing, parameter-table
  alias identity across a structural snapshot, and typed rejection of
  corrupt table handles.

## Final check

`cargo test -j1 -p lrs-vm -p lrs-kpse` on the final feature head: 455 passed,
0 failed, 12 ignored (240 PDF, 172 lib/unit, 329 gated traces plus format
reload).  Log: `/tmp/opencode/lrs-param-full-ed1a737.log` at tested code head
`ed1a737`.  Default
microtype evidence remains
[`microtype-2026-11-12/REPORT.md`](microtype-2026-11-12/REPORT.md); it was
rechecked against the fresh schema-30 format below.

Fresh combined schema-30 pdflatex format (one genuine build after the
layout stabilised): `/tmp/lrs-vm-latex-fmt.820ldl/ours/pdflatex.lfmt`,
11,325,929 bytes, SHA-256
`1cd9dd62b7ab5064478cbec65d6ec230b98849d1b62cead0b834cacd702d3aa1`.
`scripts/vm-latex-fmt.sh none` built it in 8.62 s (pdfTeX 4.71 s), exit 0;
the only normalized difference is the known dump-statistics tail, first at
line 1399.  The actual old schema-29 format
`/tmp/lrs-vm-latex-fmt.5i0lgT/ours/pdflatex.lfmt` is rejected with
`has format version 29, expected 30`.

The fresh format also passes the retained map gate
(`/tmp/opencode/lrs-param-map-gate.log`): 5,617 glyph-map entries
(5,404 numeric, 213 raw, 953 TFM keys) and both `\pdffontexpand` and the
expanded-font API load from it.  Default unmodified `case09-microtype`
against it: exit 0, no errors, one page; strict media/normalized
streams/144 dpi raster and font/CMap gates match the pinned reference, and
`.aux` bytes are identical (SHA-256
`cd99f4bb78d86a0c0108630112ff1c2ba924d8f2d0869a386b00cf03e159f8cf`).
The `[expansion=false]` control passes the same gates.  Evidence:
`/tmp/opencode/mtcase09-schema30/`.

## Limits (documented, not silently approximated)

- No VF-local expansion, PK bitmap scaling, TrueType expansion, font
  transforms/letterspacing, or `\pdfcopyfont`.  Microtype's
  `letterspacing`/`\pdfcopyfont` paths remain outside the claim.
- Manually expanded real TFMs are supported by the same lookup rules and
  gated by `m314-expand-manual` (real `cmr10+20`/`cmr10-20` TFMs and the
  identity text matrix; a missing expanded TFM would report the ordinary
  font-load error).  Missing expanded TFMs report the
  ordinary font-load error.
- The short-display/box-dump expansion annotation is implemented for
  diagnostics; exact byte identity of every exotic dump statistic remains
  outside the parity claim.
- `\fontdimen` growth is accepted only on the last font, as in the source.
  If that last font shares a persistent table with an earlier font, the new
  words are appended to that shared table.  The pinned source computes
  `fmem_ptr` offsets and can write a disjoint word in that corner; this port
  deliberately keeps ordinary table semantics instead of emulating
  source-unsafe memory aliasing.  No ordinary retained fixture reaches that
  corner.
- Default microtype is evidenced separately in the final report; a further
  real package gap, if any, is reported rather than hidden with a stub.
