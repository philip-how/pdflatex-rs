#!/bin/sh
# Middle-delimiter + Type 1 RD separator union replay, 2026-11-13.
# Branch: t3/integrate-middle-type1-features (own explicit feature branch).
# Trial base: dab4fe1.  Feature parents: 0cbe67a (middle), 81547c8 (RD).
# Actual UTC at launch: 2026-11-13T22:45Z (Friday, paid window open).
# ONE-TIME pause verified enabled/bound: scheduled-task:75b3d8e5-e3ff-45ee-
# bf56-ee5278c612be, nextRunAt=2026-11-16T00:55:00.000Z.  Hard stop there.
# No launch occurred inside a blocked paid window.  No subagent, PR, review,
# new worktree, main/trial/master/sibling push, package install or source edit.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-0ed35e19
RAW="$HOME/.cache/latex-rs-build-tmp/middle-type1-union-2026-11-13"
TARGET="$HOME/.cache/latex-rs-build-tmp/middle-type1-union-target"
UNION="$TARGET/debug/lrs-vm"
MIDDLE_BIN="$HOME/.cache/latex-rs-build-tmp/etex-middle-target/debug/lrs-vm"
MIDDLE_FMT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
OLD_FMT="$HOME/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt"
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export CARGO_TARGET_DIR="$TARGET"
export TMPDIR=/var/tmp

date -u +%Y-%m-%dT%H:%M:%SZ
cd "$ROOT"

# 0. Pins: retained artifacts are read-only and must not be overwritten.
sha256sum \
  "$MIDDLE_BIN" "$HOME/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm" \
  "$MIDDLE_FMT" "$OLD_FMT" \
  "$HOME/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13/logs/raw-sha256.txt" \
  "$HOME/.cache/latex-rs-build-tmp/corpus-stage7-native-pilot-2026-11-13/raw-sha256.txt"

# 1. Exact --no-ff feature merges on the trial base.
git merge --no-ff --no-edit 0cbe67a9262da5c1588a8a9db3d9f31260e00fab
git merge --no-ff --no-edit 81547c8ebf3b2c1740e1ad172311aca38099a4a7
git log -1 --format='%H %P'
git merge-base --is-ancestor 0cbe67a9262da5c1588a8a9db3d9f31260e00fab HEAD
git merge-base --is-ancestor 81547c8ebf3b2c1740e1ad172311aca38099a4a7 HEAD

# 2. Additivity / byte-identity to owning parents.
git diff --name-only 0cbe67a9262da5c1588a8a9db3d9f31260e00fab..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src Cargo.toml Cargo.lock vendor
git diff --name-only 81547c8ebf3b2c1740e1ad172311aca38099a4a7..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src Cargo.toml Cargo.lock vendor
git diff --diff-filter=D --name-only \
  0cbe67a9262da5c1588a8a9db3d9f31260e00fab..HEAD -- crates/lrs-vm/tests
git diff --name-status dab4fe1..HEAD -- crates/lrs-vm/tests

# 3. One coherent full Rust suite, fresh HOME target, jobs 1.
cargo test -j1 -p lrs-vm -p lrs-kpse > "$RAW/full-suite.log" 2>&1
# Measured: 554 passed, 0 failed, 25 ignored.

# 4. Both new ignored real-format middle probes against the reused genuine
#    middle format.
LRS_REAL_FORMAT="$MIDDLE_FMT" cargo test -j1 -p lrs-vm --test etex_middle \
  -- --ignored --nocapture > "$RAW/etex-middle-ignored.log" 2>&1

# 5. RD real-font PDF/program regression (also already inside the full suite).
cargo test -j1 -p lrs-vm --test pdf_shipout \
  pdf_type1_rd_separator_keeps_leading_space_charstrings -- --nocapture \
  > "$RAW/rd-real-font-test.log" 2>&1

# 6. Format reuse controls: middle primitive set byte-identical to the middle
#    parent binary; genuine middle format loads with \middle defined; the old
#    schema-33 format still loads with \middle undefined; both formats
#    unchanged before/after.
"$UNION" --list-primitives > "$RAW/primitives-union.txt"
"$MIDDLE_BIN" --list-primitives > "$RAW/primitives-middle.txt"
diff -u "$RAW/primitives-middle.txt" "$RAW/primitives-union.txt"
mkdir -p "$RAW/format-controls/old" "$RAW/format-controls/middle"
printf '\\documentclass{article}\n\\begin{document}\n\\typeout{MIDDLE-DEFINED=\\ifdefined\\middle YES\\else NO\\fi}\nformat control.\n\\end{document}\n' \
  > "$RAW/format-controls/probe.tex"
cp "$RAW/format-controls/probe.tex" "$RAW/format-controls/old/probe.tex"
cp "$RAW/format-controls/probe.tex" "$RAW/format-controls/middle/probe.tex"
( cd "$RAW/format-controls/old" && SOURCE_DATE_EPOCH=946684800 \
  FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp \
  "$UNION" -fmt="$OLD_FMT" -no-shell-escape -interaction=nonstopmode probe.tex \
  > stdout.txt 2> stderr.txt; echo "exit=$?" > status.txt )
( cd "$RAW/format-controls/middle" && SOURCE_DATE_EPOCH=946684800 \
  FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp \
  "$UNION" -fmt="$MIDDLE_FMT" -no-shell-escape -interaction=nonstopmode probe.tex \
  > stdout.txt 2> stderr.txt; echo "exit=$?" > status.txt )

# 7. Actual papers: pristine source, union binary + middle format, exact
#    reference pass schedule (01700 2, 02010 3), 120 s serial per pass,
#    frozen epoch, no shell escape, no source/tool/bbl/PDF seeding.
python3 docs/trial/middle-type1-union-2026-11-13/run_union_replay.py \
  --ids arxiv-2401.01700 arxiv-2401.02010 --timeout 120
# Measured: both passed; 55 pages / 5 passes / 55 suffix flags /
# 7 present auxiliary byte pairs all equal / 0 TeX errors / 0 tools.

# 8. Explicit public comparer and font-inventory controls on retained bytes.
python3 scripts/pdf-verify.py "$RAW/cases/arxiv-2401.01700/pdf/candidate.pdf" \
  "$RAW/cases/arxiv-2401.01700/pdf/reference.pdf"
python3 scripts/pdf-fonts.py "$RAW/cases/arxiv-2401.01700/pdf/candidate.pdf" \
  "$RAW/cases/arxiv-2401.01700/pdf/reference.pdf"
python3 scripts/pdf-verify.py "$RAW/cases/arxiv-2401.02010/pdf/candidate.pdf" \
  "$RAW/cases/arxiv-2401.02010/pdf/reference.pdf"
python3 scripts/pdf-fonts.py "$RAW/cases/arxiv-2401.02010/pdf/candidate.pdf" \
  "$RAW/cases/arxiv-2401.02010/pdf/reference.pdf"
python3 docs/trial/middle-type1-union-2026-11-13/probe_union_fonts.py \
  "$RAW/cases/arxiv-2401.02010/pdf/reference.pdf" \
  "$RAW/cases/arxiv-2401.02010/pdf/candidate.pdf" \
  "$RAW/cases/arxiv-2401.01700/pdf/reference.pdf" \
  "$RAW/cases/arxiv-2401.01700/pdf/candidate.pdf" > "$RAW/font-inventory.json"

# 9. Immutable reference manifests before/after.
python3 - <<'PY'
import hashlib, os
from pathlib import Path
for label, root, manifest, expected in [
    ("reference-610",
     Path(os.path.expanduser("~/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13")),
     Path(os.path.expanduser("~/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13/logs/raw-sha256.txt")),
     "ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac"),
    ("pilot-617",
     Path(os.path.expanduser("~/.cache/latex-rs-build-tmp/corpus-stage7-native-pilot-2026-11-13")),
     Path(os.path.expanduser("~/.cache/latex-rs-build-tmp/corpus-stage7-native-pilot-2026-11-13/raw-sha256.txt")),
     "9c62c9411324f9e5d38c5cd12dc70b0d05a9920362bf232a7f42c5ff55a8b97a")]:
    lines = [x for x in manifest.read_text().splitlines() if x.strip()]
    bad = []
    for line in lines:
        digest, relative = line.split("  ", 1)
        target = root / relative
        if not target.is_file() or hashlib.sha256(target.read_bytes()).hexdigest() != digest:
            bad.append(relative)
    assert hashlib.sha256(manifest.read_bytes()).hexdigest() == expected
    print(label, "entries", len(lines), "bad", len(bad), bad[:3])
PY

# 10. Rebuild the self-excluded raw evidence manifest.
python3 - "$RAW" <<'PY'
import hashlib, sys
from pathlib import Path
root = Path(sys.argv[1])
entries = []
for path in sorted(root.rglob("*")):
    if path.is_file() and path.name != "raw-sha256.txt":
        entries.append((hashlib.sha256(path.read_bytes()).hexdigest(),
                        path.relative_to(root).as_posix()))
(root / "raw-sha256.txt").write_text(
    "".join(f"{digest}  {relative}\n" for digest, relative in entries))
print("raw entries", len(entries),
      "manifest", hashlib.sha256((root / "raw-sha256.txt").read_bytes()).hexdigest())
PY

# 11. Docs-only delta after evidence commit; push only the explicit feature ref.
git status --porcelain
git diff --stat 40c362dcedc909ba855301cf47204d2af090aecc..HEAD
git push origin t3/integrate-middle-type1-features
git push local-origin t3/integrate-middle-type1-features
