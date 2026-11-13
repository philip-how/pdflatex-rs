# Genuine `\letterspacefont` + `\tagcode` (2026-11-13)

Status: implementation and verification complete for the bounded Type 1/VF
letterspacing slice. Both official Tufte cases now build from the pristine
class-breadth intake with the locked 3-pass schedule, locked BibTeX/makeindex
bytes, no shell escape and byte-identical every-pass auxiliary state. No
font-family, layout, microtype or full-corpus claim is made here.

## Source boundary

Canonical WEB (pinned, immutable):
`/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`,
SHA256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`,
matching `/home/philip/.cache/latex-rs-font6-ref/texlive-20260301-source/`.

Implemented from the actual source, not the report shorthand:

- `new_letterspaced_font`, `pdftex.web:17819-17840`: `get_r_token`, frozen
  identifier text, `define(u,set_font,null_font)`, `scan_optional_equals`,
  `scan_font_ident`, `scan_int`, `fix_int(cur_val,-1000,1000)` saturation.
- `letter_space_font`, `pdftex.web:17722-17817`: a **fresh**
  `read_font_info(u,font_name[f],"",font_size[f])`, optional `nolig` keyword,
  `quad(k)=0` fallback to a positive `quad(f)` (warning when still zero),
  source `round_xn_over_d(quad(k),e,1000)` on every width word, `+e`/`-e`
  name suffix plus `ls` (zero tracking therefore names `cmr100ls`),
  `vf_replace_z`, `RIGHT4(w) char(c) RIGHT4(w)` packets for every `bc..ec`,
  `vf_i_fnts=base`, `vf_e_fnts=0`, `vf_default_font=the one local`.
- `tagcode`, `pdftex.web:17234-17260`, `13455-13471`, `3783-3790`,
  `32280-32305`: valid-character lookup, `abs(fix_int(i,-7,0))` mask
  4/2/1 clearing ext/list/lig tags, positive/zero no-op, readback 1/2/4/0
  and `-1` for an invalid character. The `char_info` mutation is direct and
  ignores grouping/`\global`, as in the source.
- `nolig` calls the existing `set_no_ligatures` semantics (clear `lig_tag`
  for every existing character), not a package-level convenience.
- `knbscode`/`stbscode`/`shbscode`/`knbccode`/`knaccode` and full microtype
  tracking remain out of scope: `letterspace.sty:283-294` uses only
  `\letterspacefont`, `\fontdimen2`, `\tagcode`, `\lpcode`/`\rpcode`.

Implementation files: `crates/lrs-vm/src/fonts.rs` (construction, packets,
tag primitives), `crates/lrs-vm/src/assign.rs`, `scan.rs`, `print.rs`
(assignment/getter/printing). The primitive shares the source's
`DEF_FONT` command with `chr=1`, preserving all existing command numbers and
format meanings; `scan_font_ident` already gives `letterspacefont` the
source's current-font rule.

## Identity and persistence

The runtime virtual font points at the **original physical/base `FontId`**.
Shipout therefore reuses the existing `VfStore`, packet interpreter, font
resource/descriptor cache, subsetter, Encoding and ToUnicode: there is no
second synthetic PDF face and no clone of mutated base metrics. The synthetic
font's own TFM width word supplies the outer advance.

A format dump keeps `FontInfo` name/widths/params and the mutated `CharInfo`
tags but, exactly like pdfTeX's non-dumped `pdf_font_type`/`vf_*` arrays,
does not dump the runtime VF mapping. A loaded format therefore reports the
suffixed name, adjusted width, fresh `fontdimen` and tag state, then fails on
PDF use with `cmr10+100ls is not in pdftex.map`. That typed failure is the
reference lifetime, recorded rather than papered over by serializing VF state.
No serialized base-name field or schema-32 layout change was added.

The retained schema-32 format
`/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`
(SHA256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`)
still loads and reports `\letterspacefont`/`\tagcode` undefined, as expected.
Because a format's hash table cannot acquire names it never saw, a fresh
genuine pdflatex format was built **once** from the final code.

## Live pinned-oracle probes

Raw evidence: `probes/` (oracle pdfTeX 1.40.29 TL2026
`1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`).

- `scalars-tag-facts.json`: oracle and candidate diagnostics identical for
  zero/positive/negative/clamped tracking, names (`cmr100ls`, `cmr10+1ls`,
  `cmr10-1ls`, `cmr10+1000ls`, `cmr10-1000ls`), widths (base A 7.50002pt;
  e=±1 7.51001/7.49002pt; ±1000 17.50003pt/-2.5pt), fresh `fontdimen2/6`,
  mutation isolation, `tagcode` `f` 1→0 and invalid-char -1, and `nolig`.
- `pdf-face-*.pdffonts.txt`: both engines ship exactly
  `RGRBLM+CMR10` Type 1, subset, one resource; `pdftotext` recovers
  `ff fi A B`; `pdf-face-glyphs.json` shows identical glyph origins.
  No `cmr10+100ls` resource/descriptor/ToUnicode face exists.
- `base-size-facts.json`: an `at 12pt` base produces
  `cmr10+100ls at 12.0pt`, width 9.00002pt→10.20001pt, fresh
  `fontdimen6=12.00003pt`, `fontdimen2=4.0pt`; oracle and candidate
  diagnostics identical.
- `zero-quad-facts.json`: a synthetic TFM with `quad=0` warns
  `font has zero em size (\fontdimen6)` and keeps the width; after setting
  the base `\fontdimen6=20pt`, the fallback uses that base quad, yielding
  width 12.0pt and a fresh 20.0pt quad, identical to pdfTeX.
- `format-lifetime/`: build reports name/width/params/tag, load reports the
  same metrics/tags, and the subsequent shipout fails with the missing
  synthetic face and writes no PDF.
- `format-build-diff.txt`, `format-build-log-tails.txt`: fresh genuine
  `pdflatex.lfmt` (11,326,232 bytes, SHA256
  `ed02ff8361cf5326418ee58df20fc6fa35bd9668e0a9e009c8ef31b0c04c28cc`),
  normalized logs ours 1439 / oracle 1457 lines, first difference at
  normalized line 1399: the known dump-statistics tail, not a format-build
  failure. Both engines wrote their format and ended normally.

## Tests

New `crates/lrs-vm/tests/letterspacing.rs` (4 tests) pins the live scalars,
tag/nolig semantics, one-face PDF and dump/load lifetime. New unit tests in
`crates/lrs-vm/src/fonts.rs` cover the tag mask, `set_no_ligatures` and packet
encoding. Existing fixtures, comparers, normalizers and gates are untouched.

Final full suite: `cargo test -j1 -p lrs-vm -p lrs-kpse` —
**529 passed, 0 failed, 21 ignored** (TMPDIR=/var/tmp, jobs 1); the exact
log and per-crate sections are retained in `full-suite-result.txt`.  Every
existing fixture, comparer, normalizer and gate was left unchanged.
`docs/trial/PRIMITIVES.md` was regenerated from the actual binary:
**513 implemented, 41 missing**, including the two new names.

## Official Tufte replay

Driver: `run_tufte_letterspacing.py`. Inputs are the immutable
`docs/trial/corpus-class-breadth-intake-2026-11-13/` trees (verified source,
prepared and reference hashes; prepared tree equals pristine source). Raw
output stays outside git under
`/home/philip/.cache/latex-rs-build-tmp/letterspacing-2026-11-13/tufte/`.

Frozen environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
`TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`, `openin_any=p`/`openout_any=p`.
Candidate and reference use explicit `-no-shell-escape`; candidate workdirs
are source-only before pass 1. Locked `.bbl`/`.ind` bytes are installed after
reference pass 1. Every-pass auxiliary bytes and hashes are compared with the
public strict `texbench.compare.compare_pdfs` gate and target checks.

Result (raw `results.json`):

| case | passes | pages | gate | target | every-pass aux | candidate PDF |
| --- | --- | --- | --- | --- | --- | --- |
| ctan-tufte-handout | 3 | 5/5 | pass | pass | 3/3 (0 diffs) | 223211 B, `078050c1769e055d831e2c99411df48fa5fb57a1f65f0970812fd7e0992ea307` |
| ctan-tufte-book | 3 | 42/42 | pass | pass | 3/3 (0 diffs) | 444202 B, `6304bb5273067c3c1a592e80e32646b915cbc351069015f8e695751f8988f388` |

Per-pass candidate auxiliary state SHA256 (locked 2-pass-converged tail):
handout pass 1/2/3 =
`0bd9d05c…82d89` / `73c08f27…a9ab4` / `73c08f27…a9ab4`;
book pass 1/2/3 =
`f47b28b8…21929` / `108f00ac…b20e7` / `108f00ac…b20e7`.
Each pass matched the reference auxiliary bytes exactly; the candidate trees
were source-only before pass 1 (5 files handout, 13 files book, no `.aux`).
Reference PDFs were re-hashed from the immutable intake
(`f9507dff…5b779` handout, `c69277a6…2ba3` book) and the pristine source
trees were re-hashed after every case.

Both cases: 47/47 pages structure-clean, target-identical and raster-exact;
zero engine error lines; `byte_equal=false` (first difference at byte 10)
because the PDF files are not byte-identical even though visuals/targets/aux
match. This is not a corpus-wide or byte-equality claim.

## Artifacts

- Final feature/test code: `712a243` (docs commits follow; no source change).
  Pushed ref `t3/tufte-letterspacing-tagcode`; no PR or review launched.
- Engine: `/home/philip/.t3/worktrees/latex-rs/t3-14e186a6/target/debug/lrs-vm`,
  63,578,264 bytes, SHA256
  `35c505e5fb530277c9573ea3f683db5f23429c43dee066760e7f3f4a548f6e31`.
- Fresh genuine format: 11,326,232 bytes, SHA256
  `ed02ff8361cf5326418ee58df20fc6fa35bd9668e0a9e009c8ef31b0c04c28cc`,
  header `LRSFMT01` + schema **32** (no layout change).
- `lrs-vm --list-primitives` reports both new names; regenerated
  `PRIMITIVES.md` counts 513 of the 554 pinned names implemented, 41 missing.

## Remaining boundaries

- No `knbs*`/`stbs*`/`shbs*`/`knbc*`/`knac*`, no full microtype tracking.
- No VF serialization, no runtime code-table alias, no synthetic PDF face.
- No change to the approved partial-ligature font-six known gap.
- No full 49-document, reference-campaign, benchmark or paper-acceptance run.


## Focused review status (2026-11-13)

The independent HIGH review of exact `4d077df` returned NO-GO for two
ordinary-input P2 defects: tag mutations do not propagate through persistent
source-shared automatic-font aliases, and declaring automatic expansion on
a synthetic letterspaced font does not propagate expansion parameters to its
already virtual local fonts. Reproducers and source evidence are retained in
`/var/tmp/lrs-review-4d077df/REVIEW.md`. Both defects must be repaired before
this feature merges; the supplied Tufte successes do not close these paths.
These findings are separate from the user-deferred font-six layout gap.

The manager removed the stale manifest entry for absent `./texput.log`;
all remaining 62 committed probe artifacts verify. No probe artifact or
comparison was discarded, and no implementation was changed by this
packaging correction.

## Repair follow-up (2026-11-13, commit c51f70a)

Both P2 findings were repaired in a separate candidate: persistent source
`char_base` identity now survives automatic expansion and format dump/load
(schema 33 rejects all older headers), and `\pdffontexpand` on an already
virtual letterspaced font propagates to its locals. The retained schema-32
format above is therefore no longer loadable; the new fresh format is
11,326,404 bytes, SHA256
`c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`,
and the new engine binary SHA256 is
`5607e965839714060cb93e17895545c211c80bb463c7fe3a4bfdbabc612e6745`.
Full suite is 537/0/21; both official Tufte cases again pass three passes
with 6/6 byte-equal auxiliary snapshots. Exact repros, source rationale and
limits are in `docs/trial/letterspacing-identity-fix-2026-11-13/`.
