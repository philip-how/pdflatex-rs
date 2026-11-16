# Report — streaming identity line facts, KEEP

Actual UTC 2026-11-16, experiment window 19:39–20:40Z. Base
`03e60face2a4ceafb6f4de38ef881b2469d7a988`, reviewed source
`35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`, reviewed accounting
`699 passed / 0 failed / 66 ignored`, schema 33.

## Decision

**KEEP.** The primary paired campaign and the single bounded replica both pass
all three predeclared legs, with every edited artifact, terminal and durable
output equal to the clean edited in-memory map. The source/tests commit is
`37581f62` (`Stream identity line facts during edit readset validation`); the
evidence/docs commits are `732f85f8` and `a59733fc`.

| leg | primary | replica | threshold | result |
|---|---:|---:|---|---|
| hyperref page-1 e2e gain | **16.593%** | **18.431%** | >= 5% | PASS |
| 02010 page-25 e2e absolute gain | **6.141 ms** | **5.974 ms** | >= 2 ms | PASS |
| plain control regression | **-3.678%** (gain) | **-2.165%** (gain) | <= +1.5% | PASS |

Gate statistic: difference of the seven measured per-variant medians (the
predeclared "median" leg). The paired median ratio/delta is also reported
below and agrees in direction and significance.

## Source change

Only four files changed (333 insertions, 3 deletions):

- `crates/lrs-vm/src/session/observation.rs`: new crate-private
  `identity_lines_count_and_sha256(raw: &[u8]) -> (usize, [u8; 32])`. It is the
  identity specialisation of `host::split_lines(raw, true, identity)` plus
  `translated_lines_sha256`: LF split, CR removed only as the last line byte
  before a terminating LF and before trimming, trailing ASCII spaces trimmed,
  final partial line retained, empty file as one blank line, no extra line
  after a final LF, tabs/high bytes/NUL/BOM untouched, and the existing
  `u64` little-endian length framing with a separate count. It uses
  incremental `sha2` over borrowed slices and materialises neither the
  per-line bank nor the framing buffer.
- `crates/lrs-vm/src/session/edit.rs`: the `SourceOpen` disk branch of
  `validate_readset` uses the helper for its count/digest comparison. Every
  earlier check and every mismatch category/order is unchanged: main skip,
  overlay handling, `validate_external_identity`, read, `ExternalSourceChanged`
  raw SHA, then `ExternalSourceLinesChanged`. No raw-equality skip, no
  derivability shortcut, no cache across phases/files/branches, no change to
  resolver/local-baseline/commit phases, ledger/receipts/limits, source input
  reader, ordinary paths or non-identity translation.
- `observation_tests.rs`: differential tests against the unchanged oracle
  (structured edges, exhaustive short combinations, 4-byte combinations,
  1024 seeded arbitrary buffers) plus normalisation-distinction checks.
- `edit_admission_tests.rs`: forged expected line count and digest with
  byte-identical raw refuse with `ExternalSourceLinesChanged`; a real external
  raw rewrite that normalises to the same line bank refuses at the earlier
  `ExternalSourceChanged`; existing two-edit/immutable-snapshot, prefix,
  cached-dependency, byte-filename and lookup neighbours still pass.

The temporary timing harness and allocation probe are reverted from the
committed tree; their complete patches are retained under `instrumentation/`.

## Exactness and allocation proof

The differential tests call `host::split_lines` and
`translated_lines_sha256` directly; the oracle functions are unchanged. The
forged-facts test exercises the real `validate_readset` with the captured
readset and confirms both malformed expected values refuse while the untouched
readset passes. The normalised-raw test keeps external length/mtime/inode and
proves the helper sees equal line facts while the earlier raw check still
refuses.

Temporary allocation probe (separate build with `--cfg lrs_alloc_probe`,
never timed), 59,010-byte synthetic buffer with 1,801 lines:

| path | alloc calls | alloc bytes | free calls |
|---|---:|---:|---:|
| old `split_lines` + `translated_lines_sha256` | 5,682 | 366,971 | 1,803 |
| new helper | **0** | **0** | **0** |

The probe asserts identical count and digest before recording. This is an
allocation-site proof, not a wall-time share.

## Timing method and raw results

- Two complete guarded edits: genuine hyperref + PNG/JPEG/imported PDF pass 2
  at `AfterFirstShipout`; 02010 warm aux at shipped page 25; plain two-page
  disk source at `AfterFirstShipout` as control.
- Same harness and fixtures in both builds; only the helper source differs.
  Each sample uses one persistent tracked session and one immutable snapshot;
  the edit is written after capture; pass-2 aux/out/image bytes, lengths,
  mtimes and inodes are verified unchanged before admission and before commit.
- Timed region: `admit_main_suffix_edit` + `instantiate_edited` +
  `try_continue` + `commit`. Output/terminal/durable checks are outside it.
- CPU 3, warm cache, release, uninstrumented, canonical target, serial,
  `CARGO_INCREMENTAL=0 -j1`, `TMPDIR=/var/tmp`, fixed clock
  `946684800`, captured terminal, closed stdin,
  `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`,
  TinyTeX on PATH.
- Two warmup pairs and seven measured adjacent alternating pairs per row;
  pair order counterbalanced (even samples baseline first, odd candidate
  first). No silent discard: all warmups and outliers are in
  `evidence/*/samples.tsv`; medians use samples 2–8 only. One bounded replica
  repeated the full six warmups+pairs; no third run and no threshold rescue.

Primary medians (ms):

| row / phase | baseline | candidate | change |
|---|---:|---:|---:|
| hyperref admit | 9.017 | 5.727 | -36.5% |
| hyperref commit | 12.319 | 9.027 | -26.7% |
| hyperref e2e | 36.222 | 30.212 | **-16.593%** |
| page-25 admit | 15.060 | 12.050 | -20.0% |
| page-25 commit | 17.633 | 14.462 | -18.0% |
| page-25 e2e | 79.999 | 73.858 | **-6.141 ms** |
| plain e2e | 15.966 | 15.379 | -3.678% |

Primary paired median ratio/absolute delta and wins: hyperref `0.8341` /
`6.010 ms`, 7/7; page-25 `0.9344` / `5.219 ms`, 7/7; plain `0.9681` /
`0.452 ms`, 7/7. Retained outliers include hyperref baseline `40.057`,
candidate `32.915`; page-25 baseline `85.851`, candidate `79.127` in the
primary, and page-25 candidate `74.219` in the replica.

Replica medians (ms):

| row / phase | baseline | candidate | change |
|---|---:|---:|---:|
| hyperref admit | 8.748 | 5.465 | -37.5% |
| hyperref commit | 12.013 | 8.721 | -27.4% |
| hyperref e2e | 36.075 | 29.426 | **-18.431%** |
| page-25 admit | 14.346 | 11.464 | -20.1% |
| page-25 commit | 16.932 | 14.032 | -17.1% |
| page-25 e2e | 76.115 | 70.140 | **-5.974 ms** |
| plain e2e | 14.171 | 13.864 | -2.165% |

Replica paired ratios/wins: hyperref `0.8206`, 7/7; page-25 `0.9244`, 7/7;
plain `0.9760`, 6/7. Every sample in both campaigns had full artifact,
terminal, durable-publication and uncommitted-inventory equality.

## Timed-source identity and pins

- Timed baseline binary built from clean `03e60fac` + the retained
  measurement patch only: 9,223,096 B, SHA-256
  `5ad055edcda9aed1751cf6901ecab6b86eb37be957aa81a3793a3d39c299f639`.
- Timed candidate binary built from clean `03e60fac` + the same measurement
  patch + `production.patch` SHA-256
  `e2db83d28df75407dfce3cdb1f103a798e723b03c4c2d40f762a085f84405bea`
  (exactly the committed diff `03e60fac..37581f62` over the four files):
  9,247,680 B, SHA-256
  `90cffe63525fd9b4dcdaa4ba173588a371c67156f325d15884ca9e5fe57aa8aa`.
- Timed helper identity: `observation::identity_lines_count_and_sha256`,
  lines 778–824, span SHA-256
  `e8e95c86498a5222cac9cf9eb08defddb0641b33a82a143cf75cc3e904e66793`;
  call-site tail lines 745–769, span SHA-256
  `48bb6e4429b4633716708e1cedc72dc162f15f1e5608771467d914c457661c53`.
  File SHA-256: observation.rs
  `f7c9ca453248711adcf8aa2a015e53bf66d499e9027c347b5080c6e55c5b45a5`,
  edit.rs `ba740869af4b177d82e0f93f9360a86a9dd9f6447f422e296d2afd587d749f61`,
  observation_tests.rs
  `9596131d2a3ab3412c6e2865069657336e72526bc346943eadcbd2f427e65b45`,
  edit_admission_tests.rs
  `59b0230e825c72b51ac285536c3a2b236b0a0d86139ab3af0e086fb0bce86b06`.
- The earlier pre-final campaign binaries (before the final negative test and
  the explicit `u64` cast) are retained under `evidence/prebuild/` and are
  superseded; the primary/replica evidence cited here is the final rebuild.
- Retained format unchanged:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
  No format rebuild or new target.

## Tests and final suite

One full native suite after the final source, with `LRS_SNAPSHOT_PROOF=1`:

```
cargo test -j1 -p lrs-vm -p lrs-kpse
```

Result: **705 passed / 0 failed / 66 ignored** over 25 test binaries
(the reviewed 699 plus six new focused tests), schema 33. Heavy plain,
hyperref and 02010 snapshot proofs ran (`LRS_SNAPSHOT_PROOF=1`) rather than
skipping; format reload equivalence passed. The frozen final debug libtest is
`/var/tmp/lrs-line-digest-2026-11-16/helpers/lrs_vm-libtest-final-debug`,
101,598,392 B, SHA-256
`f64d15b3fb184e5ad01f6044902c456d711df5342bcd57560f4dcc528f9e2fd4`,
411 `--list` names (`405 + 6`), recorded in `helpers/test-list-final.txt`.
Focused new checks were also run independently before the suite.

## Pre-review

One independent DeepSeek V4.1 Flash read-only pre-review (same provider,
variant max, isolated, no builds/grandchildren) reviewed the helper, call
site, tests, patches and raw TSVs. Verdict: **NEEDS-REPAIR**, with no source
exactness defect. Repairs applied:

- HIGH "timed source not final": both binaries were rebuilt from the final
  exact source and both primary and replica campaigns were rerun; the final
  negative test and explicit `u64` cast are in the timed candidate (413
  release libtest names including the two temporary measurement tests).
- MEDIUM "replica had no warmups": the replica now runs the same two warmup
  pairs plus seven measured pairs.
- LOW order bias: pair order is counterbalanced; the plain control is reported
  as a small non-null workload, not a no-helper control.
- LOW statistic labelling: the gate uses difference of seven per-variant
  medians and the report states it; paired stats are separate.
- LOW whitespace, evidence packaging and duplicate-sample risk: EOF blank
  removed, `meta.tsv`/probe/full-suite logs copied into the bundle,
  The attempted duplicate check was ineffective at the reviewed head; the
  root correction below now rejects keys before insertion.
  `run_campaign.sh` clears its TSVs.

## Scope and limits

- No public API, CLI, editor, schema, capsule, pool, daemon, format, ledger,
  receipt, limit, resolver, local-baseline, commit-path or ordinary-input
  change. No raw-equality/derivability shortcut and no cached hash across
  phases, files, branches or validations.
- Performance evidence is the private guarded-edit libtest path on one
  machine, CPU 3, warm cache, two fixtures plus a plain control; it is not a
  pdfTeX comparison, editor latency, corpus or general speed claim. The plain
  control also validates external source files, so it is a small workload,
  not a null control.
- No crash-atomic publication, race-free filesystem or whole-distribution
  fingerprint claim. No corpus/reference/format campaign was run; corpus
  accounting is unchanged at 106 verified full passes plus accepted 14505
  reference bug/08149 NOVERDICT, font-six-only deferral, schema 33.
- Root Sol HIGH is still required before merge; this is not a self-GO. No main,
  trial or sibling push, no worktree, no manager/PLAN edit, no PR, no Arena.

## Storage and provenance

Free space was 3,386,609,664 B (~3.15 GiB) before the first build and
2,547,482,624 B (~2.37 GiB) after the final probe, above the 1.5 GiB stop
line. Only the canonical target was used; no format, source, proof, frozen
helper or prior report was deleted. Prior reports are unchanged. Complete
production and temporary measurement patches are under `instrumentation/`;
raw samples, analyses, metadata, probe and full-suite logs are under
`evidence/`; `MANIFEST.sha256` excludes itself and is verified from a fresh
archive.

## Root final review and evidence correction — 2026-11-16T20:55Z

Independent Sol HIGH GO applies to exact candidate `4ce1b6d0` / source
`37581f62`; the full report and 15 focused execution logs are retained under
`review/`. The reviewer independently verified final raw gate arithmetic and
supplied 705/0/66 accounting, without builds, broad suites or timing reruns.
Root merged the exact reviewed source as `427fcdd2`; the protected source
tail from `37581f62` is empty. No extra production change or source claim.

Two nonblocking evidence issues are repaired by root, without rebenchmarking:

- `scripts/analyze.py` previously overwrote duplicate canonical keys before
  checking them. It now rejects each `(row alias, sample, variant)` duplicate
  before insertion. The review's false-then-true reproduction and alias
  duplicate probe both refuse; unchanged final primary/replica still pass.
  Root and reviewer independently checked the historical raw rows before
  dictionary insertion; both contain 54 unique keys, so no result changes.
- The top-level metadata stdout was pre-final. Original bytes are preserved
  under `evidence/prebuild/metadata-stdout/`; the top-level files now package
  the actual retained `final-primary` stdout. Final baseline/candidate have
  407/413 names respectively (one metadata test selects 406/412 others).
  Debug production helper has 411 names. Campaign meta.tsv and raw samples
  are unchanged. Historical logs are not relabelled as final executions.

The manifest is refreshed for this packaging/tooling correction and retained
review. It covers all packet files except itself; earlier candidate and
original manifest remain recoverable from Git. No ordinary compilation,
editor latency or publication-continuity approval follows from this GO.
