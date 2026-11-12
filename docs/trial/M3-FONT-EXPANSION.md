# Automatic Type 1 font expansion (M3)

Status: implemented on `t3/automatic-type1-expansion` from the reviewed
protrusion source `80f9e19`; persistent `param_base` identity repaired on
`t3/persist-font-parameter-identity` after the scoped review reproduced two
parameter-identity P2s, and the per-font interword glue cache added on
`t3/persistent-font-glue-cache`.  This is the genuine pdfTeX
automatic-expansion slice, not a package stub.  Canonical WEB
`.spec/pdftex.web` SHA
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
- Interword glue is cached per font, not per parameter table.
  `append_normal_space`/`app_space` lazily fill `font_glue[cur_font]` from
  `param_base+space_code` values 2, 3 and 4 and reuse that specification on
  later spaces (`pdftex.web:29102-29109`).  `find_font_dimen(writing)` clears
  exactly the named font's entry for a parameter 2..4 write before performing
  the assignment (`13499-13504`); other fonts sharing the same `param_base`
  keep their cached values.  A nonzero `\spaceskip` still bypasses the cache,
  a nonzero `\xspaceskip` still replaces it at `space_factor>=2000`, and
  parameter 7 (the extra sentence space) remains a current table lookup on
  every use.  `auto_expand_font` copies `font_glue[k] := font_glue[f]`
  (`17432`); cached specifications are immutable in this port, so the value
  clone is behaviourally faithful.  `read_font_info` starts the cache at
  `null` (`13431`), reuse through `tfm_lookup` keeps whatever the reused font
  already has, and pdfTeX dumps and undumps the pointer (`33128`,
  `33159`).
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

Schema 31 is required.  The new per-font expansion configuration remains
runtime-only, exactly like the source C arrays, but the persistent
parameter-table pool is *dumped* state: pdfTeX writes `param_base[k]` for
every font (`pdftex.web:33127`).  The per-font interword glue cache is also
dumped (`font_glue[k]`, `33128`) and is not derivable after load: an alias's
old cached width/stretch/shrink remains observable even when a write through
another font changes the shared parameter words.  There is no faithful
schema-29 migration: every legal old format stores copied parameter vectors
without alias identity, and equal values do not prove that the source shared
a table.  There is likewise no schema-30 migration to the serialized cache.
`load_format` therefore rejects every header 0..=30, including an actual old
schema-30 feature format, and a fresh schema-31 format must contain the new
`\pdffontexpand` primitive meaning, the parameter pool and the glue cache.
A loaded format still starts its runtime lp/rp/ef bindings at defaults
0/0/1000 and its expansion configuration empty; only the persistent table
aliases and the dumped per-font caches survive.  Typed load validation
rejects an out-of-range table handle or a parameter count that exceeds its
table without panicking.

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
- Per-font interword glue cache (`tests/format.rs`, oracle pdfTeX values):
  - `base_font_parameter_write_keeps_expanded_alias_cached_spacing` is the
    permanent review repro: `CACHED=14.10005pt`, `PARAM=7.0pt`,
    `OTHER-WRITE=14.10005pt`, `OWN-WRITE=17.76672pt`.  The same-value
    self-assignment through `\ex` is still a write and rebuilds only that
    font's cache.
  - `font_glue_cache_populated_before_dump_survives_load` populates `\a`'s
    cache before `\dump` (13.88893pt), writes `\fontdimen2\ex=7pt` after
    load, and still gets `PERSIST-A=13.88893pt` from the dumped base cache
    while `EX-NEW=17.76672pt` rebuilds the alias.  This is a genuine
    dump/load observation, not an assumption.
  - `font_glue_cache_tracks_stretch_shrink_extra_space_and_skip_overrides`
    caches 3.33333/1.66666/1.11111 and keeps them after base-font writes to
    `\fontdimen2/3/4` and `\fontdimen6`; the fixed-width boxes produce the
    source's underfull 4429 and overfull 2.98894pt diagnostics from the
    cached stretch/shrink.  `\fontdimen7` changes sentence spacing
    immediately (`SENT11=27.9334pt`, `SENT0=16.9334pt`, not cached), and
    nonzero `\spaceskip`/`\xspaceskip` bypass the cache without overwriting
    it (`AFTER-SPACESKIP=14.10005pt`, `AFTER-XSKIP=14.10005pt`).  After the
    same-value self-writes, `OWN=17.76672pt` and the widened
    stretch/shrink clear both diagnostics.
- Unit tests cover half-away-from-zero metric rounding, step quantization,
  the source split in word accounting, lp/rp/ef aliasing, parameter-table
  alias identity across a structural snapshot, per-font cache copy on a new
  auto variant versus reuse and real-TFM null initialization, the cache's
  independence from the shared table across a snapshot, and typed rejection
  of corrupt table handles.

## Final check

`cargo test -j1 -p lrs-vm -p lrs-kpse` on the final feature head: 459 passed,
0 failed, 12 ignored (240 PDF, 173 lib/unit, 329 gated traces plus format
reload).  Log: `/tmp/opencode/font-glue-cache-schema31/full-suite-final.log`
at tested code head `1f718e4`; the final docs commit changes no code.  Default
microtype evidence remains
[`microtype-2026-11-12/REPORT.md`](microtype-2026-11-12/REPORT.md); it was
rechecked against the fresh schema-31 format below.

Fresh combined schema-31 pdflatex format (one genuine build after the
layout stabilised): `/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`,
11,325,970 bytes, SHA-256
`5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769`.
`scripts/vm-latex-fmt.sh none` built it in 8.32 s (pdfTeX 4.72 s), exit 0;
the only normalized difference is the known dump-statistics tail, first at
line 1399.  The actual old schema-30 format
`/tmp/lrs-vm-latex-fmt.820ldl/ours/pdflatex.lfmt` is rejected with
`has format version 30, expected 31`; the fresh header itself is 31.

The fresh format also passes the retained map gate
(`/tmp/opencode/font-glue-cache-schema31/map-gate.log`): 5,617 glyph-map
entries (5,404 numeric, 213 raw, 953 TFM keys) and both `\pdffontexpand` and
the expanded-font API load from it.  Default unmodified `case09-microtype`
against it: exit 0, no errors, one page; strict media/normalized
streams/144 dpi raster and font/CMap gates match the pinned reference, and
`.aux` bytes are identical (SHA-256
`cd99f4bb78d86a0c0108630112ff1c2ba924d8f2d0869a386b00cf03e159f8cf`).
The `[expansion=false]` control passes the same gates.  Evidence:
`/tmp/opencode/font-glue-cache-schema31/`.

## Limits (documented, not silently approximated)

- PK bitmap scaling, TrueType expansion, font transforms/letterspacing, or
  `\pdfcopyfont`.  VF-local expansion is implemented in the virtual-font
  slice (`M3-VIRTUAL-FONTS.md`) and therefore is not a no-op or a claim
  inherited from base expansion.  Microtype's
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
