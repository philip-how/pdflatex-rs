#!/usr/bin/env python3
"""Verify the retained page-threshold snapshot evidence bundle.

Usage: verify_evidence.py [BUNDLE_DIR]

Checks the self-excluding manifest, paired artifact/exactness evidence, the
three refusal categories, focused/full log counts, pinned helper/test-list
metadata and the recorded source hashes.  Missing absolute /var/tmp helper
paths are reported but do not fail a fresh-archive read; a present helper must
match its pin.  No build, test or timing campaign is run.
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

BASE = "a8e40130663714056fd80afdb883d52731c90b78"
SOURCE_COMMIT = "cfcd31a0013ebda5660c332ff2544fe5a111ce6a"
EXPECTED_SOURCE = {
    "crates/lrs-vm/src/session/mod.rs":
        "61875481c42cebdba00cd5c3528c5d7ba1cc758fa8b760b17b25d76eec69284f",
    "crates/lrs-vm/src/session/snapshot.rs":
        "a31d6a6d75bb77de8ce752f2311ae7e7184e944a821413a2bd29d25de2bfd4aa",
    "crates/lrs-vm/src/session/snapshot_tests.rs":
        "6e3fd47e681004cefc30b0eda5c39450764ebfc970be1d19d25d45db635597c4",
    "crates/lrs-vm/src/session/page_threshold_tests.rs":
        "7a3a378948bcd27bc1aaf1b91198606d85d764c99fdf43c7dedce9bc71ff18be",
}
NEW_TESTS = [
    "page_target_02010_later_page_refusals_keep_owner_and_baseline",
    "page_target_02010_later_pages_exact_edits_and_owner",
    "page_target_beyond_end_finishes_and_publishes_normally",
    "page_target_hyperref_image_import_page_one_control",
    "page_target_one_matches_after_first_shipout_exactly",
    "page_target_rejects_nonpositive_before_touching_prepared_attempt",
]


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def require(condition, message):
    if not condition:
        raise SystemExit(f"FAIL: {message}")


def pairs(rows):
    return {(tag, variant): (total, digest) for tag, _boundary, variant, total, digest in rows}


def main():
    bundle = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parent
    require(bundle.is_dir(), f"missing bundle {bundle}")

    manifest = bundle / "MANIFEST.sha256"
    require(manifest.is_file(), "MANIFEST.sha256 missing")
    entries = 0
    for line in manifest.read_text().splitlines():
        digest, rel = line.split("  ", 1)
        rel = rel.lstrip("./")
        require(rel != "MANIFEST.sha256", "manifest includes itself")
        path = bundle / rel
        require(path.is_file(), f"manifest path missing: {rel}")
        require(sha256(path) == digest, f"manifest hash mismatch: {rel}")
        entries += 1
    require(entries >= 10, f"manifest too small: {entries}")

    evidence = bundle / "evidence"
    exact_rows = [
        line.split("\t")
        for line in (evidence / "exactness.tsv").read_text().splitlines()
        if line
    ]
    require(len(exact_rows) == 22, f"exactness rows != 22: {len(exact_rows)}")
    exact = pairs(exact_rows)
    artifact_rows = [
        line.split("\t")
        for line in (evidence / "artifacts.tsv").read_text().splitlines()
        if line
    ]
    require(len(artifact_rows) == 70, f"artifact rows != 70: {len(artifact_rows)}")
    artifacts = {}
    for tag, boundary, variant, name, length, digest in artifact_rows:
        artifacts[(tag, variant, name)] = (int(length), digest)
        require(boundary.startswith("AfterShippedPages("), "unexpected boundary label")
    for tag in sorted({row[0] for row in exact_rows}):
        require(
            exact[(tag, "expected-edit1")] == exact[(tag, "branch-edit1")],
            f"edit1 exactness mismatch: {tag}",
        )
        if (tag, "expected-edit2") in exact:
            require(
                exact[(tag, "expected-edit2")] == exact[(tag, "branch-edit2")],
                f"edit2 exactness mismatch: {tag}",
            )
        require(
            exact[(tag, "owner-original")] == exact[(tag, "expected-original")],
            f"owner exactness mismatch: {tag}",
        )
        for variant in sorted({key[1] for key in artifacts if key[0] == tag}):
            for name in sorted({key[2] for key in artifacts if key[0] == tag and key[1] == variant}):
                value = artifacts[(tag, variant, name)]
                if variant == "expected-edit1":
                    require(
                        artifacts[(tag, "branch-edit1", name)] == value,
                        f"edit1 artifact mismatch: {tag} {name}",
                    )
                if variant == "expected-edit2":
                    require(
                        artifacts[(tag, "branch-edit2", name)] == value,
                        f"edit2 artifact mismatch: {tag} {name}",
                    )
                if variant == "expected-original":
                    require(
                        artifacts[(tag, "owner-original", name)] == value,
                        f"owner artifact mismatch: {tag} {name}",
                    )
    terminal_rows = (evidence / "terminal.tsv").read_text().splitlines()
    require(len(terminal_rows) == 22, "terminal rows != 22")
    refusals = (evidence / "refusals.tsv").read_text().splitlines()
    require(len(refusals) == 3, "refusal rows != 3")
    for category in [
        "page-threshold-changed-prefix",
        "page-threshold-changed-cached-aux",
        "page-threshold-read-ahead",
    ]:
        require(any(line.startswith(category + "\t") for line in refusals), f"missing refusal {category}")

    focused = (bundle / "logs" / "focused.log").read_text()
    require("running 6 tests" in focused, "focused log count")
    require("6 passed; 0 failed" in focused, "focused result")
    for name in NEW_TESTS:
        require(name in focused, f"focused log missing {name}")

    full = (bundle / "logs" / "full-suite.log").read_text()
    results = re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;", full)
    require(len(results) == 25, f"full result sections != 25: {len(results)}")
    totals = [sum(int(row[i]) for row in results) for i in range(3)]
    require(totals == [693, 0, 66], f"full totals {totals} != [693, 0, 66]")
    for name in NEW_TESTS:
        require(name in full, f"full log missing {name}")

    pins = json.loads((bundle / "helpers" / "pins.json").read_text())
    require(pins["source_commit"] == SOURCE_COMMIT, "source commit pin")
    for helper in pins["helpers"]:
        listed = bundle / helper["test_list"]
        require(listed.is_file(), f"missing test list {listed}")
        require(listed.stat().st_size == helper["test_list_bytes"], f"test list size {listed}")
        require(sha256(listed) == helper["test_list_sha256"], f"test list hash {listed}")
        text = listed.read_text()
        for name in NEW_TESTS:
            require(name in text, f"{listed} missing {name}")
        path = Path(helper["path"])
        if path.is_file():
            require(path.stat().st_size == helper["bytes"], f"helper size {path}")
            require(sha256(path) == helper["sha256"], f"helper hash {path}")
        else:
            print(f"note: helper not present locally, pin retained: {path}")
    for log in pins["logs"].values():
        path = bundle / log["path"]
        require(path.is_file(), f"missing log {path}")
        require(path.stat().st_size == log["bytes"], f"log size {path}")
        require(sha256(path) == log["sha256"], f"log hash {path}")

    repo_root = bundle.parents[2]
    for rel, digest in EXPECTED_SOURCE.items():
        path = repo_root / rel
        if path.is_file():
            require(sha256(path) == digest, f"source hash mismatch: {rel}")
        else:
            print(f"note: source file not present in this archive: {rel}")

    git = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        cwd=bundle,
        check=False,
        capture_output=True,
    )
    if git.returncode == 0:
        changed = subprocess.run(
            [
                "git", "diff", "--name-only", f"{BASE}..{SOURCE_COMMIT}",
                "--", "crates", "scripts", "bench", "Cargo.toml", "Cargo.lock",
                "vendor", ".cargo",
            ],
            cwd=git.stdout.decode().strip(),
            check=False,
            capture_output=True,
        )
        files = [line for line in changed.stdout.decode().splitlines() if line]
        require(
            sorted(files) == sorted(EXPECTED_SOURCE),
            f"protected source scope changed: {files}",
        )
    else:
        print("note: no git work tree; skipped protected-scope check")

    print(
        f"OK: {entries} manifest entries, 22 exactness variants, 70 artifact rows, "
        f"3 refusals, focused 6/6, full 693/0/66 over 25 sections, "
        "helper pins/test lists and source hashes verified"
    )


if __name__ == "__main__":
    main()
