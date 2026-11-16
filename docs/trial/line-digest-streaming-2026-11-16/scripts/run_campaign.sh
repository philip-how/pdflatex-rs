#!/usr/bin/env bash
# Run the paired baseline/candidate line-digest campaign from two already-built
# test binaries.  Each invocation measures one complete guarded edit sample.
# Adjacent baseline/candidate processes are paired; 0..1 are warmup pairs.
set -eu

BASE_BIN=${BASE_BIN:?}
CAND_BIN=${CAND_BIN:?}
OUT=${OUT:?}
TAG=${TAG:-primary}
SAMPLES=${SAMPLES:-"0 1 2 3 4 5 6 7 8"}
ROWS=${ROWS:-"hyperref page25 plain"}

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1
export TZ=UTC
export LC_ALL=C
export LRS_MEASURE_OUT="$OUT"
export LRS_MEASURE_CPU=cpu3
mkdir -p "$OUT"
rm -f "$OUT/samples.tsv" "$OUT/meta.tsv"

run() {
    local bin=$1 variant=$2 row=$3 sample=$4
    LRS_MEASURE_VARIANT="$variant" LRS_MEASURE_ROW="$row" \
    LRS_MEASURE_SAMPLE="$sample" LRS_MEASURE_BUILD="$variant" \
        taskset -c 3 "$bin" measure_one_line_digest_sample \
        --nocapture --test-threads=1 > "$OUT/${variant}-${row}-${sample}.log" 2>&1
}

for sample in $SAMPLES; do
    for row in $ROWS; do
        # Counterbalance order: even samples baseline first, odd candidate first.
        if [ $((sample % 2)) -eq 0 ]; then
            run "$BASE_BIN" baseline "$row" "$sample"
            run "$CAND_BIN" candidate "$row" "$sample"
        else
            run "$CAND_BIN" candidate "$row" "$sample"
            run "$BASE_BIN" baseline "$row" "$sample"
        fi
    done
done

"$BASE_BIN" measure_metadata --nocapture --test-threads=1 > "$OUT/meta-baseline.log" 2>&1
"$CAND_BIN" measure_metadata --nocapture --test-threads=1 > "$OUT/meta-candidate.log" 2>&1
echo "campaign $TAG complete: $OUT"
