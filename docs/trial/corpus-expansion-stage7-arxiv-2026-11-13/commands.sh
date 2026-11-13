#!/bin/sh
# Stage-7 arXiv reference-only corpus intake, 2026-11-13.
# 30 new SOURCE-intake IDs selected BEFORE download/compile:
#   (A) the 10 metadata-only entries left selected=false in stage 6's pinned
#       40-entry official catalogue;
#   (B) the first 20 new-distinct entries from one fixed official arXiv API
#       query cat:math.DG submitted 2024-01-01..2024-03-31 ascending.
# Official arXiv metadata/source + pinned pdfLaTeX only.  No native engine,
# format build, engine test, corpus gate, target comparison, performance run or
# review.  No harness/engine/Cargo/vendor/script/golden/normalizer/package edit,
# no package install, no source patch, no alternate main, no shell escape.
#
# Actual UTC at launch: 2026-11-13T21:10:25Z (Friday, paid window open).
# MANAGER-NOTES records the one-time pause at 2026-11-16T00:55:00.000Z,
# scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be, bound to manager thread
# c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47.  No launch occurred inside a blocked
# paid window.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-a32e7d41
HERE="$ROOT/docs/trial/corpus-expansion-stage7-arxiv-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 0. Pinned reference provenance and unchanged harness surface.
date -u +%Y-%m-%dT%H:%M:%SZ
pdflatex --version | head -2
readlink -f "$(which pdflatex)" | xargs sha256sum
sha1sum "$(readlink -f "$(which pdflatex)")"
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --stat 5b8d6b4ca1b30d4506222410cf4e9c63fe5732d7..HEAD -- \
  crates Cargo.toml Cargo.lock vendor scripts bench/texbench
sha256sum \
  "$ROOT"/docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage5-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/new-catalogue-metadata.json \
  "$ROOT"/docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage1-2026-11-13/candidates.json \
  "$ROOT"/bench/texbench/corpus/sources.lock.json

# 1. Build the stage-7 metadata inventory: 10 reused stage-6 metadata-only
#    entries + first 20 new-distinct entries of the fixed math.DG 2024Q1 API
#    response.  Dedup normalizes arXiv versions to the same document and uses
#    every stage-1..6 source lock, class breadth, the original 100-entry
#    catalogue, stage 6's full 40-entry metadata catalogue and the eight
#    original papers.  Selection is metadata-only and is written before any
#    source download.
python3 "$HERE/reference_inventory.py" inventory

# 2. Pre-register the exact 30 selected IDs in source-lock.json.
python3 "$HERE/reference_inventory.py" init

# 3. Download/extract official arXiv source archives sequentially.  Caps:
#    20 MiB per archive, 100 MiB compressed aggregate, 2 GiB extracted
#    aggregate.  The first driver version stopped on an unhandled HTTP 404
#    after 9 items (A1-A9); the driver was then fixed to record HTTP/network
#    failures per selected ID and continue.  The first 9 selected
#    statuses were preserved; the remaining 21 IDs were fetched as below.
python3 "$HERE/reference_inventory.py" fetch --delay 1.5
python3 "$HERE/reference_inventory.py" fetch --delay 1.2 \
  arxiv-2302.12767 arxiv-2401.00643 arxiv-2401.00709 arxiv-2401.00720 \
  arxiv-2401.00780 arxiv-2401.00791 arxiv-2401.00838 arxiv-2401.00937 \
  arxiv-2401.00946 arxiv-2401.01034 arxiv-2401.01129 arxiv-2401.01153 \
  arxiv-2401.01338 arxiv-2401.01492 arxiv-2401.01535 arxiv-2401.01688 \
  arxiv-2401.01700 arxiv-2401.02003 arxiv-2401.02010 arxiv-2401.02060 \
  arxiv-2401.02087

# 4. Pin official abs-page metadata bytes/hashes/categories/licenses.
python3 "$HERE/reference_inventory.py" metadata --delay 0.8

# 5. Make PDF-only, HTTP-404 and ambiguous-main reasons explicit.  Never call
#    them compiler failures and never patch a source or pick another main.
python3 "$HERE/reference_inventory.py" reclassify

# 6. Reference-compile pristine sources with the pinned pdfLaTeX, no shell
#    escape, 120 s timeout, 2-4 passes.  BibTeX/makeindex/biber only if
#    actually requested and installed.  All 11 auxiliary suffixes' presence,
#    bytes and hashes, every engine log/timing, every external output and the
#    final PDF are retained per pass.
python3 "$HERE/reference_inventory.py" compile --timeout 120 --max-passes 4

# 7. Re-label stored compile failures from the first actual error line; no
#    recompile, no retry, no reinterpretation of ready cases.
python3 "$HERE/reference_inventory.py" refine-failures
python3 "$HERE/reference_inventory.py" refine-failures

# 8. Recompute the 11-suffix presence maps from each stored per-pass aux set
#    (the first pass-artifact writer used the final work directory, which is
#    not per-pass; only the presence booleans were corrected, no bytes/hashes).
python3 - "$HERE/reference-results.json" <<'PY'
import json, sys
from pathlib import Path
p = Path(sys.argv[1]); r = json.loads(p.read_text())
AUX = ['.aux', '.bcf', '.bbl', '.idx', '.ind', '.lof', '.lot', '.nav', '.out', '.snm', '.toc']
for c in r['cases']:
    for x in c.get('passes_detail', []):
        names = {Path(n).suffix for n in x.get('auxiliary', {})}
        x['auxiliary_suffix_presence'] = {s: (s in names) for s in AUX}
p.write_text(json.dumps(r, indent=1) + "\n")
PY

# 9. Re-verify every archive, source tree, prepared tree, per-pass auxiliary
#    file, external output, log and PDF hash after the runs.
python3 "$HERE/reference_inventory.py" verify

# 10. Replay ONE cheapest stage-7 ready case in a fresh directory.  Exact
#     input/pass schedule/tool count/PDF hash/every aux bytes+hash/output
#     bytes, not the whole batch and not an old case.
python3 "$HERE/reference_inventory.py" replay --timeout 120

# 11. Verify again after replay.
python3 "$HERE/reference_inventory.py" verify

# 12. Independent ready-case audit: 30 selected/30 results accounted, zero
#     fatal log lines, Output-written line, nonempty PDF hash, converged aux,
#     pristine prepared tree, all 11 suffix entries per pass, every byte/hash.
python3 - "$HERE/source-lock.json" "$HERE/reference-results.json" <<'PY'
import hashlib, json, sys
from pathlib import Path
sys.path.insert(0, "bench/texbench")
from texbench.corpus import tree_digest
lock = json.loads(Path(sys.argv[1]).read_text())
results = json.loads(Path(sys.argv[2]).read_text())
cases = {c["id"]: c for c in results["cases"]}
AUX = {'.aux','.toc','.lof','.lot','.out','.bbl','.idx','.ind','.bcf','.nav','.snm'}
assert len(lock['items']) == len(results['cases']) == len(lock['selection']) == 30
assert set(cases) == {i['id'] for i in lock['items']} == {s['id'] for s in lock['selection']}
for item in lock['items']:
    assert item['native_status'] == 'not_run'
    case = cases[item['id']]
    assert case['status'] == item['status']
    if item['status'] != 'reference_ready':
        continue
    log = Path(case['reference_log']).read_text(errors='replace')
    assert not [x for x in log.splitlines() if x.startswith('!') or 'Fatal error occurred' in x]
    assert any(x.startswith('Output written on') for x in log.splitlines())
    pdf = Path(case['pdf'])
    assert pdf.is_file() and pdf.stat().st_size > 0
    assert hashlib.sha256(pdf.read_bytes()).hexdigest() == case['pdf_sha256']
    assert case['converged'] and 1 <= case['passes'] <= 4 and case['pages'] > 0
    assert tree_digest(Path(case['reference_work']) / 'prepared') == case['preparation']['prepared_tree_sha256']
    assert case['preparation']['prepared_tree_sha256'] == item['filetree_sha256']
    assert case['preparation']['variant'] == 'unmodified'
    assert not case['preparation']['compile_fixes']
    assert not case['preparation']['replacements']
    assert not case['preparation']['converted_eps']
    assert not case['preparation']['latin_modern_injected']
    for p in case['passes_detail']:
        assert len(p['auxiliary_suffix_presence']) == 11
        present = {Path(n).suffix for n in p['auxiliary']}
        assert p['auxiliary_suffix_presence'] == {s: (s in present) for s in sorted(AUX)}
        for r in p['auxiliary'].values():
            q = Path(r['path']); assert q.stat().st_size == r['bytes']
            assert hashlib.sha256(q.read_bytes()).hexdigest() == r['sha256']
print('independent audit ok: 30 accounted,', sum(1 for x in cases.values() if x['status']=='reference_ready'), 'ready')
PY

# 13. Raw evidence hash manifest, explicitly excluding the manifest itself.
cd "$CACHE"
find downloads sources reference-work logs replay-* -type f \
  ! -path logs/raw-sha256.txt -print0 2>/dev/null | sort -z | \
  xargs -0 sha256sum > logs/raw-sha256.txt
sha256sum -c logs/raw-sha256.txt >/dev/null
sha256sum logs/raw-sha256.txt

# 14. Hash the small committed artifact set (report excluded to avoid a
#     self-referential report hash).
cd "$HERE"
sha256sum source-lock.json reference-results.json commands.sh \
  reference_inventory.py new-catalogue-metadata.json
