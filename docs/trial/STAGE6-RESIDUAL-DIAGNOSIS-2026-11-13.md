# Stage-6 residual diagnosis (2026-11-13)

Status: **read-only diagnosis complete for the two retained stage-6
residuals; no fix, no acceptance and no new verdict.** The `2301.05280`
layout difference is localized to its earliest different line and its first
measured wrong line-break scalar. The `2301.08149` comparison remains
**no verdict**, never a pass: the unchanged 500,000-instruction form-call
guard is correctly exceeded by genuine, unique vector-figure form content in
both retained PDFs, first on page 2.

Actual UTC at session start: **`2026-11-13T20:14:08Z`** (Friday, paid window
open). The one reduced pair compiled at `20:18:43Z`; read-only form probes ran
`20:26:12Z`-`20:27:59Z`; reference/pilot manifests were rechecked at
`20:28:01Z`; the report and artifacts were completed at `20:32Z`, about 18
minutes after the first recorded UTC. The manager-recorded one-time paid pause
is still `2026-11-16T00:55:00.000Z` (task
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound thread
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`); this session is outside the blocked
paid windows. No polling, review launch, PR or manager wake was used.

This is not a fix, an 89-native-pass or 100-document result, a full-corpus
result, a performance measurement, or a gate/budget relaxation. No engine,
harness, Cargo, vendor, format, package, golden, normalizer, script, PLAN or
MANAGER-NOTES file was changed. No build, format rebuild, Rust test, reference
campaign or full-paper compile was run. Only **one** cheap reduced pair
compile was run (oracle and native on the identical reduced input, under the
frozen environment). All retained source trees, prepared trees, reference
PDFs, auxiliary files, logs, results and hash manifests were treated as
byte-immutable.

## Provenance and retained inputs

- Main head at session start: `b0ad0cfdbf87b3393df9f42a89ce7b4ed3bab46a`
  (includes pilot report commit `d368c2defe13df35cdedb2568c44b322bd68c454`).
- Retained 548-series native binary:
  `/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm`,
  SHA-256 `fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af`.
- Retained genuine schema-33 format:
  `/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt`,
  SHA-256 `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`.
- Pinned oracle: `~/.TinyTeX/bin/x86_64-linux/pdftex` /
  `pdflatex` 1.40.29, SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Retained stage-6 pilot raw:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-native-pilot-2026-11-13/`,
  manifest `raw-sha256.txt` **403 files**, SHA-256
  `ef944cb7d8f5f6c20a960f813a78069103dec967238242c944d1b56c46ecd5be`.
- Immutable reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13/`,
  manifest `logs/raw-sha256.txt` **827 files**, SHA-256
  `6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3`.
- `sha256sum -c` was rerun read-only after the diagnosis: **827/827 reference
  entries OK** and **403/403 pilot entries OK**, 0 missing/changed, 0
  self-entries. No retained input was overwritten.
- New raw evidence (outside git):
  `/home/philip/.cache/latex-rs-build-tmp/stage6-residual-diagnosis-2026-11-13/`,
  with its own self-excluded `raw-sha256.txt`. Committed support artifacts:
  `docs/trial/stage6-residual-diagnosis-2026-11-13/`.

## `2301.05280` (article, 20 pages, 2 passes): layout

### Full-paper evidence (retained, not rerun)

The pilot's first failure remains page **18**: 123 `glyph_position`, 2
`text` and 1 `raster` gate differences, first glyph `B` at reference x
`129.15782165527344` bp versus candidate `133.49755859375` bp, displacement
**+4.3397369384765625 bp** (y displacement 0). The target first differs at
canonical byte **4607**; the retained reference line keeps
`... Lagrangian immersions.` while the candidate hyphenates `... Lagrangian
immer-` / `sions.`. The exact source paragraph is
`cases/arxiv-2301.05280/prepared/main.tex` line 558, the
`\bibitem{Chen-WarpedProd1}` entry:

```
Chen, Bang-Yen. ``{\em Complex extensors, warped products and Lagrangian
immersions}.'' Soochow J. Math. {\bf 26} (2000), no.~1, 1--17. MR1755131
```

Context: article 12pt/a4paper, T1, geometry 1in, amsmath/amsthm/amsxtra/
amstext/amssymb and hyperref. There is **no microtype, protrusion or font
expansion package**. Every-pass auxiliary files are equal.

### Earliest different line and scalar

A read-only PyMuPDF rawdict probe of the retained page 18 shows that all
compared glyph advances are **identical** (for example `C` 8.4523 bp, `h`
6.5036 bp, `a` 5.858 bp, `B` 8.285 bp in both PDFs). The first difference is
the interword glue after `Chen,`: reference space width **3.1681 bp**
(`TJ -265`); candidate **7.5079 bp** (`TJ -628`). Consequently `Bang-Yen.`
starts at 129.1578 versus 133.4976 bp (+4.3398). The line ends differently
exactly as retained: reference `... immersions.”`, candidate `... immer-`.
This is a **line-setting/line-break difference**, not a font-metric, TFM or
TJ-writer difference.

### Reduced pair (one pair, identical input)

The committed reduced input
`stage6-residual-diagnosis-2026-11-13/minimal/2301.05280-reduced.tex` keeps
the exact class/package/font/T1/12pt/a4paper/`thebibliography` context and
contains only the offending entry; `\tracingparagraphs=1` is the only
diagnostic addition. The same bytes (SHA-256
`6e13882eae3405b08a5f425e11e65446c9714b7450be57454fc9fd5f0f8cdf26`) were
compiled once by `pdflatex` and once by the retained native binary, under
`SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`,
`TMPDIR=/var/tmp`, explicit `-no-shell-escape`, in a fresh directory for each
side. Both exited 0; oracle wall `0.17 s`, native wall `2.06 s` (diagnostic
timing, not a performance result). The reduced PDFs reproduce the full-paper
break: reference `... Lagrangian immersions.”`, native `... Lagrangian
immer-` / `sions.”`.

The paragraph traces give the first measured wrong scalar:

```
reference: @firstpass
  ... Lagrangian immersions\T1/cmr/m/n/12 .''
  @ via @@0 b=0 p=0 d=100
  @@1: line 1.2 t=100 -> @@0

native:    @firstpass
           @secondpass
  ... Lagrangian im-
  @\discretionary via @@0 b=3058 p=50 d=9425124
  @@1: line 1.0- t=9425124 -> @@0
  mer-
  @\discretionary via @@0 b=638 p=50 d=432404
  @@2: line 1.0- t=432404 -> @@0
  ... @@3: line 2.2- t=447504 -> @@2
```

The oracle accepts the **glue break at the space after the closing quote
(`immersions}.''`)** at `b=0, p=0, d=100` in its first pass. The native trace has no surviving
glue-break node there: its first pass produced no accepted node and its second
pass offers only the `im-` and `mer-` discretionary breaks, choosing `mer-`
with `b=638`, `d=432404`, total `447504`. Hyphenation of `immersions` is a
*consequence* of that choice, not the earliest scalar; the `Soo-chow` hyphen
display belongs to the second-pass trace and is not the full-paper break.

**Earliest measured wrong scalar:** native line-break candidate evaluation
for the glue break after the closing quote. The next measurable contract is to
instrument native `try_break` at that glue node and record `auto_breaking`,
`line_width`, `cur_active_width[0]` (total width), `cur_active_width[5]`
(total shrink), `shortfall`, `threshold`, `break_width_node` and whether the
node is a legal breakpoint, then compare with the oracle's `b=0` acceptance.
Only after that should `compute_break_width`/`disc_width` or the pretolerance
pass be inspected. No line-breaking change is justified yet.

This does not reopen the fixed writer font/internal-TJ source or the fixed
hpack zero-ratio root by symptom, and it does not assert the 14140, 13962,
14508 or font6 root.

## `2301.08149` (article, 21 pages, 2 passes): form-call budget

### Public guard and retained failure

The unchanged public comparer raises `ValueError: PDF form calls exceed
inspection budget` at exactly 500,000 accumulated content-stream
instructions (`semantics.py` `check_form_calls`). Both retained PDFs hit it
independently, on pages **2, 9, 13 and 15**; the **first failing page is 2**.
The earlier diagnostic's `first_budget_page` printout ended at 15 only because
its loop overwrote the dictionary on each failing page; the per-page order is
2, 9, 13, 15. No budget, depth, node cap or gate was changed and no comparison
was rerun.

### Form graph (parse-only, checker-equivalent accounting)

Page 2's content stream has **390** instructions and two top-level
`Do` forms that are embedded PDF vector figures:

| page | page instr | top forms (objgen, stream instr, nested `Do`) | top-level total | over 500k |
|---:|---:|---|---:|---|
| 2 | 390 | `(83,0)` 946,523, 4; `(84,0)` 946,530, 4 | 1,893,443 | **yes** |
| 6 | 407 | `(259,0)` 36,179, 4; `(260,0)` 112,954, 4 | 149,540 | no |
| 9 | 835 | `(408,0)` 709,415, 4; `(409,0)` 168,478, 3 | 878,728 | **yes** |
| 10 | 456 | `(517,0)` 190,433, 5; `(518,0)` 190,033, 0 | 380,922 | no |
| 11 | 685 | `(624,0)` 90,675, 9; `(625,0)` 59,080, 2 | 150,440 | no |
| 13 | 118 | `(736,0)` 2,625,880, 4; `(737,0)` 23,091, 4 | 2,649,089 | **yes** |
| 15 | 868 | `(852,0)` 525,898, 0; `(853,0)` 22,841, 0 | 549,607 | **yes** |
| 18 | 531 | `(1007,0)` 127,013, 0 | 127,544 | no |

The first counter is **946,913** = page 390 + first form 946,523, i.e.
**446,913 over** the 500,000 guard before the second form or any nested call
is reached. The form objects, instruction counts and stream SHA-256 values are
**identical on both sides**; for example page 2 `(83,0)` is
`99d7e6b3ddcc87c6e3626dbf53e2c95e15765aca782074776ba8c10ff47ad3e9` and
`(84,0)` is
`b73c5c89f10774416c9b128e186af36f28d5b634331236fcde07c0e54f830102` in both
reference and candidate PDFs. This is a reference-self failure under the
public comparer, not a native-engine defect; the candidate reproduces the
same form content.

The recursive checker-equivalent totals are 1,893,539 (page 2), 878,812
(page 9), 2,649,185 (page 13) and 549,607 (page 15). Every top-level form has
its own `/Resources`; the nested `/Fm0` targets are 12-instruction forms whose
resource dictionaries are direct `(0,0)` objects. Because the checker only
caches when `nested.objgen != (0,0)`, those 12-instruction calls are counted
four times per large form; that is the only repetition, 96 instructions per
large form, and it is negligible. There are **0 cycles, 0 repeated large-form
calls, 0 inherited-resource calls**. Unique streams per page are 3 (page 2),
4 (page 9), 3 (page 13) and 2 (page 15).

**Conclusion:** the guard is correct and the counts are genuine executed
instructions, not algorithmic multiplicative work, a false cycle or resource
inheritance amplification. A cached DAG summary could preserve the same
accounting and full validation state, but that is a separately scoped
proposal; it is not implemented here and the original guard/error/depth/node
caps remain unchanged. The case remains **no verdict**; it cannot be called a
pass. No metadata, font, link, resource or image validation is suppressed.

## What is not established

- `2301.05280`: the root is **not proven**. The earliest different line and
  the missing glue-break candidate are measured; the internal wrong field is
  not. No source fix was made, and no forced break or source calibration was
  used. The retained reduced input is the minimal reproduction.
- `2301.08149`: no engine verdict is possible under the unchanged public
  budget. The guard is hit by legitimate content; no pass is claimed.
- No acceptance, whole-89/100, full-corpus, performance or full-suite claim.
  The known 14505 nested-destination gap remains RED and is not accepted; the
  font6 deferral remains only font6. Neither is a waiver here.
- No review, PR, main/master/trial/sibling push, new worktree, source patch,
  package install, format rebuild or reference overwrite.

## Artifacts

- `docs/trial/STAGE6-RESIDUAL-DIAGNOSIS-2026-11-13.md` (this report)
- `docs/trial/stage6-residual-diagnosis-2026-11-13/README.md`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/minimal/2301.05280-reduced.tex`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/probes/glyph_origins_05280.py`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/probes/form_graph_targeted.py`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/probes/form_call_tree.py`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/commands.sh`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/results.json`
- `docs/trial/stage6-residual-diagnosis-2026-11-13/SHA256SUMS` (self-excluded)
- Raw cache:
  `/home/philip/.cache/latex-rs-build-tmp/stage6-residual-diagnosis-2026-11-13/`
  with reduced inputs/logs/PDFs, probe stdout/JSON, manifest checks,
  `results.json`, `commands.sh` and a self-excluded `raw-sha256.txt`.
