# Automatic Type 1 font expansion (M3)

Status: implemented on `t3/automatic-type1-expansion` from the reviewed
protrusion source `80f9e19`.  This is the genuine pdfTeX automatic-expansion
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
  character-info relationships stay shared.  `\fontdimen` changes on the
  base propagate to its automatic variants (the source's shared
  `param_base`), and a dumped/reloaded variant re-syncs those shared tables
  when it is reused.  `words` charges only `nw+ni+nk`, matching `fmem_ptr`.  The `font_max`/`font_mem_size` checks
  keep the source's stricter `>=` test for automatic expansion and the
  pinned 9000/8000000 configuration.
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

Schema 29 remains valid: no serialized layout or meaning changed.  The new
per-font state is runtime-only, exactly like the source C arrays.  A fresh
schema-29 format built with this engine is still required because it must
contain the new `\pdffontexpand` primitive meaning (an older format simply
has no such control sequence, as with any newly added primitive).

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
- Unit tests cover half-away-from-zero metric rounding, step quantization,
  the source split in word accounting, and lp/rp/ef aliasing.

## Final check

`cargo test -j1 -p lrs-vm -p lrs-kpse` on the final feature head: 448 passed,
0 failed, 12 ignored (239 PDF, 170 lib/unit, 329 gated traces plus format
reload).  Log: `/tmp/opencode/lrs-expand-full-final3.log`.  Default
microtype evidence: [`microtype-2026-11-12/REPORT.md`](microtype-2026-11-12/REPORT.md).

The fresh format also passes the retained map gate: 5,617 glyph-map entries
(5,404 numeric, 213 raw, 953 TFM keys) and both `\pdffontexpand` and the
expanded-font API load from it.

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
- Default microtype is evidenced separately in the final report; a further
  real package gap, if any, is reported rather than hidden with a stub.
