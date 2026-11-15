#!/usr/bin/env python3
"""Recompute the retained snapshot-core evidence from actual bytes.

Usage: verify_evidence.py [EVIDENCE_DIR]

The checked-in `evidence/` directory contains the machine-derived TSVs.  The
raw artifact/baseline/terminal bytes are retained next to them at
/var/tmp/lrs-snapshot-evidence-2026-11-16; pass that directory to verify the
checked-in rows.  Nothing is normalized: every length/hash is recomputed.
"""

import hashlib
import os
import sys
from collections import defaultdict

EXPECTED_REFUSALS = {
    "commit-before-run",
    "run-after-finish",
    "snapshot-not-paused",
    "active-checkpoint-guard",
    "native-handle",
    "different-session",
    "live-clock",
    "forward-terminal",
    "commit-fatal",
    "fatal-or-done-state",
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def fail(message):
    raise SystemExit("FAIL: " + message)


def read_tsv(path):
    rows = []
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            line = line.rstrip("\n")
            if line:
                rows.append(line.split("\t"))
    return rows


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "evidence"
    )
    artifacts = read_tsv(os.path.join(root, "artifacts.tsv"))
    exactness = read_tsv(os.path.join(root, "exactness.tsv"))
    terminals = read_tsv(os.path.join(root, "terminal.tsv"))
    baselines = read_tsv(os.path.join(root, "baselines.tsv"))
    refusals = read_tsv(os.path.join(root, "refusals.tsv"))

    groups = defaultdict(list)
    for tag, boundary, variant, name, length, digest in artifacts:
        path = os.path.join(root, "artifacts", tag, boundary, variant, name)
        if not os.path.isfile(path):
            fail(f"missing artifact {path}")
        data = open(path, "rb").read()
        if len(data) != int(length):
            fail(f"{path}: length {len(data)} != {length}")
        if sha256(data) != digest:
            fail(f"{path}: hash mismatch")
        groups[(tag, boundary, variant)].append((name, int(length), digest))

    if len(exactness) != len(groups):
        fail(f"exactness rows {len(exactness)} != artifact groups {len(groups)}")
    for tag, boundary, variant, length, digest in exactness:
        rows = groups.get((tag, boundary, variant))
        if rows is None:
            fail(f"missing artifact group {tag}/{boundary}/{variant}")
        framed = b"".join(
            name.encode() + b"\0" + bytes.fromhex(artifact_hash) + b"\n"
            for name, _, artifact_hash in rows
        )
        if sum(size for _, size, _ in rows) != int(length):
            fail(f"{tag}/{boundary}/{variant}: union length mismatch")
        if sha256(framed) != digest:
            fail(f"{tag}/{boundary}/{variant}: union hash mismatch")

    for tag, boundary, variant, length, digest in terminals:
        path = os.path.join(root, "terminal", tag, boundary, f"{variant}.bin")
        if not os.path.isfile(path):
            fail(f"missing terminal {path}")
        data = open(path, "rb").read()
        if len(data) != int(length) or sha256(data) != digest:
            fail(f"{path}: terminal length/hash mismatch")

    for tag, boundary, rel, length, mtime_ns, digest in baselines:
        path = os.path.join(root, "baselines", tag, rel)
        if not os.path.isfile(path):
            fail(f"missing baseline {path}")
        data = open(path, "rb").read()
        if len(data) != int(length) or sha256(data) != digest:
            fail(f"{path}: baseline byte identity mismatch")
        actual_mtime = os.stat(path).st_mtime_ns
        if actual_mtime != int(mtime_ns):
            fail(f"{path}: baseline mtime {actual_mtime} != {mtime_ns}")

    categories = {row[0] for row in refusals}
    if not EXPECTED_REFUSALS <= categories:
        fail(f"missing refusals: {sorted(EXPECTED_REFUSALS - categories)}")
    if any(row[1] != "refused" for row in refusals):
        fail("a refusal row was not a refusal")

    print(
        f"OK artifacts={len(artifacts)} groups={len(groups)} "
        f"terminals={len(terminals)} baselines={len(baselines)} "
        f"refusals={len(refusals)}"
    )


if __name__ == "__main__":
    main()
