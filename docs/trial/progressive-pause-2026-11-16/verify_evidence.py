#!/usr/bin/env python3
"""Verify the self-excluding progressive-pause evidence packet."""

import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
ERRORS = []


def check(condition, message):
    if not condition:
        ERRORS.append(message)


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def rows(path):
    out = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            out.append(line.split("\t"))
    return out


def keyed(rows_):
    return {
        (row[0], row[1], row[2]): row[3:]
        for row in rows_
    }


def verify_manifest():
    manifest = ROOT / "MANIFEST.sha256"
    if not manifest.is_file():
        ERRORS.append("missing MANIFEST.sha256")
        return
    listed = set()
    for line in manifest.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        expected, name = line.split("  ", 1)
        path = ROOT / name
        listed.add(name)
        check(path.is_file(), f"manifest file missing: {name}")
        if path.is_file():
            check(digest(path) == expected, f"manifest hash mismatch: {name}")
    check("MANIFEST.sha256" not in listed, "manifest includes itself")
    actual = {
        str(path.relative_to(ROOT))
        for path in ROOT.rglob("*")
        if path.is_file() and path.name != "MANIFEST.sha256"
    }
    check(not (actual - listed), f"files absent from manifest: {sorted(actual - listed)}")


def verify_rows():
    exact = keyed(rows(ROOT / "evidence/exactness.tsv"))
    artifact_rows = rows(ROOT / "evidence/artifacts.tsv")
    terminal = keyed(rows(ROOT / "evidence/terminal.tsv"))
    check(len(exact) == 14, f"expected 14 exactness keys, got {len(exact)}")
    check(len(artifact_rows) == 46, f"expected 46 artifact rows, got {len(artifact_rows)}")
    check(len(terminal) == 14, f"expected 14 terminal keys, got {len(terminal)}")

    boundary1 = "AfterShippedPages(ShippedPageTarget(1))"
    boundary10 = "AfterShippedPages(ShippedPageTarget(10))"
    pairs = [
        ("progressive-02010-sequence", boundary1, "expected-original", "owner-original"),
        ("progressive-02010-branch", boundary1, "expected-edit1", "older-branch-edit1"),
        ("progressive-02010-branch", boundary10, "expected-later-edit1", "branch-later-edit1"),
        ("progressive-02010-branch", boundary10, "expected-later-edit2", "branch-later-edit2"),
        ("progressive-hyperref", boundary1, "expected-original", "owner-original"),
        ("progressive-hyperref", boundary1, "expected-edited", "branch-edited"),
    ]
    for tag, boundary, left, right in pairs:
        lk = (tag, boundary, left)
        rk = (tag, boundary, right)
        for label, table in (("exactness", exact), ("terminal", terminal)):
            check(lk in table, f"{label} missing {lk}")
            check(rk in table, f"{label} missing {rk}")
            if lk in table and rk in table:
                check(table[lk] == table[rk], f"{label} pair differs: {lk} vs {rk}")
        # Every artifact file name/length/digest must match within the pair.
        left_art = {
            row[3]: (row[4], row[5])
            for row in artifact_rows
            if (row[0], row[1], row[2]) == lk
        }
        right_art = {
            row[3]: (row[4], row[5])
            for row in artifact_rows
            if (row[0], row[1], row[2]) == rk
        }
        check(bool(left_art), f"artifact rows missing {lk}")
        check(left_art == right_art, f"artifact pair differs: {lk} vs {rk}")
        check(set(left_art) == set(right_art), f"artifact name set differs: {lk} vs {rk}")

    refusals = {
        row[0]: row[1]
        for row in rows(ROOT / "evidence/refusals.tsv")
    }
    for category in [
        "progressive-changed-prefix",
        "progressive-changed-cached-aux",
        "progressive-beyond-end",
        "progressive-equal-or-backward-target",
        "progressive-nonpaused-finished",
    ]:
        check(refusals.get(category) == "refused", f"missing refusal {category}")
    check(len(refusals) == 5, f"expected 5 refusal rows, got {len(refusals)}")


def verify_log(path, expected_passed, expected_failed, expected_ignored, sections=None):
    text = path.read_text(encoding="utf-8")
    results = re.findall(
        r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;",
        text,
    )
    check(bool(results), f"no test result sections in {path.name}")
    passed = sum(int(row[0]) for row in results)
    failed = sum(int(row[1]) for row in results)
    ignored = sum(int(row[2]) for row in results)
    check(
        (passed, failed, ignored) == (expected_passed, expected_failed, expected_ignored),
        f"{path.name}: counts {(passed, failed, ignored)}",
    )
    if sections is not None:
        check(len(results) == sections, f"{path.name}: {len(results)} sections, expected {sections}")
    return passed, failed, ignored, len(results)


def verify_logs():
    focused = verify_log(ROOT / "logs/focused.log", 6, 0, 0)
    old = verify_log(ROOT / "logs/focused-old-neighbors.log", 13, 0, 0)
    full = verify_log(ROOT / "logs/full-suite.log", 699, 0, 66, sections=25)
    check(focused[0] == 6, "focused count")
    check(old[0] == 13, "old-neighbor count")
    check(full[0] == 699, "full-suite count")


def verify_pins():
    pins = json.loads((ROOT / "helpers/pins.json").read_text(encoding="utf-8"))
    check(pins["base"] == "d3a87ba7773a9bf505dfff8e96e11df591a96c64", "base pin")
    check(
        pins["source_commit"] == "35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff",
        "source pin",
    )
    check(
        pins["source_crates"] == "1d04032fdb2a093a0d6be03b6ad27a04de30d49e",
        "crates pin",
    )
    check(
        pins["format"]["sha256"]
        == "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
        "format pin",
    )
    for helper in pins["helpers"]:
        list_name = helper["test_list"]
        list_path = ROOT / list_name
        check(list_path.is_file(), f"missing helper list {list_name}")
        if list_path.is_file():
            names = [
                line.split(": test")[0]
                for line in list_path.read_text(encoding="utf-8").splitlines()
                if line.endswith(": test")
            ]
            check(len(names) == 405, f"{list_name}: {len(names)} named tests")
            check(helper["named_tests"] == 405, f"{list_name}: pin count")
            check(
                digest(list_path) == helper["test_list_sha256"],
                f"{list_name}: hash pin",
            )
    names = set(pins["new_test_names"])
    final_list = (ROOT / "helpers/test-list-final.txt").read_text(encoding="utf-8")
    for name in names:
        check(f"{name}: test" in final_list, f"final list missing {name}")
    check(len(names) == 6, "new-test name count")
    for name, entry in pins["logs"].items():
        log = ROOT / entry["path"]
        check(log.is_file(), f"missing log {entry['path']}")
        if log.is_file():
            check(log.stat().st_size == entry["bytes"], f"{name}: log bytes pin")
            check(digest(log) == entry["sha256"], f"{name}: log hash pin")
    for name, expected in pins["evidence"].items():
        if name.endswith("_sha256"):
            file_name = name.removesuffix("_sha256") + ".tsv"
            path = ROOT / "evidence" / file_name
            check(path.is_file(), f"missing evidence {file_name}")
            if path.is_file():
                check(digest(path) == expected, f"{file_name}: hash pin")


def main():
    verify_manifest()
    verify_rows()
    verify_logs()
    verify_pins()
    if ERRORS:
        print("FAILED")
        for error in ERRORS:
            print(f"- {error}")
        return 1
    print("OK: manifest self-exclusion, 14 exactness / 46 artifact / 14 terminal rows,")
    print("6 pairs, 5 refusal categories, focused 6 and 13, full 699/0/66/25 sections,")
    print("405-test helper lists and six new names.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
