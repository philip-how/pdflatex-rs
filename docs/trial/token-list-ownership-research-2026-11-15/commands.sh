#!/usr/bin/env bash
# Reproduction commands for the token-list ownership research slice.
# Research only: the instrumented binary is diagnostic and must never be
# timed.  No production source change is retained.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
export TMPDIR=/var/tmp
CACHE="$HOME/.cache/latex-rs-token-list-ownership-2026-11-15"
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
HERE=docs/trial/token-list-ownership-research-2026-11-15

# 1. Frozen pins and unchanged production source.
sha256sum \
  "$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate" \
  "$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt" \
  "$HOME/.TinyTeX/bin/x86_64-linux/pdftex" \
  "$HOME/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"
git diff --stat 343260f4 HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo

# 2. One temporary build in the inactive canonical target.
#    Check that no cargo/rustc/lrs-vm/pdftex writer is active first.
ps -eo pid,comm,args | grep -E 'cargo|rustc|cc1|lrs-vm|pdftex' | grep -v grep || true
git apply "$HERE/instrumentation/tl-site-histogram.patch"
git diff --check
CARGO_INCREMENTAL=0 cargo build -p lrs-vm --release \
  --target-dir "$TARGET" --jobs 1
mkdir -p "$CACHE/bin"
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-tl-site-counter"
sha256sum "$CACHE/bin/lrs-vm-tl-site-counter"

# 3. Untimed histogram on the two real papers.
TL_SITE_BIN="$CACHE/bin/lrs-vm-tl-site-counter" \
  python3 -u "$HERE/run_tl_site_histogram.py"

# 4. Allocation/copy bounds and the representative probe.
python3 "$HERE/derive_counts.py"
rustc -O "$HERE/microbench/token_list_repr.rs" -o /var/tmp/token_list_repr
/var/tmp/token_list_repr > "$CACHE/diagnostic/microbench-run1.txt"
/var/tmp/token_list_repr > "$CACHE/diagnostic/microbench-run2.txt"
/var/tmp/token_list_repr > "$CACHE/diagnostic/microbench-run3.txt"

# 5. Restore the source exactly and verify the patch still applies.
git checkout -- crates/lrs-vm/src/ids.rs crates/lrs-vm/src/scan.rs \
  crates/lrs-vm/src/main.rs
git status --porcelain
git diff --check
git apply --check "$HERE/instrumentation/tl-site-histogram.patch"

# 6. Self-excluding manifest (run after committing the documentation).
# (cd "$HERE" && find . -type f ! -name MANIFEST.sha256 -print0 |
#   sort -z | xargs -0 sha256sum > MANIFEST.sha256)
