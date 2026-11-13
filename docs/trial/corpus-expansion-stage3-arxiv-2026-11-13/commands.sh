#!/bin/sh
# Stage-3 arXiv reference-only corpus intake, 2026-11-13.
# Official arXiv sources + pinned pdfLaTeX reference.  No native engine, no
# harness/engine/Cargo/vendor edit, no package install, no source patch.
# Raw archives, trees, per-pass auxiliary bytes, logs and PDFs stay under /home.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-180bcc12
HERE="$ROOT/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 0. Pinned reference provenance and unchanged harness surface.
pdflatex --version | head -2
readlink -f "$(which pdflatex)" | xargs sha256sum
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --stat 678743393eac96ab4af7ce7c2cd3b473c0706b38..HEAD -- \
  crates Cargo.toml Cargo.lock vendor scripts bench/texbench

# 1. Pre-register the 20 IDs and record the exclusions before downloading.
#    The selection is stratified over all fifteen primary categories in the
#    untouched 60-entry metadata remainder; it is not based on native outcomes.
python3 "$HERE/reference_inventory.py" init

# 2. Download/extract exactly the pre-registered 20 official arXiv archives.
#    Sequential, 3 s between requests, 20 MB per archive, 200 MB cumulative.
python3 "$HERE/reference_inventory.py" fetch --delay 3

# 3. Pin the official arXiv subject/license metadata (abs pages).
python3 "$HERE/reference_inventory.py" metadata --delay 2

# 4. Reference-compile the pdflatex-declared pristine sources with 120 s
#    timeouts and at most 4 passes; BibTeX/makeindex only if requested.
#    Every pass's auxiliary bytes/hashes, logs, external-output bytes/hashes
#    and exact invocation timings are retained under the cache.
python3 "$HERE/reference_inventory.py" compile --timeout 120 --max-passes 4

# 5. Re-verify every archive, source tree, prepared tree, per-pass auxiliary
#    file, external output, log and PDF hash after the runs.
python3 "$HERE/reference_inventory.py" verify

# 6. Replay the cheapest ready case in a fresh directory and compare the exact
#    pass schedule, final auxiliary hashes, per-pass auxiliary snapshots,
#    external output hashes and PDF hash.
python3 "$HERE/reference_inventory.py" replay --timeout 120

# 7. Verify again after replay.
python3 "$HERE/reference_inventory.py" verify

# 8. Raw evidence hash manifest, explicitly excluding the manifest itself.
cd "$CACHE"
find downloads sources reference-work logs replay-* -type f \
  ! -path logs/raw-sha256.txt -print0 2>/dev/null | sort -z | \
  xargs -0 sha256sum > logs/raw-sha256.txt
sha256sum logs/raw-sha256.txt

# 9. Hash the small committed manifest/helper set (the report is not hashed
#    here to avoid a self-referential report hash).
cd "$HERE"
sha256sum source-lock.json reference-results.json commands.sh reference_inventory.py
