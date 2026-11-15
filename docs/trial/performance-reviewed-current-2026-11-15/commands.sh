#!/usr/bin/env bash
# Reproduction commands for the 2026-11-15 reviewed-current research bundle.
# All builds/diagnostics are outside the timed campaign; never time a
# profile/counter binary.  Run from the repository root.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
CACHE="$HOME/.cache/latex-rs-perf-reviewed-current-2026-11-15"
BASE=55508c3721a03b61897aa26978fa94e77207d60e
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
FMT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
HERE=docs/trial/performance-reviewed-current-2026-11-15

export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
export TMPDIR=/var/tmp

# 1. Frozen input pins.
sha256sum \
  "$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate" \
  "$FMT" \
  "$HOME/.TinyTeX/bin/x86_64-linux/pdftex" \
  "$HOME/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"
# expected: 31ba0903..., a527f09a..., 1c5ff711..., 4fb197f6...

# 2. Primary matched campaign (written before timing; fail-closed guards).
BENCH_RUN_ID=current-2026-11-15T0730Z \
  python3 -u "$HERE/helpers/bench_reviewed_current.py" \
  2>&1 | tee "$CACHE/logs/bench.out"

# 3. Untimed correctness verification.
python3 -u "$HERE/helpers/verify_reviewed_current.py" \
  2>&1 | tee "$CACHE/logs/verify.out"

# 4. Profile build (separate, never timed).  Preserve the ordinary binary
#    first; the target is inactive and reused serially.
cp -p "$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate" \
  "$CACHE/bin/lrs-vm-reviewed-current"
CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_DEBUG=1 \
  CARGO_PROFILE_RELEASE_STRIP=false RUSTFLAGS='-C force-frame-pointers=yes' \
  cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1 \
  2>&1 | tee "$CACHE/logs/build-profile.log"
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-profile"

gcc -O2 -fPIC -shared -o "$CACHE/bin/lrsprof.so" \
  docs/trial/profiling-2026-11-11/tools/lrsprof.c -ldl
python3 -u "$HERE/helpers/profile_reviewed_current.py" \
  2>&1 | tee "$CACHE/logs/profile.out"
for c in startup long macro-csname macro-ifx arxiv-2611.14493 arxiv-2401.02010; do
  python3 "$HERE/helpers/symbolize_batch.py" "$CACHE/bin/lrs-vm-profile" \
    "$CACHE"/profile/runs/"$c"/r*/stacks.txt \
    > "$CACHE/profile/$c-symbolized.txt"
done

# 5. Phase diagnostic (temporary; fully restore afterward).
git apply "$HERE/diagnosticpatch/phase-timing.patch"
git diff --check
CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_DEBUG=1 \
  CARGO_PROFILE_RELEASE_STRIP=false RUSTFLAGS='-C force-frame-pointers=yes' \
  cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-phase-diagnostic"
D="$CACHE/diagnostic/startup"
rm -rf "$D" && mkdir -p "$D"
cp docs/trial/benchmark-2026-11-11/fixtures/startup.tex "$D/"
: > "$CACHE/diagnostic/phase-startup.out"
for i in $(seq 1 30); do
  (cd "$D" && "$CACHE/bin/lrs-vm-phase-diagnostic" \
    -interaction=batchmode -no-shell-escape -fmt="$FMT" \
    -jobname=startup -progname=pdflatex startup.tex) \
    >> "$CACHE/diagnostic/phase-startup.out" 2>&1
done
git checkout -- crates/lrs-vm/src/host.rs crates/lrs-vm/src/lib.rs crates/lrs-vm/src/dump.rs

# 6. get_next counters (temporary; fully restore afterward).
git apply "$HERE/diagnosticpatch/getnext-counting.patch"
CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_DEBUG=1 \
  CARGO_PROFILE_RELEASE_STRIP=false RUSTFLAGS='-C force-frame-pointers=yes' \
  cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-getnext-counter"
git checkout -- crates/lrs-vm/src/input.rs crates/lrs-vm/src/main.rs
python3 -u "$HERE/helpers/run_getnext_counters.py" \
  2>&1 | tee "$CACHE/logs/getnext-counters.out"

# 7. TokenList counters (temporary; fully restore afterward).
git apply "$HERE/diagnosticpatch/token-list-counting.patch"
CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_DEBUG=1 \
  CARGO_PROFILE_RELEASE_STRIP=false RUSTFLAGS='-C force-frame-pointers=yes' \
  cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-tokenlist-counter"
git checkout -- crates/lrs-vm/src/ids.rs crates/lrs-vm/src/main.rs
python3 -u "$HERE/helpers/run_token_list_counters.py" \
  2>&1 | tee "$CACHE/logs/token-list-counters.out"

# 8. Cheap cumulative illustration against the retained original baseline.
python3 -u "$HERE/helpers/compare_original_baseline.py" \
  2>&1 | tee "$CACHE/logs/baseline-illustration.out"

# 9. Restore/final checks.
git status --porcelain -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git diff --check
for p in "$HERE"/diagnosticpatch/*.patch; do
  git apply --check "$p"
done

# 10. Self-excluded manifest from the committed docs tree (run after commit).
# (cd "$HERE" && find . -type f ! -name MANIFEST.sha256 -print0 |
#   sort -z | xargs -0 sha256sum > MANIFEST.sha256)
