# Reproduction

All commands are in [commands.sh](commands.sh); run from the feature worktree
at source/test commit `7ecb5bf6` (or its docs-only descendant) with
`$HOME/.cargo/bin` and `$HOME/.TinyTeX/bin/x86_64-linux` on `PATH`.  The
canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/target` is reused
serially, jobs 1, `CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`; no other target is
created.  Binaries, warmup/run directories and logs are retained under
`~/.cache/latex-rs-perf-assignment-scan-2026-11-15/`.

Order:

1. Verify the frozen baseline, format and source pins.
2. Build the ordinary candidate release and freeze it.
3. Build the two separate diagnostic binaries from
   `evidence/instrumentation/{base,candidate}.patch` + `scancount.rs`; run the
   two real papers untimed and check `check_counter_gate.py`.
4. Restore the ordinary source, rebuild and verify the release SHA-256
   `013df976…`.
5. Run the focused trace diff, the fail-closed primary campaign, the one
   target-family replication, the untimed verification script and the final
   native suite.
6. Regenerate and verify the self-excluding manifest from a fresh
   `git archive`.

The counter binaries are diagnostic and must never be timed.  Existing raw
benchmark records (all warmups, duplicates, outliers and failing guards) are
under `evidence/bench/`; the complete per-sample run directories remain in the
cache.
