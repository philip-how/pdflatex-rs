#!/bin/sh
# HPACK current-engine union evidence, 2026-11-13.
#
# Exact tested head is recorded in the report.  The reference side is the
# immutable stage-3/4/5 intake; the driver verifies every reference auxiliary,
# external output, log and PDF hash before use.  Raw evidence stays outside git
# under /var/tmp/hpack-union-2026-11-13.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-9386e1db
HERE="$ROOT/docs/trial/hpack-current-engine-union-2026-11-13"
CACHE=/var/tmp/hpack-union-2026-11-13
BINARY="$ROOT/target/debug/lrs-vm"
FORMAT=/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
export HOME=/home/philip TMPDIR=/var/tmp

# 0. Source preservation: candidate nodes.rs byte-identical to d3882221, main
#    mathmode.rs byte-identical to 09b938f; no other engine/harness delta.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --quiet d388222100ffa2838ac520b3355b3a1654ba93c0 -- crates/lrs-vm/src/nodes.rs
git -C "$ROOT" diff --quiet 09b938f -- crates/lrs-vm/src/mathmode.rs
git -C "$ROOT" diff --name-only 09b938f..HEAD -- crates/lrs-vm/src crates/lrs-kpse/src \
  vendor Cargo.toml Cargo.lock

# 1. Union binary build and identity (jobs 1, no retained binary overwritten).
cd "$ROOT"
~/.cargo/bin/cargo build -j1 -p lrs-vm
sha256sum "$BINARY" | tee "$CACHE/binary.sha256"
stat -c '%s' "$BINARY"
sha256sum "$FORMAT"
stat -c '%s' "$FORMAT"

# 2. One coherent full suite (actual count; expected 541 main + 1 hpack unit).
~/.cargo/bin/cargo test -j1 -p lrs-vm -p lrs-kpse > "$CACHE/full-suite.log" 2>&1
sha256sum "$CACHE/full-suite.log"

# 3. Four real cases, one bounded batch: 14140/13962/14508/14162.  Exact locked
#    pass counts (4/3/2/2 = 11), every-pass 11-suffix presence/bytes/hashes,
#    reference BibTeX after pass 1 only, no generated bbl before pass 1, no
#    final reference aux/PDF seed, serial 120 s timeout.
python3 "$HERE/run_union_cases.py" --output "$CACHE" --timeout 120 2>&1 | tee "$CACHE/evidence.log"

# 4. Raw manifest excluding itself, plus committed evidence checksums.
cd "$CACHE"
find . -type f ! -name raw-sha256.txt -printf '%P\0' | sort -z | xargs -0 \
  sha256sum > raw-sha256.txt
!(grep -q 'raw-sha256.txt' raw-sha256.txt)
sha256sum -c raw-sha256.txt >/dev/null
sha256sum raw-sha256.txt
cd "$ROOT"
sha256sum "$HERE"/run_union_cases.py "$HERE"/commands.sh \
  "$HERE"/results-summary.json "$HERE"/pass-proof.tsv "$HERE"/aux-proof.tsv \
  "$HERE"/manifest.sha256 > /dev/null
