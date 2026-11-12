#!/bin/sh
# Stage-1 corpus expansion: verification and pilot replay.
# Raw sources/evidence stay outside git under /home; only this manifest set is versioned.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-32386d0f
HERE="$ROOT/docs/trial/corpus-expansion-stage1-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage1-2026-11-13
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 1. Verify every extracted pilot source against the committed tree hash.
python3 "$HERE/run_pilot.py" --verify-only

# 2. Verify the pinned arXiv archive bytes against sources.lock.json.
python3 - "$HERE/sources.lock.json" <<'PY'
import hashlib, json, sys
from pathlib import Path
lock = json.loads(Path(sys.argv[1]).read_text())
for item in lock["items"]:
    if not item["archive_path"]:
        continue
    data = Path(item["archive_path"]).read_bytes()
    got = hashlib.sha256(data).hexdigest()
    assert got == item["archive_sha256"], (item["id"], got)
    print(f"{item['id']}: archive sha256 ok")
PY

# 2b. Verify all 23 pinned source trees/files (including reference-unavailable ones).
python3 - "$HERE/sources.lock.json" <<'PY'
import hashlib, json, sys
from pathlib import Path
lock_path = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(lock_path.parents[3] / "bench/texbench"))
from texbench.corpus import tree_digest
lock = json.loads(lock_path.read_text())
for item in lock["items"]:
    path = Path(item["cache_path"])
    got = hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else tree_digest(path)
    assert got == item["filetree_sha256"], (item["id"], got)
print(f"verified all {len(lock['items'])} pinned source trees/files")
PY

# 3. Replay one small pilot case through the existing public texbench runner.
#    Use a fresh output directory; reruns must preserve earlier evidence.
python3 "$HERE/run_pilot.py" \
  --output "$CACHE/replay-elsarticle-$(date +%s)" \
  --ids elsarticle-template-num

# 4. Replay all 13 reference-ready cases (about one minute; writes raw PDFs/logs
#    under /home, not git):
# python3 "$HERE/run_pilot.py" --output "$CACHE/replay-all-$(date +%s)"
