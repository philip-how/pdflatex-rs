# Genuine virtual-font execution (M3, 2026-11-12)

Status: implemented and gated.  Ordinary installed virtual fonts (`VF`) now
drive native Type 1 PDF output.  Layout still uses the virtual TFM; only the
character pixels come from the packet and its physical local fonts.

Canonical sources checked while implementing:

- `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`, SHA-256
  `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
- Matching TeX Live C/WEB tree at `/tmp/opencode/m3src` (`pdftex.web`,
  `writeenc.c`, `writefont.c`, `writet1.c`, `mapfile.c`).

## Source routines

| pdfTeX source | Port |
| --- | --- |
| `do_vf`, preamble/font definitions (`pdftex.web:18113-18182`) | `pdf::vf::parse_vf` |
| `vf_def_font`, local `tfm_lookup`/`read_font_info` (`18070-18111`) | `VfRuntimeSink::resolve_local`, `Vm::vf_load_local` |
| packet builder/canonicalization (`18184-18266`) | `pdf::vf::parse_vf` / `build_packet` |
| `auto_expand_vf` (`18312-18341`) | `Vm::ensure_vf_kind` |
| `do_vf_packet` and `output_one_char` (`18344-18559`) | `Vm::vf_do_packet`, `Vm::vf_output_char` |
| `store_scaled_f` (`13313-13338`) | `pdf::vf::store_scaled_f` |
| `literal(s, scan_special, false)` for `xxx` (`16431-16468`) | `Vm::vf_special` |
| `fe_tree`/`write_fontencodings` (`writeenc.c:22-154`) | encoding union in `PdfDocument::write_font_objects` |

The runtime keeps decoded packets as canonical DVI byte strings and
interprets them at shipout, as the source does.  There is no packed `mem`
representation and no fake aliasing of virtual TFM names.

## Runtime versus format contract

- `Vm.pdf_vf: VfStore` mirrors `pdf_font_type`, `vf_packet_base`,
  `vf_default_font`, `vf_local_font_num` and the packet strings.  These are C
  arrays in pdfTeX that `store_fmt_file` does not dump; the store is
  runtime-only, is never serialized, and is cleared by `load_format`.
- Virtual-font classification is lazy: the first character output from a
  font looks for `<tfm>.vf` through `Host::find_file(..., Format::Vf)`.  A
  hit is virtual; a miss is real.
- Local physical fonts created by `vf_def_font` are ordinary `FontInfo`
  records in `State.fonts` and *are* serialized like source `font_info`.
  After load, the VF mapping is empty; reparsing the VF resolves the same
  local TFM and `tfm_lookup` reuses the restored record.
- No serialized layout or meaning was added, so the schema remains **31**;
  an existing genuine schema-31 format loads and can execute VF packets on
  first use.  No packed architecture, no `serde(default)` migration claim.

## Supported packet language

Byte commands match `pdftex.web:18001-18010` and `18360-18559`:

- `set_char_0..127`, `set1..4`, `put1..4` (set advances, put does not);
- `fnt_num_0..63`, `fnt1..4` canonicalized to `fnt_num_0`/`fnt1`;
- `set_rule`, `put_rule`, `right1..4`, `w0..4`, `x0..4`, `down1..4`,
  `y0..4`, `z0..4`, `push`/`pop`, `nop`;
- `xxx1..4` canonicalized to `xxx1`; only leading `PDF:`/`pdf:` payloads are
  emitted, with `scan_special` and `warn=false` semantics.

Scaling uses the source `store_scaled_f` with octal `@'40000000`/`@'400`
constants, signed two's-complement fix_words and the source error for a high
byte other than 0 or 255.  Packet positions, rules, specials and pushes use
the source integer state; the packet restores the parent `cur_h`/`cur_v` on
return.  `set` advances by the current local font metric after painting,
`put` does not.

Limits are typed source failures, never panics: `vf_max_packet_length=10000`,
`vf_max_recursion=10`, `vf_stack_size=100`, malformed operands, undefined
local fonts, unbalanced pushes/pops, bad `PRE`/`POST`, and `store_scaled_f`
range errors.  A character with no stored packet paints nothing and the
outer virtual TFM advance still applies, matching the source's empty packet.

## Physical output contract

Packet characters resolve through the existing native Type 1 path:

- local TFM metrics select the face (`pdf_font_cache.face`), the canonical
  PDF resource is shared by TFM name across sizes (`/F<first VM font>`), and
  `<` map entries are subsetted through the existing Type 1 subsetter with
  the real `.enc`, `/CharSet`, `/Widths`, `/ToUnicode` and descriptor path;
- packet `set`/`put` characters mark the physical font/code, not the virtual
  TFM, so CMap and subset closure are genuine;
- rules and `PDF:` specials use the ordinary `ContentBuilder` origin/state
  handling; `BT`/`ET`, `Tm` expansion and parent cursor restoration are the
  same as physical text.

Automatic expansion is real for virtual fonts: `\pdffontexpand` parameters
are propagated to local fonts (`vf_def_font`), `auto_expand_vf` reuses the
base packets and synthesizes expanded local metrics, and each expanded local
font still maps through its base physical map entry.  The M3 expansion
fixture exercises a non-unit `Tm a`.  VF-local expansion is therefore not a
silent no-op.

Two source-level corrections came out of this work:

- `writeenc.c`'s `fe_tree` is keyed by `.enc` **file name**; all fonts using
  one encoding share one `/Encoding` object containing the union of marked
  codes.  Times regular/bold therefore share `8r.enc` exactly as pdfTeX
  does, even when their used glyph sets differ.
- local fonts inherit the virtual font's expansion declaration during VF
  load, which is required for the expanded local variants to resolve through
  their base map entry.

## Tests and evidence

Unit tests (`crates/lrs-vm/src/pdf/vf.rs`):

- signed/negative fix_word scaling and invalid high bytes;
- short and `long_char` packet parsing, width checks, canonical font
  selection, unbalanced pushes, unknown commands, oversized/invalid char
  codes, preamble checksum/design-size warnings without abort.

PDF gates (committed pinned-pdfTeX oracles under `tests/pdf/oracle/`):

- `m315-virtual-fonts` — custom small VF: set/put, right/w/x/down,
  push/pop, rule, `PDF:` special, state restore, missing packet, and a nested
  VF whose local font is another VF;
- `m315-times-vf` — installed `ptmr7t`/`ptmr8t -> ptmr8r` and
  `phvr8t -> phvr8r`, 10/17 pt, T1 accented codes;
- `m315-times-forms` — the Times VF inside a Form XObject and `\cleaders`;
- `m315-vf-expansion` — `\pdffontexpand ... autoexpand` with a genuine
  non-unit `Tm a` and expanded local packets;
- `m315-encoding-share` — Times regular/bold sharing `8r.enc` and one
  source `/Encoding` object.

Each fixture compares page count, media boxes, decompressed whitespace-
normalized streams, 144 dpi RGB rasters, font identity/widths/encoding and
ToUnicode.  Live evidence is in the final handoff log paths.

Final source suite at this integration:
`cargo test -p lrs-vm -p lrs-kpse -j1` -> **472 passed, 0 failed, 12
ignored**, including 180 library tests, 245 PDF tests, 24 format tests and
the unchanged 329-entry gated trace set.  Log:
`/tmp/opencode/vf-final-suite2.log`.  Release binary SHA-256
`9503e190b74761a46d0f457d15ce3d8e089b4dc062929d92c075b665908962de`
against retained genuine schema-31 format SHA-256
`5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769`.

Format tests (`tests/format.rs`): dump before first VF use, and dump after a
first shipout created local physical fonts.  Both reloads parse the VF
runtime state, reuse/restore ordinary font records, keep schema 31 and match
the direct oracle PDF.

Manual one-word `\usepackage{times}` and the five affected paper cases are
reported below, not in the older readiness matrix.

### Five affected papers (same frozen harness, unmodified sources)

Command: `PYTHONPATH=. python3 -m texbench run --candidate vm --suite all
--cases attention resnet gan bert higgs --format=.../pdflatex.lfmt`.
Raw report and per-pass logs:
`/home/philip/Developer/latex-rs-artifacts/vf-2026-11-12/raw/five-final/`.

| Case | Result | Remaining blocker |
| --- | --- | --- |
| gan | **gate + target + aux pass** | none; was a `ptmb7t` VF fatal |
| bert | PDF written, gate/target fail | page-1 raster exact; page-2 text/spacing and named-destination positions differ; pass-1 `.aux` differs. No VF/font diagnostic. |
| attention | candidate exits 1 | `\leftmarginkern`/`\rightmarginkern` are still undefined (microtype's PDF driver); every reported error is that converter symptom, not VF. |
| resnet | candidate exits 1 | `Misplaced \cr`/alignment errors around `residual_v1_arxiv_release.tex:249`; sibling array/align track, not VF. |
| higgs | candidate exits 1 | physical Type 1 program `/Encoding is not an array or dup vector` while loading font 102; the failure is in the Type 1 encoding parser, before any VF packet diagnostic. PK/TTF/PFA and encoding-parser scope, not VF. |

So the VF slice unblocks the whole `7t` family and gives one complete paper
gate (`gan`), but it is not a five-paper pass and makes no such claim.  The
ranked next blockers are margin-kern primitives (attention), the already
in-flight array/align repair (resnet and shor), the physical Type 1 encoding
variant (higgs), then bert's remaining text/destination differences.

One-word `\usepackage{times}` evidence (candidate/ref in separate frozen
directories): both exit 0, no `!` lines; page count/media, normalized
streams, 144 dpi raster, font identity/encoding/widths/ToUnicode and `.aux`
all match.  Artifacts:
`/home/philip/Developer/latex-rs-artifacts/vf-2026-11-12/raw/times-oneword-final/`.


## Scoped review corrections (2026-11-12)

The integrated HIGH review found two ordinary valid-VF defects, retained in
`/tmp/latex-review-6ed6076/REPORT.md`. Commit `2385fa1` corrects both:

- Read both local-font area/name length bytes before skipping the ignored
  area, following WEB18080-18089.
- Keep the current local font optional until a glyph command needs one.
  Rule, movement and special packets, including empty or absent packets,
  need no local font definition (WEB18410-18435).

The new `m315-vf-local-fonts` oracle covers a nonempty ignored local area,
rule-only font, explicit empty packet and absent packet at nondefault sizes.
Its renamed TFM assets are unchanged installed `cmr10.tfm` bytes; VF files
come from the review's small `make_cases.py`, with an empty C packet added.
The committed PDF was generated by pinned pdfTeX 1.40.29.

Both original failing repros and their isolated controls were rerun against
freshly built candidate and pinned pdfTeX: all four cleanly exit zero and
match media, streams, 144dpi rasters and font/CMap gates. Evidence:
`/home/philip/Developer/latex-rs-artifacts/vf-local-fixes-2026-11-12/`.
Final full VM/kpse suite on corrected source: **478 passed, 0 failed,
16 ignored**, including 180 library tests, 251 PDF tests, 24 format tests,
and all 332 gated traces. Runtime builds/tests use a disk-backed TMPDIR;
no evidence was deleted to recover the review's exhausted tmpfs.
The source corrections were verified by the manager; no second broad GPT
review or repeat real-paper campaign was run. All other scoped integrated
review checks had passed. Schema remains 31.

## Limits

- PK, TrueType, OpenType, PFA and synthetic font formats remain outside this
  slice.  Fonts without a readable `.vf` stay real; fonts with unsupported
  map formats still fail visibly.
- VF `xxx` strings longer than 255 bytes keep the source's eight-bit
  canonical length byte; ordinary installed VFs use short strings.
- Missing or malformed local fonts follow the ordinary TFM-error path and
  may leave the null font in the packet, as the source does; they are not
  silently replaced.
- No claim of whole-corpus, whole-option microtype, `\pdfcopyfont`,
  letterspacing or byte-identical PDF output.
