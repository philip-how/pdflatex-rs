# Microtype next slice: protrusion contract (2026-11-12)

Source checks: canonical `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web` and matching `/tmp/opencode/m3src`; oracle pdfTeX 3.141592653-2.6-1.40.29. No engine edits.

## Exact pinned behaviour

Registration: `pdftex.web:32312-32316`; command code 78 (`crates/lrs-vm/src/cmd.rs:112`). Parse (`32284-32306`): save `n=cur_chr`; `scan_font_ident`; `n=6` (`no_lig_code`) is a special no-ligature query; `n<2` means hyphen/skew char; otherwise `scan_char_num` (0..255, `10181-10188`), `scan_optional_equals`, `scan_int`. No input clamp before the setter.

Storage: global arrays `pdf_font_lp_base/rp_base/ef_base` (`20609-20611`) index per-font 256-word `pdf_mem` blocks, lazily initialised to 0/0/1000 (`17274-17292`). Setters clamp lp/rp to `[-1000,1000]`, ef to `[0,1000]` via `fix_int` (`15443-15451`). Getters default to 0/0/1000 and are macros in `/tmp/opencode/m3src/pdftex.h:33-40`; canonical WEB only calls them (`10084-10086`, `20885-20889`). The bases are raw C arrays, not eqtb, so assignments persist across groups and are effectively global. Oracle confirms.

Font copies: `copy_font_info` (`17867-17917`) does **not** copy lp/rp/ef bases; a `\pdfcopyfont` target starts at defaults. `copy_expand_params` (`17469-17481`) initialises and aliases the base font's three bases to the expanded font. This engine has no `\pdfcopyfont`/`PDF_COPY_FONT` at all, so copy semantics are a later contract, not this slice.

Consumers: `char_pw` (`20866-20896`), `left_pw`/`right_pw` (`20658-20659`), `find_protchar_left/right` (`24591-24658`), `total_pw` (`24664-24710`), margin-kern insertion right (`25908-25927`) and left (`25988-25998`), hpack margin-node width (`20979-20999`), node type/size (`3772-3773`). Level >1 uses `total_pw` in line breaking (`25196-25218`), including discretionary edge cases (`24674-24706`). Expansion is separate: `char_stretch/shrink` (`20688-20724`), `get_ef_code` consumers (`20780`, `20809`, `20841`), `hpack(cal_expand_ratio)` (`20965+`).

## Existing engine seams / gaps

Present: `FontInfo` (`crates/lrs-vm/src/fonts.rs:93-140`, no lp/rp/ef fields); `new_font` (`fonts.rs:755-850`); hyphen/skew assignment (`crates/lrs-vm/src/assign.rs:807-819`); readback (`crates/lrs-vm/src/scan.rs:621-634`); registration (`fonts.rs:894-895`); printing (`crates/lrs-vm/src/print.rs:1053-1058`); `PDF_PROTRUDE_CHARS_CODE` and name (`crates/lrs-vm/src/eqtb.rs:127,325`) but **never read**; paragraph line assembly (`crates/lrs-vm/src/paragraph.rs:2275-2380`); node enum (`crates/lrs-vm/src/nodes.rs:961-1035`); hpack (`nodes.rs:2486+`). Missing: lp/rp/ef storage and primitives, margin-kern node type, word-boundary finders, insertion, level-2 `total_pw`, and any expansion machinery. No dummy assignments.

## Proposed single first slice (protrusion only)

Manager note: this is a staged research proposal, not an approved complete
microtype contract. Default level-2 behavior requires the additional line-break
consumer described below. Verify source/probes before implementing; do not
claim default microtype parity from the level-1 subset.

1. Add `lp_codes/rp_codes/ef_codes: [i16;256]`-style fields (or sparse map) to `FontInfo`, defaults 0/0/1000; register three primitives; extend scan/readback and print; clamp exactly.
2. Add a margin-kern node (or Kern subtype) carrying `font`, `character`, `side`; include it in hpack width and node copy/free/format/shipout paths.
3. At `justify_line` line assembly, after leftskip/rightskip placement and before hpack, for `pdfprotrudechars>0` find the actual edge char with source-faithful skip/disc/box descent, compute `round_xn_over_d(quad(font), code, 1000)`, and insert the negative kern.
4. Do not implement `total_pw`/level-2 badness or expansion; a level-2 document (microtype default) will still not match, though it can load.

## Exact oracle probes

- `\font\x=cmr10 at 10pt`, then `\lpcode\x65=1234 \rpcode\x65=-2000 \efcode\x65=-5 \efcode\x66=2000`: readback `1000/-1000/0/1000`; unset 90 `0/0/1000`. `{...=321}` and `\begingroup...=8` both persist (`321`, `8`).
- `\lpcode\x`.=1000`, `\pdfprotrudechars=1`, `\hsize=4cm`, `\vbox{\x .Test\par}`: `\showbox` begins with `\kern-10.00002 (left margin)` before `.`.
- `\rpcode\x`.=1000`, `\pdfprotrudechars=2`, `Test.`: `\kern-10.00002 (right margin)` after `.` before `\parfillskip`; box width 113.81102, glue set 102.36658fil.

## Unknowns / next boundary

Canonical WEB lacks the `get_*` macro bodies and base allocation; behaviour above is from the matching `pdftex.h` and setters. Level-2 line breaking (`total_pw`) and `\pdfcopyfont` alias/default semantics are deliberately out of this slice, as is all efcode/expansion consumption. Paid engineer should verify the oracle probes before coding.

## Implementation update (2026-11-12)

The paid slice verified and implemented level 1 **and** level 2; the exact
contract and evidence are in `M2B-PROTRUSION.md`.  One correction to the
report's format assumption: pinned pdfTeX dumps `pdf_mem` code contents but
not the per-font `pdf_font_*_base` bindings.  A genuine dump/load oracle
(`/tmp/lrs-fontcode-dump-oracle-5yo8pm47`) reads `321/654/567` before dump
and `0/0/1000` after load, so code storage is runtime-only here and
`load_format` clears it.  Schema 29 is for the new `MarginKern` node, not
font-code persistence.  `\pdfcopyfont` and the expansion consumer remain
explicitly unimplemented.

