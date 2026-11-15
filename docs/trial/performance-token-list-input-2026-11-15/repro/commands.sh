#!/usr/bin/env bash
# Reproduction for the 2026-11-15 token-list get_next experiment.
# Run from the repository root.  The production tree in this bundle is the
# clean base; the candidate and counter patches are evidence-only and are
# applied temporarily.  Do not time the counter binary.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export CARGO_INCREMENTAL=0 TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1
export TZ=UTC LC_ALL=C LANG=C

BASE=68d690d71e9c661e2149c60ff9bf5328839aea9e
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
CACHE="$HOME/.cache/latex-rs-perf-token-list-input-2026-11-15"
FMT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
BASELINE="$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate"
HERE=docs/trial/performance-token-list-input-2026-11-15

test "$(git rev-parse HEAD)" = "$BASE"
git diff --stat -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo

# 1. Frozen pins.
sha256sum "$BASELINE" "$FMT" \
  "$HOME/.TinyTeX/bin/x86_64-linux/pdftex" \
  "$HOME/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"
# expected: 31ba0903..., a527f09a..., 1c5ff711..., 4fb197f6...

# 2. Candidate source, build, binary.
mkdir -p "$CACHE/bin" "$CACHE/logs" "$CACHE/bench" "$CACHE/verification" \
  "$CACHE/diagnostic" "$CACHE/artifacts"
git apply "$HERE/completeinstrumentation/token-list-fastpath.patch"
cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1 \
  2>&1 | tee "$CACHE/logs/build-candidate.log"
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-token-list-candidate"
sha256sum "$CACHE/bin/lrs-vm-token-list-candidate"
# expected: c7743c12cc293e75abb86f3efc475f0104d4822a87304697b307e474c3aaf773

# 3. Primary campaign (all timing; do not run while building/profiling).
BENCH_RUN_ID=primary-2026-11-15T0807Z \
  python3 -u "$HERE/helpers/bench_token_list.py" \
  2>&1 | tee "$CACHE/logs/bench-primary.out"

# 4. Candidate tests, including trace logs and format reload.
cargo test -j1 -p lrs-vm --target-dir "$TARGET" \
  2>&1 | tee "$CACHE/logs/cargo-test-candidate.log"

# 5. Revert the candidate, then verify all retained campaign outputs and the
#    fresh oracle comparisons on clean production source.
git checkout -- crates/lrs-vm/src/input.rs
BENCH_RUN_ID=primary-2026-11-15T0807Z \
  python3 -u "$HERE/helpers/verify_token_list.py" \
  2>&1 | tee "$CACHE/logs/verify.out"

# 6. Final full suite on clean source.
cargo test -j1 -p lrs-vm -p lrs-kpse --target-dir "$TARGET" \
  2>&1 | tee "$CACHE/logs/cargo-test-final.log"

# 7. Untimed counter build from the complete instrumented patch.
git apply "$HERE/completeinstrumentation/token-list-fastpath-counters.patch"
cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1 \
  2>&1 | tee "$CACHE/logs/build-counters.log"
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-token-list-counter"
sha256sum "$CACHE/bin/lrs-vm-token-list-counter"
# expected: 7394b826506cae39beac3587b495e39cd93578f4a01dbfa1bc7d5f900fa934eb
python3 -u "$HERE/helpers/run_token_list_counters.py" \
  2>&1 | tee "$CACHE/logs/token-list-counters.out"

# 8. Restore clean source and prove it.
git checkout -- crates/lrs-vm/src/input.rs crates/lrs-vm/src/lib.rs \
  crates/lrs-vm/src/main.rs
rm -f crates/lrs-vm/src/token_list_counters.rs
git status --porcelain -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git diff --check

# 9. Self-excluded manifest (after the evidence commit).
# (cd "$HERE" && find . -type f ! -name MANIFEST.sha256 -print0 |
#   sort -z | xargs -0 sha256sum > MANIFEST.sha256)
