# Reviewed Type 1 and shell-policy repairs — verified union (2026-11-13)

Status: **integration verified and subsequently merged to trial at `960338a`.**  Two
reviewed/locally corrected features were merged with `--no-ff` into the prepared
partial-ligature trial checkout.  The final code head is `4f6b3cd`; the later
manager-notes merge, the report commit and the latest letterspacing-documentation
merge are documentation-only and leave `crates/`, `bench/` and the built binary
unchanged.  No new engine fix,
relaxation, stub assignment, worktree, subagent, review, PR or sibling push was
performed.

Actual UTC at verification: `2026-11-13T11:33Z`.  The manager-scheduled pause is
Monday `2026-11-16T00:55:00.000Z`, still future and far outside this short
budget.  `MANAGER-NOTES.md` and the applicable notes were read first.

## Exact merge ancestry

- Base: `732c81f51377b0f93625eef9f44405f6c50218a2` (`tex-engine-trial`).
- Type 1 merge: `ef8d06d05622d7a34a8bcb41604af29c720552a9`, parents
  `732c81f...` and `95cad1ad2fee6662ee43a61d4a6cc62854f50483`.
  Feature code/tests are `13851b57cb25a8a2bfa6e93125d57f884bd4f2b7`; branch head
  `95cad1a` adds documentation only.  Focused HIGH review
  `/home/philip/.cache/latex-rs-review-95cad1a/REVIEW.md` is **GO**.
- Shell merge: `4f6b3cd3a1ce3473aff7fedefba2d682108f169d`, parents
  `ef8d06d...` and `bb537e7ec51f9199c5476f02b99a669d5e9b935b`.
  `bb537e7` is the manager's exact small repair on top of reviewed
  `1111daf`; the original HIGH review
  `/var/tmp/lrs-shell-review-1111daf/REVIEW.md` was NO-GO only for the two
  small findings that `bb537e7` now closes.
- Handoff docs merge: `93f3fc5820e5045c9a5fbad5d4412d56dafad393`, parents
  `4f6b3cd...` and `aaedca0feca171a1d9707c7ec68812a30f3c0373` (current
  manager trial notes, documentation only).
- Latest trial fetch: docs-only letterspacing commits `12b92af`/`c8edb16`
  were merged as `fed5e47fa2576995be46248909da2371266da15e`, parents
  `504d1d5...` and `c8edb16...`; this adds only the letterspacing source
  contract and probe evidence.  No engineering or source/test change.
- Both feature merges were clean `--no-ff` merges; no rebase or conflict
  resolution was needed.  The union changes exactly the expected 21 paths and
  no source/test path outside the two tested candidates.

## Source and test preservation

Production and test files are byte-identical to the tested candidates:

| file | SHA-256 |
|---|---|
| `crates/lrs-vm/src/pdf/type1subset.rs` | `71ed7e74ff5694a3c7a01b570e0ebfe4380fccaffb777f1a9761512defc4bbd0` |
| `crates/lrs-vm/tests/pdf/m312-font-math-pazo.tex` | `59780905f543672660dd681d276ed21b18d884e48aae319308e068b91ce7ccb8` |
| `crates/lrs-vm/tests/pdf/m312-font-math-pazo.d/pdftex.map` | `e52aa179ede028a1b13d0881853d36786594bb40a57e3523b961f7770d6e4b50` |
| `crates/lrs-vm/tests/pdf/oracle/m312-font-math-pazo.pdf` | `694e691a1ec04b8a304d6e5c45b16e8ec633b835b693e769fd8f7bb61a12fe2f` |
| `crates/lrs-vm/tests/pdf_shipout.rs` | `cdd861f5a52aa83ad6d28725a6a638611ad2ff20eab2b8a9e2880c4234505647` |
| `crates/lrs-vm/src/input.rs` | `fd8bf149fd92fa68edfbc7cab900312d03cecdf1f3adc7cb7bec36081dc0d0c7` |
| `crates/lrs-vm/src/io.rs` | `30b50d15573f47fe9a8764bcd05aa1e4d3a29fea358fc4a39aa725e2b217e55a` |
| `crates/lrs-vm/src/lib.rs` | `3cd37792d911e26e1c349f5597dbe4c34303576d2766cd577b6fabecfd898e1e` |
| `crates/lrs-vm/src/main.rs` | `c343d648c26ffef6f104c4b7336cc74a07ac9b5eaf8fe458bbf405a18643d36d` |
| `crates/lrs-vm/src/scan.rs` | `dd8c5bc0163a9dfe3f54a32ab3d3370883de6b2895a662b3cc13394c36bb34a4` |
| `crates/lrs-vm/src/shellescape.rs` | `3e67c6480c0505f6c66fa4934f943e6386b6b3e076820aeadc0d192b992e8b77` |
| `crates/lrs-vm/tests/shell_escape.rs` | `dabc59e26640e961059c51f774bbeda32cfaba17dd7d6ad628c6596ee7eddfa5` |
| `bench/texbench/texbench/runner.py` | `275f6ad2303fc6ca9bb730e16cacb4f47bd1bd107f439a775a3874348d78bb0b` |

Preserved from the pre-merge main:

- `crates/lrs-vm/src/paragraph.rs` `2f31a0b35e88cd75727eb3734670dee3394c8585d440213791d60af845ebbc9a`
  (exact `1acef17`).
- `crates/lrs-vm/src/pdf/import.rs` `4f315f6a19d926bf5ba98da5d4bc1e7b94a3263e4f52142f3bc86b9b0275920b`
  (exact `e7960bc`).
- `bench/texbench/texbench/compare.py` `74d794b9c8b4fc41cef053d8932e46b5c51ebccc1c2a9ce2e46aecb6817d3146`
  (exact `e7ab953`); `bench/texbench/texbench/semantics.py`
  `a4a2d47180a91cdfd816bfafb2e6631eb6ddcccf040d864fb6d28c7c32375dea`.
- `docs/trial/PLAN.md` `7288f47deda7d70d06501b61bc8bc78c4a241001915b6c4b65fb6e9edd8d97d0`
  unchanged.  `MANAGER-NOTES.md` remains the manager-owned latest file
  (`aaedca0`); this report does not edit it.

## Full suite — actual counts

Command: `TMPDIR=/var/tmp CARGO_BUILD_JOBS=1 cargo test -j1 -p lrs-vm -p lrs-kpse`

Actual: **522 passed, 0 failed, 21 ignored** across 20 result lines.  This is
the current 511/0/21 plus the Type 1 unit and live-oracle tests (+2 passed) and
the shell policy 6 process + 3 unit tests (+9 passed); counts were not forced.
The ignored font-six oracle and `linebreak_14043` remain ignored.  Log:
`/home/philip/.cache/latex-rs-build-tmp/integration-4f6b3cd/full-cargo-test.log`,
SHA-256 `21d707d851479fedb7f63cbbfab94ca1e07c96967cfbdda82bbe2d58f85eb607`.

Python harness after the public adapter change:
`(cd bench/texbench && python3 -m unittest discover -s tests)` — **70 run,
69 passed, 1 skipped**.  Log
`/home/philip/.cache/latex-rs-build-tmp/integration-4f6b3cd/python-tests.log`,
SHA-256 `6e470a0649e86125e0f6441e795d8d94a808556df0680984e796e769c1915585`.

## Format and runtime policy proof

The retained genuine schema-32 format was not rebuilt:
`/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
11,326,128 bytes, SHA-256
`32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.

Fresh loads of that exact format with `target/debug/lrs-vm`:

- default: exit 0, `STATUS=2`, restricted `\write18 enabled.` banner;
- `-no-shell-escape`: exit 0, `STATUS=0`, banner omitted;
- `-disable-write18`: exit 0, `STATUS=0`, banner omitted.

The format was dumped under the old default-2 profile, so this proves the
launch policy is runtime state, not the dumped value.  Ignored
`glyphtounicode::real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime`
passed 1/1 (5,617 entries: 5,404 numeric, 213 raw, 0 undefined, 953 `tfm:`
keys; runtime PDF counters reset).  Ignored
`format::actual_real_format_map_and_primitives` passed 1/1 with the same map
and all expected primitives defined.  No schema change or format rebuild.

## Targeted locked cases — explicit `-no-shell-escape`

Both actual papers were run from fresh source-only trees with the unchanged
public prepare/build APIs, exact locked reference pass schedule, retained
external bytes, every-pass auxiliary comparison and unchanged strict comparer.
Environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
`LC_ALL=C`, `TMPDIR=/var/tmp`.  Engine argv:
`lrs-vm -no-shell-escape -fmt=<retained> -interaction=nonstopmode <main>`.

| id | passes | pages | gate | target | every-pass aux | final aux bytes | PDF |
|---|---:|---:|---|---|---|---|---|
| 2611.14032 | 3 | 39 | pass | **fail 34/39** | 3/3 match | equal | 305,611 B, `1170bf6e...` |
| 2611.14043 | 3 | 5 | pass | pass | 3/3 match | equal | 706,383 B, `a7a346e9...` |

- **14032:** exit 0 on all three passes, 39/39 pages, no TeX error lines,
  candidate PDF `1170bf6ede51beeae98f89c592ddf1cbae83703d29715c00e0cec35cbbf7157b`,
  reference `2710f50290cde2dc8bb6e69889930cbd5ac7d5af6661d1c7c9b092d61c856177`.
  Every-pass aux hashes match on all three passes; source-owned
  `leonelli-weightlifting.bbl` (12,323 B) is the only seeded aux and no output
  PDF was seeded.  Only 5/39 target pages are identical; the other 34 keep the
  known canonical TJ-array grouping difference (page 1: reference 1,921 tokens
  vs candidate 1,830, first difference byte 3,115).  This is **not** a
  whole-case pass and was not fixed here.  No candidate external tool ran.
- **14043:** full pass, including target and every-pass aux.  Candidate PDF
  `a7a346e956f711d705b5fb7b67e62a274035bc91ae849f6e2a759c99ca6c1215`,
  reference `7bd91105eddfd5539bc3197acd4281011a2343d472a28d64b83fe82fd8f81736`;
  source and retained reference verified unchanged before/after.

Summary evidence:
`/home/philip/.cache/latex-rs-build-tmp/integration-4f6b3cd/cases/two-cases-summary.json`,
SHA-256 `5f73b489bf34f0bcfcb1ea35dbf82be9c3b1f624fd68b874f74bfc1a94f4d0c2`.
Per-case `case.json`, candidate logs/PDFs and every-pass aux bytes/hashes stay
under the same `cases/` directory.

## Combined real-format crosscase

One fresh 1-page LaTeX case: `mathpazo` + `microtype`, quoted words, fi/fl
ligature words, Pazo Type 1 math and a disabled `\write18` request.  Both sides
were run with explicit `-no-shell-escape` under the frozen environment above;
the candidate loaded the retained schema-32 format.  The reference was a fresh
pinned pdfLaTeX 1.40.29 run (`pdftex` SHA-256
`1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`).

- Both exit 0; both logs report `STATUS=0`; both print
  `runsystem(touch /var/tmp/lrs-crosscase-write18-executed)...disabled.`;
  the marker file was never created (no external command execution).
- Strict public comparer: **gate pass and target pass**, 1/1 page, no issues,
  empty per-page counts.  Independent checks also equal: media/crop boxes
  `595.276 x 841.89` with rotation 0; decoded content stream 1,064 B SHA-256
  `8973bf31...267af0`; all five embedded Type 1 programs byte-identical
  (URWPalladioL-Roma/Ital, PazoMath-Italic, CMR10, CMEX10); `main.aux` 32 B
  SHA-256 `fbabe80c...41e9`.
- PDFs: reference 47,926 B
  `d45ba3ba511f22f4de35fc31bd2a690f6dde5b166d2da6cf1a97dfbe1991e629`;
  candidate 47,844 B
  `4f92337720b45bfe274701129bba213768ed84e87172d4a33c2acd4389ce0401`
  (byte equality is not claimed).
- Evidence: `/home/philip/.cache/latex-rs-build-tmp/integration-4f6b3cd/crosscase/result.json`,
  SHA-256 `ab9e114bb9b50c37893da0c7fed0a0265d6ea168ea464061eb533e462eac8374`;
  source, logs, PDFs and compare output are beside it.

## Manager finding closure

- **Type 1 review:** generic LF/CR/one-CRLF text boundary, typed missing-header
  error, no font-specific fallback, no change to encrypted payload copying,
  Subrs, seac, tags or program policy.  Union tests pass; the 151-byte mathpazo
  repro and the new live oracle are green.  14032 gate and all three auxiliary
  passes are exact; only the pre-existing target TJ grouping remains.
- **Shell P2:** disabled commands now print through WEB `print_byte`, preserving
  `^^I`/`^^A`/`^^?`.  `shell_escape::disabled_write18_uses_tex_printing_for_control_bytes`
  passes on the union; the combined crosscase reproduces the reference
  disabled diagnostic without execution.
- **Shell P3:** the restriction flag is independent/sticky from the latest
  enable/disable setting.  `shell_escape::cli_aliases_default_and_sticky_restriction_match_source`
  passes; the process suite is 6/6 and the policy unit tests 3/3.  The
  manager's separate fresh 40-sequence evidence (33 supported status/exit
  matches, 7 explicit unrestricted rejections) was inspected at
  `/var/tmp/lrs-shell-review-fix-proof/result.json` (SHA-256
  `01954888846f2e81368076dabf273db89f54b3addee9e95610bc925fc4f7a6c8`),
  not rerun here.
- Default `\pdfshellescape` remains the pinned `2` query-only status;
  restricted execution is explicitly unsupported and unrestricted launch is
  rejected.  The public runner adds explicit `-no-shell-escape`, matching the
  reference policy; the Python suite is green.

## Known limits

- 2611.14032 still fails the target on 34/39 pages from canonical TJ-array
  grouping; it is not counted as a pass and was not changed.
- The valid font-ID-6 physical-adjacency P2 remains user-deferred.  The ignored
  oracle stays deliberately red: pinned reference first break `b=3323`, engine
  `b=10000` (`font6-known-red.log`, SHA-256
  `df923b56959b30beeb2da117d8796615c19e30038fb0ab3ba1b57ae2946ab292`).
- Tufte remains blocked at the independent microtype
  `\letterspacefont`/`\tagcode` gap; no Tufte rerun or PDF acceptance.
- No unrestricted/restricted shell execution, no format rebuild/schema change,
  no benchmark, no full-corpus or reference rerun, no gate/normalizer/tolerance
  change, and no whole-PDF byte-identity claim.

## Tested artifacts

- Tested code head: `4f6b3cd3a1ce3473aff7fedefba2d682108f169d`.
- Debug binary: `/home/philip/.t3/worktrees/latex-rs/t3-a36c9ddf/target/debug/lrs-vm`,
  63,537,768 bytes, SHA-256
  `72db51f270d17230ba5c49340f0ca964f05a096005902eb68cc24c14def12027`.
- Build log: `/home/philip/.cache/latex-rs-build-tmp/integration-4f6b3cd/build.log`.
- Retained pre-existing binaries were not overwritten.
