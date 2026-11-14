#!/bin/sh
# Reproduction commands for docs/trial/v7-package-readiness-2026-11-14.
# Diagnostic only.  No retained binary/format/evidence is modified.
set -eu

REPO=/home/philip/.t3/worktrees/latex-rs/t3-60f993d8-94f8c1cf7d77da56
BASE=/var/tmp/v7-package-readiness-2026-11-14
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
CLI=/var/tmp/v7-f1-manager-target/debug/lrs-vm
RETAINED_HELPER=/var/tmp/v7-f1-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
TARGET=/var/tmp/v7-package-readiness-target
EVIDENCE="$REPO/docs/trial/v7-package-readiness-2026-11-14"

# Frozen, no-shell-escape environment used for all runs.
run_env='env -i HOME=/home/philip PATH=/home/philip/.cargo/bin:/usr/bin:/bin TMPDIR=/var/tmp SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1'

# --- native fixture confirmation (rows 1-4: one pass) -----------------------
for n in 1 2 3 4; do
  d="$BASE/repro-native$n"
  rm -rf "$d"; mkdir -p "$d"
  cp "$EVIDENCE/fixtures/row$n-"*.tex "$d/article.tex"
  ( cd "$d" && $run_env "$CLI" -fmt="$FORMAT" -no-shell-escape article.tex )
done

# --- row 5: genuine normal two-pass schedule --------------------------------
d="$BASE/repro-native5"
rm -rf "$d"; mkdir -p "$d/pass1" "$d/pass2"
cp "$EVIDENCE/fixtures/row5-secondpass.tex" "$d/pass1/article.tex"
( cd "$d/pass1" && $run_env "$CLI" -fmt="$FORMAT" -no-shell-escape article.tex )
cp "$EVIDENCE/row5-pass1.aux" "$d/pass2/article.aux"
cp "$EVIDENCE/fixtures/row5-secondpass.tex" "$d/pass2/article.tex"
( cd "$d/pass2" && $run_env "$CLI" -fmt="$FORMAT" -no-shell-escape article.tex )

# --- build the diagnostic test helper into an own target --------------------
# The patch is test-only; the final committed tree does NOT contain it.
cd "$REPO"
git apply "$EVIDENCE/diagnostic.patch"
env CARGO_TARGET_DIR="$TARGET" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 \
  TMPDIR=/var/tmp PATH=/home/philip/.cargo/bin:/usr/bin:/bin \
  cargo test -p lrs-vm --no-run
HELPER="$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644"

# --- natural boundary state, no effects -------------------------------------
# needle is a paragraph word without spaces, so a section heading cannot match.
for n in 1 2 3 4 5; do
  d="$BASE/repro-natural$n"
  rm -rf "$d"; mkdir -p "$d"
  cp "$EVIDENCE/fixtures/row$n-"*.tex "$d/article.tex"
  if [ "$n" = 5 ]; then cp "$EVIDENCE/row5-pass1.aux" "$d/article.aux"; fi
  case "$n" in
    1|5) needle=Firstparagraphuses ;;
    2) needle=actualtext ;;
    3) needle=carries ;;
    4) needle=ordinarypunctuation ;;
  esac
  ( cd "$d" && $run_env LRS_LOADED_ROLE=natural-loaded LRS_NATURAL_NEEDLE="$needle" \
      LRS_LOADED_SOURCE="$d/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
      "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
      --nocapture --test-threads=1 )
done

# --- V7 capture attempts (fresh process; marker diagnostic copies) ----------
for n in 1 2 3 4 5; do
  d="$BASE/repro-capture$n"
  rm -rf "$d"; mkdir -p "$d"
  cp "$EVIDENCE/fixtures/row$n-"*.tex "$d/article.tex"
  if [ "$n" = 5 ]; then cp "$EVIDENCE/row5-pass1.aux" "$d/article.aux"; fi
  ( cd "$d" && $run_env LRS_LOADED_ROLE=capture-edit-loaded \
      LRS_LOADED_SOURCE="$d/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
      LRS_LOADED_CAPSULE="$d/capsule.bin" \
      "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
      --nocapture --test-threads=1 ) || true
done

# --- row 2: one genuine fresh-process edited resume -------------------------
d="$BASE/repro-resume2"
rm -rf "$d"; mkdir -p "$d/clean"
cp "$EVIDENCE/row2-resume/original-source.tex" "$d/article.tex"
( cd "$d" && $run_env LRS_LOADED_ROLE=capture-edit-loaded \
    LRS_LOADED_SOURCE="$d/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    LRS_LOADED_CAPSULE="$d/capsule.bin" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 )
cp "$EVIDENCE/row2-resume/edited-source.tex" "$d/article.tex"
# clean edited pass uses the same source path and the same (nonexistent) aux
( cd "$d/clean" && $run_env LRS_LOADED_ROLE=run \
    LRS_LOADED_SOURCE="$d/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 )
( cd "$d" && $run_env LRS_LOADED_ROLE=resume-edit-loaded \
    LRS_LOADED_SOURCE="$d/article.tex" LRS_LOADED_FORMAT="$FORMAT" \
    LRS_LOADED_CAPSULE="$d/capsule.bin" \
    "$HELPER" --exact checkpoint::tests::loaded_checkpoint_process_helper \
    --nocapture --test-threads=1 )
cmp "$d/article.log" "$d/clean/article.log"
cmp "$d/article.pdf" "$d/clean/article.pdf"
cmp "$d/article.aux" "$d/clean/article.aux"

# --- restore the pre-diagnostic source tree ---------------------------------
git checkout -- \
  crates/lrs-vm/src/checkpoint.rs \
  crates/lrs-vm/src/checkpoint/loaded.rs \
  crates/lrs-vm/src/checkpoint/tests.rs \
  crates/lrs-vm/src/font_expand.rs \
  crates/lrs-vm/src/fonts.rs \
  crates/lrs-vm/src/pdf/font.rs \
  crates/lrs-vm/src/pdf/font_attr.rs \
  crates/lrs-vm/src/pdf/object.rs

# --- verify the committed manifest from a fresh git archive -----------------
tmp=$(mktemp -d /var/tmp/v7-package-manifest.XXXXXX)
git archive HEAD | tar -x -C "$tmp"
( cd "$tmp/docs/trial/v7-package-readiness-2026-11-14" && \
  sha256sum -c MANIFEST.sha256 --ignore-missing --quiet )
rm -rf "$tmp"
