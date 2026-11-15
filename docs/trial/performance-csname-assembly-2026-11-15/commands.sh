#!/bin/sh
# Reproduction commands for
# docs/trial/performance-csname-assembly-2026-11-15.
# Run from the experiment worktree after `git checkout c25ecb10` (source/test)
# or the docs/evidence commit on top of it.  Binaries, raw timed dirs and logs
# live in HOME caches; the reused cargo target stays in /var/tmp.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp
REPO=${REPO:-$(pwd)}
CACHE=${CSNAME_CACHE:-$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15}
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
BASE_COMMIT=444fe5d3
BASELINE=$HOME/.cache/latex-rs-perf-scanner-buffer-2026-11-15/bin/lrs-vm-candidate
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
DOC=$REPO/docs/trial/performance-csname-assembly-2026-11-15
cd "$REPO"
mkdir -p "$CACHE/bin" "$CACHE/logs"
test -z "$(git status --porcelain crates/lrs-vm/src)"

# 0. Pinned inputs.
sha256sum "$BASELINE" "$FMT" \
  "$HOME/.TinyTeX/bin/x86_64-linux/pdftex" \
  "$HOME/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt" \
  "$REPO/crates/lrs-vm/src/expand.rs"

# 1. First ordinary release from the exact final source.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  >"$CACHE/logs/build-final-first.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate-first"
sha256sum "$CACHE/bin/lrs-vm-candidate-first"

# 2. Untimed counter builds.  Both patches apply to clean checkouts of
#    444fe5d3; the candidate patch also contains the production change.
#    The module is copied explicitly, never included in a patch.  Restore the
#    committed source before any ordinary build.
(
  restore_counter_source() {
    git -C "$REPO" checkout HEAD -- crates/lrs-vm/src
    rm -f "$REPO/crates/lrs-vm/src/csnamecount.rs"
  }
  trap restore_counter_source EXIT
  for variant in base candidate; do
    git -C "$REPO" checkout "$BASE_COMMIT" -- crates/lrs-vm/src
    git -C "$REPO" apply "$DOC/evidence/instrumentation/$variant.patch"
    cp "$DOC/evidence/instrumentation/csnamecount.rs" \
       "$REPO/crates/lrs-vm/src/csnamecount.rs"
    CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
      CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
      >"$CACHE/logs/build-counter-$variant.log" 2>&1
    cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-counter-$variant"
  done
)
test -z "$(git status --porcelain crates/lrs-vm/src)"

# 3. Untimed counter runs (csname fixture + both real documents).
python3 "$DOC/count_csname.py" >"$CACHE/logs/counters.out" 2>&1
cp "$CACHE/counters/summary.json" "$DOC/evidence/counters/summary.json"

# 4. Rebuild the ordinary release after the counter run and prove identity.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  >"$CACHE/logs/build-final-rebuilt.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate"
cmp "$CACHE/bin/lrs-vm-candidate-first" "$CACHE/bin/lrs-vm-candidate"
sha256sum "$CACHE/bin/lrs-vm-candidate"

# 5. Paired timed campaign: primary n=7 all rows, then one replication.
LRS_WORKTREE="$REPO" python3 "$DOC/bench_csname_assembly.py" \
  >"$CACHE/logs/bench-primary.out" 2>&1
CSNAME_TAG=repl LRS_WORKTREE="$REPO" python3 "$DOC/bench_csname_assembly.py" \
  arxiv-2611.14493 arxiv-2401.02010 long gx macro-csname macro-ifx \
  >"$CACHE/logs/bench-repl.out" 2>&1

# 6. New differential trace and focused existing csname/edef traces.
LRS_VM="$CACHE/bin/lrs-vm-candidate" scripts/vm-diff.sh \
  crates/lrs-vm/tests/trace/03-expansion-csname-bytes.tex
for t in 03-expansion-csname 02-macros-byte-names \
         04-conditionals-ifincsname 08-etex-ifcsname 07-edef-protected \
         07-edef-expand 03-expansion-case-active; do
  LRS_VM="$CACHE/bin/lrs-vm-candidate" scripts/vm-diff.sh \
    "crates/lrs-vm/tests/trace/$t.tex"
done

# 7. Untimed byte/gate/font/CMap/aux/status verification.
LRS_WORKTREE="$REPO" python3 "$DOC/verify_csname_assembly.py" \
  >"$CACHE/logs/verify.out" 2>&1

# 8. One full native suite at the stable final source.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp CARGO_INCREMENTAL=0 \
  cargo test -j1 -p lrs-vm -p lrs-kpse \
  >"$CACHE/logs/full-suite.out" 2>&1

# 9. Self-excluding evidence manifest, verified from a fresh git archive.
( cd "$DOC" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z |
  xargs -0 sha256sum > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256 >/dev/null )
sha256sum "$DOC/MANIFEST.sha256"
ARCHIVE=/var/tmp/csname-assembly-archive-verify
rm -rf "$ARCHIVE"
mkdir -p "$ARCHIVE"
git archive HEAD | tar -x -C "$ARCHIVE"
( cd "$ARCHIVE/docs/trial/performance-csname-assembly-2026-11-15" &&
  sha256sum -c MANIFEST.sha256 >/dev/null && echo "fresh archive manifest OK" )
