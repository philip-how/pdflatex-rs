# Beamer/PGF transparency resource lifecycle (2026-11-13)

Status: **diagnosed, no engine defect; the pilot gap is a compression-dependent
resource alias.**  This report does not change the gate, normalizer, harness,
engine output, source documents, or the pilot counts.  It adds source-exact
regression fixtures for the PGF mask lifecycle and records why the default
Beamer run still differs at the strict stream-target level.

> **Update 2026-11-13 (object-stream backend):** the declared
> `\pdfobjcompresslevel` deviation is now closed in
> `docs/trial/M3-PDF-OBJECT-STREAMS.md`.  Replaying the same unmodified
> 31-page default source with genuine `/ObjStm`/`/XRef` output passes gate,
> target, visual, structure, 31/31 target pages and every-pass aux; PGF mask
> keys now match because container allocation matches the source.  The
> historical diagnosis below is retained unchanged.

## Root and first source divergence

PGF does not invent mask numbers itself.  `pgfsys-pdftex.def` installs a
transparency group with `\immediate\pdfxform attr {/Group << /S /Transparency
/CS /DeviceGray >>}` and then uses `\the\pdflastxform` both as the ExtGState
resource key (`/pgfsmask<number>`) and as the `/G` form reference
(`pgfsys-pdftex.def:306-326`).  In pdfTeX, `\pdflastxform` is the **PDF object
number** of that form (`pdftex.web:34408-34438`), not the form counter
`pdf_xform_count` that names `/Fm<number>` resources.  Any PDF object allocated
earlier shifts the mask key.

Pinned pdfTeX's default output contains object-stream containers (`/Type
/ObjStm`) allocated at write points.  lrs-vm deliberately writes a
conventional xref table and no object streams, even when
`\pdfobjcompresslevel` is requested
(`crates/lrs-vm/tests/pdf_shipout.rs::conventional_xref_is_used_even_when_object_streams_are_requested`).
Each reference ObjStm consumes an object number, so every later PGF mask key
moves; the form's content, extents, group, and `/Fm` names do not.

The first source-query point is the first frame `\pdfxform`:

| query point | reference default | candidate | reference with `\pdfobjcompresslevel=0` |
|---|---:|---:|---:|
| `\begin{document}` (`\pdflastxform`) | 19 | 18 | 18 |
| after `\begin{frame}` | 20 | 19 | 19 |
| end of minimal title page | 32 | 31 | 31 |

The control sets `\pdfobjcompresslevel=0` **before** `\documentclass`; setting
it later is too late because the first PDF write fixes the level.  Under that
control, every query and every `/pgfsmask<number>` key matches exactly.

## Full 31-page pilot diagnosis

Reference and candidate both have 20 ExtGState soft masks on every page (the
resources are pooled).  Matching each candidate mask to the reference mask by
the SHA-256 of its decoded `/SMask /G` stream plus BBox gives a 1:1 mapping:
no candidate mask is extra, unused, or missing, and no reference mask is
dropped.  All 20 masks in each file are invoked at least once in the page
content.  The only difference is the key name.

For all 31 pages, after replacing each `/pgfsmask<number>` token by its
semantic mask identity, the normalized content streams are identical.  The
144 dpi rasters are exact on all 31 pages, font identity/encoding/widths/
ToUnicode pass, other page objects match, every auxiliary file matches, and
both engines exit 0.  The sole gate failure is `pdf_envelope` (the ExtGState
dictionary keys); the target fails only on the same names.

The mask-number offsets are exactly the object-stream effect: across the 20
masks the offset ranges from 1 to 10, and in all 20 cases it equals the number
of reference ObjStm objects whose object number is below the reference mask
form number.  The reference contains 11 ObjStm objects
(`11,291,444,609,717,909,1087,1255,1444,1613,1774`); the candidate contains 0.

Diagnostic control (not the acceptance case): recompiling the same 31-page
source with `\pdfobjcompresslevel=0` before `\documentclass` makes the
reference names match the candidate.  The existing harness comparison then
reports gate **true**, target **true**, visual **true**, structure **true**,
31/31 identical target pages, zero page differences.  This proves the gap is
object-number/compression aliasing, not a PGF lifecycle, form ownership,
resource reset, or write-once defect.  The control source is not counted as a
pilot case and no case source was changed.

The stage-1 report's wording "extra `/pgfsmask1050`" describes a name-level
lookup, not an extra semantic resource: candidate `/pgfsmask1050` is the same
mask as reference `/pgfsmask1056`.  Its minimal-title values were superseded by
this reproduction; the direction of the offset depends on where object-stream
containers happen to be allocated.

## Source contract and fixtures

No engine code was changed.  Generic PDF object/form/resource/C-global-reset
semantics and all existing font/Type1/VF/encoding behavior are untouched.

New additive fixtures:

- `crates/lrs-vm/tests/pdf/m316-pgf-mask-lifecycle.tex` reproduces PGF's
  primitive sequence: reserved page-resource objects, fading source form,
  immediate DeviceGray transparency-group mask form, `/pgfsmask<lastxform>`
  ExtGState and `/G`, nested-form use, later-page reuse without a new install.
  The committed oracle is
  `crates/lrs-vm/tests/pdf/oracle/m316-pgf-mask-lifecycle.pdf`.
  `pdf_shipout.rs::pgf_transparency_mask_lifecycle_uses_source_form_object_number`
  checks the source query log (`FADE=4`, `MASK=5`, `NESTED=8`, `REUSE=8`),
  exact mask name/object identity, both page uses, the DeviceGray group, the
  144 dpi/stream gate, fonts, and the whole normalized object graph against
  pinned pdfTeX.
- `crates/lrs-vm/tests/beamer/pgf-transparency-title.tex` is the official CTAN
  Darmstadt conference-talk title page plus one declared PGF fading used twice
  on page 2.  It instruments `\pgf@sys@pdf@install@mask` only with
  `\typeout` source queries; the rendered PDF is unchanged.  The committed
  oracle and aux are under `tests/beamer/oracle/`.
  `tests/beamer.rs::real_beamer_title_transparency_mask_lifecycle_is_source_exact`
  (ignored unless `LRS_REAL_FORMAT` is set) requires exactly three installs
  (`22`, `34`, `66`), one install for the reused fading, a second-page double
  use of `/pgfsmask66`, nested mask forms, exact content/raster/fonts and an
  identical `.aux`.
- `docs/trial/beamer-transparency/verify_alias.py` is a read-only diagnostic
  used for the analysis above; it does not participate in acceptance.

The fixture sets `\pdfobjcompresslevel=0` before `\documentclass` so its
pinned oracle and lrs-vm agree on object numbers.  That is a deterministic
*new fixture* choice, not a workaround for the existing pilot case.  At this
head the new 2-page Beamer fixture passes the existing
`bench.texbench.compare.compare_pdfs` gate, target, visual and structure
checks with 2/2 identical target pages, exact `.aux`, and the full VM/kpse
suite is green (`full-vm-kpse.log` in the evidence directory above).

## Case status and limits

- Beamer pilot (default, unmodified source): 31 pages, zero engine errors,
  every-pass aux pass, 31/31 exact 144 dpi rasters, 31/31 semantic mask sets,
  31/31 content streams identical after alias replacement, but gate false and
  strict stream target false because the ExtGState key names differ.  It is
  **not** claimed as a 31-page strict gate/target pass.  A fresh
  `run_pilot.py --ids beamer-conference-talk` replay verified the pinned source
  tree and reproduced reference PDF SHA-256
  `75b3ad6f181941f51caae88227cc603a1c57d0c3ae5678ba64ca48461bfa571b` and
  candidate SHA-256
  `d2e3dd7dfb43178617f0d7a0037fbd664ff9b0948755c934e2484d9083e1253f`
  (`gate_passed=false`, `target_passed=false`, `aux_passed=true`, 31 pages).
- Pilot counts remain 11/13 gate+target, 12/13 target, 13/13 aux.  The other
  failing case is the separate DenseNet InfoDict/date track.
- Implementing PDF object streams would be a compression/backend feature, not
  a resource-lifecycle fix, and is outside this task.  Renaming masks,
  subtracting one from object numbers, stripping resources, or forcing
  `\pdfobjcompresslevel=0` in the actual case would be calibration/workaround
  and was not done.  (The genuine backend was implemented in the separate
  object-stream task; see the update note above.)
- The strict target is defined as identical content tokens, so it cannot pass
  while object compression differs.  The gate includes resource keys even
  though the PLAN gate text does not list arbitrary ExtGState key names; that
  is a harness representational choice.  It is recorded here rather than
  changed.

## Verification at this head

- `cargo test -j1 -p lrs-vm -p lrs-kpse`: 494 passed, 0 failed, 18 ignored
  (the ignored count includes the real-format Beamer test and the existing
  real-format article tests).  Logs: `full-vm-kpse-final.log`.
- `cargo test -j1 -p lrs-vm --test pdf_shipout
  pgf_transparency_mask_lifecycle_uses_source_form_object_number`: 1 passed.
  Log: `m316-test.log`.
- `LRS_REAL_FORMAT=... cargo test -j1 -p lrs-vm --test beamer -- --ignored`:
  1 passed.  Log: `beamer-test-final.log`.
- The new 2-page Beamer oracle also passes the existing harness gate, target,
  visual and structure checks (2/2 target pages identical) and its aux matches
  exactly; this is a new compression-neutral fixture, not a pilot case.

## Reproduction evidence

Pinned candidate:
`/home/philip/.t3/worktrees/latex-rs/t3-01834334/target/release/lrs-vm`,
SHA-256 `1be3215aa5cc47af5e6c15e9cc11c4362ad5d33b7e66c2b15b4f388269f657e6`.
Format: `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
Canonical WEB: `.spec/pdftex.web` SHA-256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.

Raw reproduction files are under
`/home/philip/.cache/latex-rs-build-tmp/beamer-transparency-2026-11-12/`:
minimal/default and object-compression controls, full default pair, full
object-compression control, source-query logs, and
`full-default-alias.txt`.  The original pilot evidence remains under
`/home/philip/.cache/latex-rs-build-tmp/corpus-stage1-2026-11-13/`.

The central read-only check is:

```sh
python3 docs/trial/beamer-transparency/verify_alias.py \
  .../pilot-run/beamer-conference-talk/reference/beamerexample-conference-talk.pdf \
  .../pilot-run/beamer-conference-talk/candidate/beamerexample-conference-talk.pdf
```

The full object-compression control was produced from the same unmodified
31-page source with only this diagnostic line inserted before
`\documentclass`:

```tex
\pdfobjcompresslevel=0
```

and compared with the unchanged candidate using the existing
`bench.texbench.compare.compare_pdfs` (gate/target/visual/structure true,
31/31 target pages identical).  No repository source was edited for the
control and it is excluded from the pilot acceptance counts.
