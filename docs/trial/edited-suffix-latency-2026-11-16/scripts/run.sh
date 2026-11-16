#!/usr/bin/env bash
# Reproduce the 2026-11-16 edited-suffix latency measurement.
#
# Applies its own retained temporary measurement patch to a clean protected
# source tree, builds one serial release libtest in the canonical target, runs
# the six-row campaign, memory, local-root fanout, neutrality and metadata
# into a scratch evidence directory, then builds the uninstrumented comparison
# helper and runs neutrality again.  The trap restores only the files the patch
# touched.  No production, public, format or guard change is made.

set -eu

ROOT=$(git rev-parse --show-toplevel)
BUNDLE="$ROOT/docs/trial/edited-suffix-latency-2026-11-16"
PATCH="$BUNDLE/instrumentation/instrumentation.patch"
PATCH_SHA256="9ab4eb8298caf65d655eeded1f85a9b19877011a9de5d0d2804227bd55828b54"
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
FORMAT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FORMAT_SHA256="a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
BASE_COMMIT="22425c626824b1ee516eb14b2f5d4868e081c009"
CRATES_TREE="bd63056cc2dc0829352682e3c4704ca39bcae5ae"
OUT=${LRS_REPRO_OUT:-/var/tmp/lrs-edit-measure-repro-2026-11-16}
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
test "$(git rev-parse HEAD)" = "$BASE_COMMIT"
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
export LRS_MEASURE_OUT="$OUT/instrumented"
export LRS_MEASURE_BUILD=instrumented
export LRS_MEASURE_CPU=cpu3
mkdir -p "$LRS_MEASURE_OUT"

echo "== instrumented release libtest =="
RUSTFLAGS='--cfg lrs_measure_taps -A unexpected_cfgs' \
    cargo test -p lrs-vm --release --lib --no-run -j1 \
    --target-dir "$TARGET" --message-format=json \
    > "$OUT/cargo-instrumented.json"
EXE=$(python3 - "$OUT/cargo-instrumented.json" <<'PY'
import json, sys
for line in open(sys.argv[1]):
    try:
        message = json.loads(line)
    except json.JSONDecodeError:
        continue
    if message.get("reason") == "compiler-artifact" and message.get("target", {}).get("name") == "lrs-vm" and message.get("profile", {}).get("test"):
        executable = message.get("executable")
        if executable:
            print(executable)
PY
)
test -n "$EXE"
mkdir -p "$OUT/helpers"
cp "$EXE" "$OUT/helpers/lrs_vm-libtest-instrumented"
sha256sum "$EXE"

echo "== six-row campaign (CPU 3, n=7 after 2 warmups) =="
taskset -c 3 "$EXE" measure_edited_suffix_ --nocapture --test-threads=1 \
    > "$OUT/six-rows.log" 2>&1
taskset -c 3 "$EXE" measure_memory_snapshots --nocapture --test-threads=1 \
    > "$OUT/memory.log" 2>&1
taskset -c 3 "$EXE" measure_local_fanout --nocapture --test-threads=1 \
    > "$OUT/fanout.log" 2>&1
taskset -c 3 "$EXE" measure_instrumentation_neutrality --nocapture --test-threads=1 \
    > "$OUT/neutrality-instrumented.log" 2>&1
taskset -c 3 "$EXE" measure_metadata --nocapture --test-threads=1 \
    > "$OUT/meta.log" 2>&1

echo "== uninstrumented comparison helper =="
RUSTFLAGS='' cargo test -p lrs-vm --release --lib --no-run -j1 \
    --target-dir "$TARGET" --message-format=json \
    > "$OUT/cargo-uninstrumented.json"
EXE2=$(python3 - "$OUT/cargo-uninstrumented.json" <<'PY'
import json, sys
for line in open(sys.argv[1]):
    try:
        message = json.loads(line)
    except json.JSONDecodeError:
        continue
    if message.get("reason") == "compiler-artifact" and message.get("target", {}).get("name") == "lrs-vm" and message.get("profile", {}).get("test"):
        executable = message.get("executable")
        if executable:
            print(executable)
PY
)
test -n "$EXE2"
cp "$EXE2" "$OUT/helpers/lrs_vm-libtest-uninstrumented"
sha256sum "$EXE2"
LRS_MEASURE_OUT="$OUT/uninstrumented" LRS_MEASURE_BUILD=uninstrumented \
    taskset -c 3 "$EXE2" measure_instrumentation_neutrality \
    --nocapture --test-threads=1 > "$OUT/neutrality-uninstrumented.log" 2>&1

echo "== compare on/off and instrumented/uninstrumented artifacts =="
diff <(cut -f1,3-8 "$OUT/instrumented/neutrality.tsv") \
     <(cut -f1,3-8 "$OUT/uninstrumented/neutrality.tsv")

echo "== done; evidence in $OUT =="
