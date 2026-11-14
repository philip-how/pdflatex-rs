#!/usr/bin/env bash
# Reproduce the paired Phase 0 INITEX event logs.
# Research helper only; does not touch production sources, formats or binaries.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
WORK=${1:-/tmp/opencode/pw-phase0-repro}
REF=${REF:-/home/philip/.cache/latex-rs-font6-ref/bin/pdftex-pristine}
NATIVE=${NATIVE:-/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm}

mkdir -p "$WORK"
cp "$ROOT/PHASE0.tex" "$WORK/t.tex"
cd "$WORK"

# Plain paired runs (no GDB): both must exit 0.
TEXMFCNF=${TEXMFCNF:-/home/philip/.TinyTeX/texmf-dist/web2c} \
TEXMFROOT=${TEXMFROOT:-/home/philip/.TinyTeX} \
  "$REF" -ini -interaction=nonstopmode t.tex > ref-run.log 2>&1
"$NATIVE" -ini t.tex > native-run.log 2>&1

# Paired event logs.
gdb -q -batch -x "$ROOT/ref-events.gdb" --args "$REF" > ref-events.log 2>&1
gdb -q -batch -x "$ROOT/native-events.gdb" --args "$NATIVE" > native-events.log 2>&1

# Destination construction/raw-word focus.
gdb -q -batch -x "$ROOT/ref-dest.gdb" --args "$REF" > ref-dest.log 2>&1
gdb -q -batch -x "$ROOT/native-dest.gdb" --args "$NATIVE" > native-dest.log 2>&1

# One first-hit probe showing the native inline GlueSpec value and caller.
gdb -q -batch -x "$ROOT/native-glue-value.gdb" --args "$NATIVE" > native-glue-value.log 2>&1

sha256sum "$REF" "$NATIVE"
echo "logs in $WORK"
