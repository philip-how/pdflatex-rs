# Reproduction

For a future reproduction, run commands from an isolated clean checkout at source/test commit
`8efa96c0fa20cfaeec1bfe6fadb53c1b41ad13a3` (or its docs-only descendant) with
`$HOME/.cargo/bin` and `$HOME/.TinyTeX/bin/x86_64-linux` on `PATH`.  The
canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/target` is
reused serially, jobs 1, `CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`; no other
target is created.  Binaries, counter/benchmark/verification run directories
and logs are retained under
`~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/`.  All commands are in
[commands.sh](commands.sh).

Order:

1. Verify the frozen baseline `013df976…`, retained format `a527f09a…` and
   pinned pdfTeX identities.
2. Build the ordinary candidate release from the committed source and freeze
   it; SHA-256 is `04fa1282…`.
3. Build the two temporary instrumented counter binaries from
   [completeinstrumentation/base.patch](completeinstrumentation/base.patch) and
   [candidate.patch](completeinstrumentation/candidate.patch) plus
   [flushcount.rs](completeinstrumentation/flushcount.rs); run the three
   cases untimed and enforce
   [completeinstrumentation/check_counter_gate.py](completeinstrumentation/check_counter_gate.py).
4. Restore the ordinary source and verify the ordinary release SHA-256
   `04fa1282…`.
5. Run the focused unit tests, 14 focused trace diffs and the untimed
   PDF/aux/status verification.
6. Run the fail-closed primary campaign and, only if it qualifies, the one
   replica on long plus the two target real papers.
7. Run one final native `cargo test -j1 -p lrs-vm -p lrs-kpse`; freeze the
   actual lib unit test helper from cargo JSON and check `--list`.
8. Regenerate and verify the self-excluding manifest from a fresh
   `git archive`.

The counter and prototype binaries are diagnostic and must never be timed.
The complete per-sample benchmark run directories remain in the cache; their
raw records, warmups, duplicates and outliers are committed under
[evidence/](evidence/).

## Instrumentation source discipline

The base and candidate patches are complete patches against base `1e3827f5`.
They add `crates/lrs-vm/src/flushcount.rs`, `pub mod flushcount;`, a
`flushcount::dump()` call in `main.rs`, a temporary manual `Clone for
NodeSlot` that arms the clone counter only while `flush_node_list` is on the
stack, and the visit/free/span hooks.  They were applied only to build the
two frozen counter binaries; the ordinary source was restored before the
ordinary release, focused tests and timing.  The instrumentation was never
part of a committed source state.

## Environment

* `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`.
* `BENCH_CPU=3`, `BENCH_REPS=7`, `BENCH_WARMUPS=2` (defaults in the runner).
* Fail closed on timeout, nonzero exit, any TeX `!` log line, missing/wrong
  page PDF, a competing build/engine process, or load1 > 2.  No retry or
  discard.

## Historical run and export clarification

Actual timing ran before the candidate was committed. Both campaign source
hashes are `62e9b67af4e350d75729018956d7f8538179a30a09689d1be43f7943642dced8`.
Independent review reconstructed that hash from `8efa96c0`, reversing only
formatting of one test assertion; the timed production function is identical.
The committed source is the future reproduction base, not the historical HEAD.

Raw JSON is authoritative. The original runner wrote escaped CRLF text in its
CSV export; committed CSV files normalize those separators and contain 144/54
records. Sample values and JSON were not changed. Future exports must decode
those separators or use a CSV writer. The reproduction restoration commands
now explicitly restore candidate source to both index and worktree; restoring
from the index alone would leave the staged counter base installed.
