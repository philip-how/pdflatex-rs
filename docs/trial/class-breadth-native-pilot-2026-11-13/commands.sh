#!/bin/sh
# Five-class native differential pilot, 2026-11-13.  The class-breadth
# reference intake is immutable; this script verifies it, runs the retained
# reviewed native binary on exactly the five reference-ready pristine sources,
# and compares with the public texbench APIs.  Raw candidate evidence stays
# outside git under HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-bed9dbeb
HERE="$ROOT/docs/trial/class-breadth-native-pilot-2026-11-13"
REF=/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/class-breadth-native-pilot-2026-11-13
BINARY=/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: current runtime tree, retained runtime hashes, reference
#    intake hashes and the self-excluded reference raw manifest.  Any mismatch
#    stops before a candidate case runs.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only e7960bc..HEAD -- \
  crates Cargo.toml Cargo.lock vendor scripts
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d
sha256sum "$ROOT"/docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-class-breadth-intake-2026-11-13/reference-results.json \
  "$ROOT"/docs/trial/corpus-class-breadth-intake-2026-11-13/reference_inventory.py \
  "$ROOT"/docs/trial/corpus-class-breadth-intake-2026-11-13/commands.sh
( cd "$REF" && sha256sum -c logs/raw-sha256.txt >/dev/null )

# 1. Cheap primitive diagnostic for the first fatal tufte difference:
#    native pdfshellescape=2 versus reference pdfshellescape=0.  No package,
#    source or format change.  This runs before the pilot so results.json
#    carries the diagnostic summary.
D="$CACHE/diagnostic"
mkdir -p "$D"
cat > "$D/shellescape.tex" <<'EOF'
\documentclass{article}
\begin{document}
\typeout{DIAG:pdfshellescape=\the\pdfshellescape}
\typeout{DIAG:pdftexversion=\the\pdftexversion}
\typeout{DIAG:pdftexrevision=\pdftexrevision}
x
\end{document}
EOF
( cd "$D" && SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
  "$BINARY" -fmt="$FORMAT" -interaction=nonstopmode shellescape.tex \
  > native.txt 2>&1 )
( cd "$D" && SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
  "$BINARY" -no-shell-escape -fmt="$FORMAT" -interaction=nonstopmode shellescape.tex \
  > native-with-no-shell-escape-flag.txt 2>&1 )
( cd "$D" && SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
  /home/philip/.TinyTeX/bin/x86_64-linux/pdflatex -no-shell-escape \
  -interaction=nonstopmode shellescape.tex > reference.txt 2>&1 )
python3 - "$D" "$BINARY" "$FORMAT" <<'PY'
import hashlib, json, pathlib, re, sys
d = pathlib.Path(sys.argv[1])
binary, format_path = sys.argv[2], sys.argv[3]
def h(name): return hashlib.sha256((d / name).read_bytes()).hexdigest()
def n(name): return (d / name).stat().st_size
def value(name, key):
    text = (d / name).read_text(errors="replace")
    return int(re.search(rf"DIAG:{key}=(\d+)", text).group(1))
out = {
 "schema_version": 1,
 "purpose": "Minimal primitive diagnostic for the first fatal difference in the two tufte cases; not a corpus rerun and not a fix.",
 "source": {"path": str(d / "shellescape.tex"), "bytes": n("shellescape.tex"), "sha256": h("shellescape.tex")},
 "native": {"command": [binary, f"-fmt={format_path}", "-interaction=nonstopmode", "shellescape.tex"], "exit": 0, "pdfshellescape": value("native.txt", "pdfshellescape"), "pdftexversion": value("native.txt", "pdftexversion"), "pdftexrevision": value("native.txt", "pdftexrevision"), "log": "native.txt", "log_bytes": n("native.txt"), "log_sha256": h("native.txt")},
 "native_with_no_shell_escape_flag": {"command": [binary, "-no-shell-escape", f"-fmt={format_path}", "-interaction=nonstopmode", "shellescape.tex"], "exit": 0, "pdfshellescape": value("native-with-no-shell-escape-flag.txt", "pdfshellescape"), "note": "the native CLI ignores unknown engine options; behavior is unchanged", "log": "native-with-no-shell-escape-flag.txt", "log_bytes": n("native-with-no-shell-escape-flag.txt"), "log_sha256": h("native-with-no-shell-escape-flag.txt")},
 "reference": {"command": ["/home/philip/.TinyTeX/bin/x86_64-linux/pdflatex", "-no-shell-escape", "-interaction=nonstopmode", "shellescape.tex"], "exit": 0, "pdfshellescape": value("reference.txt", "pdfshellescape"), "pdftexversion": value("reference.txt", "pdftexversion"), "pdftexrevision": value("reference.txt", "pdftexrevision"), "log": "reference.txt", "log_bytes": n("reference.txt"), "log_sha256": h("reference.txt")},
 "environment": {"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1", "TZ": "UTC", "LC_ALL": "C", "TMPDIR": "/var/tmp"},
 "root": "The retained engine reports \\pdfshellescape=2 and cannot be told to report 0 via -no-shell-escape. hardwrap.sty (loaded by tufte-common.def) tests \\ifnum\\pdf@shellescape>0 at line 56 and then executes \\@@input\"|kpsewhich -var-value=max_print_line\" at line 57. The engine has no pipe-input primitive: it reports ! I can't find file `\"|kpsewhich -var-value=max_print_line\"' and stops before page 1. The reference reports 0, skips the pipe and uses the default max_print_line. This is a genuine engine primitive/root difference, not a document or package error.",
 "first_case_effect": ["ctan-tufte-handout pass 1", "ctan-tufte-book pass 1"],
 "not_done": ["no hardwrap/tufte/package/stub/source edit", "no format rebuild", "no reference corpus rerun", "no -shell-escape workaround"]
}
(d / "diagnostic.json").write_text(json.dumps(out, indent=1) + "\n")
PY

# 2. Native differential pilot.  Serial, 120 s per engine pass, fresh
#    source-only workdirs, exact locked 2/3 pass schedules and locked external
#    output bytes.  The native CLI ignores -no-shell-escape; this is recorded,
#    not worked around.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 --force \
  --ids ctan-memoir-trims ctan-tufte-handout ctan-tufte-book \
        ctan-koma-scrlttr2-letter ctan-europecv-template

# 3. Raw evidence checksums, self-excluded, plus the committed summary-only
#    report artifacts.
cd "$CACHE"
find cases diagnostic engine.json reference-verify.json results.json run.log \
  verification.txt -type f ! -name raw-sha256.txt -print0 | \
  sort -z | xargs -0 sha256sum > raw-sha256.txt
sha256sum raw-sha256.txt
sha256sum -c raw-sha256.txt >/dev/null
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/input-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh \
  "$ROOT"/docs/trial/CLASS-BREADTH-NATIVE-PILOT-2026-11-13.md > "$HERE/SHA256SUMS"
sha256sum "$HERE"/SHA256SUMS
