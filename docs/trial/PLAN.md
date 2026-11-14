# Trial plan: a primitive-level TeX engine (`lrs-vm`)

Branch: `tex-engine-trial`.  This document is the source of truth for
direction.  Agents implement it; they do not change it.  If something here
looks wrong, say so in your hand-off report instead of working around it.

## Goal

Every LaTeX document produces the same PDF as pdfLaTeX, produced entirely
by our own Rust code.  We never call `pdftex`/`pdflatex`, `kpsewhich` or
other TeX tools at build time; they are only the test oracle.  Performance
comes second, but nothing may close off: a fast format snapshot,
incremental re-typesetting, and native Rust accelerators for hot packages.

### Compatibility profile (pinned)

- Reference: TeX Live 2026 / TinyTeX at `~/.TinyTeX`, pdfTeX
  3.141592653-2.6-1.40.29, its installed packages, fonts, `texmf.cnf` and
  `pdftex.map`.  We behave as that exact pdfTeX would.
- "Same PDF" means, in order of strictness:
  1. **Gate:** same page count and media boxes; the same glyphs from the
     same fonts at the same positions (to pdfTeX's output precision,
     0.001 bp at `\pdfdecimaldigits=3`), same rules/paths, images, links,
     annotations, outlines and document info except Producer/Creator/IDs;
     rasters identical at 144 dpi.
  2. **Target:** page content streams identical after decompression and
     whitespace normalization.
  3. Not a goal: byte-identical files (object numbering, subset tags,
     trailer IDs, compression).
- Auxiliary files (`.aux`, `.toc`, `.out`, `.bbl` input, ...) must match
  pdfLaTeX's byte for byte on every pass.
- External programs: the harness runs BibTeX/Biber/makeindex for both
  engines and feeds the same outputs to both.  Native Rust replacements
  are out of scope for this trial.

## Architecture

- New crate `crates/lrs-vm`: a faithful implementation of TeX82, e-TeX and
  pdfTeX 1.40.29 as observed, including pdfTeX's changes to existing
  algorithms (font expansion and character protrusion in the line breaker,
  `\pdfadjustspacing`, `\pdfprotrudechars`, ...), not only its new
  primitives.  It executes the real `latex.ltx`, `.cls` and `.sty` files.
  It does not depend on `lrs-tex`, `lrs-layout` or `lrs-engine`.
- User direction (2026-11-11): `lrs-vm` is the primary repository path.  The
  older pipeline lives together under `legacy/crates/` (`lrs-tex`,
  `lrs-layout`, `lrs-pdf`, `lrs-engine`, `lrs-cli`); one workspace keeps it
  buildable, while the workspace `default-members` select `lrs-vm` and
  `lrs-kpse` so the default build/test path is native.  Legacy-only assets,
  examples and historical benchmark material live under `legacy/`; shared
  harnesses such as `bench/texbench` stay at the root.  This authorizes
  organizational relocation, not legacy rewrites or deletion.
- **Back end:** `lrs-vm` gets its own shipout/PDF writer that consumes TeX
  boxes losslessly (whatsits, `\pdfliteral`, object reservation and
  references, forms, annotations, color stack, exact shipout order).
  Individual pieces of `lrs-pdf` (Type1 parsing/subsetting, image decoding,
  compression) may be reused only after checking them for calibration code
  and floating-point positioning.  Do not route through `lrs-pdf`'s
  document model.
- **Files:** a Rust kpathsea-compatible resolver (reads `texmf.cnf`,
  `ls-R` databases, applies TeX's search order, default extensions and
  local-file shadowing).  No subprocesses.
- **No silent stubs.**  A primitive is either implemented to match pdfTeX
  or left undefined (so `\ifdefined` and friends see the truth).  Never
  fake a result: packages branch on these.  `docs/trial/PRIMITIVES.md` is
  the feature matrix and must be kept current.
- Behaviour that LaTeX code sets (fonts, parameters, page layout, float
  rules) comes from executing that code.  The engine core never matches on
  package, class or document names and never contains calibration
  constants.  The only constants are TeX's and pdfTeX's own defaults.
- **Accelerators** (milestone 5) are an explicit registry.  An accelerator
  is guarded by the exact meaning of the macro it replaces and of every
  helper it depends on; if any guard fails, or tracing is on, the macro is
  interpreted instead.  It must leave state, diagnostics and side effects
  identical to the interpreted macro.

## Specification and licensing

`scripts/fetch-spec.sh` downloads into `.spec/` (gitignored).

- `lrs-vm` is licensed **GPL-2.0-or-later** (other crates keep
  MIT/Apache).  This lets us port from `pdftex.web` and pdfTeX's C sources
  (`texk/web2c/pdftexdir/*.c`, e.g. `writet1.c`, `writefont.c`,
  `writeenc.c`, `tounicode.c`) as well as `tex.web` and `etex.ch`.
- Cite the source on ported routines (`// tex §366`, `// pdftex §1502`,
  `// writet1.c: t1_subset`) so the code can be checked against it.  Keep
  Knuth's naming condition: we never call our program TeX.
- Port algorithms, not architecture.  Never copy the Pascal/C memory model:
  no global `mem` array of words, no packed-field encodings, no global
  mutable state, no goto-shaped control flow.  Data structures are
  idiomatic Rust; control flow and arithmetic follow the source routine by
  routine.  Compact encodings are welcome for speed (e.g. a `u32` token)
  but only behind a typed newtype API; no code outside that type's module
  does arithmetic on the raw bits.  Arithmetic:
  `scaled` is i32 sp with TeX's `xn_over_d`, `x_over_n`, `nx_plus_y`,
  `badness`, `round_decimals`, `print_scaled` and TFM fix_word scaling
  (§571-575).  `glue_ratio` is `f64`, as in web2c, and is used exactly
  where tex.web uses it (glue setting in shipout, §625, §634).  Nowhere
  else may floating point affect a dimension.
- Node lists live in an arena with `u32` handles.  All interpreter state
  is plain, serializable data.  The format file (`.lfmt`) is a serialized
  snapshot taken under INITEX's dump rules; it is distinct from future
  incremental checkpoints and must reload into a state that behaves
  identically (tested by running the trace suite on a reloaded format).
  INITEX-only operations such as `\patterns` (§960) are tested separately
  in explicitly labelled INITEX-only traces and loaded-mode rejection tests;
  ordinary checks in mixed traces must remain covered after format reload.
- Diagnostics (`\show*`, `\tracing*`, errors) are byte-identical to
  pdfTeX's log.  They are our finest-grained oracle, not a nicety.

## Oracle and tests

- `crates/lrs-vm/tests/trace/*.tex` + committed expected `.log`:
  normalized log equality with `pdftex -ini -etex`.
  `scripts/vm-oracle.sh` regenerates them; `scripts/vm-diff.sh` diffs one.
- Differential fuzzing: generated token soup, macro programs and box
  programs run through both engines; any log difference is a bug.
- TRIP and e-TRIP: complete applicable pass, with documented and justified
  mode differences.  Not a pass-rate.
- `bench/texbench/`: the full-document harness (moved from `/tmp`),
  comparing **unmodified** sources by default.  Prepared variants (e.g.
  `lmodern` injection) are kept only as labelled extra cases.  A corpus
  document that does not compile under the pinned pdfLaTeX gets the
  smallest source fix that makes it compile there, recorded in the case
  and applied identically to both engines.
- From the first shipped page on, every milestone is also gated by PDF and
  auxiliary-file comparison, not only traces.
- Speed tracking from milestone 1: time to process `latex.ltx` (which
  loads the expl3 kernel) and to load the `.lfmt`, against pdfTeX.

## Milestones

0. **Groundwork.**  Harness vendored in `bench/texbench/`;
   `docs/trial/PRIMITIVES.md` lists every primitive pdfTeX defines, which
   ones `latex.ltx` executes during format build (measured, in first-use
   order), and which ones the corpus uses at run time.
1. **Interpreter and format.**  Everything `latex.ltx` needs, driven by the
   measured list (this includes some box and pdfTeX primitives).  Accept:
   trace suite green; `lrs-vm -ini -etex latex.ltx` gives a log identical
   to pdfTeX's and dumps an `.lfmt`; the trace suite passes again on the
   reloaded format.
2. **Typesetting.**  Nodes, packing, paragraph builder with hyphenation and
   pdfTeX's expansion/protrusion, math, alignment, page builder, `\output`,
   inserts, marks.  Accept: `\showbox`/`\showlists` traces identical;
   TRIP/e-TRIP complete.
3. **Fonts and PDF.**  `pdftex.map`, `.enc`, TFM/VF, Type1 embedding and
   subsetting, `\pdfglyphtounicode`, shipout, the pdfTeX PDF primitives
   used by `pdftex.def`, `graphicx`, `hyperref`, `color`.  Accept: the
   texbench smoke suite passes at the gate level.
4. **Corpus parity.**  Corpus of at least 100 documents across classes and
   common packages (sources from arXiv and CTAN examples, unmodified).
   Exit: 100% gate-level on the corpus.  Fix the engine, never documents.
   **User scope amendment (2026-11-14):** the current 108-document checkpoint
   may proceed with the two explicitly accepted limitations documented in
   [USER-ACCEPTED-CORPUS-LIMITATIONS-2026-11-14.md](USER-ACCEPTED-CORPUS-LIMITATIONS-2026-11-14.md):
   the confirmed reference-memory bug in 14505 and inspection-budget no-verdict
   in 08149. Keep their strict FAIL/NO VERDICT results and the full inventory.
   Report 106 verified full passes + two accepted limitations; do not claim
   literal 100% gate parity or require a memory-compatibility rewrite for
   14505. This is not a general waiver for other differences or regressions.
5. **Speed.**  Snapshot load time, incremental re-typesetting from
   checkpoints (designed in a spike after milestone 2, before state
   representation is frozen), guarded accelerators, parallelism.

## Rules for agents

- Work in your own worktree branched from `tex-engine-trial`.  Link the
  toolchain first: `ln -s /home/philip/Developer/latex-rs/.tools .tools`.
  TeX binaries: `export PATH=$HOME/.TinyTeX/bin/x86_64-linux:$PATH`.
- Small, focused commits.  `cargo test -p lrs-vm` must pass before you
  hand off.  Do not touch other crates unless your task says so.
- Never special-case a test input to make it pass.  If a test needs a
  feature you were not asked to build, leave it failing and report it.
- Hand-off report: what is done, what is not, test counts, and anything
  in this plan that looked wrong.
