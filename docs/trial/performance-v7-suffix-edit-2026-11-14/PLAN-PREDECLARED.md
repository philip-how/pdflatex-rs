# Predeclared measurement plan — V7 loaded-LaTeX suffix-edit reuse

Written before any timed outcome.  Actual UTC start of this plan: see the
measurement report; the file is committed before the first timed sample.

## Fixed workloads (not changed after outcomes)

Three fixtures, same genuine `article` shape, differing only in the count of a
synthetic valid macro loop that executes to completion **before** the V7
capture boundary:

| fixture | loop iterations | purpose |
| --- | ---: | --- |
| `tiny` | 0 | unchanged-prefix control; loop machinery present, zero body work |
| `prefix-100k` | 100,000 | moderately expensive executed prefix |
| `prefix-1m` | 1,000,000 | expensive executed prefix |

`\prefixcount` is a real `\newcount` register; the loop is
`\loop\ifnum\prefixcount<N \advance\prefixcount by 1 \repeat`.  The count is
printed after the boundary, so its saved value proves the loop executed before
capture and was not replayed.  The loop is synthetic preprocessing work in a
genuine article; it is **not** evidence about general package/editor
performance.

Feasibility allowance (predeclared): before timing, one untimed run per fixture
is allowed.  If the 1,000,000-iteration fixture cannot complete a full run in
<= 10 s wall, or capture is refused for that fixture, the expensive fixture
falls back to 300,000 iterations (and the plan/report says so); otherwise the
counts above stand.  No timing outcome may change a count.

## Roles (one release libtest executable, same binary and wrapper)

`target/release/deps/lrs_vm-*`, test
`checkpoint::tests::loaded_checkpoint_process_helper`, roles:

- `run` — ordinary `Vm::new` (untracked), clean full compile of the EDITED
  source from an empty output directory and no aux/PDF seed.
- `capture-edit-loaded` — tracked V7 constructor, original source, stops at the
  `|` marker and writes the capsule; no PDF, no finalisation.
- `resume-edit-loaded` — fresh tracked V7 process, ordinary format load,
  capsule decode/validate/restore, then final suffix execution and output.

All roles are complete fresh OS processes.  Full vs resume differ in the
actual mode a real user would use (ordinary untracked compile vs the tracked
V7 profile); this is disclosed, not presented as a pure checkpoint delta.

## Timed design

- Per fixture: 2 discarded warmups, then 7 timed pairs.  A pair is
  `full edited compile` + (`capture` then `resume`).  Order alternates:
  even repetitions full-first, odd repetitions capture-first.
- Capture is timed as its own fresh process; resume is timed as its own fresh
  process.  The pair total is the sum of the paired capture and resume walls.
- Preparation (writing the original source, the on-disk suffix edit, directory
  creation, removing a full-run PDF/aux between samples) happens outside the
  timed process.  Each resume starts in the capture directory with the freshly
  captured log/aux prefixes present and no PDF/new outputs.
- CPU 3 affinity, warm cache, frozen `SOURCE_DATE_EPOCH=1763000000`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`,
  `LRS_MAX_PRINT_LINE`/`LRS_LOG_OPENOUT` removed.  No build, cargo, rustc,
  pdfTeX or other engine may run during samples.
- Samples are retained as a LIST (no set/dedup, no sorting away duplicates).
  Report median/MAD, ratio-of-medians, and the median of per-pair ratios
  separately.
- Zero samples may be dropped for being slow.  A sample is excluded only for a
  predeclared hard reason: child exit != expected, timeout, or observed
  competing engine/build (`cargo`/`rustc`/`cc1`/`ld`/`lrs-vm`/`pdftex`) or
  load1 > 2.0 around the sample.  Every excluded raw record stays in JSON.

## Untimed acceptance for every workload and every timed sample

Accepted before timing (fresh directory, outside all timers):

1. ordinary uninterrupted ORIGINAL run;
2. V7 capture of ORIGINAL (no PDF);
3. actual on-disk suffix edit: inserted line, changed text, changed label and
   reference; the whole raw prefix through the marker line, including the loop
   and buffered marker line, is byte-unchanged; no original-source backup file
   remains or is passed to resume;
4. ordinary clean full compile of EDITED (empty initial aux, no PDF seed);
5. fresh V7 resume using only capsule + edited source.

Acceptance: resumed log/PDF/`article.aux` bytes equal the clean edited full
run; original outputs differ; captured log/aux are prefixes of the final files;
`PREFIX-MARKER-ONCE` once, `REPLAYED-EVERYJOB` zero times, startup banner once;
`AFTER-CHECKPOINT-EDITED: SAVED-MACRO/42/1` present; `PREFIX-COUNT=N` present;
no `!` log lines; one emitted page; exits 0.

Every timed sample is compared byte-for-byte to the accepted per-fixture
artifacts (log/PDF/aux hashes), not only the last sample.  Capture output has
no PDF; resume has no `!` lines; prefix preservation is checked for each pair.

## Derived quantities (explicitly labelled)

- `C` = capture median, `R` = resume median, `F` = full edited median.
- One-edit startup scenario: `C + R` versus `F` (median of paired sums vs
  median of fulls, and median of per-pair `(C+R)/F`).
- One-capture / k-edit amortisation (DERIVED arithmetic, not separately
  measured for k > 1): `T(k) = C + k*R`; `T(k)/F = ...`; break-even
  `k* = C / (F - R)` only if `R < F`.  Assumes every edit is a valid
  unchanged-prefix suffix edit whose resume cost is the measured `R`, the
  capsule is reused unchanged, and capture is paid once.  This is not a claim
  about general incremental editing or editor latency.

## Feasibility outcome (untimed, before timed samples)

One untimed `run` per fixture: `tiny` 0.09 s, `prefix-100k` 0.12 s,
`prefix-1m` 0.47 s wall.  An untimed `prefix-1m` V7 capture reached the marker,
exited 0 and wrote an 8,109,699-byte capsule.  Both are inside the predeclared
limit, so the 0/100,000/1,000,000 counts stand unchanged.
