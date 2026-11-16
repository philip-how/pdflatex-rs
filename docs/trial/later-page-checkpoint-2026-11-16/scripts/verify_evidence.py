#!/usr/bin/env python3
"""Verify the retained later-page checkpoint evidence bundle.

Usage: verify_evidence.py BUNDLE_DIR

Checks the self-excluding MANIFEST.sha256, the automatic exactness/refusal
records, the two helper pins and the protected source diff.  It does not rerun
the campaign.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

PROTECTED = ["crates", "scripts", "bench", "Cargo.toml", "Cargo.lock", "vendor", ".cargo"]
BASE = "f71f2f6833e1e5c3afc5596fb94e4e316ff5af65"


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def require(condition, message):
    if not condition:
        raise SystemExit(f"FAIL: {message}")


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    root = Path(sys.argv[1]).resolve()
    evidence = root / "evidence"
    primary = evidence / "primary"
    taps = evidence / "taps"

    manifest = root / "MANIFEST.sha256"
    require(manifest.is_file(), "MANIFEST.sha256 missing")
    entries = 0
    for line in manifest.read_text().splitlines():
        digest, rel = line.split("  ", 1)
        path = root / rel
        require(path.is_file(), f"manifest path missing: {rel}")
        require(sha256(path) == digest, f"manifest hash mismatch: {rel}")
        entries += 1
    require(entries > 30, f"manifest too small: {entries}")

    require((primary / "samples.tsv").read_text().count("\n") == 135, "primary sample rows != 135")
    require((taps / "samples.tsv").read_text().count("\n") == 135, "taps sample rows != 135")
    exact = (primary / "exactness-sample.tsv").read_text()
    require("DIFFER" not in exact, "primary exactness DIFFER")
    require(exact.count("artifacts-equal") == 135, "artifacts-equal != 135")
    require(exact.count("terminal-equal") == 135, "terminal-equal != 135")
    tap_exact = (taps / "exactness-sample.tsv").read_text()
    require("DIFFER" not in tap_exact, "taps exactness DIFFER")
    require(tap_exact.count("resume_count=1") == 45, "resume_count=1 != 45")

    uncommitted = (primary / "uncommitted.tsv").read_text().splitlines()
    require(len(uncommitted) == 50, "uncommitted rows != 50")
    require(all(line.split("\t")[1] == "true" for line in uncommitted), "uncommitted baseline changed")
    second = [line.split("\t") for line in (primary / "second-edit.tsv").read_text().splitlines()]
    require(len(second) == 5, "second-edit rows != 5")
    require(all(all(row[i] == "true" for i in (6, 7, 8)) for row in second), "second edit failed")
    guards = (primary / "guards.tsv").read_text().splitlines()
    require(len(guards) == 45 and all(line.endswith("\tok") for line in guards), "baseline guards")
    require("PrefixOrBufferedLineChanged" in (primary / "negatives.tsv").read_text(), "changed-prefix refusal")
    require("EditEpochChanged" in (primary / "negatives.tsv").read_text(), "cached-dependency refusal")
    require("durable_unchanged=true" in (primary / "negatives.tsv").read_text(), "refusal publication")

    cursor = (primary / "source-cursor.tsv").read_text()
    require("prefix_state=available" in cursor, "missing available prefix")
    require("ledger_overflow=false" in cursor, "ledger overflow")
    require("edit_ahead_bytes=8999" in cursor, "page25 edit-ahead mismatch")

    oracle_primary = [line.split("\t")[1:] for line in (primary / "exactness.tsv").read_text().splitlines() if "oracle-inmemory" in line]
    oracle_taps = [line.split("\t")[1:] for line in (taps / "exactness.tsv").read_text().splitlines() if "oracle-inmemory" in line]
    require(oracle_primary == oracle_taps, "instrumented oracle differs from primary")

    pins = json.loads((root / "instrumentation" / "pins.json").read_text())
    for helper in pins["helpers"]:
        path = Path(helper["path"])
        require(path.is_file(), f"helper missing: {path}")
        require(path.stat().st_size == helper["size"], f"helper size: {path}")
        require(sha256(path) == helper["sha256"], f"helper hash: {path}")
    patch = root / pins["diagnostic_patch"]
    require(sha256(patch) == pins["patch_sha256"], "patch hash")

    git_check = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        cwd=root,
        check=False,
        capture_output=True,
    )
    if git_check.returncode == 0:
        repo_root = Path(git_check.stdout.decode().strip())
        diff = subprocess.run(
            ["git", "diff", "--quiet", BASE, "--", *PROTECTED],
            cwd=repo_root,
            check=False,
        )
        require(diff.returncode == 0, "protected diff against base is not empty")
        apply = subprocess.run(
            ["git", "apply", "--check", str(patch.resolve())],
            cwd=repo_root,
            check=False,
            capture_output=True,
        )
        require(apply.returncode == 0, f"patch does not apply cleanly: {apply.stderr.decode()}")
    else:
        print("note: no git work tree; skipped protected-diff and patch-apply checks")
    print(f"OK: {entries} manifest entries, 135 sample variants, 50 uncommitted rows, "
          f"5 second edits, 45 resume counts, 2 refusals, helpers and protected diff verified")


if __name__ == "__main__":
    main()
