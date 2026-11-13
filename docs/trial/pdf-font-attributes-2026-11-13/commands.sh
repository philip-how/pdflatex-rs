#!/bin/sh
# Compact reproduction commands for the pdffontattr/cmap feature.
# Run from the repository root.  Raw evidence lives outside git under
# /home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export HOME=/home/philip TMPDIR=/var/tmp CARGO_BUILD_JOBS=1

# 1. Build the owned debug/release binary (jobs=1, existing HOME caches).
cargo build -j1 -p lrs-vm
cargo build -j1 -p lrs-vm --release

# 2. Genuine fresh pdflatex format from the real ini (no patch/stub), retaining
#    the work dir.  Expected first normalized difference is the known
#    dump-statistics tail at line 1399, not an engine/source difference.
LRS_VM="$PWD/target/release/lrs-vm" KEEP=1 scripts/vm-latex-fmt.sh none

# 3. Focused tests: primitive meanings, invalid font, strict PDF font fixture.
cargo test -j1 -p lrs-vm --lib font_attr
cargo test -j1 -p lrs-vm --test pdf_shipout font_attributes_and_package_cmaps -- --nocapture
cargo test -j1 -p lrs-vm --test trace -- --nocapture

# 4. One full source suite, actual counts.
cargo test -j1 -p lrs-vm -p lrs-kpse

# 5. Exactly one bounded fresh-source 14493 replay with the new format.
python3 docs/trial/pdf-font-attributes-2026-11-13/run_14493_replay.py

# 6. Self-excluded raw evidence manifest.
A=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13
(cd "$A" && find . -type f ! -name raw-sha256.txt -print0 | sort -z |
  xargs -0 sha256sum > raw-sha256.txt && sha256sum -c raw-sha256.txt >/dev/null)
sha256sum "$A/raw-sha256.txt"
