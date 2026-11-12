#!/bin/sh
# Stage-2 reference-only corpus intake, 2026-11-13.
# Pinned official arXiv sources + pinned pdfLaTeX reference.  No native engine,
# no harness/engine edits, no source patching.  Raw evidence stays under /home.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-b8198a67
HERE="$ROOT/docs/trial/corpus-expansion-stage2-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 0. Pinned reference provenance (no native binary is used or hashed).
pdflatex --version | head -2
readlink -f "$(which pdflatex)" | xargs sha256sum
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --stat 38ee842..HEAD -- crates Cargo.toml Cargo.lock vendor scripts bench/texbench

# 1. Download/extract the first 20 distinct metadata-candidate IDs and pin
#    archive SHA-256 + source tree SHA-256.  Sequential, 3 s between requests.
python3 "$HERE/reference_inventory.py" fetch --delay 3 \
  arxiv-2611.14517 arxiv-2611.14465 arxiv-2611.14469 arxiv-2611.14480 arxiv-2611.14043 \
  arxiv-2611.14486 arxiv-2611.14369 arxiv-2611.14440 arxiv-2611.14477 arxiv-2611.14003 \
  arxiv-2611.14464 arxiv-2611.14011 arxiv-2611.14399 arxiv-2611.14333 arxiv-2611.14123 \
  arxiv-2611.14248 arxiv-2611.13485 arxiv-2611.14483 arxiv-2611.14125 arxiv-2611.14515

# 2. Pin the official arXiv license URL/identifier and primary subject.
python3 "$HERE/reference_inventory.py" metadata --delay 2 \
  arxiv-2611.14517 arxiv-2611.14465 arxiv-2611.14469 arxiv-2611.14480 arxiv-2611.14043 \
  arxiv-2611.14486 arxiv-2611.14369 arxiv-2611.14440 arxiv-2611.14477 arxiv-2611.14003 \
  arxiv-2611.14464 arxiv-2611.14011 arxiv-2611.14399 arxiv-2611.14333 arxiv-2611.14123 \
  arxiv-2611.14248 arxiv-2611.13485 arxiv-2611.14483 arxiv-2611.14125 arxiv-2611.14515

# 3. Reference-compile the 17 sources that declare pdflatex.  Uses the existing
#    public texbench.prepare (variant=unmodified) and texbench.build.build with
#    REFERENCE, 120 s timeouts, at most 4 passes, BibTeX/makeindex as needed.
python3 "$HERE/reference_inventory.py" compile --timeout 120 --max-passes 4 \
  arxiv-2611.14517 arxiv-2611.14465 arxiv-2611.14469 arxiv-2611.14480 arxiv-2611.14043 \
  arxiv-2611.14486 arxiv-2611.14440 arxiv-2611.14003 arxiv-2611.14464 arxiv-2611.14011 \
  arxiv-2611.14333 arxiv-2611.14123 arxiv-2611.14248 arxiv-2611.13485 arxiv-2611.14483 \
  arxiv-2611.14125 arxiv-2611.14515

# 4. Re-verify every pinned archive and extracted tree after processing.
python3 "$HERE/reference_inventory.py" verify

# 5. Cheap replay of one small reference-ready case (5 pages, 3 passes, BibTeX)
#    in a fresh directory; compares PDF, final aux and pass count exactly.
python3 "$HERE/reference_inventory.py" replay arxiv-2611.14043 --timeout 120

# 6. Independent audit: every ready case has zero fatal log lines, an
#    Output-written line, matching PDF hash, and prepared tree == source tree.
python3 - "$HERE/source-lock.json" "$HERE/reference-results.json" <<'PY'
import json, hashlib, sys
from pathlib import Path
lock = json.loads(Path(sys.argv[1]).read_text())
cases = {c["id"]: c for c in json.loads(Path(sys.argv[2]).read_text())["cases"]}
for item in lock["items"]:
    if item["status"] != "reference_ready":
        continue
    case = cases[item["id"]]
    log = Path(case["reference_log"]).read_text(errors="replace")
    assert not [x for x in log.splitlines() if x.startswith("!") or "Fatal error occurred" in x]
    assert any(x.startswith("Output written on") for x in log.splitlines())
    assert hashlib.sha256(Path(case["pdf"]).read_bytes()).hexdigest() == case["pdf_sha256"]
    assert case["preparation"]["prepared_tree_sha256"] == item["filetree_sha256"]
    print(item["id"], "audit ok")
PY

# 7. Raw evidence hash manifest (archives, trees, pass logs, PDFs, replay).
cd "$CACHE"
find downloads sources reference-work logs -type f ! -path logs/raw-sha256.txt -print0 | sort -z | \
  xargs -0 sha256sum > logs/raw-sha256.txt
sha256sum logs/raw-sha256.txt
