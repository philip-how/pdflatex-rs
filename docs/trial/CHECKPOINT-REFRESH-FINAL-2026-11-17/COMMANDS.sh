#!/bin/sh
# Historical final verification invocation; no format rebuild.
# Run only from exact committed source with adequate storage and a unique
# nonexistent LRS_REFRESH_EVIDENCE_ROOT; never overwrite retained evidence.
# Canonical target serial, CARGO_INCREMENTAL=0 TMPDIR=/var/tmp.
set -eu
: "${LRS_REFRESH_EVIDENCE_ROOT:?Set a unique nonexistent absolute evidence directory}"
case "$LRS_REFRESH_EVIDENCE_ROOT" in /*) ;; *) exit 2;; esac
test ! -e "$LRS_REFRESH_EVIDENCE_ROOT"
git diff --quiet fdfc0610bbddaa858aa062fa01e8e5e04f36d930 -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
python3 - <<'PREFLIGHT'
import shutil
assert shutil.disk_usage('/var/tmp').free >= 4 * 1024**3, "root resolution required before build"
PREFLIGHT
env -u RUST_MIN_STACK \
 PATH=/home/philip/.cargo/bin:$PATH \
 CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
 CARGO_INCREMENTAL=0 TMPDIR=/var/tmp \
 LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
 LRS_CHECKPOINT_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
 LRS_SNAPSHOT_PROOF=1 LRS_REQUIRE_REAL_ARTICLE=1 \
 LRS_REFRESH_EVIDENCE_ROOT="$LRS_REFRESH_EVIDENCE_ROOT" \
 cargo test --offline -j1 -p lrs-vm -p lrs-kpse
