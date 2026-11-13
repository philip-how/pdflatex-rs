# Letterspacing source contract (2026-11-13)

Status: source research for the next Tufte blocker. No implementation, engine
build, Tufte rerun, or package patch. Evidence: pinned pdfTeX 1.40.29
`~/.TinyTeX/bin/x86_64-linux/pdftex`
SHA256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`;
canonical WEB
`/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`
SHA256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`;
installed `letterspace.sty` 2026/03/01 v3.2d. Retained shell-policy run:
`/home/philip/.cache/latex-rs-build-tmp/runtime-shell-escape-policy-2026-11-13/results.json`
(both Tufte cases `candidate_error`, exit 1). The brief's
`docs/trial/runtime-shell-escape-policy-2026-11-13` path is absent from this
checkout; no sibling checkout was inspected. Probes and raw outputs:
`docs/trial/letterspacing-source-contract-2026-11-13/`.

## Actual consumer path

`tufte-common.def:665-726` loads standalone `letterspace.sty`. Its only
tracking-font setup is `letterspace.sty:283-294`:

1. `\letterspacefont\MT@lsfont\font@name\MT@letterspace@`
2. `\fontdimen2\MT@lsfont=(1000+e)/1000 * \fontdimen2\MT@lsfont`
3. `\tagcode\MT@lsfont`f=-1` (disable `f` ligatures)
4. `\lpcode`/`\rpcode` on the current char, each `e/2` (protrusion)

`knbscode`, `stbscode`, `shbscode` (and `knbccode`/`knaccode`) do **not**
appear in `letterspace.sty`; they occur only in
`microtype-pdftex.def:521-613` full tracking. They are not required for Tufte
and are deferred, not a wishlist item for this slice.

## Source contract

**Registration/scanner.** `letterspace_font=101` is a primitive
(`pdftex.web:6842`) and an assignment (`31598`, `32353`). `new_letterspaced_font`
(`17819-17840`) scans: `get_r_token`; `define(u,set_font,null_font)`;
`scan_optional_equals`; `scan_font_ident`; `scan_int`;
`fix_int(cur_val,-1000,1000)` (`15443`: saturate); then
`letter_space_font(u,k,e)`; finally
`equiv(u):=f; eqtb[font_id_base+f]:=eqtb[u]; font_id_text(f):=t`.
The count is clamped, never rejected.

**Font construction.** `letter_space_font` (`17722-17817`) calls
`read_font_info(u,font_name[f],"",font_size[f])`, i.e. a **fresh TFM read** in
the base's area at the base's size, not a clone of the base's runtime
`fontdimen` table. Optional `nolig` keyword after the count calls
`set_no_ligatures` (letterspace.sty instead uses `\tagcode`). `nw :=
height_base-width_base`; every width word gets
`round_xn_over_d(quad(k),e,1000)`; if `quad(k)=0` it inherits a nonzero
`quad(f)`, else warns `font has zero em size (\fontdimen6)`. It appends
`+<e>ls` (or `-<e>ls`) to `font_name`, creates one local font
(`vf_e_fnts=0`, `vf_i_fnts=f`, `vf_local_font_num=1`) and a packet for every
`c` in `bc..ec`: `RIGHT4(w), char(c), RIGHT4(w)`, where
`w=round_xn_over_d(quad(f),e,2000)` encoded by the `vf_replace_z` fixed-point
scheme (`17770-17816`). The outer TFM word supplies the full advance; the
packet moves the glyph by half tracking on each side.

**tagcode.** `assign_font_int` chr 5 (`3783-3790`, `32280-32305`) scans font,
`scan_char_num` (0..255, bad input clamped to 0, `10181-10189`), optional `=`,
`scan_int`; `set_tag_code` (`17234-17260`) only acts on `is_valid_char`
(`bc<=c<=ec` and `char_exists`). `abs(fix_int(i,-7,0))` is a bit mask: 4
clears `ext_tag`, 2 clears `list_tag`, 1 clears `lig_tag`; positive/zero is a
no-op. Assignment ignores grouping/`\global` (it mutates `char_info`, like
`pdf_mem` codes, not eqtb). Readback `\the\tagcode\font\char` uses
`get_tag_code` (`13455-13471`): 1/2/4 for lig/list/ext, 0 for none, -1 for an
invalid char. Probe 6 read base `f`=1, letterspaced `f`=0 after `-1`.

**lp/rp/ef/kn/st/sh.** `set_lp_code`/`set_rp_code` (`17274-17290`) clamp
`[-1000,1000]`; `set_ef_code` clamps `[0,1000]`; `set_kn_bs_code`,
`set_st_bs_code`, `set_sh_bs_code`, `set_kn_bc_code`, `set_kn_ac_code`
(`17295-17330`) all clamp `[-1000,1000]`. They live in `pdf_mem` blocks with
lazy `init_font_base` defaults 0 (ef 1000). `kn_bs/st_bs/sh_bs` adjust
interword glue in `adjust_interword_glue` (`17340-17370`);
`kn_bc/kn_ac` build auto-kerns (`17372-17401`). Readback exists for all
(`10082-10093`). These tables are runtime-only.

**PDF identity.** Probe 2 (`p2.tex`) ships a letterspaced CMR10 and yields
**one** embedded font object, `RGRBLM+CMR10`, Type 1, subset, object 4; there
is no `cmr10+100ls` resource, descriptor, or ToUnicode map. `pdftotext`
recovers `ff fi A B`. Tracking is therefore advance/positioning from the
expanded TFM width table plus packet shifts, against the shared physical face.
The Rust PDF layer already keys resources by map identity + TFM name
(`pdf/mod.rs:118-140`, `pdf/font.rs` descriptor cache); the letterspaced
record must not create a second face.

**Format dump/load.** `font_info` (name, widths, `char_info`, params,
`font_glue`) is dumped (`33091-33128`); `pdf_font_type` and all `vf_*`
pointers are not (`17985`, `33227-33243`). Probe 3 dumped a format containing
`cmr10+100ls`; probe 5 loaded it and still saw `\fontname=cmr10+100ls`,
`\fontdimen2=3.33333pt`, and width `16.58337pt`, but PDF shipout failed:
`!pdfTeX error: pdftex (file cmr10+100ls): Font cmr10+100ls at 72 not found`.
Thus the font record persists but the virtual mapping does not; letterspacing
is runtime-only in practice. Do not add VF state to the format schema.

## Existing Rust seams

- `crates/lrs-vm/src/fonts.rs`: `parse_tfm`, `read_font_info`,
  `State::install_parsed_font`, `FontInfo` (`widths`, `char_info`, `name`,
  `param_table`), `find_font_dimen`/`set_font_param`, `register`.
- `crates/lrs-vm/src/assign.rs::assign_assign_font_int` currently handles
  chr 0..4 only; add tag 5 and later 7..11. Register `letterspacefont` beside
  `font`; add `cmd`/dispatch/print cases mirroring `DEF_FONT`.
- `crates/lrs-vm/src/pdf/vf.rs`: `ParsedVf`, `VfLocal`, `VfStore`, `VfKind`,
  `store_scaled_f`. A synthetic `ParsedVf { locals:[base], default_local:0,
  packets }` reuses shipout unchanged.
- `crates/lrs-vm/src/pdf/shipout.rs::ensure_vf_kind`/`vf_output_char` already
  execute packets; a pre-set `VfStore` entry bypasses `.vf` lookup.
- `crates/lrs-vm/src/dump.rs` already calls `self.pdf_vf.reset()` on load,
  matching the source's non-dumped VF arrays.

Minimal slice: clone the parsed base `FontInfo`, adjust all width words,
suffix `name`, install a fresh param table, synthesize packets, and record
the runtime VF mapping; add `tagcode` setter/readback over `CharInfo.tag`.
No new serialized field is needed if `FontInfo.name` carries the suffix; the
risk is later face lookup by that suffixed name, so either keep a base-name
field (schema bump) or guarantee the runtime VF entry is always consulted.
This identity choice is the one source-uncertain point; probe it first.

## Acceptance examples

- `\letterspacefont\lsfont\tenrm 100`: `\fontname\lsfont`=`cmr10+100ls`;
  `\wd\hbox{\tenrm AB}`=14.58337pt vs `\wd\hbox{\lsfont AB}`=16.58337pt;
  base unchanged. After the sty formula, `\fontdimen2\lsfont`=3.66666pt
  (1.1×3.33333pt), base still 3.33333pt.
- `\tagcode\lsfont`f=-1`: readback 1→0; `\hbox{ffi}` width 8.33336pt→
  11.88893pt (three glyphs + 3pt tracking), base font still 8.33336pt.
- PDF: one subset CMR10 object, no extra font resource; text extractable.
- Format: name/fd2/width survive; PDF use fails as quoted above (expected
  reference limitation, not an acceptance pass).

## Explicit boundaries

Implemented today: `lpcode`/`rpcode`/`efcode` tables, VF file parsing and
packet execution, persistent font parameter/glue state, shared PDF font
resources, partial ligature fix. Proposed next slice: `letterspacefont` font
construction + `tagcode`. Deferred: `knbscode`/`stbscode`/`shbscode` and
`knbccode`/`knaccode`, full microtype tracking, `nolig` convenience keyword,
VF/format persistence, OpenType/XeTeX paths, and any claim that Tufte or
letterspacing works.
