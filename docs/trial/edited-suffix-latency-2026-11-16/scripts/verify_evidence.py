#!/usr/bin/env python3
"""Recompute retained evidence hashes and the self-excluding manifest."""
import hashlib
import json
import sys
from pathlib import Path

BUNDLE = Path(__file__).resolve().parent.parent
EVIDENCE = BUNDLE / "evidence"


def sha(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def rows(name):
    path = EVIDENCE / name
    if not path.exists():
        return []
    return [line.rstrip("\n").split("\t") for line in path.open() if line.strip()]


failures = []

# 1. Representative actual artifact bytes against the automatic artifact table.
artifact_rows = rows("artifacts.tsv")
expected = {}
for row in artifact_rows:
    if len(row) == 5 and row[1] == "oracle-inmemory":
        tag, context, name, length, digest = row
    elif len(row) == 6:
        tag, sample, variant, name, length, digest = row
        context = f"{sample} {variant}"
    else:
        continue
    expected[(tag, context, name)] = (int(length), digest)

mapping = [
    ("expected-inmemory", "oracle-inmemory"),
    ("branch-sample", "sample2 branch"),
    ("second-edit", "second-edit branch"),
]
checked = 0
for directory in sorted((EVIDENCE / "artifacts").iterdir()):
    if not directory.is_dir():
        continue
    for variant, context in mapping:
        target_dir = directory / variant
        if not target_dir.is_dir():
            continue
        for path in sorted(target_dir.iterdir()):
            key = (directory.name, context, path.name)
            if key not in expected:
                failures.append(f"no artifact row for {key}")
                continue
            length, digest = expected[key]
            data = path.read_bytes()
            if len(data) != length or hashlib.sha256(data).hexdigest() != digest:
                failures.append(f"artifact bytes/hash mismatch: {path}")
            checked += 1

# 2. Exactness / guard / publication counters.
sample_rows = rows("samples.tsv")
branches = [row for row in sample_rows if len(row) > 4 and row[3] == "branch"]
tracked = [row for row in sample_rows if len(row) > 4 and row[3] == "clean-tracked"]
untracked = [row for row in sample_rows if len(row) > 4 and row[3] == "clean-untracked"]
if len(branches) != 54 or len(tracked) != 54 or len(untracked) != 54:
    failures.append(f"sample counts: branch={len(branches)} tracked={len(tracked)} untracked={len(untracked)}")
if any(row[9] != "true" for row in branches):
    failures.append("a branch prefix proof is false")
if any(row[10] != "true" for row in branches):
    failures.append("a branch durable-publication proof is false")
if any(row[11] != "true" or row[12] != "true" or row[13] != "true" for row in branches):
    failures.append("a branch exactness/marker row is false")
if any("DIFFER" in "\t".join(row) for row in rows("exactness-sample.tsv")):
    failures.append("exactness-sample.tsv contains DIFFER")
if any("FAIL" in "\t".join(row) for row in rows("guards.tsv")):
    failures.append("guards.tsv contains FAIL")
if any(
    "mismatch" in "\t".join(row) or "unexpected" in "\t".join(row) or "missing" in "\t".join(row)
    for row in rows("committed.tsv")
):
    failures.append("committed.tsv contains a publication problem")
if any(row[2] != row[3] for row in rows("markers.tsv") if len(row) == 4):
    failures.append("marker count differs")
if any(row[-3:] != ["true", "true", "true"] for row in rows("second-edit.tsv")):
    failures.append("second-edit row failed")
if any(row[7] != "true" for row in rows("neutrality.tsv") if len(row) >= 8):
    failures.append("neutrality row not equal")
if any(row[1] != "true" for row in rows("uncommitted.tsv")):
    failures.append("an uncommitted branch changed the durable baseline")
instrumented_neutrality = {tuple(row[0:1] + row[2:8]) for row in rows("neutrality.tsv")}
uninstrumented_neutrality = {tuple(row[0:1] + row[2:8]) for row in rows("neutrality-uninstrumented.tsv")}
if instrumented_neutrality != uninstrumented_neutrality:
    failures.append("instrumented/uninstrumented neutrality hashes differ")

print(f"checked {checked} retained artifact files")

# 3. Pins.
pins_path = BUNDLE / "instrumentation" / "pins.json"
if pins_path.exists():
    pins = json.loads(pins_path.read_text())
    for item in pins["helpers"]:
        path = Path(item["path"])
        if not path.is_file():
            failures.append(f"helper missing: {path}")
        elif sha(path) != item["sha256"]:
            failures.append(f"helper hash changed: {path}")
    format_path = Path(pins["format"]["path"])
    if not format_path.is_file() or sha(format_path) != pins["format"]["sha256"]:
        failures.append("format pin missing/changed")
    patch_path = BUNDLE / "instrumentation" / "instrumentation.patch"
    if sha(patch_path) != pins["patch_sha256"]:
        failures.append("instrumentation patch hash changed")

# 4. Self-excluding manifest.
manifest = BUNDLE / "MANIFEST.sha256"
if manifest.exists():
    listed = 0
    for line in manifest.read_text().splitlines():
        if not line.strip():
            continue
        digest, rel = line.split("  ", 1)
        path = BUNDLE / rel
        if not path.is_file():
            failures.append(f"manifest path missing: {rel}")
        elif sha(path) != digest:
            failures.append(f"manifest hash mismatch: {rel}")
        listed += 1
    print(f"checked {listed} manifest entries")

if failures:
    print("\nFAILURES")
    for failure in failures:
        print(f"- {failure}")
    sys.exit(1)
print("evidence verification OK")
