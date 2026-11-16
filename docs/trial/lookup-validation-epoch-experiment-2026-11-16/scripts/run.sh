#!/usr/bin/env bash
# Reproduce the 2026-11-16 duplicate-lookup attribution experiment.
#
# Applies the retained test-only patch to a clean protected source tree, builds
# one tap-instrumented and one uninstrumented release libtest in the canonical
# target, runs the two attribution rows three times each, and regenerates the
# analysis.  The trap restores only the files the patch touched.
#
# No production, public, guard, format or ordinary-CLI change is made.  This
# experiment stopped at attribution: no optimization prototype and no paired
# end-to-end timing campaign are part of this bundle.

set -eu

ROOT=$(git rev-parse --show-toplevel)
BUNDLE="$ROOT/docs/trial/lookup-validation-epoch-experiment-2026-11-16"
PATCH="$BUNDLE/instrumentation/instrumentation.patch"
PATCH_SHA256="7e3998091ea9c4e38e1e074c8f0c51eb4acdf94f69baabab13b897ffa89a5053"
TARGET=${LRS_TARGET:-/var/tmp/hyperref-canonical-role-2026-11-15/target}
FORMAT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FORMAT_SHA256="a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
CRATES_TREE="1d04032fdb2a093a0d6be03b6ad27a04de30d49e"
OUT=${LRS_REPRO_OUT:-/var/tmp/lrs-lookup-validation-repro-2026-11-16}
NEW_FILES="crates/lrs-vm/src/session/edit_measure_tests.rs crates/lrs-vm/src/session/measure_taps.rs"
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

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1
export TZ=UTC
export LC_ALL=C
export LANG=C
mkdir -p "$OUT"

build_helper() {
    local rustflags="$1" json="$2"
    if [ -n "$rustflags" ]; then
        RUSTFLAGS="$rustflags" cargo test -p lrs-vm --release --lib --no-run -j1 \
            --target-dir "$TARGET" --message-format=json > "$json"
    else
        env -u RUSTFLAGS cargo test -p lrs-vm --release --lib --no-run -j1 \
            --target-dir "$TARGET" --message-format=json > "$json"
    fi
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

echo "== tap-instrumented helper =="
TAPS=$(build_helper "--cfg lrs_measure_taps -A unexpected_cfgs" "$OUT/cargo-taps.json")
cp "$TAPS" "$OUT/lrs_vm-libtest-lookup-taps"
sha256sum "$TAPS"

echo "== uninstrumented helper =="
PLAIN=$(build_helper "" "$OUT/cargo-plain.json")
cp "$PLAIN" "$OUT/lrs_vm-libtest-lookup-plain"
sha256sum "$PLAIN"

for i in 1 2 3; do
    echo "== taps run $i =="
    LRS_MEASURE_TAPS=1 LRS_MEASURE_OUT="$OUT/evidence/taps$i" LRS_MEASURE_CPU=cpu3 \
        taskset -c 3 "$TAPS" measure_attribution_ --nocapture --test-threads=1 \
        > "$OUT/taps$i.log" 2>&1
    echo "== plain run $i =="
    LRS_MEASURE_PLAIN=1 LRS_MEASURE_OUT="$OUT/evidence/plain$i" LRS_MEASURE_CPU=cpu3 \
        taskset -c 3 "$PLAIN" measure_attribution_ --nocapture --test-threads=1 \
        > "$OUT/plain$i.log" 2>&1
done

echo "== analysis =="
python3 "$BUNDLE/scripts/analyze.py" "$OUT/evidence" "$OUT/analysis.txt" > /dev/null
cat "$OUT/analysis.txt"

echo "== done; evidence in $OUT =="
