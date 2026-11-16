# Reproduction — streaming identity line facts

Actual UTC 2026-11-16. The committed tree is the reviewed source plus the
small feature; the timing harness is **not** committed. Reproduce from a clean
`03e60face2a4ceafb6f4de38ef881b2469d7a988` checkout in the same canonical
target.

## Environment

```sh
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp CARGO_INCREMENTAL=0 SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
BUNDLE=docs/trial/line-digest-streaming-2026-11-16
```

Pins: format
`/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`;
`production.patch` SHA-256
`e2db83d28df75407dfce3cdb1f103a798e723b03c4c2d40f762a085f84405bea`;
`measurement.patch` contains the temporary harness, accessor and allocator
probe.

## Build baseline and candidate

From clean `03e60fac`:

```sh
git apply "$BUNDLE/instrumentation/measurement.patch"
cargo test -p lrs-vm --release --lib --no-run -j1 --target-dir "$TARGET" \
    --message-format=json > /tmp/baseline.json
# copy the test executable from the JSON to helpers/lrs_vm-libtest-baseline-final

git checkout -- crates
rm -f crates/lrs-vm/src/session/edit_measure_tests.rs
git apply "$BUNDLE/instrumentation/measurement.patch"
git apply "$BUNDLE/instrumentation/production.patch"
cargo test -p lrs-vm --release --lib --no-run -j1 --target-dir "$TARGET" \
    --message-format=json > /tmp/candidate.json
# copy the test executable to helpers/lrs_vm-libtest-candidate-final
```

The two source states differ only by `production.patch`. Delete the temporary
files and restore the tree after building; the committed feature does not
include them.

## Campaign

```sh
BASE_BIN=.../lrs_vm-libtest-baseline-final \
CAND_BIN=.../lrs_vm-libtest-candidate-final \
OUT=/var/tmp/lrs-line-digest-2026-11-16/final-primary TAG=primary \
    bash "$BUNDLE/scripts/run_campaign.sh"
python3 "$BUNDLE/scripts/analyze.py" OUT/samples.tsv primary

# one bounded replica, same shape including warmups
BASE_BIN=... CAND_BIN=... OUT=.../final-replica TAG=replica \
    bash "$BUNDLE/scripts/run_campaign.sh"
python3 "$BUNDLE/scripts/analyze.py" OUT/samples.tsv replica
```

`run_campaign.sh` runs rows `hyperref page25 plain` for samples `0 1 2 3 4 5 6
7 8`, clears its TSVs, and counterbalances order (even samples baseline first,
odd candidate first). Samples 0–1 are warmups; 2–8 are the seven measured
pairs. Each invocation is one complete `admit + instantiate + continue +
commit` sample in a fresh process, CPU 3, with full in-memory artifact,
terminal, durable and uncommitted-inventory checks.

## Allocation probe

```sh
git apply "$BUNDLE/instrumentation/measurement.patch"
git apply "$BUNDLE/instrumentation/production.patch"
RUSTFLAGS="--cfg lrs_alloc_probe -A unexpected_cfgs" LRS_MEASURE_OUT=... \
cargo test -p lrs-vm --lib -j1 --target-dir "$TARGET" probe_allocations \
    -- --nocapture --test-threads=1
```

Never timed. Restore the tree afterwards.

## Final feature checks

```sh
LRS_SNAPSHOT_PROOF=1 cargo test -j1 -p lrs-vm -p lrs-kpse --target-dir "$TARGET"
```

Expected reviewed accounting plus the feature: 705 passed, 0 failed, 66
ignored; the six focused tests are listed in `helpers/test-list-final.txt`
alongside the other 405 names.

## Evidence

- `evidence/primary/`, `evidence/replica/`: raw `samples.tsv`, `analysis.txt`,
  metadata.
- `evidence/probe/allocations.tsv`: allocation counts.
- `evidence/logs/full-suite.log`: final native suite.
- `evidence/helpers/pins-final.txt`: final binary paths/sizes/hashes.
- `evidence/prebuild/`: superseded pre-final campaign, retained unchanged.
- `source-tail.txt`: exact helper and call-site source with span hashes.
- `MANIFEST.sha256`: self-excluding; verify from a fresh archive with
  `sha256sum -c MANIFEST.sha256`.
