#!/usr/bin/env bash
# Reproduce the 2026-11-16 later-page checkpoint measurement.
#
# Applies the retained temporary measurement patch to a clean protected source
# tree, builds one serial uninstrumented release libtest in the canonical
# target, runs the five accepted rows (2 warmups + n=7) plus metadata, then
# builds the tap-instrumented helper and repeats the same rows for phase
# attribution only.  The trap restores only the files the patch touched.
# No production, public, format or guard change is made.

set -eu

ROOT=$(git rev-parse --show-toplevel)
BUNDLE="$ROOT/docs/trial/later-page-checkpoint-2026-11-16"
PATCH="$BUNDLE/instrumentation/instrumentation.patch"
PATCH_SHA256="6133fb4e3c30cf14db08edc531cf06d96d1b52109ba36517bff0e4f68e66ab5d"
TARGET=${LRS_TARGET:-/var/tmp/hyperref-canonical-role-2026-11-15/target}
FORMAT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FORMAT_SHA256="a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
CRATES_TREE="bd63056cc2dc0829352682e3c4704ca39bcae5ae"
OUT=${LRS_REPRO_OUT:-/var/tmp/lrs-later-page-repro-2026-11-16}
NEW_FILES="crates/lrs-vm/src/session/taps.rs crates/lrs-vm/src/session/edit_measure_tests.rs"
PROTECTED="crates scripts bench Cargo.toml Cargo.lock vendor .cargo"

cleanup() {
    cd "$ROOT" || return 0
    rm -f $NEW_FILES
    git checkout -- crates 2>/dev/null || true
}
trap cleanup EXIT INT TERM

cd "$ROOT"

echo "== pins =="
echo "$FORMAT_SHA256  $FORMAT" | sha256sum -c -
echo "$PATCH_SHA256  $PATCH" | sha256sum -c -
test "$(git rev-parse HEAD:crates)" = "$CRATES_TREE"

echo "== protected tree must be clean =="
if ! git diff --quiet -- $PROTECTED; then
    echo "refusing to start: protected source tree already differs" >&2
    git diff --stat -- $PROTECTED >&2
    exit 1
fi
for file in $NEW_FILES; do
    if [ -e "$file" ]; then
        echo "refusing to start: $file already exists" >&2
        exit 1
    fi
done
git apply --check "$PATCH"
git apply "$PATCH"

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1
export TZ=UTC
export LC_ALL=C
export LANG=C
mkdir -p "$OUT/primary" "$OUT/taps" "$OUT/helpers"

build_helper() {
    local rustflags="$1" json="$2"
    RUSTFLAGS="$rustflags" cargo test -p lrs-vm --release --lib --no-run -j1 \
        --target-dir "$TARGET" --message-format=json > "$json"
    python3 - "$json" <<'PY'
import json, sys
last = None
for line in open(sys.argv[1]):
    try:
        message = json.loads(line)
    except json.JSONDecodeError:
        continue
    if message.get("reason") == "compiler-artifact" and message.get("executable"):
        if message.get("profile", {}).get("test"):
            last = message["executable"]
if not last:
    raise SystemExit("no test executable in cargo JSON")
print(last)
PY
}

echo "== uninstrumented primary release libtest =="
EXE=$(build_helper "" "$OUT/cargo-primary.json")
cp "$EXE" "$OUT/helpers/lrs_vm-libtest-uninstrumented"
sha256sum "$EXE"

echo "== primary rows (CPU 3, n=7 after 2 warmups) =="
LRS_MEASURE_OUT="$OUT/primary" LRS_MEASURE_BUILD=uninstrumented \
LRS_MEASURE_CPU=cpu3 taskset -c 3 "$EXE" measure_ \
    --nocapture --test-threads=1 > "$OUT/primary/run.log" 2>&1

echo "== instrumented helper =="
EXE2=$(build_helper "--cfg lrs_measure_taps -A unexpected_cfgs" "$OUT/cargo-instrumented.json")
cp "$EXE2" "$OUT/helpers/lrs_vm-libtest-instrumented"
sha256sum "$EXE2"

echo "== tap-attribution rows =="
LRS_MEASURE_TAPS=1 LRS_MEASURE_OUT="$OUT/taps" LRS_MEASURE_BUILD=instrumented \
LRS_MEASURE_CPU=cpu3 taskset -c 3 "$EXE2" measure_ \
    --nocapture --test-threads=1 > "$OUT/taps/run.log" 2>&1

echo "== analysis =="
python3 "$BUNDLE/scripts/analyze.py" "$OUT" "$OUT/analysis.txt" > /dev/null
cat "$OUT/analysis.txt"

echo "== done; evidence in $OUT =="
