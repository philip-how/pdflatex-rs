# Stage-3 last-node engine recheck (2026-11-13)

Status: **bounded read-only replay complete**. Five prior stage-3 residuals
were rerun once, serially, on the newly merged page-builder last-node engine
(`435ed21`, merge `6ee4e72`). The 14468 every-pass sidecar proof is **closed**:
all 3 locked passes reproduced every public auxiliary suffix byte-for-byte,
with the locked BibTeX `.bbl` installed before each pass snapshot. 14511 is
also a full pass on this code. 14492 and 14514 now pass the strict PDF gate
and every-pass auxiliary check and differ only in the normalized target;
14140's four sub-quantum glyph origins are unchanged.

Actual UTC read first: `2026-11-13T12:43:42.525Z`. One serial engine
campaign ran `2026-11-13T12:49:25Z`-`12:54:39Z` (5 engine cases, 18 passes,
196 candidate pages). Campaign walltimes are not performance claims.

This is an incremental five-case recheck. It is not a fresh 49/11/100
combined result, not a reacceptance of the old five passing stage-3 cases,
not a 14032 replay, and not a speed measurement. No engine, harness, source,
package, format, golden, normalizer, PLAN or MANAGER-NOTES file was changed.
No build, format rebuild, new worktree, PR, review, or push to
main/trial/master/sibling was made.

## Engine, source, format and command

- Trial head: `294e65eb0f78074f164d729ccae5e636c23c78bb`
  (`t3/stage3-lastnode-recheck`).
- Exact engine source: `435ed218c799f06dcd514af75b27f2bbd6cc7564`;
  merge `6ee4e72`. `git diff 435ed21..HEAD --` the engine paths
  (`crates/lrs-vm/src`, `crates/lrs-kpse/src`, `vendor`, `Cargo.toml`,
  `Cargo.lock`) **and** `bench/texbench` is empty. Engine-tree SHA-256
  (154 entries): `1939e207b0cd8eb1fcab77dffc8b40eefdf64bfac87e39bd1c241b5fb885a34d`.
  Source-relevant tree SHA-256 (306 entries, includes `bench/texbench`):
  `c2a656c54a996a8e33318cf174f9bf7b7e883c3cbd1ecc256d83654e5e5a609f`.
- Retained binary: `/var/tmp/lrs-diag-target/debug/lrs-vm`, **63,539,592**
  bytes, SHA-256
  `856f4031a5a89fe483dfc20f53632a32d742b70efae81c3507f3ddc50a0235ca`.
- Retained genuine schema-32 format:
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  **11,326,128** bytes, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`,
  header `LRSFMT01`, schema 32.
- Binary hash, size, format hash/size, magic and schema were verified before
  every case. The frozen environment was `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`; 120 s per
  pass; serial cases.
- Candidate argv (resolved unchanged through the public
  `texbench.runner.resolve_candidate`, label `vm`):
  `["/var/tmp/lrs-diag-target/debug/lrs-vm", "-no-shell-escape",
  "-fmt=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt",
  "-interaction=nonstopmode", "{main}"]`.
  The explicit `-no-shell-escape` matches the locked reference policy. The
  candidate ran no external tool and has no shell/subprocess fallback.
- Paid guard: actual UTC was checked before launch; scheduled task
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was read back as
  `enabled=true`, bound to manager thread
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, with
  `nextRunAt=2026-11-16T00:55:00.000Z` future. No paid child was launched.

## Reference lock and immutability

The reference side is the immutable stage-3 arXiv intake; it was verified,
never recompiled:

- `source-lock.json` SHA-256
  `cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51`
- `reference-results.json` SHA-256
  `f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732`
- Stage-3 `commands.sh` SHA-256
  `6e214bb6c64d3b259ee139115c607cfbd2bf68991dd340ee0ed925412639e0c8`
- `reference_inventory.py` SHA-256
  `f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5`
- Reference raw manifest: **1,251 files, 0 self-entries**, SHA-256
  `b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f`.
  Every entry verified before and after the campaign; zero missing/changed.
- Prior candidate raw evidence: **581 manifest entries, 0 self-entries**,
  **582 actual files** (581 + manifest), SHA-256
  `ae2af012af2e5cba6a7f5cf17a0d7d310aea39cded24fa4e3d7b06e4bd1a5343`.
  All 581 hashes verified before and after; unchanged. All 15 prior
  committed/raw report artifacts were also hashed before and after and are
  unchanged.
- Every case reported `source_unchanged=true` and `reference_unchanged=true`.
  Archive bytes/SHA-256, pinned pristine source tree, retained reference
  prepared tree, reference PDF, every reference pass auxiliary file,
  final auxiliary, external output and reference logs were rechecked.

Locked pristine source and archive per case:

| id | source tree SHA-256 | archive SHA-256 |
|---|---|---|
| 2611.14468 | `3c16a685b4b976016e86ab7b6bcd287f24010a042862680f4691475d6aa85c1a` | `0103f3f1aea475faf220201f1190d80d91054eb96b0a5170d075f593dee414fd` |
| 2611.14492 | `4aa72e133105cf89e2a5bb19b496362156e1f1c311dfed0ca1ce0af7d77750fe` | `ebf22ea08fa247990cd573017bed6f8e28581651bb6f4471f13a4d5c31101d01` |
| 2611.14511 | `347df505ce93d158f6f283131058a10d88e12a601eac318d3614261c259fc2cb` | `4c373ddb96a9a369ed9c51fcbb0454f39220664f0acbe84930abfc1b38bbbe3a` |
| 2611.14514 | `d2e4b572d416d951f8a6e7a6abc26e62a26a371aff89acb8f03066c18a82b5d4` | `ac422ba00b561ff7e0178fae5dc74a6fac23b3381284a3388f68bb437ad9bb79` |
| 2611.14140 | `c028c56eecf052058918a7b9b450fb01b29ad22c4b48df0548557a5bbefc72ff` | `b6392ad8c1093c7e939d4f265d089d3e6d2afca8563aae2f6160f0b7e351798a` |

All prepared candidate trees equalled the pristine source digest; all five
preparations had `compile_fixes=[]`, `replacements=[]`, `converted_eps=[]`
and `latin_modern_injected=false`. Source-owned auxiliary files before pass 1
were empty for all five; candidate initial auxiliary files were also empty
and no reference workdir/final auxiliary/PDF was copied in.

## Method

- Exactly the five old differences were selected, in the order **14468,
  14492, 14511, 14514, 14140**. The old passing stage-3 cases and 14032 were
  not rerun.
- Locked pass counts: 14468=3, 14492=4, 14511=4, 14514=3, 14140=4; total 18
  passes, 196 reference pages. The per-case pass count and page count were
  asserted against the lock before the run.
- Every candidate pass auxiliary snapshot captured the complete public
  `AUX_SUFFIXES` set (`.aux`, `.toc`, `.lof`, `.lot`, `.out`, `.bbl`, `.idx`,
  `.ind`, `.bcf`, `.nav`, `.snm`) by bytes, SHA-256 and file presence.
  Reference counterparts were copied from the immutable per-pass snapshots
  and re-hashed. Comparison is exact presence + exact bytes on **every** pass,
  not only the final converged tail.
- The candidate ran **0** external tools. The exact locked BibTeX bytes were
  installed through the public `texbench.build` external-output path after
  each locked pass and before that pass's auxiliary snapshot (`run_tools=False`).
  The installed bytes are present in the same-pass snapshot; 18 pass-level
  installs were made. These installs are idempotent re-installs of the same
  locked `.bbl` that the reference produced when BibTeX actually ran at pass 1.
- The public strict comparer was unchanged: same strict gate, target, media,
  144 dpi raster, font/outline/resource/destination/link metadata and
  `0.001 bp` position tolerance. No tolerance, key, guard, budget, golden or
  normalizer was weakened. PDF whole-byte equality is informational only.

## Actual result

| id | pages | passes | exit | PDF valid | gatePDF | target | every-pass aux | full pass | candidate PDF SHA-256 | bytes (ref) |
|---|---:|---:|---:|---|---|---|---|---|---|---:|
| 2611.14468 | 30 | 3 | 0 | yes | **pass** | **pass** | **pass (3/3)** | **pass** | `290f34e3b60ad1e1913c31b785f3cb7ae64af0d7a87310afb923e53397b57646` | 520,934 (520,595) |
| 2611.14492 | 27 | 4 | 0 | yes | pass | fail | pass (4/4) | fail | `d5981191b8fbebc48aca3e1e18b4862ae4695d7bb7f9e459d475975ec12e1f2c` | 1,036,380 (1,036,446) |
| 2611.14511 | 32 | 4 | 0 | yes | **pass** | **pass** | **pass (4/4)** | **pass** | `6c59872be4cbc4bd395b5e835526a6384e50c17cde16903ccf5938131dc1501b` | 6,536,566 (6,537,910) |
| 2611.14514 | 55 | 3 | 0 | yes | pass | fail | pass (3/3) | fail | `7175185a3607f6685f414688a2f304790b2456929c78cf6121ade198c8000cf2` | 1,403,406 (1,403,540) |
| 2611.14140 | 52 | 4 | 0 | yes | fail | fail | pass (4/4) | fail | `905f1faba4fa117240706a1c8db8a6277be8771bd4a0d8dc8c4a2ad7dba25954` | 616,777 (616,202) |

Counts: 5 selected / 5 measured; 18 candidate passes / 196 candidate pages;
0 engine failures/timeouts; 0 candidate TeX error lines; 5 valid PDFs with
matching page counts; 4 strict-gate passes; 2 target passes; **5/5
every-pass auxiliary passes**; 2 explicit full passes; 0/5 byte-identical
PDFs (informational). Reference passes/pages were also 18/196.

## 14468: every-pass sidecar proof closed

Fresh source-only replay; no old candidate or reference auxiliary bytes were
borrowed. At every locked pass the candidate and immutable reference have
exactly these three public auxiliary files, with identical SHA-256 and bytes:

| pass | `.aux` SHA-256 | `.bbl` SHA-256 (installed external) | `.out` SHA-256 | bytes aux/bbl/out |
|---:|---|---|---|---|
| 1 | `527df243f4aa68c898119b4e61fcfc1a64f2ce8f82a5acd981180af4b9bd21d6` | `ca9e815dadd68a2e20202aaa6c75582da731d4ffe87e3227bac6bd5c69dcc262` | `851abe8cebe3feade168a46e1f0a870cca57567f8b8241acfbefa835d42e66a6` | 38,927 / 8,056 / 6,493 |
| 2 | `8295f81099c0cc6da7d52624790d99bc0a0f2c7f082c2c53c47dcefed6de79b7` | `ca9e815dadd68a2e20202aaa6c75582da731d4ffe87e3227bac6bd5c69dcc262` | `a417ee836c2900fbed4835fa573e5864ecd98cb5606c43e918ada6b70229e51c` | 40,030 / 8,056 / 6,591 |
| 3 | `8295f81099c0cc6da7d52624790d99bc0a0f2c7f082c2c53c47dcefed6de79b7` | `ca9e815dadd68a2e20202aaa6c75582da731d4ffe87e3227bac6bd5c69dcc262` | `a417ee836c2900fbed4835fa573e5864ecd98cb5606c43e918ada6b70229e51c` | 40,030 / 8,056 / 6,591 |

The `.bbl` installed before each snapshot is the exact locked external byte
sequence (8,056 B, same SHA-256 at passes 1/2/3). Candidate initial auxiliary
files were empty; the source owns no auxiliary file. The strict PDF gate and
target pass, visual and structure are exact, and the 30-page candidate PDF is
valid. This is the requested fresh all-pass sidecar acceptance for 14468.

## Other four on the new code (measured, no root claim)

The previous recheck's candidate PDFs/status are retained only for comparison;
nothing from them was reused as input.

- **14511 — full pass now.** All 4 pass snapshots are exact (3 files each:
  `main.aux`, `main.bbl`, `main.out`), strict gate and target pass, 32 pages,
  visual and structure exact. Prior candidate
  `49e367b2...` had gatePDF/target failures; the new candidate is
  `6c59872b...`.
- **14492 — target only.** All 4 pass snapshots are now exact (previous
  recheck: 0/4) and the strict PDF gate now passes (previous: fail). Only the
  target differs: page 4, 4,038 reference tokens vs 4,035 candidate tokens,
  first different canonical-content byte 9,136. The first window is a
  TJ-array grouping difference: reference `... (steps.) -307 (On) ] TJ
  [ -271 (I) ] TJ ...` vs candidate `... (steps.) -307 (On) -271 (I) ] TJ
  ...`; visible text is unchanged and `visual_exact=true`. Candidate
  `d5981191...` vs prior `8dc49c69...`.
- **14514 — target only.** All 3 pass snapshots are exact, the strict PDF
  gate now passes (previous: fail), and the target differs on page 2:
  2,603 vs 2,597 tokens, first different byte 1,373. The first window is
  again TJ-array grouping: reference `... (same) -247 (evidence.) ] TJ
  [ -332 (C) ] TJ ...` vs candidate `... (same) -247 (evidence.) -332 (C) ]
  TJ ...`; `visual_exact=true`. Candidate `7175185a...` vs prior
  `11f758cb...`.
- **14140 — unchanged.** All 4 pass snapshots are exact and the candidate PDF
  is byte-identical to the previous recheck (`905f1fab...`). The strict gate
  still fails page 25 with four glyph-origin x displacements, each exactly
  **-0.01092529296875 bp**, zero y displacement (`a`, `d`, `d`, `e`); glyph
  counts are 2,714 on both sides and the 144 dpi raster is exactly equal
  (`0` changed pixels). Target page 25 is 6,866 vs 6,868 tokens, first
  different byte 26,400; the window shows word/kerning grouping differences
  such as `(add) 1 (ing)` vs `(adding)`.

The last-node change co-occurs with new 14468/14511 full passes and with
14492/14514 gate/aux changes; 14140 is unchanged. This is measurement only:
no shared root is asserted, and 14492's, 14514's and 14140's remaining target
differences are recorded as first observed output differences, not diagnosed
causes.

## Artifacts and reproduction

Committed artifacts (all under
`docs/trial/stage3-lastnode-recheck-2026-11-13/`):

- `run_lastnode_recheck.py` — locked replay/compare driver.
- `diagnose_target.py` — read-only target-window context extractor.
- `run-lock.json`, `preflight.json`, `postflight.json`, `results.json`
- `commands.sh` — exact commands and hash checks.
- `SHA256SUMS` — committed-artifact hashes, excluding itself.

Raw evidence (outside git):

- `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-lastnode-recheck-2026-11-13/`
- Per-case prepared source, candidate PDF/logs, every-pass candidate and
  reference auxiliary bytes, per-pass SHA-256 evidence, strict compare
  output, target windows, `case.json`.
- `raw-sha256.txt` covers the raw tree and excludes itself.
- `target-diagnostics.json` and per-case `target-diff.json`.

Reproduce the preflight and campaign with `commands.sh`; do not overwrite the
retained binary or format. Reference artifacts are verified, never
recompiled. The report and helper were not present in the reviewed engine
commit; only this own feature ref is pushed.

## Not claimed

- Not a fresh 49-document, 11-document or 100-document result; not a full
  combined corpus acceptance.
- Not a reacceptance of the five old passing stage-3 papers; they were not
  run. 14032 was not run.
- Not whole-PDF byte identity; `byte_equal` is informational.
- Not a root-cause claim for 14492, 14514 or 14140, and no same-root link
  between them. Their first observed differences are recorded above.
- No engine fix, comparer/tolerance/golden/normalizer change, build, format
  rebuild, package/source edit, forced break, new worktree, PR or review.
- Campaign walltimes are not performance data.
