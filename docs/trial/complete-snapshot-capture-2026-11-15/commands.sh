#!/bin/sh
# Reproduce the temporary complete-snapshot research campaign.
#
# Run from the clean prepared checkout (base 2d963c84) on the research branch.
# This script modifies source only while the campaign runs and restores it at
# the end.  It never writes to the retained format or prior helpers.
set -eu

REPO=${1:-$PWD}
FORMAT=${LRS_SESSION_FORMAT:-/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt}
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
EVIDENCE=${LRS_DEEPSNAP_OUT:-/var/tmp/lrs-deepsnap-2026-11-16/evidence}
PATCH="$REPO/docs/trial/complete-snapshot-capture-2026-11-15/instrumentation/instrumentation.patch"
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_TARGET_DIR="$TARGET"
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1
export TZ=UTC
export LC_ALL=C
export LANG=C
export LRS_DEEPSNAP_OUT="$EVIDENCE"

cd "$REPO"
test -f "$FORMAT"
mkdir -p "$EVIDENCE"
rm -f "$EVIDENCE/timing.tsv" "$EVIDENCE/commit.tsv" "$EVIDENCE/memory.tsv" \
      "$EVIDENCE/owner-costs.tsv" "$EVIDENCE/campaign-meta.txt"

# Refuse to run over a dirty protected source tree.
git diff --quiet -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo

git apply "$PATCH"

# Build the release libtest once.  The JSON artifact stream carries the exact
# executable path for the lrs-vm lib test target.
BIN=$(cargo test --release -j1 -p lrs-vm --lib --no-run --message-format=json 2>/dev/null |
python3 -c '
import json,sys
for line in sys.stdin:
    try: msg=json.loads(line)
    except Exception: continue
    if msg.get("reason")=="compiler-artifact" and msg.get("executable"):
        t=msg.get("target",{})
        if t.get("name")=="lrs-vm" and "lib" in t.get("kind",[]):
            print(msg["executable"]); break
')

timing() {
    taskset -c 3 "$BIN" session::deepsnap_tests::deepsnap_timing_and_exactness \
        --exact --test-threads=1
}

memory() {
    case_name=$1
    boundary_name=$2
    run=$3
    LRS_DEEPSNAP_MEMORY_CASE=$case_name \
    LRS_DEEPSNAP_MEMORY_BOUNDARY=$boundary_name \
    LRS_DEEPSNAP_MEMORY_RUN=$run \
        taskset -c 3 "$BIN" session::deepsnap_tests::deepsnap_memory \
        --exact --test-threads=1 >/dev/null
}

LRS_DEEPSNAP_TIMING=1 timing

for case_name in plain hyperref 02010; do
    for boundary_name in end-preamble after-first-shipout; do
        for run in 0 1 2 3 4; do
            memory "$case_name" "$boundary_name" "$run"
        done
    done
done

LRS_DEEPSNAP_OWNER_COSTS=1 taskset -c 3 "$BIN" \
    session::deepsnap_tests::deepsnap_owner_costs --exact --test-threads=1

# Restore the exact source tree.  Only the temporary files created by the
# patch are removed; the evidence bundle is docs-only.
git checkout -- \
    crates/lrs-vm/src/dispatch.rs crates/lrs-vm/src/eqtb.rs \
    crates/lrs-vm/src/font_expand.rs crates/lrs-vm/src/fonts.rs \
    crates/lrs-vm/src/host.rs crates/lrs-vm/src/lib.rs \
    crates/lrs-vm/src/nodes.rs crates/lrs-vm/src/pdf/font.rs \
    crates/lrs-vm/src/pdf/font_attr.rs crates/lrs-vm/src/pdf/image.rs \
    crates/lrs-vm/src/pdf/import.rs crates/lrs-vm/src/pdf/link.rs \
    crates/lrs-vm/src/pdf/meta.rs crates/lrs-vm/src/pdf/mod.rs \
    crates/lrs-vm/src/pdf/object.rs crates/lrs-vm/src/pdf/vf.rs \
    crates/lrs-vm/src/pdfregex.rs crates/lrs-vm/src/registry.rs \
    crates/lrs-vm/src/session/io.rs crates/lrs-vm/src/session/mod.rs
rm -f crates/lrs-vm/src/deepsnap.rs crates/lrs-vm/src/session/deepsnap_tests.rs

git diff --quiet -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git apply --check "$PATCH"
echo "snapshot campaign complete; protected source diff empty; patch reapplies"
