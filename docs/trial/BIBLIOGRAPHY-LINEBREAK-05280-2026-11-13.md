# Bibliography line break in arXiv:2301.05280 (2026-11-13)

Status: **root measured, generic fix implemented, and the single bounded
paper rerun passes the unchanged strict PDF gate and target with every locked
auxiliary pass exact.** This closes the `2301.05280` layout residual from the
stage-6 pilot; it is not an 89/100, full-corpus, performance or whole-suite
parity claim. `2301.08149` stays **no verdict**, the `14505` nested-destination
gap stays **RED**, and the font-6 deferral is untouched.

Actual UTC at session start: **`2026-11-13T20:35Z`** (Friday; outside the
blocked paid windows). The acceptance pair ran `20:49:57Z`-`20:50:10Z`; the
final suite and report were completed inside the 45-60 minute checkpoint
budget. The manager's one-time paid pause
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` remains verified
enabled/bound to thread `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47` with
`nextRunAt=2026-11-16T00:55:00.000Z`; it was not touched, and no polling,
review, PR or manager wake was used.

## Provenance

- Base branch/head: `t3/generic-bibliography-linebreak` at
  `459ee908572799fbad54fce8f29c9644ab191218` (`f4848b2` docs correction
  included). Only this feature branch was committed/pushed.
- Exact tested source head: `520826cf4a3eb9a7ce492254ced3c2ae426aef4e`
  (the `paragraph.rs` fix, unit test and `linebreak_05280.rs` oracle). The
  report/artifact commit is a docs-only delta on top of that tested tree; the
  fixed binary and all runs above came from `520826c`'s code.
- Retained baseline binary (not overwritten):
  `/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm`,
  SHA-256 `fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af`.
- Retained genuine schema-33 format (not overwritten):
  `/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt`,
  11,326,528 B, SHA-256
  `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`.
- Fixed binary built only for this trial:
  `/home/philip/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm`,
  64,310,136 B, SHA-256
  `caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9`.
  The retained baseline binary and format were only read.
- Oracle: `~/.TinyTeX/bin/x86_64-linux/pdftex` 1.40.29, SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Canonical WEB contract: see `SOURCE-CONTRACT.md`; SHA-256
  `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
- Immutable stage-6 lock: `docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/`
  (`source-lock.json` `d386771e...`, `reference-results.json`
  `c4269de3...`) and raw
  `~/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13/`
  (`logs/raw-sha256.txt` `6ff26fec...`, **827/827 `sha256sum -c` OK**
  before and after; 0 changed/missing). The retained native-pilot raw
  manifest was also rechecked read-only: **403/403 OK**, SHA-256
  `ef944cb7d8f5f6c20a960f813a78069103dec967238242c944d1b56c46ecd5be`.

## Measured root: missing WEB normal-kern breakpoint clause

The retained reduced input
`docs/trial/stage6-residual-diagnosis-2026-11-13/minimal/2301.05280-reduced.tex`
(SHA-256 `6e13882e...`, exact 12pt/A4 T1, 1in geometry, `thebibliography`,
no microtype/protrusion/expansion) was rerun on the pre-fix binary with
temporary, removed instrumentation (raw dump retained outside git). The
paragraph list around the break is:

```
NodeId(147) char  font=45 "s"                 (italic `immersions`)
NodeId(148) char  font=42 "."
NodeId(151) lig   font=42 ch=17               (T1 `''` ligature)
NodeId(152) kern  width=64155sp subtype=0     (normal kern)
NodeId(153) glue  width=256620sp st=128310sp sh=85539sp
```

The pre-fix engine reported at `NodeId(153)`:

```
prevkind=kern legal=false auto=true width=28533049 stretch=1025797 shrink=609989
```

so `try_break` was **not called at that glue in either pass**. The first pass
therefore found no feasible break for the bibliography paragraph at all
(`@firstpass` then `@secondpass`); the second pass offered only the `im-`
(`b=3058`) and `mer-` (`b=638`) discretionaries and chose `mer-`
(`d=432404`). The absence from the trace was consequently a real list/legal
predicate rejection, not a lost node: the node is present and was skipped by
the native legal-break test.

The source contract (`pdftex.web:25602-25609`) has three clauses:

```
if is_char_node(prev_p) then try_break(0,unhyphenated)
else if precedes_break(prev_p) then try_break(0,unhyphenated)
else if (type(prev_p)=kern_node)and(subtype(prev_p)<>explicit) then
  try_break(0,unhyphenated);
```

`precedes_break` is `type(p) < math_node` (`pdftex.web:3639`), so it excludes
kern nodes (type 11). The native glue arm had only the first two clauses; the
normal-kern clause was missing. **First wrong scalar/source branch:** the
legal-break predicate for a glue node after a non-explicit kern. Line width,
badness, tolerance, pretolerance, `compute_break_width`, `disc_width`, font
metrics, italic correction and the writer were not changed.

With the predicate fixed, the same instrumented run shows:

```
legal=true
try_break pi=0 cur_p=NodeId(153) pass=0 second=false threshold=100
r=1 l=1 line_width=28488056 cur_active_width[0]=28533049
shortfall=-44993 b=0 fit=2
```

and the reduced trace becomes byte-identical in the relevant lines to the
oracle:

```
@firstpass
[]\T1/cmr/m/n/12 Chen, Bang-Yen. ``\T1/cmr/m/it/12 Complex extensors, warped products and Lagrangian immersions\T1/cmr/m/n/12 .''
@ via @@0 b=0 p=0 d=100
@@1: line 1.2 t=100 -> @@0
```

The chosen-line space width (`3.1681 bp` reference vs `7.5079 bp` baseline)
and the `immer-`/`sions` hyphenation were outcomes, not the root.

## Fix (generic, runtime only)

`crates/lrs-vm/src/paragraph.rs`:

- added `LineBreaker::glue_break_legal`, mirroring all three WEB clauses; a
  glue after a `Node::Kern { subtype != EXPLICIT }` is now a legal breakpoint,
  while explicit kerns keep their separate `kern_break` path;
- the glue arm calls that predicate instead of the two-clause match.

No schema/layout format change: the fix is line-breaking runtime behavior, the
retained schema-33 format loads unchanged, and no format rebuild was done.
No package, source, golden, normalizer, prelude, guard, harness, PLAN or
MANAGER-NOTES file was changed. The existing quote-hyphenation, emergency
background, hpack zero-ratio and TJ-source rules are preserved.

## Permanent regressions (baseline RED, fixed GREEN)

- `crates/lrs-vm/tests/linebreak_05280.rs` (new, ignored in normal runs;
  requires `LRS_REAL_FORMAT`):
  - exact reduced quoted entry: asserts the first-pass closing-quote line,
    `@ via @@0 b=0 p=0 d=100`, `@@1: line 1.2 t=100 -> @@0`, and the absence of
    `@secondpass`/the `mer-` discretionary;
  - ordinary-neighbour control (same entry without the italic/quoted phrase):
    asserts the unchanged `@ via @@0 b=2 p=0 d=144` and
    `@@1: line 1.2 t=144 -> @@0`.
  - Explicit run: **2 passed / 0 failed** in 2.07 s
    (`evidence/ignored-tests.log`).
- Baseline RED was reproduced with the retained binary on the same quoted
  source: `@secondpass` present, no `b=0` glue acceptance, `mer-`
  `b=638`/`d=432404` present (`evidence/reduced-baseline-red/main.log`,
  `evidence/root-cause-markers.txt`). The fixed binary's reduced run has no
  `@secondpass` and matches the oracle (`evidence/reduced-green/`).
- Unit regression in `paragraph.rs`:
  `glue_break_after_normal_kern_is_legal` covers char, normal kern, ligature,
  explicit kern, glue, penalty and empty predecessor.

Full suite on the exact final code (comments-only edits afterwards did not
change the binary; rebuilt SHA stayed `caf5fe6e...`):

```
cargo test -j1 -p lrs-vm -p lrs-kpse
549 passed; 0 failed; 23 ignored   (retained baseline: 548/0/21)
```

The +1 passed is the new unit test; the +2 ignored are the two format-gated
05280 integration tests. Log:
`/var/tmp/bibline-05280-suite/full-suite-final.log`, SHA-256
`0e4ae27b472dcff76636264e416dc286d8a6692ee34ae54a4daa48c0c1ebc08e`
(raw copy under the evidence directory).

## Single bounded acceptance run (fresh pristine source, retained format)

One fresh run of **only** `arxiv-2301.05280`; no other paper and no corpus
run. The report-local driver
`docs/trial/bibliography-linebreak-05280-2026-11-13/run_acceptance.py` uses the
unchanged public `prepare`, `build` and `compare_pdfs` APIs.

- prepared fresh from the pinned source
  `~/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13/sources/arxiv-2301.05280`
  with `variant="unmodified"`: prepared-tree SHA-256
  `14bc314a42c915a122d0925f00158380e3b21b8ae229a811c8e0f61c0799875c`,
  equal to the lock; 0 compile fixes/replacements/EPS conversions/LM
  injection.
- source-only start: no output PDF seed, no non-source `.aux`/`.out`/`.bbl`;
  pre-pass-1 names and bytes equal the pristine source (05280 has no
  source-owned `.bbl`).
- fixed binary + retained schema-33 format, explicit `-no-shell-escape`,
  `-interaction=nonstopmode`, frozen
  `SOURCE_DATE_EPOCH=946684800`/`FORCE_SOURCE_DATE=1`/`TZ=UTC`/`LC_ALL=C`,
  `TMPDIR=/var/tmp`, 120 s per pass, serial, **2 locked passes**, 0 external
  tool runs.
- all 20 pages emitted; PDF valid (`fitz` and `pikepdf` page count 20, no
  password, not repaired), 431,813 B, SHA-256
  `3f555a91f1876b1f5937e4ce24c209dee124c895717d053543d559cb80dba781`.
- each locked pass, all **11** suffix flags and exact names/bytes/SHA-256
  equal the immutable reference:
  - pass 1 and pass 2: `main.aux` 9,135 B
    `aad38cebfc25048b99a1198a8f8928eb116d498f96d84a0180dfeea13312447f`,
    `main.out` 794 B
    `1845cbb40d43530c3200d080ccb1575c95dcfb7c8f127fc7572b3b17275207a0`;
    `.bbl/.bcf/.idx/.ind/.lof/.lot/.nav/.snm/.toc` all absent in both.
- unchanged public comparer (`gate+target`, 144 dpi raster, all existing
  budgets/floors): **gate PASS, target PASS, near_passed true**, 0 gate
  divergences, 0 differing target pages. Reference PDF 432,013 B SHA-256
  `d178ce0f4a08e8f26d6fba2661890611104e37e1c084b06305268b37b67e0cfa`;
  `byte_equal=false` with first different byte 10 (PDF header/ID bytes), which
  is informational, not a gate.
- page 18 extracted text is identical on both sides for the affected entry:
  `[16] Chen, Bang-Yen. “Complex extensors, warped products and Lagrangian
  immersions.”` followed by `Soochow J. Math. 26 (2000), no. 1, 1–17.
  MR1755131`; no `immer-` break
  (`evidence/page18-reference.txt`, `evidence/page18-candidate.txt`).
- source and prepared trees unchanged after the run; immutable stage-6 files
  rechecked before/after.

Raw acceptance output (outside git):
`/home/philip/.cache/latex-rs-build-tmp/bibliography-linebreak-05280-2026-11-13/`,
`results.json`, `raw-sha256.txt` (self-excluded, **36 files**, SHA-256
`b7fe6d21e30b8fa765d38b1cf53273d39cae1b65be326b4a27de2a6364642a49`,
`sha256sum -c` passed), plus reduced baseline/fixed traces, control,
instrumented dumps, full-suite and reference/pilot manifest-check evidence.

## What is not claimed / untouched

- `2301.08149`: unchanged **no verdict**; the public 500,000-instruction form
  guard is still correctly exceeded by genuine reference content.
- `14505`: unchanged RED; no XYZ/destination change.
- Font-6 deferral remains only font-6; no waiver.
- No stage-6 corpus rerun, no other paper, no full 89/100, no performance
  measurement, no gate/budget/rounding change, no "near-as-pass".
- No review, PR, merge, new worktree, manager wake, or main/trial/sibling
  push. Only `t3/generic-bibliography-linebreak` was pushed.

## Repro

```
# focused format-gated regressions
LRS_REAL_FORMAT=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt \
  cargo test -j1 -p lrs-vm --test linebreak_05280 -- --ignored --nocapture

# full suite
cargo test -j1 -p lrs-vm -p lrs-kpse

# one bounded acceptance run (raw outside git)
TMPDIR=/var/tmp python3 docs/trial/bibliography-linebreak-05280-2026-11-13/run_acceptance.py
```

## Committed artifacts

- `docs/trial/BIBLIOGRAPHY-LINEBREAK-05280-2026-11-13.md` (this report)
- `docs/trial/bibliography-linebreak-05280-2026-11-13/SOURCE-CONTRACT.md`
- `docs/trial/bibliography-linebreak-05280-2026-11-13/run_acceptance.py`
- `docs/trial/bibliography-linebreak-05280-2026-11-13/commands.sh`
- `docs/trial/bibliography-linebreak-05280-2026-11-13/SHA256SUMS`
  (self-excluded)
- `crates/lrs-vm/src/paragraph.rs` (fix + unit test)
- `crates/lrs-vm/tests/linebreak_05280.rs` (red/green oracle + neighbour
  control)
