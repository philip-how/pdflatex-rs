# Loaded-checkpoint overhead and bounded restart cost

Measurement-only report for reviewed source
`de04df1900bbb8c6b56c4c2a8f751b4f339d60a1` (V6 loaded-format profile) against
reviewed source `00d5b7423c396c6623f5e735da1432867f080c7d` (V3, no loaded
provenance/ledger).  No engine/source/format/test/gate change, no optimisation,
no PR, no merge, no full-suite or corpus rerun.  This establishes the cost of
the current implementation before any edit-reuse work; it is **not** an
incremental-editing claim.

First actual UTC 2026-11-14T11:35:48Z (Saturday).  `docs/trial/MANAGER-NOTES.md`
and `docs/trial/PLAN.md` were read first.  The manager's 11:33:31Z verification
of enabled/bound pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next Monday 2026-11-16T00:55Z) was
accepted as the hard stop.  Work finished 2026-11-14T11:55Z; no polling, no
children, no manager-doc or PLAN edit.

## Result in one paragraph

The loaded implementation is **not zero-cost in ordinary mode**.  Every ordinary
format load now canonicalises the format path and hashes the complete
11,326,570-byte format, costing **+6.3 ms** on a 48.3 ms startup (1.131×) and
about **+7 ms** on each page-producing fixed workload (1.04–1.10×).  A focused
bounded raw-utility workload paid **+20.7 ms** (1.261×); after subtracting the
startup delta this is about **7.2 µs per utility call** for path
canonicalisation, ownership classification, result hashing and ledger dedup
(indicative, not phase-isolated).  On the unchanged 354-byte loaded article, a
fresh capture+resume pair took **194.6 ms** versus **84.6 ms** for the same
one-process full run: **2.30× / +110.0 ms**.  The 8.1 MB capsule makes the
small-article checkpoint materially slower than simply running it again.  This
is restart cost at one pre-first-shipout boundary, not edit latency.

## Identities

| Item | Value |
|---|---|
| Candidate source | `de04df1900bbb8c6b56c4c2a8f751b4f339d60a1`, tree `0d0ab2da24516fdfb1ca7c05684dc33ea46786d9`; engine tree byte-equal to reviewed `e3b442f1d4c5ad3b2282b5bc0294fcb6e3a52109` (`git diff --quiet e3b442f de04df1 -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo` exit 0) |
| Baseline source | `00d5b7423c396c6623f5e735da1432867f080c7d`; built from retained checkout `/home/philip/.t3/worktrees/latex-rs/t3-bed229f8-d40869584d38f7de` at `fb93877f2f1347ae03a5825670324a2b965283b1` (docs-only later commits; engine-tree diff to `00d5b74` exit 0, checkout clean) |
| Candidate release | `/home/philip/.cache/latex-rs-build-tmp/perf-loaded-candidate-2026-11-14-target/release/lrs-vm`, 4,147,928 B, sha256 `c641df56353d4aed6966f26bd50f3651ddf91280892c5bbed98788e9cfc4a24f` |
| Baseline release | `/home/philip/.cache/latex-rs-build-tmp/perf-loaded-baseline-2026-11-14-target/release/lrs-vm`, 4,128,928 B, sha256 `7e09d135b5f39b7bc308231fec851916eed4c696dc9a3b954dda0bf2717b5164` |
| Candidate release unit-test helper | `…/perf-loaded-candidate-2026-11-14-target/release/deps/lrs_vm-2e9ad020dd81c7a8`, 6,427,648 B, sha256 `57baf8303c5c37879bf13a223b782f606bbe8676b3cf4d5ded4c4e1a577a18f3` |
| Genuine format (reused, immutable) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, sha256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pdfTeX oracle / format | `…/.TinyTeX/bin/x86_64-linux/pdftex` sha256 `1c5ff711…b600bc40b`; `…/texmf-var/web2c/pdftex/pdflatex.fmt` sha256 `4fb197f6…01260946` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3`), cargo 1.99.1 (`5f94df478`) |
| Machine / build | i5-1135G7, 8 logical CPUs, Ubuntu 25.10, kernel 6.17.0-41; release profile, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`, `--locked --offline`; serial builds: baseline 1 m 16 s, candidate 1 m 13 s, candidate test helper 4 m 59 s |

## A. Ordinary compilation, baseline vs candidate

Method: same retained format, `-interaction=batchmode -no-shell-escape`, frozen
`SOURCE_DATE_EPOCH=946684800`/`FORCE_SOURCE_DATE=1`/`TZ=UTC`/`LC_ALL=C`/
`LANG=C`/`TMPDIR=/var/tmp`; fresh process and fresh directory per sample, pinned
to CPU 3; two discarded warmups; alternating engine order; n=7 for fixed
workloads and n=5 for the two real warm-aux cases.  Zero samples discarded;
load1 0.30–0.86, CPU-3 observed 390–4210 MHz.  Paired ratios are medians of
per-repetition candidate/baseline wall ratios (a **list**, not a set; no dedup
of equal ratios).  Raw JSON contains every wall/CPU/RSS/load/frequency record.

| Workload | n | baseline median ± MAD ms | candidate median ± MAD ms | Δ ms | ratio of medians | paired ratio |
|---|---:|---:|---:|---:|---:|---:|
| startup + format load | 7 | 48.307 ± 0.291 | 54.652 ± 0.286 | **+6.345** | **1.131** | **1.133** |
| macro `\csname` ×10⁶ | 7 | 504.261 ± 1.559 | 528.988 ± 23.299 | +24.726 | 1.049 | 1.049 |
| macro `\ifx` ×10⁶ | 7 | 454.663 ± 0.861 | 458.138 ± 3.209 | +3.475 | 1.008 | 1.005 |
| hello, 1 page | 7 | 70.262 ± 0.120 | 77.376 ± 0.201 | **+7.114** | **1.101** | **1.109** |
| long, 55 pages | 7 | 179.356 ± 1.528 | 186.525 ± 1.302 | **+7.169** | **1.040** | **1.036** |
| xcolor+graphicx+hyperref, 1 page | 7 | 213.185 ± 0.717 | 220.921 ± 0.907 | **+7.737** | **1.036** | **1.041** |
| focused raw utilities, 1 page | 7 | 79.414 ± 0.264 | 100.115 ± 0.101 | **+20.701** | **1.261** | **1.266** |
| arXiv:2611.14493, 10 pages, warm aux | 5 | 1008.164 ± 1.938 | 1022.553 ± 2.653 | +14.389 | 1.014 | 1.014 |
| arXiv:2401.02010, 27 pages, warm aux | 5 | 384.843 ± 2.851 | 391.231 ± 0.860 | +6.388 | 1.017 | 1.014 |

CPU medians follow wall time closely (startup 47.7→54.0 ms; hello 69.3→76.4;
long 178.3→185.5; raw utilities 78.4→99.0; 2611.14493 1006.9→1020.2).
Peak RSS is essentially unchanged (47.1 MB class for fixed/27-page cases,
64.5 MB for 2611.14493).

### Reading the ordinary-mode cost

* The fixed **+6.3–7.7 ms** is consistent with the new per-`load_format` work
  in `dump.rs`: `std::fs::canonicalize` plus `sha256` over the whole format
  (line ~249), executed for every ordinary load even though the private
  checkpoint is never used.  Startup contains that work once; page-producing
  cases amortise it.  It is not a deserialization rewrite.
* The focused raw-utility fixture executes `\pdffilesize`, `\pdfmdfivesum file`,
  `\pdffilemoddate` and `\pdffiledump` 500 times each (2,002 calls including
  the final size/MD5 message), all on one stable 1,152-byte file.  The delta
  is **+20.701 ms**.  Subtracting the measured startup delta leaves
  **≈14.36 ms / ≈7.2 µs per call** for canonicalisation, ownership
  classification, result SHA-256 and the dedup scan.  That subtraction is
  indicative: it assumes the extra per-process cost is additive and does not
  isolate code layout.
* Receipt accounting for that fixture is derived from the fixture and the
  documented ledger rule, not from an exported counter: **4 unique
  observations, 1,998 identical calls suppressed, 1,024-entry bound not
  reached**.  The reviewed 1,100-identical-request control independently
  covers dedup/overflow.  Raw-file bytes were stable before and after the
  timed samples (`raw-data.txt` sha256
  `0451395c75f8e5bf822971d910a08bf9da7faf988bdafdf5c0515926d7714c0d`).
* **Noisy control, reported not hidden.**  `\csname` is materially noisier in
  the candidate: primary 504.261→528.988 ms (paired 1.049, candidate MAD
  23.3 ms).  A single replication of the two macro controls gave
  baseline 502.109→candidate 587.463 ms (paired **1.169**, candidate samples
  in roughly 505/515/590 ms bins) while `\ifx` stayed 1.009–1.010.  The
  `\csname` path performs no format hashing after load and no raw utility, so
  this is not explained by the measured per-load work; code layout/frequency
  drift is possible but unproven.  It is an unexplained measured regression,
  not dismissed as noise and not a universal no-regression claim.  No further
  campaign was run.

### Untimed correctness for A

Fresh directories, outside all timed samples:

* Candidate PDF bytes equal baseline PDF bytes for all six measured article
  cases; real-case candidate PDFs also equal the retained candidate hashes
  (`8efeabda…` for 2611.14493, `f929b9a3…` for 2401.02010).
* Public strict gate `scripts/pdf-verify.py` exit 0 against pinned pdfTeX for
  hello (1 page), long (**55/55 pages**, including 144 dpi rasters), gx
  (1 page), raw utilities (1 page), and the real cases against their locked
  reference PDFs (10/10 and 27/27 pages).
* Text extraction, font inventory after subset-prefix stripping, and decoded
  `ToUnicode`/CMaps are equal for every compared pair.
* Auxiliary suffix **key union** is equal between baseline and candidate
  (`.aux`, `.out`, `.toc`, `.bbl`, `.bcf`, `.idx`, `.ind`, `.lof`, `.lot`,
  `.nav`, `.snm`, `.vrb`, `.blg`, `.ilg` when present); no missing/extra key
  is accepted by the comparison.  Real-case post-pass aux is unchanged from
  the converged pass-3 inputs.
* Raw-utility marker text is equal (`RAWUTIL-CALLS=500SIZE=1152
  MD5=2B7F…70FA`); zero `!` log lines; all exits 0.
* Status probe still equals pdfTeX.  The verification JSON is
  `verification-outputs.json`.

## B. Private loaded-checkpoint restart cost

Method: **one** candidate release unit-test helper built from the same
candidate target; `loaded_checkpoint_process_helper` invoked as separate fresh
processes with roles `run` (uninterrupted full article), `capture` (stop at the
pre-first-shipout `|` marker and write the capsule) and `resume` (fresh process,
load the same format, decode/validate the capsule, restore and continue).  Same
354-byte `article.tex` fixture, same genuine format, same frozen environment
(`SOURCE_DATE_EPOCH=1763000000`), CPU 3, two discarded warmup repetitions,
seven timed repetitions, zero discarded.  The capture process is the only
producer of the capsule and prefix; resume runs in that same **task-owned fresh
sample directory** because the capsule binds the exact output directory, so
the captured log/aux prefix is already durable and there is **no prefix-copy
prep I/O** to add or hide.  The prefix is snapshotted before resume starts.

| Configuration | n | wall median ± MAD ms | CPU median ms | peak RSS median kB |
|---|---:|---:|---:|---:|
| full run (one process) | 7 | 84.571 ± 0.630 | 83.67 | 48,320 |
| capture at marker | 7 | 101.407 ± 0.484 | 100.41 | 52,368 |
| fresh-process resume | 7 | 93.045 ± 0.673 | 91.94 | 51,528 |
| capture + resume | 7 | **194.571 ± 0.816** | — | — |

Per-repetition restart/full ratio: median **2.301** (range 2.240–2.324).
Absolute overhead: **+110.0 ms / +130.1 %**.

Captured size: capsule **8,107,835 B**; durable log prefix **1,977 B**; durable
aux prefix **8 B**.  Final resumed output: 2,762-byte log, 28,647-byte PDF,
66-byte aux.  For every one of the seven samples the resumed log, PDF and aux
are **byte-identical** to the uninterrupted full run, the captured log/aux
prefixes are preserved, capture produced **no PDF**, both runs exited 0 with no
`!` lines, and the PDF is 1 page.  Capsule size is constant; its SHA-256 differs
per sample because the fresh sample directory path is bound in the capsule.

### Honest boundary split

* `capture` includes ordinary format load (which now includes the format
  canonicalisation/SHA), execution to the marker, source/history/aux
  observation, capsule encoding and the 8.1 MB write.
* `resume` includes ordinary format load, reading/decoding the 8.1 MB capsule,
  environment/aux-prefix/raw-receipt validation, state restoration, append-handle
  acquisition and continuation through shipout.
* `full` includes ordinary format load and the same continuation without any
  checkpoint work.
* Using the separate A startup median (54.652 ms, candidate) only as an
  **indicative** fixed-cost reference: full ≈29.9 ms, capture ≈46.8 ms,
  resume ≈38.4 ms, restart pair ≈139.8 ms beyond startup.  The internal
  read/decode/validation/restore split was **not** measured; no instrumentation
  API or public checkpoint CLI was added just to split it.
* The small article produces an **8.1 MB** capsule, so restart is slower than
  running the article once.  This is the opposite of an editing speed-up and
  is reported as such.  No 8 MB-prefix or artificial large-prefix claim is
  made, and no incremental-editing latency is claimed: V6 still supports only
  unchanged-source article/one-aux restart in the crate-private profile.

## Limits

* One machine, one pinned CPU, warm page cache, `powersave`; no cold-cache,
  thermal, interactive-editor or general-LaTeX claim.
* A compares two real source revisions, but their engine delta is exactly the
  loaded checkpoint implementation (8 files, 4,476 insertions / 21 deletions);
  it does not isolate canonicalisation from SHA-256 within the 6.3 ms startup
  delta.
* The raw-utility receipt counts are derived from the fixture and ledger rule,
  not read from an exported counter; the 1,100-identical-request review control
  is the independent dedup evidence.
* The `\csname` control regression is real in these runs but unexplained; no
  blanket no-regression claim follows.
* B measures the candidate only; full and capture+resume share the same binary,
  format and wrapper.  It is an unchanged-source restart boundary, not edit
  reuse, and its identical-output check is per fresh sample (logs embed the
  sample path, so log hashes differ across sample roots).
* No full test suite, 108-case corpus, reference campaign or format build was
  repeated.  The reviewed V6 suite status remains 573 passed / 0 failed /
  45 ignored.

## Reproduction and raw evidence

Committed here: `bench_paired.py`, `bench_restart.py`, `verify_outputs.py`,
`commands.sh`, `rawutil.tex`, `raw-data.txt`, `article.tex`,
`raw-paired-primary.json`, `raw-paired-replica1.json`, `raw-restart.json`,
`verification-outputs.json`, and `MANIFEST.sha256` (self-excluding).

Raw cache outside git: `/home/philip/.cache/latex-rs-perf-loaded-2026-11-14/`
with build logs, full sample CSV/JSON, restart records and verification JSON.
Its self-excluding `raw-sha256.txt` covers every retained file.  The two
optimized targets and the candidate test target were not cleaned; no retained
target, binary, format, capsule or prior evidence was modified.
