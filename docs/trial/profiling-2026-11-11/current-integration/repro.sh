#!/usr/bin/env bash
# Reproduce the current-main integration benchmark in this report.
#
# The baseline must be built from main 1cf2921 in a separate source copy and
# the candidate from this branch.  Both use the same retained schema-27
# format.  The benchmark harness is unchanged; this script only records the
# exact environment used on 2026-11-11.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

WORKTREE="$(cd "$(dirname "$0")/../../../.." && pwd)"
FORMAT="${LRS_FMT:-/tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt}"
SCRATCH="${LRS_INTEGRATION_SCRATCH:-$HOME/.cache/lrs-perf-integration-20261111}"
BENCH="$WORKTREE/docs/trial/benchmark-2026-11-11/bench.py"
VERIFY="$WORKTREE/docs/trial/benchmark-2026-11-11/verify.py"

mkdir -p "$SCRATCH"
cargo build --release -p lrs-vm -j 1 --manifest-path "$WORKTREE/Cargo.toml"
sha256sum "$WORKTREE/target/release/lrs-vm"

for tag in final3 final4; do
    root="$SCRATCH/bench-$tag"
    mkdir -p "$root/raw" "$root/runs"
    ln -sfn "$WORKTREE/docs/trial/benchmark-2026-11-11/fixtures" "$root/fixtures"
    BENCH_TAG="$tag" BENCH_ROOT="$root" LRS_WORKTREE="$WORKTREE" \
    LRS_VM="$WORKTREE/target/release/lrs-vm" LRS_FMT="$FORMAT" \
        python3 "$BENCH"
    BENCH_TAG="$tag" BENCH_ROOT="$root" LRS_WORKTREE="$WORKTREE" \
    LRS_VM="$WORKTREE/target/release/lrs-vm" LRS_FMT="$FORMAT" \
        python3 "$VERIFY"
done

# Cross-check the final 55-page PDF against pinned pdfTeX and the baseline.
L="$SCRATCH/bench-final3/runs/replication-final3/long/lrs/r06/long.pdf"
P="$SCRATCH/bench-final3/runs/replication-final3/long/pdftex/r06/long.pdf"
B="$SCRATCH/bench-baseline/runs/replication-baseline/long/lrs/r06/long.pdf"
python3 "$WORKTREE/scripts/pdf-verify.py" "$L" "$P"
python3 "$WORKTREE/scripts/pdf-verify.py" "$L" "$B"
