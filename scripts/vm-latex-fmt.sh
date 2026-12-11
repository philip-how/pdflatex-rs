#!/usr/bin/env bash
# Reproduce fmtutil's pdflatex format build with pdfTeX and pdflatex-rs and print
# the first normalized log difference.
#
#   scripts/vm-latex-fmt.sh [tracing]
#
# tracing is one of:
#   commands  \tracingcommands=3 (default)
#   full      \tracingcommands=3 \tracingmacros=2 \tracingassigns=1
#   none      no tracing (final acceptance log)
#
# Both engines run exactly as fmtutil invokes pdflatex:
#   ENGINE -ini -jobname=pdflatex -progname=pdflatex \
#          -translate-file=cp227.tcx '*WRAPPER.ini'
# with `\input pdflatex.ini` as the format source.  The wrapper only sets
# the tracing parameters before latex.ltx is read, identically for both.
#
# PDFLATEX_RS_BIN selects the binary (default: target/release/pdflatex-rs); KEEP=1 keeps
# the work directory (its path is always printed).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

TRACING=${1:-commands}
ENGINE=${PDFLATEX_RS_BIN:-${LRS_VM:-"$ROOT/target/release/pdflatex-rs"}}
PDFTEX=${PDFTEX:-pdftex}
NORMALIZE="$ROOT/scripts/vm-normalize.py"
FIRST_DIFF="$ROOT/scripts/vm-first-diff.py"
# A runaway diagnostic stream (e.g. a conditional loop) can fill the disk;
# cap each engine.  A killed log is a diagnostic prefix, never a pass.
ENGINE_TIMEOUT=${ENGINE_TIMEOUT:-45}

command -v "$PDFTEX" >/dev/null || { echo "error: pdftex not found (TinyTeX?)" >&2; exit 1; }
[ -x "$ENGINE" ] || { echo "error: $ENGINE not built (cargo build -p pdflatex-rs --release)" >&2; exit 1; }

case "$TRACING" in
    commands) SETUP='\tracingcommands=3' ;;
    full)     SETUP='\tracingcommands=3 \tracingmacros=2 \tracingassigns=1' ;;
    none)     SETUP='' ;;
    *) echo "error: tracing must be commands, full or none" >&2; exit 2 ;;
esac

WORK=$(mktemp -d "${TMPDIR:-/tmp}/pdflatex-rs-latex-fmt.XXXXXX")
cleanup() { [ "${KEEP:-0}" = 1 ] || rm -rf "$WORK"; }
trap cleanup EXIT

describe_status() {
    case "$1" in
        0) echo "ok" ;;
        124) echo "time limit reached (timeout)" ;;
        137) echo "killed (SIGKILL after timeout)" ;;
        153) echo "file size limit reached (SIGXFSZ)" ;;
        *) echo "exit status $1" ;;
    esac
}

for engine in oracle ours; do
    mkdir -p "$WORK/$engine"
    {
        [ -n "$SETUP" ] && printf '%s\n' "$SETUP"
        printf '%s\n' '\tracingonline=0'
        printf '%s\n' '\input pdflatex.ini'
    } >"$WORK/$engine/wrap.ini"
done

args=(-ini -jobname=pdflatex -progname=pdflatex -translate-file=cp227.tcx '*wrap.ini')

echo "work directory: $WORK"
echo "tracing: $TRACING"

# A nonzero status means the log is a diagnostic prefix, never a pass: the
# engine may have hit ENGINE_TIMEOUT or the ulimit file cap.
start=$(date +%s.%N)
set +e
(cd "$WORK/oracle" && (ulimit -f 1200000; timeout "$ENGINE_TIMEOUT" "$PDFTEX" "${args[@]}" </dev/null >/dev/null 2>&1))
oracle_status=$?
set -e
mid=$(date +%s.%N)
echo "pdftex:  $(echo "$mid - $start" | bc) s, $(describe_status "$oracle_status")"

start=$(date +%s.%N)
set +e
(cd "$WORK/ours" && (ulimit -f 1200000; timeout "$ENGINE_TIMEOUT" "$ENGINE" "${args[@]}" </dev/null >/dev/null 2>&1))
ours_status=$?
set -e
mid=$(date +%s.%N)
echo "pdflatex-rs:  $(echo "$mid - $start" | bc) s, $(describe_status "$ours_status")"

for engine in oracle ours; do
    if [ -f "$WORK/$engine/pdflatex.log" ]; then
        # Count with the shared normalizer, but stream straight into wc: a
        # second full copy of a >1 GB trace can exhaust /tmp for no gain.
        python3 "$NORMALIZE" <"$WORK/$engine/pdflatex.log" |
            wc -l >"$WORK/$engine/normalized.lines"
    else
        echo "error: $engine produced no log" >&2
        exit 1
    fi
done

echo "normalized lines: ours $(cat "$WORK/ours/normalized.lines"), oracle $(cat "$WORK/oracle/normalized.lines")"
if [ -f "$WORK/ours/pdflatex.lfmt" ]; then
    stat -c 'lfmt size: %s bytes' "$WORK/ours/pdflatex.lfmt"
fi
if [ -f "$WORK/oracle/pdflatex.fmt" ]; then
    stat -c 'fmt size:  %s bytes' "$WORK/oracle/pdflatex.fmt"
fi

# vm-first-diff expects the raw logs, not the normalized copies above: it
# applies the one shared normalization itself.  Feeding it an already
# normalized log would drop the first real line and could fake a match.
set +e
python3 "$FIRST_DIFF" "$WORK/ours/pdflatex.log" "$WORK/oracle/pdflatex.log" \
    ${CONTEXT:+-n "$CONTEXT"}
diff_status=$?
set -e

if [ "$oracle_status" -ne 0 ] || [ "$ours_status" -ne 0 ]; then
    echo "RESULT: ENGINE FAILED (pdftex: $(describe_status "$oracle_status");" \
         "pdflatex-rs: $(describe_status "$ours_status"))"
    echo "The comparison above is of diagnostic prefixes only; NOT a pass."
    exit 3
fi
exit "$diff_status"
