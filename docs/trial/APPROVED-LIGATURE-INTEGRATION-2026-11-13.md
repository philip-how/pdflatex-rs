# Approved partial ligature integration — verified feature handoff (2026-11-13)

Status: **integration verified on feature branch
`t3/integrate-approved-ligature-fix`; subsequently merged to trial at
`ab32622`.**  The
normal-font ligature correction is accepted and merged.  The ordinary valid
font-ID-6 physical-adjacency P2 remains **open and user-deferred**; this report
does not close it and does not count its failing output as a pass.

Actual UTC at verification: `2026-11-13T11:14Z`.  Paid hard stop is still
`2026-11-16T00:55:00.000Z`; `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`
was rechecked at that time: `enabled=true`,
`boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
`nextRunAt=2026-11-16T00:55:00.000Z`.

## Exact merge and preserved source

- Integrated `origin/t3/ligature-fix-known-font6-gap`
  `1acef17d9ecc140e0370dadfdd864473f48b0dcd` with `--no-ff` into trial-based
  `06efab070a49eb191a1977998e512847dcc04087`.  Merge commit
  `6ad1952158765f7312c6d481d8858da219c974cb`.
- The feature contains tested runtime `1eb86436ea5efa9ad2239081829e0cc6e323cfad`
  plus comment/documentation corrections only.  No algorithm changed here.
- Production `crates/lrs-vm/src/paragraph.rs` is byte-identical to `1acef17`:
  blob `484d330a59d43585e23b8f53f733a1fe01fb520e`, SHA-256
  `2f31a0b35e88cd75727eb3734670dee3394c8585d440213791d60af845ebbc9a`.
  Its parent/merge-base blob was `34ebd3d09c230506aefecc5d8310f0f4f8c53512`.
- No source fix beyond this exact merge; the integration adds only the
  feature's `paragraph.rs`, its ignored 14043 oracle, its historical diagnosis,
  and the permanent font-six oracle described below.  No physical allocator,
  guessed constant, neighbour shortcut, or font-six “invalid input” claim was
  added.
- Current reviewed precision source is preserved: `crates/lrs-vm/src/pdf/import.rs`
  blob `ff5852c6de57a0e285ccbc171242ea3ee716b7eb`, SHA-256
  `4f315f6a19d926bf5ba98da5d4bc1e7b94a3263e4f52142f3bc86b9b0275920b`,
  equal to `e7960bc`.
- Strict comparer is preserved: `bench/texbench/texbench/compare.py` blob
  `9e9840ff814af3e9487e3c91363c4e325f566842` at both `HEAD` and `e7ab953`;
  `git diff e7ab953..HEAD -- bench/texbench` is empty.
- Retained schema-32 format is unchanged and was not rebuilt:
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  11,326,128 bytes, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
  No new format or incompatible layout was introduced; runtime
  font-store/persistence files were not touched.

## Full suite — actual counts

Command: `TMPDIR=/var/tmp cargo test -j1 -p lrs-vm -p lrs-kpse`

Actual: **511 passed, 0 failed, 21 ignored** across 19 test binaries.  This is
the retained baseline 510/0/19 plus the feature unit test (+1 passed), the
feature's ignored `linebreak_14043` oracle (+1 ignored), and the new ignored
font-six oracle (+1 ignored).  Counts were not forced.  Full log:
`fullsuite.txt` (44,288 bytes, SHA-256
`a1e59fc06e6a1bfac3f873da73298d6557a7c43f7b73137c8b5c5d815542de03`).

## Permanent valid font-ID-6 failure evidence

- `crates/lrs-vm/tests/fixtures/font6-ligature-gap/main.tex` — exact minimized
  ordinary valid source from the focused review, SHA-256
  `d143ca7ba169eba0ffafbdc91471965048f13d1df7e125d38b43c03829d99cb1`.
- `.../reference-trace.txt` — pinned pdfTeX 3.141592653-2.6-1.40.29
  (TeX Live 2026) expected first-pass trace, SHA-256
  `a9c95dcc0c547a7bed882e274687c09d431becccf2d04df26d5ec1fd61204c5e`.
- `crates/lrs-vm/tests/font6_ligature_known_gap.rs` — ignored live
  differential oracle.  Deliberately run result: **0 passed, 1 failed**.  The
  pinned reference matches the committed trace, and the candidate still
  diverges at the decisive line: reference `b=3323`, engine `b=10000`.
- This is an explicit red known-gap test, not `should_panic`, not a normalizer
  or gate relaxation, and never a normal-suite pass.  Reason in the test and
  fixture README: user-deferred P2 on legitimate font ID 6.  Evidence:
  `font6-known-gap-red.txt`.

Run it deliberately with:

```text
LRS_PDFTEX=/home/philip/.local/bin/pdftex \
cargo test -p lrs-vm --test font6_ligature_known_gap -- --ignored --nocapture
```

## Original 14043 live oracle

With the retained format and pinned `spconf.sty`, the existing ignored
`tests/linebreak_14043.rs` now passes:

```text
LRS_REAL_FORMAT=<schema-32 lfmt> \
LRS_LINEBREAK_14043_SPCONF=<pinned spconf.sty> \
cargo test -p lrs-vm --test linebreak_14043 -- --ignored --nocapture
```

Actual: **1 passed, 0 failed, 0 ignored**.  Evidence: `linebreak-14043.txt`.

## Affected stage-2 documents — actual strict results

Method: `run_affected_cases.py` reuses the committed stage-2 pilot driver
(SHA-256 `76685be056ed38a89fe0c07058ad312694adaa0ba8961718bd1949507c976281`)
with only the merged binary and four selected cases substituted.  It stages
pristine source-only candidate trees (prepared hash equals pinned source hash,
zero compile fixes, zero EPS conversions), reuses the locked reference pass
schedule and external bytes, checks every-pass auxiliary SHA-256 maps plus
final auxiliary bytes, and calls the unchanged public `compare_pdfs` strict
gate/target at 144 dpi.  No reference was rerun and no full-12/full-49 campaign
was performed.

| id | pages | passes | gate | target | every-pass aux | final aux bytes | candidate PDF SHA-256 / bytes | reference PDF SHA-256 |
|---|---:|---:|---|---|---|---|---|---|
| 2611.14043 | 5 | 3 | pass | pass | 3/3 | equal | `a7a346e956f711d705b5fb7b67e62a274035bc91ae849f6e2a759c99ca6c1215` / 706,383 | `7bd91105eddfd5539bc3197acd4281011a2343d472a28d64b83fe82fd8f81736` |
| 2611.14480 | 6 | 4 | pass | pass | 4/4 | equal | `0bae3e06cea59525f56576aaaac859afbd9460916b5539ec33ea8e698528fcea` / 716,022 | `c08be1a029d49d6aa22f63a3130ef86b205891d0c8cb3858ee831048c37c144f` |
| 2611.14333 | 23 | 4 | pass | pass | 4/4 | equal | `9b222d74bf340ccdbeca0e714f8be4c0a476c31e762bff38b9b27cc849c4e102` / 425,400 | `f096f0820424d6a18398786d1ba6c16bcfc570509303eae3b6517461de5d2e85` |
| 2611.14515 | 25 | 4 | pass | pass | 4/4 | equal | `6b061153827ef485ff1662add8ed5f62568b98457755c516353a1cb1ac742a0e` / 589,708 | `692e80f2653983d6f56802cc9ae5ac4c5d8edb3736efdc357743f3a229a0642b` |

Actual totals: **4/4 gate+target+aux pass; 59/59 pages emitted and measured;
15/15 every-pass auxiliary snapshots matched** (three files per pass, 45 file
hashes), final auxiliary bytes equal, and all **15/15 external `.bbl` installs**
matched their locked bytes at the exact pass number.  Candidate log error
counts were zero in all four cases and all four PDFs validated (PyMuPDF +
pikepdf).  Byte equality was 0/4, which is not required and is not claimed.

Final auxiliary byte sizes (reference candidate bytes were compared equal;
exact SHA-256 values for every final file are in `stage2-cases/*.json`):
14043 `main.aux` 7,236 / `main.bbl` 7,908 / `main.out` 2,175; 14480
`Pterodactyl_1020Group.aux` 6,379 / `.bbl` 6,545 / `.out` 1,671; 14333
`main.aux` 18,852 / `main.bbl` 10,128 / `main.out` 6,371; 14515
`main.aux` 38,807 / `main.bbl` 21,150 / `main.out` 2,592.

Per-case specifics:

- 2611.14043 (3 passes): gate, target and aux now pass; external
  `main.bbl` 7,908 bytes SHA-256
  `e23b58bb5eb41fd5ec3edde35b02fb22bc6aa0c4ef0a32abc8c5adc3e09e83be`.
- 2611.14480 (4 passes): gate, target and aux now pass;
  `Pterodactyl_1020Group.bbl` 6,545 bytes SHA-256
  `289c8c70cbfe6f2924530c22ae641a1ef96c25e806a862b2fbf1312cf1b18e20`.
- 2611.14333 (4 passes): whole case now passes, including target pages 8 and
  15 (both `identical=true`, 1542 and 1719 tokens respectively).  The earlier
  p15 residual was already removed by the Cfloat precision source; the p8
  caption line is addressed by this ligature correction.  External
  `main.bbl` 10,128 bytes SHA-256
  `9752c9ffbc2d87db7fd9188e1048200a58375934d513ff2c4545a09466f799dd`.
- 2611.14515 (4 passes): precision case remains a strict pass on all 25 pages;
  external `main.bbl` 21,150 bytes SHA-256
  `a2392179f7effa77845931e10ea799de31f100f6739034eb0a7d70f2f589181b`.

Source inputs were also re-verified unchanged before and after each run:

| id | archive SHA-256 | resolved source/prepared tree SHA-256 |
|---|---|---|
| 2611.14043 | `744ec9fbca75053b8efcd211978e2b50e9893214a06e80402baa1ac2c6309e02` | `f7951a5a12e808e36032a7abb4dea8cfadf6c93e5c7e82597cc12fcc2a4e3b35` |
| 2611.14480 | `83a7b499cc08ea1667928a0c510df0e7e3762ed676fece17148da86a296333e6` | `246ef4bdaffaccae821f0bc29850d20600f03de566fb6f0ae2d426c406348b74` |
| 2611.14333 | `722a6a7b70d3d63c200c3ecb252fd36affd902a3f97f15b26cc3f057db333600` | `30265836159a40c9127c8370b4bc390a8a47d559c0181f1e8a0cd449d592db4f` |
| 2611.14515 | `1a39e6b5c29954edc300438350cc454029ced3c700222cb75e11db7b59b8cf70` | `48e1dbade6d1025a2bb4947827f8f1ceafd968c72265929137f2408f87ea7fb6` |

## Actual candidate inputs and flags

- Debug engine:
  `/home/philip/.t3/worktrees/latex-rs/t3-6444a827/target/debug/lrs-vm`,
  63,576,168 bytes, SHA-256
  `371d268a85ccea54941a0a41ae55010142e56c6d2a6aa4940cceb44da868c665`.
  A release build was not needed or produced.
- Format: schema-32 `pdflatex.lfmt` above; argv
  `lrs-vm -fmt=<lfmt> -interaction=nonstopmode {main}`.
- Frozen environment used by `texbench.build`: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`.
- Reference protocol remains pinned pdfTeX 1.40.29 / TeX Live 2026, executable
  SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`,
  with the locked pass schedule and retained external bytes.
- Historical invocation difference is retained and reported, not repaired
  here: the native default shell-escape status is 2, while the reference run
  used `-no-shell-escape` (status 0).  No external subprocess was needed for
  these cases; shell policy is a separate active task.
- Reference intake locks: `source-lock.json` SHA-256
  `1ebae35c7f3a2e2d017c6c58636afbfddf446f784ff34064267b6034f8c34e14`,
  `reference-results.json` SHA-256
  `f691c42e360f584e3638fe7df965496bd4e50f54690a52227758661b50218d88`,
  `reference_inventory.py` SHA-256
  `392b2c0a1d428b5b932a83439d4ebe83610ba5e9275e95db87cce2f994fb4d48`,
  `commands.sh` SHA-256
  `588d55d41f8e0270422999d8327fb7875c90c9abf145d65f6954ade1d47feeda`.
- No sibling shell-policy, Type1-subset, or other active-branch code was
  imported.

## Evidence files in this directory

`fullsuite.txt`, `linebreak-14043.txt`, `font6-known-gap-red.txt`,
`stage2-affected.txt`, `stage2-affected-results.json`,
`stage2-affected-engine.json`, and `stage2-cases/arxiv-2611.*.json`; hashes in
`EVIDENCE-SHA256SUMS`.  Raw candidate trees, PDFs, logs, every-pass aux
snapshots and compare reports remain under
`/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/approved-ligature-2026-11-13/`.

## Not claimed

- The valid font-ID-6 P2 is not fixed, not waived, and not a pass; its ignored
  oracle stays red.  Physical allocator/adjacency state is still unimplemented.
- No full-parity, 100-document, 12-case, 49-case or milestone claim.
- No reference rerun, fresh reference hash, full suite of the reference corpus,
  benchmark, format rebuild, or new schema.
- No gate normalization, alias, exemption, document/source patch, or weakened
  comparer.  Failures and known gaps remain failures.
