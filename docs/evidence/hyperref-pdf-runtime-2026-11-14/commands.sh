#!/bin/sh
# Reproduction for docs/evidence/hyperref-pdf-runtime-2026-11-14.
# Diagnostic only.  Applies a test-only patch, builds one own target, runs the
# retained genuine fixtures/format, then restores crates/ to the committed
# state.  It never writes the retained format, retained helper or old evidence.
set -eu

REPO=$(cd "$(dirname "$0")/../../.." && pwd)
EV="$REPO/docs/evidence/hyperref-pdf-runtime-2026-11-14"
BASE=/var/tmp/hyperref-pdf-runtime-repro
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
ROW3="$REPO/docs/trial/v7-package-readiness-2026-11-14/fixtures/row3-hyperref.tex"
TARGET=/var/tmp/hyperref-pdf-runtime-repro-target
HELPER="$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644"
RUN='env -i HOME=/home/philip PATH=/home/philip/.cargo/bin:/usr/bin:/bin TMPDIR=/var/tmp SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 RUST_MIN_STACK=67108864'

# --- rebuild the test-only observer in an isolated target -------------------
cd "$REPO"
git apply "$EV/diagnostic.patch"
env PATH=/home/philip/.cargo/bin:/usr/bin:/bin \
  CARGO_TARGET_DIR="$TARGET" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp \
  cargo test -p lrs-vm --no-run

# --- 1. genuine hyperref natural boundary, no effects -----------------------
rm -rf "$BASE/row3"; mkdir -p "$BASE/row3"
cp "$ROW3" "$BASE/row3/article.tex"
( cd "$BASE/row3" && $RUN \
    LRS_LOADED_ROLE=natural-pdf-report LRS_PROBE_NEEDLE=carries \
    LRS_LOADED_SOURCE="$BASE/row3/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 >report.stdout.txt 2>report.stderr.txt )
grep -E '^(boundary |host |out |pdf doc=|objects |slot\[|meta |scalars |stores |pdf_whatsits|disk |loaded_validation|runtime_subset)' \
  "$BASE/row3/report.stderr.txt"

# --- 2. generic primitive fixture: native baseline ---------------------------
rm -rf "$BASE/generic"; mkdir -p "$BASE/generic"
cp "$EV/fixtures/row5-primitives.tex" "$BASE/generic/article.tex"
( cd "$BASE/generic" && $RUN \
    LRS_LOADED_ROLE=run \
    LRS_LOADED_SOURCE="$BASE/generic/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 >/dev/null 2>native.stderr.txt )
for f in log pdf aux; do mv "$BASE/generic/article.$f" "$BASE/generic/native.$f"; done

# natural boundary report for the same fixture
( cd "$BASE/generic" && $RUN \
    LRS_LOADED_ROLE=natural-pdf-report LRS_PROBE_NEEDLE=smallestpdfprobe \
    LRS_LOADED_SOURCE="$BASE/generic/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 >/dev/null 2>generic-report.stderr.txt )

# --- 3a. full State + PDF runtime serialized roundtrip ----------------------
( cd "$BASE/generic" && $RUN \
    LRS_LOADED_ROLE=roundtrip-pdf LRS_PROBE_NEEDLE=smallestpdfprobe \
    LRS_PROBE_SNAPSHOT="$BASE/generic/full.bin" \
    LRS_LOADED_SOURCE="$BASE/generic/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 >full.stdout.txt 2>full.stderr.txt )
for f in log pdf aux; do mv "$BASE/generic/article.$f" "$BASE/generic/full.$f"; done
cmp "$BASE/generic/native.log" "$BASE/generic/full.log"
cmp "$BASE/generic/native.pdf" "$BASE/generic/full.pdf"
cmp "$BASE/generic/native.aux" "$BASE/generic/full.aux"

# --- 3b. State-only contrast (must be red) ----------------------------------
( cd "$BASE/generic" && $RUN \
    LRS_LOADED_ROLE=roundtrip-pdf-state-only LRS_PROBE_NEEDLE=smallestpdfprobe \
    LRS_PROBE_SNAPSHOT="$BASE/generic/state-only.bin" \
    LRS_LOADED_SOURCE="$BASE/generic/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 >state-only.stdout.txt 2>state-only.stderr.txt )
for f in log pdf aux; do mv "$BASE/generic/article.$f" "$BASE/generic/state-only.$f"; done
if cmp -s "$BASE/generic/native.pdf" "$BASE/generic/state-only.pdf"; then
  echo "ERROR: State-only contrast unexpectedly matched" >&2; exit 1
fi
if cmp -s "$BASE/generic/native.aux" "$BASE/generic/state-only.aux"; then :; else
  echo "ERROR: State-only aux unexpectedly differed" >&2; exit 1
fi
echo "State-only contrast is red as expected"

# --- restore the committed source tree -------------------------------------
cd "$REPO"
git checkout -- \
  crates/lrs-vm/src/checkpoint.rs \
  crates/lrs-vm/src/checkpoint/tests.rs \
  crates/lrs-vm/src/pdf/mod.rs \
  crates/lrs-vm/src/pdf/object.rs
rm -f crates/lrs-vm/src/checkpoint/pdf_probe.rs
git status --short

# --- verify the self-excluding manifest from a fresh archive ----------------
tmp=$(mktemp -d /var/tmp/hyperref-pdf-manifest.XXXXXX)
git archive HEAD | tar -x -C "$tmp"
( cd "$tmp/docs/evidence/hyperref-pdf-runtime-2026-11-14" &&
  sha256sum -c MANIFEST.sha256 --quiet )
rm -rf "$tmp"
