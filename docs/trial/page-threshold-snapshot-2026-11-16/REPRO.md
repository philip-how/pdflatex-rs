# Reproduction

Actual UTC 2026-11-16. Use the canonical target and do not create another
target or rebuild the retained format. The feature branch source is
`cfcd31a0`; the docs contract is `de49a3c8`.

Environment:

```
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0 TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
```

Focused proof (the retained debug helper is already pinned; rebuild only if
needed):

```
cargo test -p lrs-vm --lib --no-run -j1 --target-dir "$TARGET" --message-format=json
LRS_SNAPSHOT_PROOF=1 \
LRS_PAGE_THRESHOLD_OUT=/var/tmp/lrs-page-threshold-2026-11-16/evidence \
LRS_SNAPSHOT_OUT=/var/tmp/lrs-page-threshold-2026-11-16/evidence \
  "$TARGET"/debug/deps/lrs_vm-* page_target_ -- --nocapture --test-threads=1
```

The final pinned helper path and hashes are in `helpers/pins.json`; run it
directly for the exact focused binary:

```
/var/tmp/lrs-page-threshold-snapshot-2026-11-16/helpers/lrs_vm-libtest-page-threshold-final \
  page_target_ -- --nocapture --test-threads=1
```

Full native suite (once on final source):

```
LRS_SNAPSHOT_PROOF=1 cargo test -j1 -p lrs-vm -p lrs-kpse --target-dir "$TARGET"
```

Expected: 693 passed / 0 failed / 66 ignored over 25 result sections
(687 baseline + six new tests). The old snapshot proofs run under
`LRS_SNAPSHOT_PROOF=1`.

Evidence verification:

```
cd docs/trial/page-threshold-snapshot-2026-11-16
python3 verify_evidence.py .
```

It checks the self-excluding manifest, paired expected/branch and
owner/expected-original exactness rows, all artifact rows, the three refusal
categories, the focused/full log counts, and the pinned helper/test lists when
those absolute paths are present. No 108 corpus/reference/format build or
timing campaign is part of this reproduction.
