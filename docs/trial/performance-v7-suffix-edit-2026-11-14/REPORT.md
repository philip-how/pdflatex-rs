# V7 loaded-LaTeX suffix-edit reuse: measured cost, not optimisation

Measurement-only report for the reviewed and merged V7 private profile.  No
production source, profile, format, schema, gate or manager-note change; no
optimisation, PR, merge, new worktree, subagent or review.  This report does
**not** self-approve a speed-up and is not a general editor, package or
incremental-editing claim.

- First actual UTC: **2026-11-14T13:28:56Z** (Saturday; paid window allowed).
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read first.
  The manager's 13:27:51Z verification of enabled/bound one-time pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next/hard stop
  `2026-11-16T00:55:00Z`) was accepted.  No polling; work finished before the
  stop.
- Checkout `e23b4dc` contains the reviewed merge `1800559` of exact
  `baf68f3`; tested source is `040b4a75`.  `git diff baf68f3..HEAD -- crates
  scripts bench Cargo.toml Cargo.lock vendor .cargo` is empty.
- Fixed workloads and counts were predeclared in
  [PLAN-PREDECLARED.md](PLAN-PREDECLARED.md) before timed samples.

## Result in one paragraph

On the supported private one-article/one-aux/pre-first-shipout V7 profile,
skipping a genuinely executed unchanged macro prefix **does** outweigh fresh
process format load + capsule decode/validate/restore once the prefix is large
enough.  With zero synthetic loop work, resume was **1.200×** the clean edited
full compile (median paired 1.198; pair capture+resume **2.527×**), so the tiny
case is **still slower**.  At 100,000 executed loop iterations, fresh resume
was **0.798×** the full compile (it saved 23.8 ms) but one capture still made
the one-edit pair **2.061×** slower; the derived break-even is **6.26 edits**.
At 1,000,000 iterations, resume was **0.194×** the full compile (390.5 ms
saved), the one-edit pair was **1.254×** slower, and the derived break-even is
**1.32 edits** — i.e. the second unchanged-prefix edit pays back the capture.
Capture itself costs about one full run at these prefix sizes (1.327× / 1.262×
/ 1.061× of the corresponding full compile).  All 21 timed resumes were
byte-identical to their clean edited full run and to the accepted artifact;
all emits were one page with zero `!` lines and exit 0.

## Identities

| Item | Value |
|---|---|
| Trial source | `e23b4dc34a2035ab1582f3ee8b10f9952da76734`, tree clean |
| Tested V7 source | `040b4a75d0c36519fc4e1eca477d699ec588f863` |
| Reviewed V7 candidate | `baf68f3087d33ab2f95c4026d6f9382837c7c021`; merge `1800559` |
| Release libtest binary | `/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8`, 6,608,648 B, sha256 `99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395` |
| Genuine format (reused, immutable) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, sha256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Toolchain | rustc/cargo 1.99.1; release, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`, `--locked --offline`; build 1 m 43 s |
| Machine | i5-1135G7, 8 logical CPUs, Ubuntu 25.10, kernel 6.17.0-41, CPU 3 affinity, warm cache |

Fixtures (rendered by [make_fixtures.py](make_fixtures.py)):

| Fixture | Loop iterations | Original sha256 | Edited sha256 |
|---|---:|---|---|
| `tiny` | 0 | `c2ee15b7ec601da5546af5b22bf65c31f21ba5aba3723accd8c1e02cc82dbfba` | `093a334a16ae083feff5e1f4481a75451cfcb674678a51f52b89b2b3a89c0496` |
| `prefix-100k` | 100,000 | `5aa4a71c15889733b9715f9914c072eec4ec87733bb325f7529b27c4d30c63b7` | `12b5944453a28086b727afb3092fc2a50625a9284fad293219cc3c9a9b619fd4` |
| `prefix-1m` | 1,000,000 | `425dfc8f03155030f4ad2631002419f93f293ba741b6138b3363506926c77f26` | `81460d212b6c19b475a98f52e75dacaa0f7c8152b9089e96bd6eba3dd3927d23` |

## Method

Three genuine `article` fixtures share one shape; the only difference is the
count of a real `\newcount` loop (`\loop\ifnum\prefixcount<N \advance ...`).
The loop completes **before** the `|` capture marker; `\prefixcount` is printed
after the marker.  The suffix edit inserts a line, changes the typed text,
changes the label/reference, and shifts the overfull-box warning from
`15--19` to `16--20`.  The whole raw prefix through the buffered marker line is
byte-identical between original and edited source (422 / 427 / 428 B).

One release libtest executable and one process wrapper run all roles:

- `run`: ordinary untracked `Vm::new`, clean full compile of the **edited**
  source from an empty output directory and no aux/PDF seed.
- `capture-edit-loaded`: tracked V7 constructor, original source, stops at the
  marker, writes the capsule; no PDF and no finalisation.
- `resume-edit-loaded`: fresh tracked V7 process, ordinary format load,
  capsule decode/validate/restore, then appended suffix execution and output.

Thus full vs resume is the actual mode a user would run (ordinary untracked
compile vs the tracked V7 profile); the comparison is not a pure checkpoint
delta and the resume side carries tracking-mode work.  Every timed value
includes the complete fresh OS process, format load, decode/validate/restore
and output as applicable; there is no phase attribution or instrumentation.

Per fixture: two discarded warmups, then seven timed pairs.  A pair is a full
edited compile plus a capture and a fresh resume.  Order alternates
(even repetitions full-first, odd capture-first).  Preparation — writing the
original/edited source to one fixed path, directory creation, removing a
full-run PDF/aux between samples — is outside every timed process.  Each
resume starts in a fresh capture directory with its freshly captured log/aux
prefixes present, no PDF/new output, and only the edited source on disk; there
is no original-source backup file.  Capture is timed as its own process.

Frozen environment: `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`,
`TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`, `LRS_MAX_PRINT_LINE` and
`LRS_LOG_OPENOUT` removed.  No build, cargo, rustc, pdfTeX or other engine ran
during samples.  Raw samples are retained as a list (no set/dedup).  Zero
samples were dropped for being slow; no sample was discarded for any reason.

## Results (n=7 timed pairs per fixture, zero discarded)

Medians ± MAD in ms; pair = capture + resume.  `ratio of medians` divides the
medians; `paired` is the median of the per-repetition ratio list (range shown).

| Fixture | Full F | Capture C | Resume R | Pair C+R | pair/F (ratio of medians) | pair/F median paired | R/F (ratio of medians) | R/F median paired | capture/F |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `tiny` | 78.372 ± 0.435 | 103.999 ± 0.840 | 94.042 ± 0.744 | 198.042 ± 2.482 | **2.527** | 2.529 (2.350–2.675) | **1.200** | 1.198 | 1.327 |
| `prefix-100k` | 118.004 ± 0.640 | 148.945 ± 1.307 | 94.206 ± 0.478 | 243.188 ± 1.731 | **2.061** | 2.051 (1.988–2.087) | **0.798** | 0.794 | 1.262 |
| `prefix-1m` | 484.296 ± 4.027 | 513.758 ± 3.834 | 93.803 ± 0.250 | 607.510 ± 3.108 | **1.254** | 1.252 (1.239–1.267) | **0.194** | 0.195 | 1.061 |

Absolute pair overhead versus the same-run full compile: `tiny` +119.670 ms
(+152.7 %), `prefix-100k` +125.184 ms (+106.1 %), `prefix-1m` +123.215 ms
(+25.4 %).  Resume alone saves −15.671 ms (i.e. loses), 23.797 ms and
390.493 ms respectively.

### Raw timed samples (wall ms)

| Fixture | Rep | Order | Full | Capture | Resume | Pair | Pair/Full | Resume/Full |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| tiny | 0 | full-first | 83.166 | 103.159 | 92.246 | 195.405 | 2.3496 | 1.1092 |
| tiny | 1 | capture-first | 78.223 | 106.934 | 95.413 | 202.346 | 2.5868 | 1.2198 |
| tiny | 2 | full-first | 79.508 | 102.262 | 93.298 | 195.560 | 2.4596 | 1.1734 |
| tiny | 3 | capture-first | 79.630 | 104.393 | 94.553 | 198.945 | 2.4984 | 1.1874 |
| tiny | 4 | full-first | 78.319 | 103.999 | 94.042 | 198.042 | 2.5287 | 1.2008 |
| tiny | 5 | capture-first | 77.937 | 103.926 | 93.353 | 197.279 | 2.5313 | 1.1978 |
| tiny | 6 | full-first | 78.372 | 110.891 | 98.768 | 209.659 | 2.6752 | 1.2603 |
| prefix-100k | 0 | full-first | 117.652 | 147.120 | 93.729 | 240.849 | 2.0471 | 0.7967 |
| prefix-100k | 1 | capture-first | 118.004 | 147.041 | 98.928 | 245.969 | 2.0844 | 0.8384 |
| prefix-100k | 2 | full-first | 117.523 | 149.045 | 93.343 | 242.388 | 2.0625 | 0.7943 |
| prefix-100k | 3 | capture-first | 118.934 | 148.945 | 94.242 | 243.188 | 2.0447 | 0.7924 |
| prefix-100k | 4 | full-first | 117.363 | 150.253 | 94.666 | 244.919 | 2.0868 | 0.8066 |
| prefix-100k | 5 | capture-first | 118.814 | 149.430 | 94.206 | 243.636 | 2.0506 | 0.7929 |
| prefix-100k | 6 | full-first | 119.125 | 143.622 | 93.171 | 236.793 | 1.9878 | 0.7821 |
| prefix-1m | 0 | full-first | 495.966 | 517.652 | 98.638 | 616.291 | 1.2426 | 0.1989 |
| prefix-1m | 1 | capture-first | 484.480 | 507.459 | 94.688 | 602.146 | 1.2429 | 0.1954 |
| prefix-1m | 2 | full-first | 480.038 | 507.579 | 93.553 | 601.132 | 1.2523 | 0.1949 |
| prefix-1m | 3 | capture-first | 484.296 | 515.578 | 93.759 | 609.337 | 1.2582 | 0.1936 |
| prefix-1m | 4 | full-first | 479.395 | 513.758 | 93.752 | 607.510 | 1.2672 | 0.1956 |
| prefix-1m | 5 | capture-first | 487.970 | 509.924 | 94.479 | 604.403 | 1.2386 | 0.1936 |
| prefix-1m | 6 | full-first | 480.269 | 513.951 | 93.803 | 607.754 | 1.2654 | 0.1953 |

All 21 full/capture/resume exits were 0, all resumes printed
`RESUME-LOADED-EDIT-OK`, all capture processes printed
`checkpoint-test: captured`, every capture produced no PDF, all final outputs
were one page with zero `!` log lines, and every prefix was preserved.  Load1
was 0.18–0.36; CPU-3 frequency observations ranged 400–4211 MHz (low-frequency
samples are retained, not discarded); no competing `cargo`/`rustc`/`cc1`/`ld`/
`lrs_vm`/`pdftex` process was observed.  Six warmups were also retained.

## Untimed acceptance (every fixture)

Before timing, a fresh-directory original full run, V7 capture, on-disk suffix
edit, clean edited full build and fresh resume were performed for each fixture.
The resumed and clean edited log/PDF/`article.aux` bytes are equal; all three
differ from the original outputs.  Captured log/aux are exact prefixes of the
final files.  `PREFIX-MARKER-ONCE` appears once, `REPLAYED-EVERYJOB` zero
times, the startup banner once; `PREFIX-COUNT=N`,
`AFTER-CHECKPOINT-EDITED: SAVED-MACRO/42/1` and the shifted warning
`15--19 → 16--20` are present.  Original and edited source prefixes are
identical; only the unread suffix changes.

| Fixture | Source prefix | Capsule | Captured log/aux prefix | Original log/pdf/aux (sha256 prefix) | Edited/resumed log/pdf/aux |
|---|---:|---:|---|---|---|
| tiny | 422 B, `edde8d23…` | 8,108,431 B | 1,979 B / 8 B | `8c9d54ac…` / `5f46ea19…` / `b330e811…` | `55f38fa9…` / `56a71250…` / `b21572c0…` |
| prefix-100k | 427 B, `bbaf7969…` | 8,108,472 B | 1,979 B / 8 B | `69b1e31d…` / `5f46ea19…` / `b330e811…` | `2937e67c…` / `56a71250…` / `b21572c0…` |
| prefix-1m | 428 B, `52691e11…` | 8,108,465 B | 1,979 B / 8 B | `70f261e3…` / `5f46ea19…` / `b330e811…` | `78e3168e…` / `56a71250…` / `b21572c0…` |

The 1,979-byte captured log prefix is identical for all three fixtures
(`ad1f09d3…`): it ends before the post-boundary count output, so it contains
no `PREFIX-COUNT` line.  Timed-sample capsule sizes are constant per fixture
(8,108,451 / 8,108,492 / 8,108,485 B) because the retained per-sample output
path has a fixed length; their hashes differ by sample directory.

## Capture, startup scenario and amortisation

- **One-edit startup scenario** is capture + resume.  It is slower than the
  clean edit at every measured prefix (2.527×, 2.061×, 1.254×) because capture
  re-executes the whole prefix and serialises an ~8.1 MB capsule.
- **One-capture / repeated-edit amortisation is DERIVED arithmetic**, not
  separately measured for k > 1.  `C`, `R`, `F` are the medians above;
  `T(k) = C + k·R`; the capsule is reused unchanged; each edit is a valid
  unchanged-prefix suffix edit whose fresh resume costs the measured `R`.
  Break-even `k* = C / (F − R)` exists only when `R < F`.
  The table compares total checkpoint cost with **k full rebuilds**,
  `T(k)/(k·F)`; it does not divide every column by a single rebuild.

| Fixture | T(1)/F | T(2)/(2F) | T(3)/(3F) | T(10)/(10F) | T(100)/(100F) | derived k* |
|---|---:|---:|---:|---:|---:|---:|
| tiny | 2.527 | 1.864 | 1.642 | 1.333 | 1.213 | none (R > F) |
| prefix-100k | 2.061 | 1.429 | 1.219 | **0.925** | **0.811** | **6.26 edits** |
| prefix-1m | 1.254 | **0.724** | **0.547** | **0.300** | **0.204** | **1.32 edits** |

This amortisation is an arithmetic scenario, not a general incremental-edit
latency or editor claim, and the capped `T(100)` row is not a measured
100-edit workload.

## Interpretation and limits

- The answer to the bounded question is **yes for a sufficiently expensive
  executed prefix**: at 1M loop iterations, a fresh unchanged-prefix resume
  costs 0.194× the clean full compile, and capture pays back on the second
  edit.  At 100k it pays back around the seventh edit.  The tiny case is
  **still slower**, both as a one-edit pair and per resume.
- Capture cost is not amortised by the first edit; a one-shot edit is always
  slower in this profile.  The capsule is ~8.1 MB for this article, so the
  result is about this profile and these synthetic prefix sizes.
- The prefix loops are synthetic preprocessing work in a genuine article.
  They are **not** evidence of general package, editor, real-document or
  corpus performance.
- Full is ordinary untracked native while resume/capture are tracked V7
  processes.  The measured resume therefore includes tracking-mode format
  identity and receipt work that a tracked full run would also pay; no attempt
  was made to calibrate it away, and no phase attribution is claimed.
- One machine, one pinned CPU, warm cache, `powersave`; no cold-cache,
  thermal, multi-document, after-shipout, group/input/conditional, image or
  font-runtime claim.  Only the pre-first-shipout article/one-aux V7 profile
  was measured.
- No production/source/profile change and no full suite/108/reference/format
  build.  Focused controls only: the ignored V7 positive, all 25 ignored
  `loaded_` V6/V7 tests (25 passed / 0 failed), and the 17 non-ignored
  checkpoint controls (17 passed / 0 failed / 26 ignored).  Stdout and stderr
  are both retained.
- No self-GO, no general speed claim, no incremental-editing support claim.

## Evidence and reproduction

Committed here:

- `PLAN-PREDECLARED.md`, `make_fixtures.py`, the six `article-*.tex` fixtures.
- `bench_v7_suffix.py` (the measurement driver), `verify_evidence.py`,
  `commands.sh`, `REPORT.md`.
- `raw-acceptance.json`, `raw-timed.json` (every sample, exits, wall/CPU/RSS,
  load/frequency snapshots, discard fields, hashes, ratio lists).
- `accept/{tiny,prefix-100k,prefix-1m}/` original/edited/resumed logs and aux,
  plus captured prefix log/aux.
- `tests/` focused stdout and stderr logs.
- `MANIFEST.sha256` (self-excluding) and `archive-verification.txt`.

External raw cache (not in git):
`/home/philip/.cache/latex-rs-v7-suffix-2026-11-14/` contains every fresh
sample directory, retained capsules (one per capture), prefix copies, focused
test evidence and its self-excluding `raw-sha256.txt` (845 entries, sha256
`697ed6ae8de3c42be277aede825b34f733de85298ff4decdaa7bc196ccaf7ff7`,
992 MB total).  The retained format and all prior binaries/formats/evidence
were not modified or rebuilt.
