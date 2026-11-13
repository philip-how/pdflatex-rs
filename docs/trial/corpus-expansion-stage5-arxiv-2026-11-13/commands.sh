#!/bin/sh
# Stage-5 arXiv reference-only corpus intake, 2026-11-13.
# Official arXiv source archives + pinned pdfLaTeX reference.  No native engine,
# no harness/engine/Cargo/vendor edit, no package install, no source patch.
# Raw archives, trees, per-pass auxiliary bytes, logs and PDFs stay under /home.
#
# Paid-window provenance at launch: actual UTC recorded in the report (Friday,
# window open).  MANAGER-NOTES.md records the one-time pause at
# 2026-11-16T00:55:00.000Z, scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be,
# bound to manager thread c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47.  No launch
# occurred inside a blocked paid window.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-ad438aa6
HERE="$ROOT/docs/trial/corpus-expansion-stage5-arxiv-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 0. Pinned reference provenance and unchanged harness surface.
date -u +%Y-%m-%dT%H:%M:%SZ
pdflatex --version | head -2
readlink -f "$(which pdflatex)" | xargs sha256sum
sha1sum "$(readlink -f "$(which pdflatex)")"
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --stat 0def38456db46f6093b0569583e86a7e914deede..HEAD -- \
  crates Cargo.toml Cargo.lock vendor scripts bench/texbench
sha256sum "$ROOT"/docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/reference-results.json \
  "$ROOT"/docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/reference_inventory.py

# 1. Pre-register the exact 20 remaining metadata-only IDs and verify dedup
#    against stage-1/2/3/4, class breadth and the eight original papers.  The
#    selection is recorded before any stage-5 archive download.
python3 "$HERE/reference_inventory.py" init

# 2. Download/extract the pre-registered 20 official arXiv archives.
#    Sequential, 3 s between requests, 20 MB per archive, 100 MB cumulative.
python3 "$HERE/reference_inventory.py" fetch --delay 3

# 3. Make PDF-only and ambiguous-main reasons explicit; never call them
#    compiler failures and never patch a source.
python3 "$HERE/reference_inventory.py" reclassify

# 4. Pin the official arXiv subject/license metadata (abs pages).
python3 "$HERE/reference_inventory.py" metadata --delay 2

# 5. Reference-compile the pdflatex-declared pristine sources with 120 s
#    timeouts and at most 4 passes; BibTeX/makeindex only if requested.
#    Every pass's auxiliary bytes/hashes and suffix presence, logs, external
#    output bytes/hashes and exact invocation timings are retained.
python3 "$HERE/reference_inventory.py" compile --timeout 120 --max-passes 4

# 5b. Re-label stored compile failures by the first actual missing resource
#     (class, package, font encoding, image, bib database or conflict); no
#     recompile, no retry, no status reinterpretation of ready cases.
python3 "$HERE/reference_inventory.py" refine-failures

# 6. Re-verify every archive, source tree, prepared tree, per-pass auxiliary
#    file, external output, log and PDF hash after the runs.
python3 "$HERE/reference_inventory.py" verify

# 7. Replay one cheapest ready case in a fresh directory and compare the exact
#    pass schedule, final auxiliary hashes, per-pass auxiliary snapshots,
#    external output hashes and PDF hash.  No batch repeat.
python3 "$HERE/reference_inventory.py" replay --timeout 120

# 8. Verify again after replay.
python3 "$HERE/reference_inventory.py" verify

# 9. Independent ready-case audit: zero fatal log lines, Output-written line,
#    nonempty PDF hash, converged aux, prepared tree equals pristine source.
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

# 10. Raw evidence hash manifest, explicitly excluding the manifest itself.
#     Re-run after all cache writes; verify each listed hash.
cd "$CACHE"
find downloads sources reference-work logs replay-* -type f \
  ! -path logs/raw-sha256.txt -print0 2>/dev/null | sort -z | \
  xargs -0 sha256sum > logs/raw-sha256.txt
sha256sum -c logs/raw-sha256.txt >/dev/null
sha256sum logs/raw-sha256.txt

# 11. Hash the small committed manifest/helper set (the report is not hashed
#     here to avoid a self-referential report hash).
cd "$HERE"
sha256sum source-lock.json reference-results.json commands.sh reference_inventory.py
