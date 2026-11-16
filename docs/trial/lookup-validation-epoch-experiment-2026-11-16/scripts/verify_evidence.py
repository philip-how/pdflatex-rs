#!/usr/bin/env python3
"""Verify the retained lookup-validation attribution bundle.

Usage: verify_evidence.py BUNDLE_DIR

Checks the self-excluding MANIFEST.sha256, the retained raw counters, the exact
duplicate-key counts, the helper pins, the temporary patch and the protected
source tree.  It does not rebuild or rerun the engine.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

PROTECTED = ["crates", "scripts", "bench", "Cargo.toml", "Cargo.lock", "vendor", ".cargo"]
BASE = "deed58be695c31365e98f378e5cfd48b50bf975a"
CRATES_TREE = "1d04032fdb2a093a0d6be03b6ad27a04de30d49e"


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def require(condition, message):
    if not condition:
        raise SystemExit(f"FAIL: {message}")


def rows(path):
    return [line.split("\t") for line in path.read_text().splitlines() if line]


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    root = Path(sys.argv[1]).resolve()
    evidence = root / "evidence"

    manifest = root / "MANIFEST.sha256"
    require(manifest.is_file(), "MANIFEST.sha256 missing")
    entries = 0
    for line in manifest.read_text().splitlines():
        digest, rel = line.split("  ", 1)
        path = root / rel
        require(path.is_file(), f"manifest path missing: {rel}")
        require(sha256(path) == digest, f"manifest hash mismatch: {rel}")
        entries += 1
    require(entries > 60, f"manifest too small: {entries}")

    pins = json.loads((root / "instrumentation" / "pins.json").read_text())
    require(pins["base_commit"] == BASE, "base pin")
    require(pins["crates_tree"] == CRATES_TREE, "crates tree pin")
    require(pins["runs"]["taps"] == ["taps1", "taps2", "taps3"], "taps run list")
    require(pins["runs"]["plain"] == ["plain1", "plain2", "plain3"], "plain run list")
    patch = root / pins["instrumentation_patch"]
    require(sha256(patch) == pins["patch_sha256"], "patch hash")
    for helper in pins["helpers"]:
        path = Path(helper["path"])
        require(path.is_file(), f"helper missing: {path}")
        require(path.stat().st_size == helper["size"], f"helper size: {path}")
        require(sha256(path) == helper["sha256"], f"helper hash: {path}")

    for run in ["taps1", "taps2", "taps3", "plain1", "plain2", "plain3"]:
        for tag in ["hyperref-page1", "02010-page25"]:
            require((evidence / run / tag / "admission.tsv").is_file(), f"{run}/{tag} admission")
            passes = rows(evidence / run / tag / "passes.tsv")[0]
            require(len(passes[3].split(",")) == 5, f"{run}/{tag} passes")

    # Exact duplicate keys are deterministic for each captured readset.
    expected = {
        "hyperref-page1": (124, 56, 68),
        "02010-page25": (294, 173, 121),
    }
    for tag, (total, unique, duplicates) in expected.items():
        lookups = rows(evidence / "taps1" / tag / "lookups.tsv")
        require(len(lookups) == total, f"{tag} lookup rows")
        keys = {
            (row[3], row[4], row[5], row[6], row[7]) for row in lookups
        }
        require(len(keys) == unique, f"{tag} unique exact keys")
        require(total - len(keys) == duplicates, f"{tag} duplicate events")
        duplicate_line = [
            row for row in rows(evidence / "taps1" / tag / "duplicates.tsv") if row[0] == "exact"
        ][0]
        require(int(duplicate_line[2]) == unique, f"{tag} duplicate report unique")
        require(int(duplicate_line[3]) == duplicates, f"{tag} duplicate report events")

    for tag, observations in {"hyperref-page1": 654, "02010-page25": 8693}.items():
        require(
            len(rows(evidence / "taps1" / tag / "observations.tsv")) == observations,
            f"{tag} observation inventory",
        )

    analysis = (evidence / "analysis.txt").read_text()
    for needle in [
        "gross x2=1.348 ms (4.34%)",
        "strict x2=1.123 ms (3.61%)",
        "gross x2=2.581 ms (3.66%)",
        "strict x2=1.809 ms (2.57%)",
        "duplicate_events=68 (54.8%)",
        "duplicate_events=121 (41.2%)",
    ]:
        require(needle in analysis, f"analysis missing: {needle}")

    git_check = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        cwd=root,
        check=False,
        capture_output=True,
    )
    if git_check.returncode == 0:
        repo_root = Path(git_check.stdout.decode().strip())
        tree = subprocess.run(
            ["git", "rev-parse", "HEAD:crates"],
            cwd=repo_root,
            check=False,
            capture_output=True,
        )
        require(tree.stdout.decode().strip() == CRATES_TREE, "reviewed crates tree changed")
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
    print(
        f"OK: {entries} manifest entries, 3+3 runs, exact duplicate keys 68/124 and 121/294, "
        f"helpers, patch and protected tree verified"
    )


if __name__ == "__main__":
    main()
