# Reproduction

Actual UTC 2026-11-16. Base
`d3a87ba7773a9bf505dfff8e96e11df591a96c64`; final source
`35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`; contract commit `00a33a9f`.

Use the existing canonical target; do not create a new target or rebuild the
retained format. The format is read-only in this feature.

```
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0 TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
```

## Focused final proofs

The frozen final libtest is already pinned. Running it directly is sufficient:

```
ROOT=/var/tmp/lrs-progressive-pause-2026-11-16
BIN=$ROOT/helpers/lrs_vm-libtest-progressive-final
mkdir -p "$ROOT/repro-evidence"
LRS_SNAPSHOT_PROOF=1 \
LRS_PROGRESSIVE_OUT="$ROOT/repro-evidence" \
LRS_SNAPSHOT_OUT="$ROOT/repro-evidence" \
  "$BIN" --test-threads=1 --nocapture session::progressive_pause_tests::
```

Expected: six tests pass. The 02010 sequence takes one owner through
page 1 → 10 → 20 → 25 → 27 with two retained snapshots and three branch
publications; hyperref pauses at page 1 and 2; plain pending tokens are observed
as internal `let` control sequences, so no direct marker-token identity is
claimed.

Old snapshot/page-threshold neighbors:

```
LRS_SNAPSHOT_PROOF=1 LRS_SNAPSHOT_OUT="$ROOT/repro-old" \
  "$BIN" --test-threads=1 session::snapshot_tests:: session::page_threshold_tests::
```

Expected: 13 passed / 0 failed / 0 ignored.

## Full native suite

Once on final source:

```
LRS_SNAPSHOT_PROOF=1 \
  cargo test -j1 -p lrs-vm -p lrs-kpse --target-dir "$TARGET"
```

Expected: **699 passed / 0 failed / 66 ignored over 25 result sections**
(693 prior + six new functions), including `trace_logs` and
`format_reload_equivalence`. Do not run a new timing, corpus, reference or
format campaign.

## Evidence verification

```
cd docs/trial/progressive-pause-2026-11-16
python3 verify_evidence.py .
```

It checks the self-excluding manifest, exactness/artifact/terminal row counts,
paired expected/branch and owner/expected-original digests, refusal categories,
log totals, frozen helper/list pins, and the new test names. Absolute helper
paths are optional when the packet is read outside this machine.

The final helper path, size, SHA-256, test-list counts and log hashes are in
`helpers/pins.json`. The pre-review helper and list are preserved beside it
under `/var/tmp/lrs-progressive-pause-2026-11-16/helpers/`.
