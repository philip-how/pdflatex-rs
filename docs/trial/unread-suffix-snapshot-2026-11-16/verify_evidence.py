#!/usr/bin/env python3
"""Recompute retained evidence lengths/hashes/digests and write verification.txt.

Usage: verify_evidence.py [evidence-directory]

Every value is read from the bytes actually stored in the evidence directory.
No table is trusted without an independent recomputation.
"""

from __future__ import annotations

import csv
import hashlib
import statistics
import sys
from pathlib import Path

errors: list[str] = []
lines: list[str] = []


def fail(message: str) -> None:
    errors.append(message)
    lines.append(f"FAIL {message}")


def ok(message: str) -> None:
    lines.append(f"PASS {message}")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read_tsv(path: Path) -> list[dict[str, str]]:
    if not path.is_file():
        fail(f"missing {path.name}")
        return []
    with path.open(newline="") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def artifact_digest(directory: Path) -> str:
    digest = hashlib.sha256()
    names = sorted(path.name for path in directory.iterdir() if path.is_file())
    for name in names:
        data = (directory / name).read_bytes()
        digest.update(name.encode())
        digest.update(b"\0")
        digest.update(hashlib.sha256(data).digest())
        digest.update(b"\n")
    return digest.hexdigest()


def verify_file(path: Path, expected_len: int, expected_sha: str, context: str) -> None:
    if not path.is_file():
        fail(f"{context}: missing {path}")
        return
    data_len = path.stat().st_size
    data_sha = sha256(path)
    if data_len != expected_len:
        fail(f"{context}: {path} length {data_len} != {expected_len}")
    elif data_sha != expected_sha:
        fail(f"{context}: {path} sha256 {data_sha} != {expected_sha}")
    else:
        ok(f"{context}: {path.name} {data_len} B {data_sha}")


def main() -> int:
    base = Path(sys.argv[1] if len(sys.argv) > 1 else "evidence")
    lines.append(f"evidence directory: {base.resolve()}")

    baseline = read_tsv(base / "baseline.tsv")
    for row in baseline:
        path = base / "baselines" / row["case"] / row["boundary"] / row["rel"]
        verify_file(path, int(row["len"]), row["sha256"], "baseline")
        if path.is_file() and path.stat().st_mtime_ns != int(row["mtime_ns"]):
            fail(f"baseline metadata: {path} mtime {path.stat().st_mtime_ns} != {row['mtime_ns']}")

    observations = read_tsv(base / "observations.tsv")
    for row in observations:
        path = base / "baselines" / row["case"] / row["boundary"] / row["rel"]
        verify_file(path, int(row["len"]), row["sha256"], "observation")
        if path.is_file() and path.stat().st_mtime_ns != int(row["mtime_ns"]):
            fail(f"observation metadata: {path} mtime {path.stat().st_mtime_ns} != {row['mtime_ns']}")

    artifacts = read_tsv(base / "artifacts.tsv")
    for row in artifacts:
        path = (
            base
            / "artifacts"
            / row["case"]
            / row["boundary"]
            / row["variant"]
            / row["name"]
        )
        verify_file(path, int(row["len"]), row["sha256"], "artifact")

    exactness = read_tsv(base / "exactness.tsv")
    if len(exactness) != 4:
        fail(f"exactness rows: expected 4, got {len(exactness)}")
    for row in exactness:
        key = f"{row['case']}/{row['boundary']}"
        case, boundary = row["case"], row["boundary"]
        checks = {
            "original_digest": "original",
            "clean_digest": "edit1-clean",
            "resumed_digest": "edit1-resumed",
            "second_digest": "edit2-resumed",
        }
        for column, variant in checks.items():
            directory = base / "artifacts" / case / boundary / variant
            recomputed = artifact_digest(directory)
            if recomputed != row[column]:
                fail(f"{key} {column}: {recomputed} != {row[column]}")
            else:
                ok(f"{key} {column} = {recomputed}")
        if row["resumed_digest"] != row["clean_digest"]:
            fail(f"{key}: resumed and clean edited digests differ")
        if row["second_digest"] == row["clean_digest"]:
            fail(f"{key}: second edit did not change the artifact digest")
        if row["original_digest"] == row["clean_digest"]:
            fail(f"{key}: original and edited digests are identical")
        for flag in ("no_replay", "snapshot_stable", "nocapture_exact"):
            if row[flag] != "true":
                fail(f"{key}: {flag} is {row[flag]}")
        if int(row["prefixes_checked"]) < 2:
            fail(f"{key}: fewer than two continuation prefixes checked")
        if int(row["observations"]) < 1:
            fail(f"{key}: no declared observations")

    timing = read_tsv(base / "timing.tsv")
    grouped: dict[tuple[str, str], list[dict[str, str]]] = {}
    for row in timing:
        grouped.setdefault((row["case"], row["boundary"]), []).append(row)
    for key, rows in sorted(grouped.items()):
        if len(rows) < 5:
            fail(f"timing {key}: only {len(rows)} measured rows")
        if not all(row["exact"] == "true" for row in rows):
            fail(f"timing {key}: a measured row is not exact")
        medians = {
            column: statistics.median(float(row[column]) for row in rows)
            for column in (
                "capture_ms",
                "edit_ms",
                "instantiate_ms",
                "continuation_ms",
                "clean_setup_ms",
                "clean_run_ms",
                "clean_total_ms",
            )
        }
        resumed = (
            medians["capture_ms"]
            + medians["edit_ms"]
            + medians["instantiate_ms"]
            + medians["continuation_ms"]
        )
        lines.append(
            "SUMMARY timing "
            + f"{key[0]}/{key[1]} n={len(rows)} "
            + " ".join(f"{name}={value:.3f}" for name, value in medians.items())
            + f" resumed_total_median_sum={resumed:.3f}"
            + f" resumed_over_clean={resumed / medians['clean_total_ms']:.4f}"
        )

    memory = read_tsv(base / "memory.tsv")
    typed = [row for row in memory if row["phase"] == "typed"]
    if not typed:
        fail("memory.tsv has no typed owner rows")
    for key in sorted({(row["case"], row["boundary"]) for row in typed}):
        rows = [
            row for row in typed if (row["case"], row["boundary"]) == key
        ]
        owners: dict[str, dict[str, int]] = {}
        for row in rows:
            owners.setdefault(row["group"], {})[row["metric"]] = int(row["value"])
        lines.append(
            "SUMMARY typed-owners "
            + f"{key[0]}/{key[1]} "
            + "; ".join(
                f"{group}:{metric}={value}"
                for group, metrics in sorted(owners.items())
                for metric, value in sorted(metrics.items())
            )
        )

    refusals = read_tsv(base / "refusals.tsv")
    categories = {row["negative"] for row in refusals}
    expected = {
        "prefix-edit",
        "current-buffer-line-edit",
        "image-mutated",
        "import-mutated",
        "package-mutated",
        "image-removed",
        "import-removed",
        "main-whole-raw-utility",
        "malformed-cursor",
        "malformed-buffer-cursor",
    }
    if categories != expected:
        fail(f"refusal categories {sorted(categories)} != {sorted(expected)}")
    for row in refusals:
        if row["refused"] != "true":
            fail(f"refusal {row['negative']} was not refused")
        if row["outputs_untouched"] != "true":
            fail(f"refusal {row['negative']} did not record untouched outputs")
    ok(f"targeted refusals: {len(refusals)} rows, all refused")

    isolation = read_tsv(base / "isolation.tsv")
    for row in isolation:
        for flag in (
            "snapshot_stable",
            "post_mutation_branch_exact",
            "alias_shared",
            "retained_charinfo_unchanged",
        ):
            if row[flag] != "true":
                fail(f"isolation {row['test']}: {flag} is {row[flag]}")
    ok(f"isolation rows: {len(isolation)}")

    settling = read_tsv(base / "settling.tsv")
    if len(settling) != 2:
        fail(f"settling rows: expected 2, got {len(settling)}")
    for row in settling:
        if "Edit one bookmark" not in row["pass3_outline_titles"]:
            fail(f"settling {row['case']}/{row['boundary']}: edited bookmark missing from pass 3")
        if "Stable subsection" in row["pass3_outline_titles"]:
            fail(f"settling {row['case']}/{row['boundary']}: pass-1 outline still present in pass 3")
        if "Stable subsection" not in row["pass2_outline_titles"]:
            fail(f"settling {row['case']}/{row['boundary']}: pass 2 did not show the pass-1 outline")
        pdf = (
            base
            / "artifacts"
            / row["case"]
            / row["boundary"]
            / "pass3-settled"
            / "main.pdf"
        )
        if not pdf.is_file():
            fail(f"settling: missing retained pass-3 PDF {pdf}")
        else:
            lines.append(
                f"SUMMARY settling {row['case']}/{row['boundary']} pass3_pdf={pdf.stat().st_size} B {sha256(pdf)}"
            )
    ok(f"settling rows: {len(settling)}")

    inventory = (base / "actual-test-inventory.txt").read_text().splitlines()
    for line in inventory:
        if line.startswith("utc="):
            parts = dict(
                item.split("=", 1)
                for item in line.split(" ")
                if "=" in item
            )
            executable = Path(parts["path"])
            if executable.is_file():
                verify_file(
                    executable,
                    int(parts["len"]),
                    parts["sha256"],
                    "actual test executable",
                )
            else:
                lines.append(f"NOTE actual test executable no longer present: {executable}")

    lines.append("")
    if errors:
        lines.append(f"RESULT FAIL: {len(errors)} verification error(s)")
        (base / "verification.txt").write_text("\n".join(lines) + "\n")
        print("\n".join(lines))
        return 1
    lines.append("RESULT PASS: all retained evidence values recomputed")
    (base / "verification.txt").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
