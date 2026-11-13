# e-TeX `\middle` delimiters: source contract, implementation and evidence

Date: 2026-11-13. Branch: `t3/etex-middle-delimiters` (unmerged, pending one
batched Sol HIGH review). Base: `6117fb4`; tested source/fixture commit
`00d9cbf`; this report and its evidence manifest follow it.

## Result

`\middle` is now a genuine e-TeX primitive and is handled by the same
`left_right` scanner as `\left`/`\right`, not by an alias, macro, package
patch or harmless no-op.  The port follows `pdftex.web` §1120/§680 for
registration, scanning, delimiter sizing, math-class spacing, bin/ord
context, generalized fractions, printing and error recovery.

The reduced real-format expression extracted from arXiv:2401.01700 source
line 772 compiles with exit status 0, zero TeX errors, and matches the pinned
pdfLaTeX PDF at both the content/raster gate and the font gate using a fresh
genuine format built by this engine.  The actual 2401.01700 paper's former
first gap (`Undefined control sequence` on `\middle`, 46 errors) is gone: its
pass-1 `main.aux`/`main.out` are byte-identical to the reference, with zero
TeX errors.  The paper still stops on the **separate** Type 1 CharString
fatal (`CharString stack has 10 entries, command 4 needs 1`) in the font
writer; that is not this scope and is not counted as a pass.  No PDF was
forced and no second pass was attempted.

## Source contract

Pinned sources (unchanged):

- Canonical WEB: `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`
  SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
- Oracle: `~/.TinyTeX/bin/x86_64-linux/pdftex` 1.40.29 (TeX Live 2026),
  SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Official source tree: `~/.cache/latex-rs-font6-ref/texlive-20260301-source/texk/web2c/pdftexdir`.

Exact source facts used:

- `pdftex.web:21647-21668`: `left_noad`/`right_noad`; `middle_noad==1` is a
  `right_noad` subtype, and `delimiter==nucleus` for both.
- `pdftex.web:31214-31270`: `primitive("middle",left_right,middle_noad)`;
  `math_left_right` treats `t<>left_noad` outside `math_left_group` as
  mismatched, reports `Extra \middle` with help `I'm ignoring a \middle that
  had no matching \left.` inside `math_shift_group`, or calls `off_save`.
  For a middle it creates a `right_noad` with subtype `middle_noad`, scans
  the delimiter, calls `fin_mlist(p); unsave`, then starts a fresh
  `math_left_group` with `link(head):=q; tail:=p; delim_ptr:=p`.
- `pdftex.web:31160-31200`: `fin_mlist` compleat-noad path uses the most
  recent `delim_ptr`, not the leftmost noad: a fraction that crosses a
  middle is inserted after the last `\left`/`\middle`.
- `pdftex.web:22443-22464`, `23091-23160`: first pass treats a
  `right_noad` (including middle) as a left context for bin/ord conversion;
  second pass sizes every left/middle/right delimiter from the same global
  `max_h`/`max_d` and `make_left_right`, classifies a middle as
  `close_noad` before it and `open_noad` after it.
- `pdftex.web:21838-21843`: `show_node_list` prints `\middle` for a
  `right_noad` with subtype `middle_noad`, and prints limits only for noads
  before `left_noad`.
- `pdftex.web:37586-37772`: `\middle` is an e-TeX primitive with `chr_code`
  `middle_noad`; `print_cmd_chr` prints `\middle`.

## Implementation

Files changed (source delta is exactly commit `00d9cbf` on base `6117fb4`):

- `crates/lrs-vm/src/mathmode.rs`
  - `math_left_right`: faithful `t=LEFT_NOAD/MIDDLE_NOAD/RIGHT_NOAD`
    dispatch, `Extra \middle` recovery, direct `right_noad` subtype
    construction, middle `fin_mlist`/`unsave`/`push_math` continuation.
  - `fin_mlist`: fraction placement through `delim_ptr`; the old
    "insert after the first left noad" approximation is gone.
  - `mlist_to_hlist`: middle acts as `left_noad` for the next noad's
    bin/ord context; after emitting a `right_noad`, the spacing class for
    the next element becomes `open_noad`.
  - primitive registration: `r.primitive("middle", LEFT_RIGHT,
    MIDDLE_NOAD as i32)`.
  - new unit test: the primitive meaning is `left_right`/`middle_noad=1`,
    with ordinary `\left`/`\right` meanings unchanged.
- `crates/lrs-vm/src/nodes.rs`
  - `MIDDLE_NOAD: u8 = 1` (right-noad subtype), documented as distinct
    from the op-noad subtype `limits=1`.
  - `SemanticNest.delim_ptr` (`eTeX_aux`): the most recent left/middle
    noad.  It is `#[serde(skip)]`, cleared by `push_math`/`push_nest` and
    restored by `pop_nest`, matching the source's runtime `eTeX_aux`.
  - `show_noad` prints `\middle`, and limits printing is gated to noads
    before `left_noad` as in the WEB.
- `crates/lrs-vm/src/print.rs`
  - `print_cmd_chr` reports `\middle` for `left_right` chr 1; `\show\middle`
    and `\meaning\middle` are now exact.

No package, font file, PDF subsetter, normalizer, tolerance, gate, golden,
budget or guard was weakened.  No Unicode `U` delimiter was invented.

### Schema and format compatibility

Schema stays **33**: the bincode layout of `FormatState`, `NoadNode`,
`SemanticNest` and `Payload` is unchanged.  `delim_ptr` is runtime-only and
serde-skipped; a math group cannot cross a format boundary (the loader
discards the semantic nest), exactly like `clang`.  There is no
`serde(default)` compatibility shim.

Old formats are not given the new primitive: loading the retained genuine
schema-33 format (`a14707ec...`) with the new binary leaves `\middle`
undefined (`MIDDLE-DEFINED=NO`, exit 0, zero errors).  A new format is
required and was built once, genuinely, from `latex.ltx`:

- `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
- size 11,326,570 bytes
- SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`
- build command: `LRS_VM=<new binary> KEEP=1 ENGINE_TIMEOUT=600 scripts/vm-latex-fmt.sh none`
- log/gate: 1,439 normalized ours lines vs 1,457 pdfTeX lines; first
  normalized difference at line 1,399 is **only** the known dump-statistics
  tail (the three source `strings/memory/multiletter` dump lines), matching
  the established schema-33 format-build difference.  No other difference.
- format-build logs are retained in the evidence directory.

The retained old binary
(`bibline-05280-target/debug/lrs-vm`, SHA `caf5fe6e...`) and old format
(`pdf-font-attributes-2026-11-13/pdflatex.lfmt`, SHA `a14707ec...`) were not
overwritten.

### Minimal real-paper extraction

`crates/lrs-vm/tests/fixtures/etex-middle-delimiters/main.tex` (committed)
contains the paper's exact context `\bra{\vec{n}}\ket{\vec{n}\times\vec{x}}
= 0` (the `physics` package expands this to
`\left\langle ... \middle\vert ... \right\rangle`) plus ordinary
`\left`/`\right` controls, one and multiple middles, nested left/right,
invisible `.`, `\scriptstyle`, display style with `\vcenter`-sized
delimiters, scripts, operator limits, and middles around/crossing generalized
fractions.  The committed `oracle.pdf` is the pinned pdfLaTeX output for
that byte-identical source (2 reference passes, exit 0, zero TeX errors).

## Tests and evidence

### Committed regression fixtures

- `crates/lrs-vm/tests/trace/13-math-middle-delimiters.tex` + `.log`: initex
  trace oracle from pdfTeX for `\show\middle`, `\meaning\middle`,
  `\showbox` of one/multiple/nested/invisible/style/display middles,
  fraction-crossing middles, operator limits, math-class spacing and
  `\showlists` (`\left"28300`, `\middle"26A30C`).
- `crates/lrs-vm/tests/trace/13-math-middle-delimiter-errors.tex` + `.log`:
  `Extra \middle` in math, missing `\right` after a middle, `\left` outside
  math, missing `$`, and missing `\right` with a fraction crossing a middle.
- Both are listed in `tests/trace/PASSING`; the existing generic
  `format_reload_equivalence` test therefore also runs both traces on a
  dumped-and-reloaded format.
- `crates/lrs-vm/tests/etex_middle.rs` (ignored unless
  `LRS_REAL_FORMAT` is set): runs the committed fixture, requires exit 0,
  zero `! ` lines, `MIDDLE-DEFINED=YES`, then applies
  `scripts/pdf-verify.py` and `scripts/pdf-fonts.py` against the committed
  oracle PDF.

### Red/green

Red baseline (old retained binary, same committed trace input):

- `scripts/vm-diff.sh` exit 1; `\middle=undefined`, `MEANING=[undefined]`,
  `Undefined control sequence`, and box widths differ (for example the first
  middle box 27.63315pt vs the oracle 20.13313pt).  Full diff retained as
  `old-binary-trace-red.diff`; the error-recovery diff is
  `old-binary-error-trace-red.diff`.
- The old binary/old format on the reduced LaTeX fixture exits 1 with 12
  `Undefined control sequence` errors and `MIDDLE-DEFINED=NO`.

Green (new binary):

- `scripts/vm-diff.sh` exits 0 for both new traces; committed `.log` files
  are the pdfTeX oracle bytes after normalization.
- Reduced real-format fixture: exit 0, 0 `! ` lines,
  `MIDDLE-DEFINED=YES`, PDF-verify and PDF-fonts both PASS
  (1 page, media, normalized streams, 144 dpi raster, font identity/
  encoding/Widths/ToUnicode).  Candidate PDF SHA-256
  `2118170fa605ad9e55f05820ce81f709bac9024616487521ecc6c4eb172dcbe7`.
  `tests/etex_middle.rs` passes with the fresh format.
- New binary + retained old format: exit 0, `MIDDLE-DEFINED=NO`, zero
  errors (no magic primitive injection).

### Actual arXiv:2401.01700, bounded single pass

Input is the immutable prepared source from the stage-7 pilot,
`prepared/main.tex` SHA-256
`f94c9f3c10b07ef02dc2f2c6ef4416c815c50b5eca8b9168103ae00e3e8f490d`.
Run with the new binary and fresh format, `-no-shell-escape
-interaction=nonstopmode`, 300 s cap, no bbl, no source edit:

- exit 1, no PDF (the known font fatal).
- **0** TeX error lines; previously 46 (`Undefined control sequence` in
  `\middle`).
- Pass-1 `main.aux` SHA-256
  `52d9393b803688ce6a9375eb1ad1d0259362d841a0659cf72dd404b753a4506c`
  and `main.out` SHA-256
  `434dac714e5c09fa6a1dadb3fc74d6d6b52faced6c22d357050ea4af097a203b`
  are byte-identical to the locked reference pass-1 snapshots.
- Remaining first fatal:
  `lrs-vm: CharString stack has 10 entries, command 4 needs 1` (log line
  937), the separate Type 1 font/PDF subsetter defect owned by the sibling
  diagnosis.  Per the brief, no attempt was made to force a PDF, copy the
  reference PDF, patch the paper or "fix" font files here.  Because the
  fatal occurs in pass 1, the 2-pass locked replay is not applicable and was
  not attempted; this case is **not** a pass.

### Suite

One full run on the final source, fresh HOME target directory, `-j1`:

- command: `CARGO_TARGET_DIR=~/.cache/latex-rs-build-tmp/etex-middle-target TMPDIR=/var/tmp cargo test -j1 -p lrs-vm -p lrs-kpse`
- result: **550 passed, 0 failed, 24 ignored**, total.  The base was 549
  passed / 0 failed / 23 ignored; this change adds one unit test and one new
  ignored real-format test.  The two new trace fixtures are gated cases
  inside the existing `trace_logs` and `format_reload_equivalence`
  functions, which both passed (including rebuilding a format and rerunning
  every gated trace on the loaded format).
- new binary SHA-256 `fa2849b7c87b25e198262f9314684fad9498525bdf382664a251cb3b8870555d`.

## Remaining limits

- The actual 2401.01700 document is still a native failure because of the
  separate Type 1 CharString fatal; it is not counted as a corpus pass and no
  PDF/gate verdict exists for it.  Its TeX-level `\middle` gap is closed.
- `\showgroups`' context parentheses for a `math_left_group` remain the
  pre-existing simplified form (`()` instead of `(\middle)`); the
  `\tracinggroups` entering/leaving lines match pdfTeX exactly
  (`entering math left group ...` / `leaving math left group ...`), and the
  committed error/show traces match byte-for-byte after normalization.  No
  broad groups-diagnostic rewrite was made in this task.
- Only the e-TeX/TeX82 middle behavior in `pdftex.web` is implemented; no
  Unicode-math `U` delimiter or package-specific alias was invented.
- No full 108-document corpus, reference-crate or sibling-track rerun was
  performed.  No other track was inspected, imported or merged.

## Evidence layout (outside git)

`~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/`:

- `pdflatex.lfmt` — fresh genuine schema-33 format (hash above)
- `format-build.lrs.log`, `format-build.pdftex.log` — build logs
- `old-binary-trace-red.diff`, `old-binary-error-trace-red.diff`
- `trace-green.txt`
- `reduced-real-format/` — fixture run, PDF, log, verify/fonts results
- `old-format-load/` — new binary + retained old format control
- `actual-2401.01700/work/` — prepared source, log, aux/out, status
- `full-suite.log`
- `raw-sha256.txt` — self-excluded SHA-256 manifest (its own hash is
  recorded in the hand-off, not inside itself)

Manifest self-excluded SHA-256:
`e65e65e7e2152e14f8dbe0f065aed4e21feaee226c6aeae381f4d51a781c9e1c`
(32 files; `raw-sha256.txt` is not inside itself).

## Reproduction commands

```sh
export PATH=$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_TARGET_DIR=$HOME/.cache/latex-rs-build-tmp/etex-middle-target
export TMPDIR=/var/tmp

# build + trace regression (pdfTeX oracle already committed)
cargo build -j1 -p lrs-vm
LRS_VM=$CARGO_TARGET_DIR/debug/lrs-vm scripts/vm-diff.sh \
  crates/lrs-vm/tests/trace/13-math-middle-delimiters.tex
LRS_VM=$CARGO_TARGET_DIR/debug/lrs-vm scripts/vm-diff.sh \
  crates/lrs-vm/tests/trace/13-math-middle-delimiter-errors.tex

# fresh format (once)
LRS_VM=$CARGO_TARGET_DIR/debug/lrs-vm KEEP=1 ENGINE_TIMEOUT=600 \
  scripts/vm-latex-fmt.sh none

# reduced real-format gate
LRS_REAL_FORMAT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
  cargo test -j1 -p lrs-vm --test etex_middle -- --ignored --nocapture

# full suite
cargo test -j1 -p lrs-vm -p lrs-kpse
```
