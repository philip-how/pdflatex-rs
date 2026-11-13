#!/bin/sh
# Reproduction commands for the letterspacing/schema-33 x lastnodetype union.
# Raw outputs are outside git under /var/tmp/lrs-union-e45894c.
set -eu
ROOT=/home/philip/.t3/worktrees/latex-rs/t3-2ccfddca
U=/var/tmp/lrs-union-e45894c
BIN=$ROOT/target/debug/lrs-vm
F33=/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
F32=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export TMPDIR=/var/tmp

# Merge (already committed): parents 6f4eef6 (lastnode) + 0ed7a0a (reviewed
# letterspacing artifacts); merge head e45894c, no manual conflict resolution.
git -C "$ROOT" show -s --format='%H %P' e45894c133e1237730de896cd07458b74ff70a12

# Source preservation.
git -C "$ROOT" diff --quiet 8011d0ed24e297d645a9e68ce769732179f1f738 e45894c -- \
  crates/lrs-vm/src/fonts.rs crates/lrs-vm/src/font_expand.rs crates/lrs-vm/src/snapshot.rs
git -C "$ROOT" diff --quiet 6f4eef62dbc20ba4b2c93161d35dcf20d38334cd e45894c -- \
  crates/lrs-vm/src/nodes.rs crates/lrs-vm/src/page.rs
git -C "$ROOT" diff 8011d0ed24e297d645a9e68ce769732179f1f738 e45894c -- \
  crates/lrs-vm/src/dump.rs   # exactly the +1 last_node_type reset
git -C "$ROOT" diff 6f4eef62dbc20ba4b2c93161d35dcf20d38334cd e45894c -- \
  crates/lrs-vm/src/scan.rs   # exactly the +1 tagcode line

# Reviewed parent manifest.
( cd "$ROOT/docs/trial/letterspacing-identity-fix-2026-11-13" && sha256sum -c SHA256SUMS )

# Full suite (exact union source tree).
( cd "$ROOT" && PATH="$HOME/.cargo/bin:$PATH" cargo test -j1 -p lrs-vm -p lrs-kpse ) \
  > "$U/full-tests.log" 2>&1

# Python harness, adapter unchanged.
( cd "$ROOT/bench/texbench" && python3 -m unittest discover -s tests ) \
  > "$U/python-tests.log" 2>&1

# Format checks: genuine schema 33 loads; actual retained schema 32 rejects.
sha256sum "$BIN" "$F33" "$F32"
( cd "$U/loadcheck" && "$BIN" -no-shell-escape -interaction=nonstopmode -fmt="$F33" load.tex )
( cd "$U/loadcheck" && "$BIN" -no-shell-escape -interaction=nonstopmode -fmt="$F32" load.tex ) || true
"$BIN" --list-primitives > "$U/loadcheck/primitives-union.txt"

# Focused original alias-load/auto-min repro (binary path only adapted).
( cd "$U/repro" && python3 repro-union.py )

# Official Tufte handout/book and 14468 cross-proof on the union/format 33.
( cd "$U" && python3 run_tufte_union.py --output "$U/tufte" --timeout 120 )
( cd "$U" && python3 run_14468_union.py --output "$U/lastnode" --timeout 120 )

# Evidence hashes (self-excluded manifests).
( cd "$U" && sha256sum -c "$ROOT/docs/trial/letterspacing-schema33-union-2026-11-13/raw-manifest.txt" )
