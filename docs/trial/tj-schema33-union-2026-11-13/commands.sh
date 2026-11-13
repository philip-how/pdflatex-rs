#!/bin/sh
# Reproduction commands for the TJ-array grouping x schema-33 verified union.
# Raw outputs are outside git under
# /home/philip/.cache/latex-rs-build-tmp/merge-tj-union-2026-11-13.
set -eu
ROOT=/home/philip/.t3/worktrees/latex-rs/t3-4570e39a
U=/home/philip/.cache/latex-rs-build-tmp/merge-tj-union-2026-11-13
BIN=$ROOT/target/debug/lrs-vm
F33=/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
F32=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export PATH="$HOME/.cargo/bin:$PATH" TMPDIR=/var/tmp

# Merge: --no-ff reviewed TJ tip onto current main, then the docs-only trial
# pickup.  Tested engine/source head is b7a3036; the pickup changes only
# docs/trial/MANAGER-NOTES.md.
git -C "$ROOT" show -s --format='%H %P' b7a3036f4a06ff27e76ebdb419053cf433fc3f6a
git -C "$ROOT" show -s --format='%H %P' beb42a4893722ed1b90ceb2cc0a27078f2f88954
git -C "$ROOT" diff --stat 4120f01f5afa2c474892c56be2ccaa83da552f7a \
  b7a3036f4a06ff27e76ebdb419053cf433fc3f6a

# Source preservation: exact TJ patch and unchanged current schema-33 files.
git -C "$ROOT" diff 059e6e9c7f3c4ad10f7ab0fa59c8f4056f088383 \
  origin/t3/pdf-tj-array-grouping -- crates/lrs-vm/src/pdf/content.rs \
  crates/lrs-vm/src/pdf/shipout.rs | sha256sum
git -C "$ROOT" diff 4120f01f5afa2c474892c56be2ccaa83da552f7a \
  b7a3036f4a06ff27e76ebdb419053cf433fc3f6a -- \
  crates/lrs-vm/src/fonts.rs crates/lrs-vm/src/font_expand.rs \
  crates/lrs-vm/src/snapshot.rs crates/lrs-vm/src/nodes.rs \
  crates/lrs-vm/src/page.rs scripts bench/texbench crates/lrs-vm/tests/pdf/prelude.tex

# Reviewed parent artifacts.
(cd /home/philip/.cache/latex-rs-build-tmp/review-tj-58965b5 && sha256sum -c SHA256SUMS)

# Build and one full suite on the exact union source tree.
( cd "$ROOT" && cargo build -j1 -p lrs-vm ) > "$U/build.log" 2>&1
( cd "$ROOT" && cargo test -j1 -p lrs-vm -p lrs-kpse ) > "$U/full-tests.log" 2>&1

# Format checks: genuine schema 33 loads with runtime alias/lastnode state;
# actual retained schema 32 is type-rejected; no format rebuild.
sha256sum "$BIN" "$F33" "$F32"
( cd "$U/loadcheck" && "$BIN" -no-shell-escape -interaction=nonstopmode -fmt="$F33" load.tex )
( cd "$U/loadcheck" && "$BIN" -no-shell-escape -interaction=nonstopmode -fmt="$F32" load.tex ) || true
"$BIN" --list-primitives > "$U/loadcheck/primitives-union.txt"

# One bounded paper batch: 3 TJ-affected arXiv cases + the two official Tufte
# cases, fresh source-only prepared trees, locked pass schedules, locked
# external bytes, every-pass public AUX snapshots, strict gate and target.
( cd "$U/drivers" && python3 run_tj_recheck.py )
( cd "$U/drivers" && python3 run_tufte_union.py --output "$U/tufte" --timeout 120 )

# Self-excluded raw evidence manifest (written by assemble.py).
( cd "$U" && python3 assemble.py )
