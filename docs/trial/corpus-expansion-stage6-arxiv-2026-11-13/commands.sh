#!/bin/sh
# Stage-6 arXiv reference-only corpus intake, 2026-11-13.
# NEW official arXiv metadata catalogue; the original 100-entry metadata
# catalogue is exhausted and is NOT recounted here.  Official arXiv source
# archives + pinned pdfLaTeX reference only.  No native engine, format build,
# engine test, corpus gate, target comparison, performance run or review.
# No harness/engine/Cargo/vendor/script/golden/normalizer/package edit, no
# package install, no source patch, no alternate main.
#
# Actual UTC at launch: 2026-11-13T19:31:32Z (Friday, paid window open).
# MANAGER-NOTES.md records the one-time pause at
# 2026-11-16T00:55:00.000Z, scheduled-task:
# 75b3d8e5-e3ff-45ee-bf56-ee5278c612be, bound to manager thread
# c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47.  No launch occurred inside a blocked
# paid window.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-44ce5a4d
HERE="$ROOT/docs/trial/corpus-expansion-stage6-arxiv-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 0. Pinned reference provenance and unchanged harness surface.
date -u +%Y-%m-%dT%H:%M:%SZ
pdflatex --version | head -2
readlink -f "$(which pdflatex)" | xargs sha256sum
sha1sum "$(readlink -f "$(which pdflatex)")"
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --stat e7059e60315993943feaa1fd045cbcbf3221491e..HEAD -- \
  crates Cargo.toml Cargo.lock vendor scripts bench/texbench
sha256sum \
  "$ROOT"/docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage5-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage1-2026-11-13/candidates.json \
  "$ROOT"/bench/texbench/corpus/sources.lock.json

# 1. Build the NEW official arXiv metadata inventory from a fixed API query
#    (cat:math.GM, submitted 2023-01-01..2023-03-31, submitted-date ascending,
#    40 metadata entries) and select the first 30 de-duplicated IDs once,
#    before any source download/compile.  Dedup basis: stage-1..5 locks,
#    class-breadth lock, the original 100-entry catalogue and the eight
#    original papers, normalizing arXiv versions to the same document.
python3 "$HERE/reference_inventory.py" inventory

# 2. Pre-register the 30 selected IDs in source-lock.json before download.
python3 "$HERE/reference_inventory.py" init

# 3. Download/extract the 30 official arXiv source archives sequentially.
#    Limits enforced before download/extract: 20 MiB per archive, 100 MiB
#    compressed aggregate, 2 GiB extracted aggregate; stop and record
#    remaining selected IDs as limit_skipped on the first cap violation.
python3 "$HERE/reference_inventory.py" fetch --delay 2.5

# 4. Pin official abs-page metadata bytes/hashes/categories/licenses.
python3 "$HERE/reference_inventory.py" metadata --delay 1.2

# 5. Make PDF-only and ambiguous-main reasons explicit; never call them
#    compiler failures and never patch a source or pick an alternate main.
python3 "$HERE/reference_inventory.py" reclassify

# 6. Reference-compile the pdflatex-declared and no-README pristine sources
#    with the pinned pdfLaTeX, no shell escape, 120 s timeouts and at most
#    4 passes.  BibTeX/makeindex/biber only if requested and installed.
#    Every pass retains all 11 auxiliary suffixes' presence plus exact
#    bytes/hashes, engine log bytes/hash/timing, external-tool outputs,
#    source-owned .bbl provenance, and final PDF bytes/hash.
python3 "$HERE/reference_inventory.py" compile --timeout 120 --max-passes 4

# 7. Re-label stored compile failures by the first actual missing resource;
#    no recompile, no retry, no reinterpretation of ready cases.
python3 "$HERE/reference_inventory.py" refine-failures

# 8. Re-verify every archive, source tree, prepared tree, per-pass auxiliary
#    file, external output, log and PDF hash after the runs.
python3 "$HERE/reference_inventory.py" verify

# 9. Replay ONE cheapest ready case in a fresh directory and compare the exact
#    pass schedule, EVERY auxiliary hash, tool count, archive/tree/prepared
#    and PDF hashes.  No batch repeat, no old-case rerun.
python3 "$HERE/reference_inventory.py" replay --timeout 120

# 10. Verify again after replay.
python3 "$HERE/reference_inventory.py" verify

# 11. Independent ready-case audit: zero fatal log lines, Output-written line,
#     nonempty PDF hash, converged aux, pristine prepared tree.
python3 - "$HERE/source-lock.json" "$HERE/reference-results.json" <<'PY'
import hashlib, json, sys
from pathlib import Path
sys.path.insert(0, "bench/texbench")
from texbench.corpus import tree_digest
lock = json.loads(Path(sys.argv[1]).read_text())
results = json.loads(Path(sys.argv[2]).read_text())
cases = {c["id"]: c for c in results["cases"]}
for item in lock["items"]:
    if item["status"] != "reference_ready":
        continue
    case = cases[item["id"]]
    log = Path(case["reference_log"]).read_text(errors="replace")
    assert not [x for x in log.splitlines()
                if x.startswith("!") or "Fatal error occurred" in x]
    assert any(x.startswith("Output written on") for x in log.splitlines())
    pdf = Path(case["pdf"])
    assert pdf.is_file() and pdf.stat().st_size > 0
    assert hashlib.sha256(pdf.read_bytes()).hexdigest() == case["pdf_sha256"]
    assert case["converged"] and case["pages"] > 0
    assert case["warnings_count"] >= len(case["warnings"])
    prepared = Path(case["reference_work"]) / "prepared"
    assert tree_digest(prepared) == case["preparation"]["prepared_tree_sha256"]
    assert case["preparation"]["prepared_tree_sha256"] == item["filetree_sha256"]
    assert case["preparation"]["variant"] == "unmodified"
    assert not case["preparation"]["compile_fixes"]
    assert not case["preparation"]["replacements"]
    assert not case["preparation"]["converted_eps"]
    assert not case["preparation"]["latin_modern_injected"]
    print(item["id"], "audit ok")
PY

# 12. Raw evidence hash manifest, explicitly excluding the manifest itself.
#     Re-run after all cache writes; verify every listed hash.
cd "$CACHE"
find downloads sources reference-work logs replay-* -type f \
  ! -path logs/raw-sha256.txt -print0 2>/dev/null | sort -z | \
  xargs -0 sha256sum > logs/raw-sha256.txt
sha256sum -c logs/raw-sha256.txt >/dev/null
sha256sum logs/raw-sha256.txt

# 13. Hash the small committed manifest/helper set (the report is not hashed
#     here to avoid a self-referential report hash).
cd "$HERE"
sha256sum source-lock.json reference-results.json commands.sh \
  reference_inventory.py new-catalogue-metadata.json
