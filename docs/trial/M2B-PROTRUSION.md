# M2b character protrusion (pdfTeX `lpcode`/`rpcode`/`efcode`)

Status: implemented and gated on `t3/microtype-protrusion-linebreaking`;
merged into the expansion line at `80f9e19`.  This is the real
character-protrusion slice, including both `\pdfprotrudechars=1` (edge
kerns) and `>1` (`total_pw` in the line-break badness).  Font expansion is
now implemented by [`M3-FONT-EXPANSION.md`](M3-FONT-EXPANSION.md):
`\efcode` feeds `char_stretch`/`char_shrink` and `do_subst_font`, expanded
margin kerns participate in the hpack expansion pass, and level-2 badness
adds the source's marginal-kern variation.  The protrusion oracles below
remain the regression baseline.

Canonical source: `.spec/pdftex.web` SHA
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
(matching `/tmp/opencode/m3src`), oracle pdfTeX
3.141592653-2.6-1.40.29.

## Assignment and readback contract

- Primitives `\lpcode`, `\rpcode` and `\efcode` are
  `assign_font_int` codes 2/3/4 (`pdftex.web:3783-3785`,
  `32312-32316`).  Parsing is `scan_font_ident`, `scan_char_num`,
  `scan_optional_equals`, `scan_int` (`32284-32306`).
- Setter clamps (`pdftex.web:15443-15451`, `17274-17292`): lp/rp
  `[-1000,1000]`, ef `[0,1000]`.  Unset getters are lp/rp 0 and ef 1000
  (`pdftex.h:33-40`).
- The tables are C arrays, not eqtb: assignments ignore grouping and
  `\global`.  A second `\font` declaration with the same file and size is
  the same internal font and shares codes; a declaration at another size
  is a new font with defaults.  `\nullfont` accepts and returns codes like
  any other font.  `\pdfcopyfont` is not implemented, so no copy-font
  claim is made; a future copy target must start unbound, as
  `copy_font_info` does not copy the bases.
- Storage is `FontCodeStore` in `crates/lrs-vm/src/fonts.rs`: typed
  256-entry lp/rp/ef tables behind a `FontCodeId` handle, with
  `bindings: Vec<Option<FontCodeId>>` keyed by `FontId`.  The handle
  indirection keeps pdfTeX's expanded-font aliasing feasible
  (`copy_expand_params`, `pdftex.web:17469-17481`), but expansion is not
  implemented.

### Format behavior (verified, not assumed)

Pinned INITEX dump/load, `/tmp/lrs-fontcode-dump-oracle-5yo8pm47`:
before `\dump` the codes are `321/654/567`; after loading the same
format and re-declaring the same font they read `0/0/1000`, both
processes exit 0.  Source explanation: `pdf_mem` blocks are dumped
(`pdftex.web:33227-33243`), but the per-font `pdf_font_lp_base` /
`rp_base` / `ef_base` C arrays are absent from the format.  The public
getters therefore observe their unset defaults.

`FontCodeStore` is runtime-only (outside `State` and outside `FormatState`)
and `load_format` clears every binding.  An ordinary public format load
resets the codes even though the raw tables existed before the dump.  The
structural snapshot DTO likewise carries only `FontInfo` metrics, so a direct
`FormatState` capture/restore cannot accidentally make the bindings
persistent.  Within one process, assignments remain global across `{...}` and
`\begingroup`, as the source arrays do.  The format regression in `tests/format.rs` proves
both halves.  Schema 29 is still required for the `MarginKern` node
layout, not for font-code persistence.

## Protrusion contract

- `char_pw` (`pdftex.web:20866-20896`) uses `round_xn_over_d(quad(font),
  code, 1000)`, where `quad` is fontdimen 6 (not simply the font size;
  internally this is `params[5]` in the Rust one-based-to-zero-based
  mapping).  Zero codes return zero; negative codes retain their sign.  A ligature node contributes
  its ligature character/font.
- `Node::MarginKern { width, font, character, side }` is the typed
  equivalent of pdfTeX `margin_kern_node` (`pdftex.web:3772-3778`).
  The node owns the edge character identity; no pointer to a live glyph
  is stored.  For a positive code the inserted width is negative.
- `find_protchar_left`/`find_protchar_right` (`24591-24658`) and
  `cp_skipable` (`24532`) are ported, including hlist descent,
  discretionary pre/post lists, empty hlists, zero-width math, glue
  `zero_glue` identity, normal/zero/auto kerns, and image/form whatsits.
- Level 1: `justify_line` inserts the right margin kern before
  `\rightskip` (`25908-25927`) and the left margin kern before
  `\leftskip` (`25988-25998`).  `hpack` adds the kern width
  (`20979-20999`), and shipout advances `cur_h` without painting a glyph
  (`14712`).  `\showbox` prints `\kern<width> (left margin)` or
  `(right margin)` (`4302-4310`).
- Level 2: `try_break` adds `total_pw(r, cur_p)` to `shortfall` when
  `\pdfprotrudechars>1` (`25196-25218`).  `total_pw` (`24664-24710`)
  handles the actual line edges for both discretionary branches and the
  paragraph's first/previous-break ends.  This changes break fitness and
  can select a different break pattern, not just PDF glyph positions.
- `\unhbox`/`\unhcopy` remove top-level margin kerns from the unboxed
  list (`30178-30186`); copying a box register preserves them.
  Copy/flush are otherwise the normal typed-node paths.
- Level `<=0` is the off control.  No paragraph rescans per word are
  added: level 2 uses the same active/passive line-break walk plus one
  bounded edge search per candidate break.

## Evidence

- Trace oracles (`pdftex -ini -etex`, normalized):
  `10-fonts-lpcode-rpcode-efcode`, `11-boxes-margin-kern`,
  `11-boxes-margin-kern-unbox`, `11-boxes-margin-kern-level2`,
  `11-boxes-margin-kern-hyphenation` (INITEX patterns).
  They cover defaults, clamps, group persistence, aliases/new sizes,
  nullfont, readback/`\show`, level 0/1/2 showbox, negative codes,
  different sizes, ligature, nested hbox, math adjacency,
  leftskip/rightskip, hangindent, parshape, last line, copy/unbox
  ownership, and a level-1 vs level-2 break difference.
- PDF oracles `m313-protrusion-levels` (3 pages: levels 0/1/2 with the
  same paragraph; page 2 vs page 3 break after different words) and
  `m313-protrusion-edges` (6 pages: mixed fonts/sizes, negative codes,
  ligature, discretionary, nested hbox, math adjacency, skips,
  hangindent, parshape, negative margin kerns).  Both pass page count,
  media, normalized streams, 144 dpi rasters and font checks against
  committed pdfTeX PDFs.
- Fresh schema-29 format load resets code bindings to `0/0/1000` and
  the new `MarginKern` node round-trips through the serialized DTO.
- Package gate: the existing `case09-microtype` source with the single
  legitimate option `\usepackage[expansion=false]{microtype}` compiled
  against a fresh genuine schema-29 format.  Both pdflatex and `lrs-vm`
  exit 0 with no TeX errors; page count, media, normalized streams, 144 dpi
  raster, font/ToUnicode and `.aux` bytes match.  The default
  `case09-microtype` still exits 1 at `\pdffontexpand` (undefined), which
  is the real expansion gap, not a stub; protrusion must not be claimed as
  whole-microtype parity.

## Limits

- `\pdffontexpand`, automatic expanded metrics, `\pdfadjustspacing`
  width substitution, expansion `Tm` scaling and lp/rp/ef alias binding
  are implemented in the M3 expansion slice (see
  [`M3-FONT-EXPANSION.md`](M3-FONT-EXPANSION.md)); the limits there apply
  to VF/PK/TTF, `\pdfcopyfont` and letterspacing.
- No `\pdfcopyfont`; the source copy-default semantics are documented but
  not exercised as a feature.
- Microtype's default configuration enables expansion; a package PDF
  with expansion left on can still differ for that real missing feature.
  `expansion=false` protrusion is the supported scope.
- Protrusion inside leaders/forms follows the normal margin-node handling
  only when those boxes actually contain one; no separate leader
  protrusion feature is claimed.

## Focused review correction: final right edge

The scoped review found one `prev_rightmost` termination defect. The corrected
implementation compares the next link with the requested endpoint before
unwrapping it, so a null endpoint returns the actual tail (WEB:34368).
`m313-protrusion-last-line` preserves the clean 60pt, level-2 reviewer repro:
right-margin protrusion at the final break now matches the pinned PDF oracle.
All three focused protrusion PDF tests pass, including both earlier oracles.
Review evidence: `/tmp/microtype-review-n27a_6q6/`; corrected targeted log:
`/tmp/lrs-protrusion-last-line-targeted.log`.

Corrected-source full check: `cargo test -j1 -p lrs-vm -p lrs-kpse`
passed 437 tests, 0 failed, 12 ignored (233 PDF, 166 lib, 320 gated traces
plus format reload). Log: `/tmp/lrs-protrusion-corrected-full.log`.
