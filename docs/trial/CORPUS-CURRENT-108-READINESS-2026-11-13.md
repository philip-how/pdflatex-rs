# Current-engine all-108 readiness checkpoint (2026-11-14)

**Scope.** One consolidated current-engine readiness checkpoint over the complete
declared inventory of **108 reference-ready real documents**. This is not a
cherry-picked success count, not the PLAN milestone-4 exit, and not a
performance measurement. The declared corpus was locked before any outcome was
observed; all failures and no-verdict cases stay in the accounting.

**Verdict.** **106 / 108 gate-level pass; 107 / 108 target pass; 108 / 108
all-pass auxiliary exact.** One case remains RED (`2611.14505`) and one cannot
receive a verdict under the unchanged public comparer (`2301.08149`).
PLAN's corpus exit requires **100% gate-level** on a declared corpus of at
least 100 documents; **that exit is not met** (106/108 = 98.15%). No
100-document parity, milestone, or performance claim is made.

## Authority, time and checkout

| Item | Value |
| --- | --- |
| actual UTC at start | `2026-11-13T23:23:00Z` Friday |
| actual UTC at report | `2026-11-14T00:23:00Z` Saturday |
| manager verification | paid window open `2026-11-13T23:22:15Z`; pause `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` enabled/bound to `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`; next pause Monday `2026-11-16T00:55:00.000Z` |
| direction | `docs/trial/PLAN.md` (authoritative); `docs/trial/MANAGER-NOTES.md` |
| branch | `t3/current-108-readiness-check` |
| trial HEAD | `0d9914f7a640894404ac2d75cd95e4ca6035250e` |
| reviewed union merge | `31058ec` |
| reviewed source / tested tree | `f1bad165414a2a4854a28535ef4960cef9ea6ffb` / `40c362dcedc909ba855301cf47204d2af090aecc` |
| worktree | supplied isolated worktree `/home/philip/.t3/worktrees/latex-rs/t3-4887f267` |

No build was run, no suite or format was rebuilt, no source/package/document
was edited, and no trial/main/sibling ref was pushed.

## Engine and source correspondence

The run used the retained reviewed union runtime and genuine format, verified
before and after every case and unchanged throughout:

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `middle-type1-union-target/debug/lrs-vm` | 64,312,352 | `fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c` |
| `etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |

Format magic `LRSFMT01`, schema **33**. The source proof is empty for
`git diff f1bad16..HEAD` over `crates/lrs-vm/src`, `crates/lrs-kpse/src`,
`vendor`, `Cargo.toml`, `Cargo.lock` and `scripts`, and for
`git diff b88bcaf..HEAD -- bench/texbench/texbench bench/texbench/tests`.
The candidate command was exactly:

```text
lrs-vm -fmt=<retained format> -no-shell-escape -interaction=nonstopmode <main>
```

Per process: `timeout=120s`, `jobs=1` (documents were run sequentially).
Environment: `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`. Debug timings are retained only as
run metadata; **no speed claim** is made.

## Locked inventory: exactly 108 unique documents

The inventory was constructed from the committed intake locks before outcomes
and written to `inventory.json`; `inventory-lock.json` records its SHA-256
**`f59ee22b3e5683b9083ff94d54ada253bedbd3d14622fb7db3c61b68c1dd40fc`**.
`--run` recomputed the stable inventory payload and refused to run on any
change. All 108 case IDs are unique, and all populated normalized arXiv IDs
(version suffix stripped) are unique. The five generated smoke fixtures are
**separate** and are not counted here.

| Group | Declared | Actual locked | Passes | Reference pages |
| --- | ---: | ---: | ---: | ---: |
| original eight real papers | 8 | 8 | 20 | 175 |
| stage-1 | 13 | 13 | 32 | 184 |
| stage-2 | 12 | 12 | 38 | 289 |
| official class breadth | 5 | 5 | 12 | 54 |
| stage-3 | 11 | 11 | 35 | 382 |
| stage-4 | 16 | 16 | 45 | 352 |
| stage-5 | 11 | 11 | 33 | 302 |
| stage-6 | 13 | 13 | 30 | 218 |
| stage-7 | 19 | 19 | 47 | 510 |
| **total** | **108** | **108** | **292** | **2,466** |

The original eight are the texbench `papers` lock, not a recent intake:

| Case | Locked arXiv revision | Variant |
| --- | --- | --- |
| attention | `1706.03762v7` | unmodified |
| resnet | `1512.03385v1` | unmodified |
| adam | `1412.6980v9` | unmodified |
| gan | `1406.2661v1` | **unmodified+compile-fix** |
| bert | `1810.04805v2` | unmodified |
| higgs | `1207.7214v2` | **unmodified+compile-fix** (plus the recorded EPS staging) |
| shor | `quant-ph/9508027v2` | unmodified |
| ricci | `math/0211159v1` | unmodified |

Stage-1 is 10 arXiv papers plus 3 CTAN class examples; stage-2, stage-3,
stage-4, stage-5, stage-6 and stage-7 contribute 12, 11, 16, 11, 13 and 19
reference-ready arXiv documents respectively; class breadth contributes 5 CTAN
class examples. Every excluded/unavailable intake item stays outside the 108
and is not counted as a pass.

**Variant labels are candid:** **106 unmodified** and **2
unmodified+compile-fix** (GAN and Higgs). GAN applies the recorded
`\newcommand`→`\providecommand` fix; Higgs applies the recorded
`preprintcover.sty` fix and staged EPS→PDF assets. These are not called
pristine/unmodified-only. The same retained prepared trees were used on both
engines.

## Method

* Each case got a **fresh source-only workdir** from its pinned source or pinned
  prepared variant. No reference PDF, final auxiliary file, or candidate output
  was seeded. Source-owned `.bbl` inputs were allowed.
* The candidate ran the **exact locked reference pass count**. The reference
  schedule determined external outputs; locked BibTeX/makeindex bytes were
  installed **only after their actual producing pass and before that pass's
  auxiliary snapshot**, never before pass 1. The candidate ran **zero external
  tools**.
* **Every pass** captured the actual candidate auxiliary bytes/SHA-256 and all
  **11 suffix presence flags** (`.aux .toc .lof .lot .out .bbl .idx .ind .bcf
  .nav .snm`) and compared them byte-for-byte against the retained or
  rehydrated reference evidence.
* The **unchanged strict public comparer** was used: gate with font, resource,
  link, metadata, 0.001 bp position quantum, 144 dpi full raster isolation, and
  the original node/form/depth guards; target with decompressed normalized page
  content streams. A near match is never a pass.
* Engine error/timeout/invalid-PDF, genuine difference, no-verdict comparer
  block, missing evidence and not-run were kept as distinct states.

### Reference evidence: retained 70, narrowly rehydrated 38

Stages 3–7 retain every-pass reference auxiliary bytes and suffix presence.
They were reused read-only (**70 cases**).

The original-eight, stage-1, stage-2 and class-breadth intakes retain final
auxiliary bytes (stage-2/class also per-pass hashes) but not every intermediate
byte snapshot. For those **38 cases**, only the missing per-pass reference
evidence was rehydrated into a **new disjoint cache** with the same pinned
pdfLaTeX 3.141592653-2.6-1.40.29, source/prepared tree, flags, environment and
locked pass schedule. The old caches were not written.

All 38 rehydrations passed:

* rehydrated final PDF is **byte-identical** to the retained locked PDF;
* final auxiliary hashes match every retained locked final hash;
* stage-2/class per-pass auxiliary hash and suffix-presence maps match the old
  locked maps exactly (all passes);
* every locked external-output hash matches the rehydrated bytes;
* original reference PDFs/aux/archives were rehashed before and after and were
  unchanged.

## Results

| Group | Cases | Passed | Gate | Target | All-pass aux | Different | No verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| original eight | 8 | 8 | 8 | 8 | 8 | 0 | 0 |
| stage-1 | 13 | 13 | 13 | 13 | 13 | 0 | 0 |
| stage-2 | 12 | 12 | 12 | 12 | 12 | 0 | 0 |
| class breadth | 5 | 5 | 5 | 5 | 5 | 0 | 0 |
| stage-3 | 11 | 11 | 11 | 11 | 11 | 0 | 0 |
| stage-4 | 16 | 16 | 16 | 16 | 16 | 0 | 0 |
| stage-5 | 11 | 10 | 10 | 11 | 11 | 1 | 0 |
| stage-6 | 13 | 12 | 12 | 12 | 13 | 0 | 1 |
| stage-7 | 19 | 19 | 19 | 19 | 19 | 0 | 0 |
| **total** | **108** | **106** | **106** | **107** | **108** | **1** | **1** |

Actual totals: **292/292 locked passes** completed; **2,466/2,466 pages**
emitted; **2,445 pages** have a gate/target verdict (the 21 pages of `08149`
are emitted but no-verdict); **292/292 pass-level auxiliary comparisons exact**;
**3,212/3,212 suffix-presence flags** checked; **108/108 valid PDFs**;
**0 candidate TeX error lines**; **0 candidate external-tool runs**;
**176 pass-level locked external-byte installs** (27 cases with generated
BibTeX outputs, 28 cases with source-owned/upstream `.bbl`, 53 with none).
Whole-file byte equality was 0/108, which is informational and not a gate.

The source-owned `.bbl` cases identified by the intake locks are
`2301.06224`, `2301.08149`, `2302.02378`, `2302.04674`, `2302.07641` and
`2401.00937`; other original/stage cases also carry upstream `.bbl` inputs.
All locked bytes were reused; no candidate BibTeX/Biber/makeindex was invoked.

New middle/Type1-RD union cases `2401.01700` (28 pages) and `2401.02010`
(27 pages) both pass gate, target and all auxiliary passes in this run.

## Remaining blockers (unchanged, no waiver)

### `arxiv-2611.14505` — RED (table.8 destination defect)

51/51 pages emitted; target passes 51/51; all auxiliary passes exact; valid PDF;
zero TeX errors. Gate fails on document semantics and link destinations. The
first gate divergence is **page 10**: two link destinations differ
(`to[0]` reference `471.572` vs candidate `472.899`; `to[1]` reference
`4179.468` vs candidate `98.771`). The same destination pair also appears on
**page 33** and in catalog named destinations. This is the known 14505 table.8
RED; it remains RED and is **not waived**.

### `arxiv-2301.08149` — NOVERDICT (public comparer form budget)

21/21 pages emitted; candidate PDF valid; all 2/2 auxiliary passes exact
(including the 6,341 B source-owned `polynomials.bbl`). The unchanged public
comparer raises `ValueError: PDF form calls exceed inspection budget` before a
gate/target verdict. The 500,000-instruction form-call guard is a public
comparer resource limit, not an engine result; the previous read-only
diagnostic found the guard reached independently on both PDFs. This case is
counted as **no verdict**, never as a pass and never as an engine failure. No
budget was raised and no comparison was rerun.

### Font-six deferral

The permanent ignored font-six oracle is a Rust-test oracle, not one of the 108
documents. It was not rerun or modified. Its **only** existing user deferral
remains; no other waiver, including 14505 and 08149, was introduced.

## Run continuity and deliberate corrections

The outer shell timeout interrupted the first candidate loop after **104/108**
case records had been written. Completed case records were reused unchanged; the
38 narrow reference rehydrations were repeated once into the same new cache
with identical verified PDF/auxiliary checks, and the remaining cases were
completed. No completed candidate run was repeated for convenience.

Two report-local status bugs were found only after that loop and corrected
deliberately: (1) the log scanner treated the source banner line
`!!WARNING!!` as a TeX error, falsely flagging `shor`; the scanner now requires
`! ` or a lone `!`. (2) five class-breadth cases had no `filetree_sha256` in
their lock, so the source-unchanged check compared a digest against `null`;
their pinned `source_tree_sha256` equals the prepared hash and is now used.
Those six cases were rerun from fresh prepared workdirs and all six pass. This
correction changed only report-local status/verification plumbing; it did not
change the engine, harness, comparer, documents or reference evidence.

## Immutability and evidence

Before/after per case, **108/108** report `source_unchanged`,
`prepared_unchanged`, `reference_unchanged`, `engine_unchanged` and
`source_runtime_unchanged` all true. Pinned source trees, prepared trees,
reference PDFs, reference auxiliary files, external outputs and every available
pinned archive were rehashed. All **105** available archive files match their
source locks (8 original-eight, 10 stage-1 arXiv, and 87 later-intake
archives). Three stage-1 CTAN pilot cases have no archive record in the pilot lock
(`elsarticle-template-num`, `koma-book-remarkbox`,
`beamer-conference-talk`); their pinned source trees were still verified. No
retained artifact was overwritten.

Prior manifest immutability was checked read-only:

| Intake cache | Manifest entries | Verified | Manifest SHA-256 |
| --- | ---: | --- | --- |
| stage-2 | 1,125 | pass | `5572122262427e86d3c5799638bb6e0ab5dc00ce03d44492508ec07e73fa31c3` |
| class breadth | 409 | pass | `07011a69667f15d45aae9537dd875d2daefed3838d06cf3abc9355da517fc213` |
| stage-3 | 1,251 | pass | `b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f` |
| stage-4 | 790 | pass | `ba4534dd7df2f2a139122a939d7346fc7a8844e4aca3bb37656be5149ef0c561` |
| stage-5 | 1,576 | pass | `bd18bd90eeabfe5ebde44a797470dd4221bde0985d2bb359103a75eb6f4e782e` |
| stage-6 | 827 | pass | `6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3` |
| stage-7 | 610 | pass | `ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac` (matches the recorded expected hash) |

The original-eight checkpoint manifest
(`docs/trial/CORPUS-CHECKPOINT-2026-11-13/artifact-manifest.sha256`,
`1f33396a1bfc27aa7181d8c68ef1e4b917f5148bc0d00c416c82932e4187cc31`)
verified all 93 entries. Stage-1 has no raw manifest; its retained reference
PDFs and auxiliary files were verified directly.

The new raw cache is
`/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13`
with a self-excluding **6,812-file** manifest `raw-sha256.txt`, SHA-256
`306941c005b9f03e6df04b84a9732fed9448caeb52cc172a8ced834963bab856`.
Evidence includes per-case candidate workdirs, captured auxiliary bytes,
comparison output, rehydrated reference workdirs and the 38 rehydration
records.

## Not claimed

* 100% gate-level milestone exit, 100-document parity, or any parity claim.
* Performance; debug timings are recorded, not interpreted.
* Any new reference campaign; only 38 narrow missing-evidence rehydrations.
* Any waiver for font-6, 14505 or 08149.
* Whole-PDF byte equality, TRIP/e-TRIP, or arbitrary-viewer equality.
* Exactness beyond the measured 2,466 pages and 292 passes.

## Report-local files

* `corpus-current-108-readiness-2026-11-13/run_readiness.py` — report-local
  driver (inventory lock, narrow rehydration, candidate replay, comparer).
* `inventory.json`, `inventory-lock.json`, `summary.json`, `results.json`,
  `rehydration.json`, `prior-manifests.json`.
* `commands.sh` — preflight, run, aggregate and verification commands.
* `artifact-manifest.sha256` — self-excluding hashes of the report-local files.

## Manager evidence verification (2026-11-14)

All nine compact manifest entries and all 6,812 raw manifest entries verified.
Independent direct re-reading of the captured auxiliary indices confirmed
108 cases, 292 passes, 3,212 suffix flags and **716 actual reference/candidate
file pairs**, each byte-identical with matching recorded hashes. No engine,
reference or candidate rerun was needed.

The raw cache's `results.json` contains the preceding manifest digest because
the driver wrote results and then regenerated the manifest covering that file.
The final external `raw-sha256.txt` digest is `306941c005b9f03e6df04b84a9732fed9448caeb52cc172a8ced834963bab856`;
all its entries verify. The committed distilled `results.json` now points to
that authoritative final digest. The immutable raw cache and its earlier
self-reference metadata were preserved unchanged; this correction does not
change case outcomes or evidence bytes.
