#!/usr/bin/env python3
"""Report-local union replay for arXiv:2401.01700 and arXiv:2401.02010.

This is the disjoint union-proof driver: it reuses the immutable stage-7 arXiv
reference schedule (never recompiled) and runs only the two formerly
middle-starved cases with the integrated middle+RD union binary and the
retained genuine middle schema-33 format.  Every reference archive, source
tree, prepared tree, per-pass auxiliary byte, log and PDF is re-hashed before
and after each case; candidate work starts from the pristine pinned source
with the public texbench prepare/build APIs, the exact reference pass count,
no shell escape, and the public comparer.

01700 must now complete its 2 locked passes and produce a valid 28-page PDF;
02010 must complete its 3 locked passes and produce a valid 27-page PDF.  All
11 auxiliary suffix flags are captured at every actual pass, and every
present auxiliary file pair is compared as literal bytes, not only hashes.
No external tool output is installed (both reference cases have zero tool
runs).  Raw candidate work stays outside git.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import BuildError, build  # noqa: E402
from texbench.compare import compare_pdfs  # noqa: E402
from texbench.corpus import tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402
import texbench.build as texbuild  # noqa: E402

STAGE7 = ROOT / "docs/trial/corpus-expansion-stage7-arxiv-2026-11-13"
SOURCE_LOCK = STAGE7 / "source-lock.json"
REFERENCE_RESULTS = STAGE7 / "reference-results.json"
STAGE7_COMMANDS = STAGE7 / "commands.sh"
STAGE7_INVENTORY = STAGE7 / "reference_inventory.py"
STAGE7_CATALOGUE = STAGE7 / "new-catalogue-metadata.json"
STAGE6_LOCK = ROOT / "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/source-lock.json"
STAGE1_LOCK = ROOT / "docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json"
STAGE2_LOCK = ROOT / "docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json"
STAGE3_LOCK = ROOT / "docs/trial/corpus-expansion-stage3-arxiv-2026-11-13/source-lock.json"
STAGE4_LOCK = ROOT / "docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/source-lock.json"
STAGE5_LOCK = ROOT / "docs/trial/corpus-expansion-stage5-arxiv-2026-11-13/source-lock.json"
CLASS_LOCK = ROOT / "docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json"
REF_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13")
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-2026-11-13")
BINARY = Path("/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt")
BINARY_SHA256 = "fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c"
FORMAT_SHA256 = "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
BINARY_BYTES = 64312352
FORMAT_BYTES = 11326570
FORMAT_SCHEMA = 33
TESTED_SOURCE = "40c362dcedc909ba855301cf47204d2af090aecc"
ENGINE_MERGE = "40c362dcedc909ba855301cf47204d2af090aecc"
HARNESS_SOURCE = "b88bcaf3071916135ff849d2189cc0bc80fa8807"
TESTED_SOURCE_FULL = TESTED_SOURCE
START_HEAD = "dab4fe1"
MIDDLE_PARENT = "0cbe67a9262da5c1588a8a9db3d9f31260e00fab"
RD_PARENT = "81547c8ebf3b2c1740e1ad172311aca38099a4a7"
TRIAL_BASE = "dab4fe1"
MIDDLE_ENGINE = ["crates/lrs-vm/src/mathmode.rs", "crates/lrs-vm/src/nodes.rs",
                 "crates/lrs-vm/src/print.rs"]
RD_ENGINE = ["crates/lrs-vm/src/pdf/type1subset.rs"]
UNION_IDS = ["arxiv-2401.01700", "arxiv-2401.02010"]
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-no-shell-escape",
          "-interaction=nonstopmode", "{main}"]
REFERENCE = "retained stage-7 pdfLaTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)"
AUX_SUFFIXES = {".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx", ".ind",
                ".bcf", ".nav", ".snm"}
EXPECTED = {
    SOURCE_LOCK: "59ef57a1a57ca80e28fe8eee6e829804114266eaa9fd3d2705fea590413b227c",
    REFERENCE_RESULTS: "dd0e0663166e4c26c4eda836be377b345b58abade22c6a1be4d19e5b962bded1",
    STAGE7_COMMANDS: "832e3b5c977fcb0104509a1f6948484b11b86f1cdf7dcd09ab39d3f6f9ac4273",
    STAGE7_INVENTORY: "81682cde356883888a80dcba38274746450c408514e6793504806238f7c16f77",
    STAGE7_CATALOGUE: "f4c9b81a1751ef06d27b99d9db40da82ee23dd5491ae8cd1ec86e4116cd5d1b9",
    REF_CACHE / "logs/raw-sha256.txt": "ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac",
}
EXPECTED_REFERENCE_MANIFEST_FILES = 610
ORIGINAL_EIGHT = ["arxiv-1207.7214", "arxiv-1406.2661", "arxiv-1412.6980",
                  "arxiv-1512.03385", "arxiv-1706.03762", "arxiv-1810.04805",
                  "arxiv-math/0211159", "arxiv-quant-ph/9508027"]
SOURCE_OWNED_BBL_EXPECTED = {
    "arxiv-2302.04674": [{"path": "TEquation.bbl", "bytes": 10162,
                          "sha256": "f365aa073d278c0485fe792d2063fe6c3381e6340a905512f52e0c44f811d022"}],
    "arxiv-2302.07641": [{"path": "main.bbl", "bytes": 9376,
                          "sha256": "eef3da236769a89de47e9e5510414971e9b4b3c0ad956eb1806c42506b56e91f"}],
    "arxiv-2401.00937": [{"path": "precorn.bbl", "bytes": 5755,
                          "sha256": "a4f03be3c88215b36b9ce47faae0694aca1e1d364e13e57d681bc73caafae9ab"}],
}
GENERATED_BBL_EXPECTED = {
    "arxiv-2401.01129": [{"path": "arXiv_version.bbl", "bytes": 4481,
                          "sha256": "afc8d674ea3b8e9cffe8e1ef9cf44270a49dd39682207b2cd6a38d568e3ec629",
                          "tool": "bibtex", "argv": ["bibtex", "arXiv_version"],
                          "pass": 1}],
}
HARNESS_PATHS = ["bench/texbench/texbench", "bench/texbench/tests"]
HARNESS_FILES = ["bench/texbench/texbench/compare.py",
                 "bench/texbench/texbench/build.py",
                 "bench/texbench/texbench/prepare.py",
                 "bench/texbench/texbench/corpus.py"]
_CAPTURED_SNAPSHOTS: list[dict] = []
_EXECUTIONS: list[dict] = []
_ORIGINAL_AUX_FILES = texbuild._aux_files
_ORIGINAL_EXECUTE = texbuild.execute


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def digest_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=1) + "\n")
    temporary.replace(path)


def stable(value: dict) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def source_runtime_key(proof: dict) -> dict:
    # A docs-only commit may advance HEAD during the campaign; only the
    # source-relevant diff proof and pinned engine identities are invariants.
    return {key: value for key, value in proof.items() if key != "trial_head"}


def aux_files(tree: Path) -> dict[str, bytes]:
    return {p.relative_to(tree).as_posix(): p.read_bytes()
            for p in sorted(tree.rglob("*"))
            if p.is_file() and p.suffix in AUX_SUFFIXES}


def aux_presence(tree: Path) -> dict[str, bool]:
    suffixes = {p.suffix for p in tree.rglob("*") if p.is_file()}
    return {suffix: (suffix in suffixes) for suffix in sorted(AUX_SUFFIXES)}


def snapshot_presence(files: dict[str, bytes]) -> dict[str, bool]:
    suffixes = {Path(name).suffix for name in files}
    return {suffix: (suffix in suffixes) for suffix in sorted(AUX_SUFFIXES)}


def _remember_aux(work: Path) -> dict[str, bytes]:
    files = _ORIGINAL_AUX_FILES(work)
    _CAPTURED_SNAPSHOTS.append({name: bytes(data) for name, data in files.items()})
    return files


def _timed_execute(argv: list[str], cwd: Path, log: Path, timeout: float) -> None:
    """Record exact candidate engine invocation wall-clock timings.

    The public ``build.execute`` remains the only implementation; this wrapper
    only observes it (and re-raises its exception unchanged).
    """
    record = {"argv": list(argv), "cwd": str(cwd), "log": str(log),
              "started_utc": utc()}
    clock = time.monotonic()
    try:
        _ORIGINAL_EXECUTE(argv, cwd, log, timeout)
        record["error"] = None
    except BaseException as exc:
        record["error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        raise
    finally:
        record["duration_seconds"] = round(time.monotonic() - clock, 6)
        record["finished_utc"] = utc()
        _EXECUTIONS.append(record)


def verify_engine() -> dict:
    missing = [str(p) for p in (BINARY, FORMAT) if not p.is_file()]
    if missing:
        raise SystemExit(f"retained engine/format unavailable: {missing}")
    binary_sha, format_sha = sha256(BINARY), sha256(FORMAT)
    if binary_sha != BINARY_SHA256:
        raise SystemExit(f"binary hash mismatch: {binary_sha}")
    if format_sha != FORMAT_SHA256:
        raise SystemExit(f"format hash mismatch: {format_sha}")
    if BINARY.stat().st_size != BINARY_BYTES:
        raise SystemExit(f"binary size mismatch: {BINARY.stat().st_size}")
    if FORMAT.stat().st_size != FORMAT_BYTES:
        raise SystemExit(f"format size mismatch: {FORMAT.stat().st_size}")
    header = FORMAT.read_bytes()[:12]
    if header[:8] != b"LRSFMT01":
        raise SystemExit(f"format magic mismatch: {header[:8]!r}")
    version = int.from_bytes(header[8:12], "little")
    if version != FORMAT_SCHEMA:
        raise SystemExit(f"format schema mismatch: {version}")
    return {"binary": str(BINARY), "binary_sha256": binary_sha,
            "binary_bytes": BINARY.stat().st_size,
            "format": str(FORMAT), "format_sha256": format_sha,
            "format_bytes": FORMAT.stat().st_size, "format_magic": header[:8].decode(),
            "format_schema": version, "engine_argv": ENGINE,
            "timeout_seconds": 120, "max_passes": 4,
            "environment": {"SOURCE_DATE_EPOCH": "946684800",
                            "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                            "LC_ALL": "C", "TMPDIR": os.environ.get("TMPDIR")}}


def _git_diff(source: str, paths: list[str] | None = None) -> list[str]:
    result = subprocess.run(
        ["git", "-C", str(ROOT), "diff", "--name-only", f"{source}..HEAD", "--",
         *(paths or ["crates/lrs-vm/src", "crates/lrs-kpse/src", "vendor",
                     "Cargo.toml", "Cargo.lock"])],
        capture_output=True, text=True, check=False)
    if result.returncode:
        raise SystemExit(f"git diff failed for {source}: {result.stderr[-1000:]}")
    return [line for line in result.stdout.splitlines() if line.strip()]


def source_runtime_proof() -> dict:
    head = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True).stdout.strip()
    diffs = {name: _git_diff(name) for name in (TESTED_SOURCE, ENGINE_MERGE)}
    bad = {name: names for name, names in diffs.items() if names}
    if bad:
        raise SystemExit(f"engine source differs from tested baseline: {bad}")
    harness_diff = _git_diff(HARNESS_SOURCE, HARNESS_PATHS)
    if harness_diff:
        raise SystemExit(f"harness differs from reviewed baseline: {harness_diff}")
    harness_hashes = {name: sha256(ROOT / name) for name in HARNESS_FILES}
    return {"trial_head": head, "start_head": START_HEAD,
            "tested_source": TESTED_SOURCE, "engine_merge": ENGINE_MERGE,
            "harness_source": HARNESS_SOURCE,
            "harness_paths": HARNESS_PATHS,
            "harness_diff_paths": [],
            "harness_file_sha256": harness_hashes,
            "diff_paths": [],
            "proof": ("git diff {tested_source,engine_merge}..HEAD -- "
                      "crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml "
                      "Cargo.lock is empty in every case; git diff "
                      "harness_source..HEAD -- bench/texbench/texbench "
                      "bench/texbench/tests is empty")}


def raw_manifest_check() -> dict:
    path = REF_CACHE / "logs/raw-sha256.txt"
    lines = [line for line in path.read_text().splitlines() if line.strip()]
    missing, changed, self_entries = [], [], 0
    for line in lines:
        digest, relative = line.split("  ", 1)
        if relative == "logs/raw-sha256.txt":
            self_entries += 1
            continue
        target = REF_CACHE / relative
        if not target.is_file():
            missing.append(relative)
        elif sha256(target) != digest:
            changed.append(relative)
    return {"files": len(lines), "self_entries": self_entries,
            "missing": missing[:20], "changed": changed[:20],
            "manifest_sha256": sha256(path),
            "passed": len(lines) == EXPECTED_REFERENCE_MANIFEST_FILES
            and self_entries == 0 and not missing and not changed}


def lock_ids(path: Path) -> set[str]:
    data = json.loads(path.read_text())
    return {item["id"] for item in data["items"]}


def _git(rev: str, *args: str) -> str:
    result = subprocess.run(["git", "-C", str(ROOT), rev, *args], capture_output=True,
                            text=True, check=False)
    if result.returncode:
        raise SystemExit(f"git {args} failed: {result.stderr[-1000:]}")
    return result.stdout


def _git_blob_sha(rev: str, path: str) -> str:
    data = subprocess.run(["git", "-C", str(ROOT), "show", f"{rev}:{path}"],
                          capture_output=True, check=True).stdout
    return hashlib.sha256(data).hexdigest()


def union_identity() -> dict:
    """Prove the union tree is additive and each engine file is byte-identical
    to the feature parent that owns it, and that the only engine delta from the
    middle parent is the independent pure-PDF Type 1 subsetter.

    The format layout and primitive meanings are therefore exactly the middle
    parent's, so its genuine schema-33 format remains valid: the RD change is
    downstream of font loading and never serialized into the format.
    """
    checks = {}
    for name in MIDDLE_ENGINE:
        local = sha256(ROOT / name)
        parent = _git_blob_sha(MIDDLE_PARENT, name)
        checks[name] = {"owner": "middle", "local": local, "parent": parent,
                        "identical": local == parent}
    for name in RD_ENGINE:
        local = sha256(ROOT / name)
        parent = _git_blob_sha(RD_PARENT, name)
        checks[name] = {"owner": "rd", "local": local, "parent": parent,
                        "identical": local == parent}
    middle_delta = [line for line in _git(
        "diff", "--name-only", f"{MIDDLE_PARENT}..HEAD", "--",
        "crates/lrs-vm/src", "crates/lrs-kpse/src", "Cargo.toml", "Cargo.lock",
        "vendor").splitlines() if line.strip()]
    rd_delta = [line for line in _git(
        "diff", "--name-only", f"{RD_PARENT}..HEAD", "--",
        "crates/lrs-vm/src", "crates/lrs-kpse/src", "Cargo.toml", "Cargo.lock",
        "vendor").splitlines() if line.strip()]
    if middle_delta != RD_ENGINE:
        raise SystemExit(f"middle-parent engine delta is not exactly the RD subsetter: {middle_delta}")
    if sorted(rd_delta) != sorted(MIDDLE_ENGINE):
        raise SystemExit(f"RD-parent engine delta is not exactly the middle files: {rd_delta}")
    if not all(check["identical"] for check in checks.values()):
        raise SystemExit(f"union engine file differs from its owning parent: {checks}")
    removed = [line for line in _git(
        "diff", "--diff-filter=D", "--name-only", f"{MIDDLE_PARENT}..HEAD", "--",
        "crates/lrs-vm/tests").splitlines() if line.strip()]
    if removed:
        raise SystemExit(f"union removed parent test artifacts: {removed}")
    harness_delta = [line for line in _git(
        "diff", "--name-only", f"{HARNESS_SOURCE}..HEAD", "--",
        "bench/texbench/texbench", "bench/texbench/tests").splitlines() if line.strip()]
    if harness_delta:
        raise SystemExit(f"union harness differs from reviewed baseline: {harness_delta}")
    test_added = [line for line in _git(
        "diff", "--name-only", f"{TRIAL_BASE}..HEAD", "--",
        "crates/lrs-vm/tests").splitlines()
        if line.strip() and not line.startswith("crates/lrs-vm/tests/")]
    if test_added:
        raise SystemExit(f"unexpected non-test delta under tests: {test_added}")
    return {
        "middle_parent": MIDDLE_PARENT, "rd_parent": RD_PARENT,
        "union_head": _git("rev-parse", "HEAD").strip(),
        "engine_file_identity": checks,
        "middle_parent_engine_delta": middle_delta,
        "rd_parent_engine_delta": sorted(rd_delta),
        "removed_test_paths": removed,
        "harness_delta_paths": harness_delta,
        "test_path_delta": _git("diff", "--name-only", f"{TRIAL_BASE}..HEAD", "--",
                                "crates/lrs-vm/tests").splitlines(),
        "format_reuse_proof": (
            "only crates/lrs-vm/src/pdf/type1subset.rs differs from the middle parent "
            "over crates/lrs-vm/src, crates/lrs-kpse/src, Cargo.toml, Cargo.lock and "
            "vendor; that file is the pure Type 1 CharString dictionary parser and is "
            "not part of FormatState/NoadNode/SemanticNest/Payload serialization or "
            "primitive registration, so persisted layout and primitive meanings are "
            "byte-identical to the middle parent and its genuine format is reused"),
        "passed": (all(check["identical"] for check in checks.values())
                   and middle_delta == RD_ENGINE
                   and sorted(rd_delta) == sorted(MIDDLE_ENGINE)
                   and not removed and not harness_delta and not test_added),
    }



def _first_bang(text: str) -> str | None:
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("!"):
            return stripped[:400]
    return None


def load_cases() -> tuple[list[dict], dict]:
    for path, expected in EXPECTED.items():
        actual = sha256(path)
        if actual != expected:
            raise SystemExit(f"stage-7 artifact hash mismatch: {path} {actual} != {expected}")
    lock = json.loads(SOURCE_LOCK.read_text())
    results = json.loads(REFERENCE_RESULTS.read_text())
    by_id = {case["id"]: case for case in results["cases"]}
    items = lock["items"]
    ids = [item["id"] for item in items]
    statuses = Counter(item["status"] for item in items)
    if (len(items) != 30 or len(set(ids)) != 30
            or statuses != Counter({"reference_ready": 19,
                                    "reference_unavailable": 11})):
        raise SystemExit(f"unexpected stage-7 status counts: {dict(statuses)}")
    if any(item.get("native_status") != "not_run" for item in items):
        raise SystemExit("a stage-7 native_status is not not_run")
    lock_counts = lock["counts"]
    for key, expected in {"selected": 30, "reference_ready": 19,
                          "reference_unavailable": 11,
                          "excluded_not_pdflatex": 0, "native_not_run": 30,
                          "ready_passes_total": 47,
                          "ready_pages_total": 510,
                          "ready_external_invocations": 1}.items():
        if lock_counts.get(key) != expected:
            raise SystemExit(f"stage-7 lock count {key}={lock_counts.get(key)} != {expected}")
    for key, expected in {"reference_ready": 19, "reference_unavailable": 11,
                          "ready_passes_total": 47, "ready_pages_total": 510,
                          "ready_external_invocations": 1}.items():
        if results["counts"].get(key) != expected:
            raise SystemExit(f"stage-7 results count {key}={results['counts'].get(key)} != {expected}")
    unavailable = []
    for item in items:
        if item["status"] != "reference_unavailable":
            continue
        case = by_id[item["id"]]
        excerpt = item.get("error_excerpt") or ""
        unavailable.append({"id": item["id"], "reason": item.get("reason"),
                            "first_failure": case.get("error_first_line")
                            or _first_bang(excerpt)
                            or (excerpt.splitlines()[0] if excerpt else "")})
    excluded = [{"id": item["id"], "declared_compiler": item.get("declared_compiler"),
                 "reason": item.get("reason")}
                for item in items if item["status"] == "excluded_not_pdflatex"]
    ready_items = [item for item in items if item["status"] == "reference_ready"]
    ready_cases = [by_id[item["id"]] for item in ready_items]
    if len(ready_items) != 19 or len(ready_cases) != 19:
        raise SystemExit("expected exactly 19 reference-ready cases")
    total_passes = sum(case["passes"] for case in ready_cases)
    total_pages = sum(case["pages"] for case in ready_cases)
    if total_passes != 47 or total_pages != 510:
        raise SystemExit(f"reference totals changed: {total_passes} passes, {total_pages} pages")
    for item, case in zip(ready_items, ready_cases):
        if case.get("status") != "reference_ready" or case.get("native_status") != "not_run":
            raise SystemExit(f"inconsistent ready status for {item['id']}")
        if item.get("native_status") != "not_run":
            raise SystemExit(f"native already run for {item['id']}")
        if item["preparation"]["prepared_tree_sha256"] != item["filetree_sha256"]:
            raise SystemExit(f"prepared tree is not pristine for {item['id']}")
        if (item["preparation"]["compile_fixes"] or item["preparation"]["converted_eps"]
                or item["preparation"]["replacements"]
                or item["preparation"]["latin_modern_injected"]):
            raise SystemExit(f"reference preparation edited source for {item['id']}")
        if case["preparation"]["prepared_tree_sha256"] != item["preparation"]["prepared_tree_sha256"]:
            raise SystemExit(f"reference preparation disagree for {item['id']}")
        if [p["pass"] for p in case["passes_detail"]] != list(range(1, case["passes"] + 1)):
            raise SystemExit(f"{item['id']}: bad reference pass schedule")
        expected_external_keys = list(range(1, case["passes"] + 1))
        actual_external_keys = sorted(int(number) for number in case.get("external_outputs", {}))
        if actual_external_keys != expected_external_keys:
            raise SystemExit(f"{item['id']}: reference external schedule changed")
        for record in case["passes_detail"]:
            if set(record.get("auxiliary_suffix_presence", {})) != AUX_SUFFIXES:
                raise SystemExit(f"{item['id']}: reference suffix map is incomplete")
        expected_bbl = SOURCE_OWNED_BBL_EXPECTED.get(item["id"], [])
        expected_generated = GENERATED_BBL_EXPECTED.get(item["id"], [])
        if item.get("source_owned_bbl", []) != expected_bbl:
            raise SystemExit(f"{item['id']}: source-owned bbl record changed")
        for record in expected_bbl:
            source_path = Path(item["source_path"]) / record["path"]
            if (not source_path.is_file() or source_path.stat().st_size != record["bytes"]
                    or sha256(source_path) != record["sha256"]):
                raise SystemExit(f"{item['id']}: source-owned bbl absent from pinned source")
        for record in expected_generated:
            source_path = Path(item["source_path"]) / record["path"]
            if source_path.exists():
                raise SystemExit(f"{item['id']}: generated bbl already exists in pristine source")
        external_files = {int(number): sorted(files)
                          for number, files in case.get("external_outputs", {}).items()}
        expected_files = sorted(record["path"] for record in expected_bbl + expected_generated)
        if any(files != expected_files for files in external_files.values()):
            raise SystemExit(f"{item['id']}: unexpected reference external files {external_files}")
        expected_provenance = ("source_owned" if expected_bbl else
                               "external_tool" if expected_generated else "none")
        if case.get("bbl_provenance") != expected_provenance:
            raise SystemExit(f"{item['id']}: unexpected bbl provenance")
    overlaps = {
        "stage1": sorted(set(ids) & lock_ids(STAGE1_LOCK)),
        "stage2": sorted(set(ids) & lock_ids(STAGE2_LOCK)),
        "stage3": sorted(set(ids) & lock_ids(STAGE3_LOCK)),
        "stage4": sorted(set(ids) & lock_ids(STAGE4_LOCK)),
        "stage5": sorted(set(ids) & lock_ids(STAGE5_LOCK)),
        "stage6": sorted(set(ids) & lock_ids(STAGE6_LOCK)),
        "class_breadth": sorted(set(ids) & lock_ids(CLASS_LOCK)),
        "original_eight": sorted(set(ids) & set(ORIGINAL_EIGHT)),
    }
    if any(overlaps.values()):
        raise SystemExit(f"stage-7 IDs are not new/deduplicated: {overlaps}")
    cases = []
    for item, case in zip(ready_items, ready_cases):
        base = REF_CACHE / "reference-work" / item["id"]
        snapshots = []
        for record in case["passes_detail"]:
            snapshots.append({
                "pass": record["pass"],
                "files": {name: {"bytes": value["bytes"], "sha256": value["sha256"],
                                 "path": value["path"]}
                          for name, value in sorted(record["auxiliary"].items())},
                "presence": {suffix: bool(value) for suffix, value in
                             sorted(record.get("auxiliary_suffix_presence", {}).items())}})
        final_aux = {name: {"bytes": value["bytes"], "sha256": value["sha256"],
                            "path": value["path"]}
                     for name, value in case["auxiliary_final"].items()}
        if {name: value["sha256"] for name, value in final_aux.items()} != {
                name: value["sha256"] for name, value in snapshots[-1]["files"].items()}:
            raise SystemExit(f"{item['id']}: final auxiliary summary disagrees")
        external = {}
        for number, files in case.get("external_outputs", {}).items():
            external[int(number)] = {
                name: {"bytes": value["bytes"], "sha256": value["sha256"],
                       "path": value["path"]}
                for name, value in sorted(files.items())}
        logs = {record["pass"]: {"path": record["engine_log"]["path"],
                                 "bytes": record["engine_log"]["bytes"],
                                 "sha256": record["engine_log"]["sha256"]}
                for record in case["passes_detail"]}
        cases.append({
            "id": item["id"], "source": Path(item["source_path"]),
            "main": item["main_tex"], "class": item["class"],
            "main_sha256": item["main_sha256"],
            "source_tree_sha256": item["filetree_sha256"],
            "prepared_tree_sha256": item["preparation"]["prepared_tree_sha256"],
            "archive": Path(item["archive_path"]),
            "archive_sha256": item["archive_sha256"], "archive_bytes": item["archive_bytes"],
            "source_owned_bbl": item.get("source_owned_bbl", []),
            "reference_prepared": base / "prepared",
            "reference_work": base / "work",
            "reference_pdf": Path(case["pdf"]),
            "reference_pdf_sha256": case["pdf_sha256"],
            "reference_pdf_bytes": case["pdf_bytes"],
            "passes": case["passes"], "reference_pages": case["pages"],
            "reference_aux_snapshots": snapshots,
            "reference_final_aux": final_aux,
            "reference_external_outputs": external,
            "reference_external_commands": case.get("external_commands", []),
            "reference_engine_logs": logs,
            "reference_warnings_count": case.get("warnings_count"),
            "reference_log": case.get("reference_log"),
        })
    external_runs = [(case["id"], command["argv"], command["pass"])
                     for case in cases for command in case["reference_external_commands"]]
    expected_external = [
        (ident, record["argv"], record["pass"])
        for ident, records in sorted(GENERATED_BBL_EXPECTED.items())
        for record in records]
    if external_runs != expected_external:
        raise SystemExit(f"stage-7 reference external schedule changed: {external_runs}")
    for case in cases:
        if case["id"] not in GENERATED_BBL_EXPECTED:
            continue
        for command in case["reference_external_commands"]:
            record = command["log"]
            path = Path(record["path"])
            if not path.is_file() or sha256(path) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external command log changed")
    upstream_bbl = sorted(case["id"] for case in cases
                          if not case["reference_external_commands"]
                          and any(files for files in case["reference_external_outputs"].values()))
    if upstream_bbl != sorted(SOURCE_OWNED_BBL_EXPECTED):
        raise SystemExit(f"unexpected source-owned external outputs: {upstream_bbl}")
    preflight = {
        "counts": {"intake_selected": 30, "reference_ready": 19,
                   "reference_unavailable": 11, "excluded_not_pdflatex": 0,
                   "native_not_run": 30, "pilot_cases": 19,
                   "ready_passes": total_passes, "ready_pages": total_pages,
                   "reference_external_tool_runs": len(external_runs),
                   "source_owned_bbl_cases": len(upstream_bbl),
                   "generated_bbl_cases": len(GENERATED_BBL_EXPECTED)},
        "reference_command": results["reference"]["command"],
        "reference_environment": results["reference"]["environment_effective"],
        "reference_binary_sha256": results["reference"]["binary_sha256"],
        "unavailable": unavailable, "excluded": excluded,
        "dedup": {name: {"overlap": value} for name, value in overlaps.items()},
        "reference_external_tool_runs": len(external_runs),
        "reference_external_detail": [{"id": ident, "argv": argv, "pass": number}
                                      for ident, argv, number in external_runs],
        "source_owned_bbl_cases": upstream_bbl,
        "source_owned_bbl": {case["id"]: case["source_owned_bbl"]
                             for case in cases if case["source_owned_bbl"]},
    }
    return cases, preflight


def verify_reference_case(case: dict) -> dict:
    if tree_digest(case["source"]) != case["source_tree_sha256"]:
        raise SystemExit(f"{case['id']}: pinned source tree changed")
    main_path = case["source"] / case["main"]
    if not main_path.is_file() or sha256(main_path) != case["main_sha256"]:
        raise SystemExit(f"{case['id']}: pinned main input changed")
    if tree_digest(case["reference_prepared"]) != case["prepared_tree_sha256"]:
        raise SystemExit(f"{case['id']}: retained reference prepared tree changed")
    if case["prepared_tree_sha256"] != case["source_tree_sha256"]:
        raise SystemExit(f"{case['id']}: reference prepared tree differs from pristine source")
    if sha256(case["archive"]) != case["archive_sha256"]:
        raise SystemExit(f"{case['id']}: pinned archive changed")
    if case["archive"].stat().st_size != case["archive_bytes"]:
        raise SystemExit(f"{case['id']}: pinned archive size changed")
    if sha256(case["reference_pdf"]) != case["reference_pdf_sha256"]:
        raise SystemExit(f"{case['id']}: retained reference PDF changed")
    if case["reference_pdf"].stat().st_size != case["reference_pdf_bytes"]:
        raise SystemExit(f"{case['id']}: retained reference PDF size changed")
    checked = 0
    for snapshot in case["reference_aux_snapshots"]:
        for name, record in snapshot["files"].items():
            path = Path(record["path"])
            if not path.is_file() or sha256(path) != record["sha256"]:
                raise SystemExit(f"{case['id']}: reference auxiliary p{snapshot['pass']} {name} changed")
            if path.stat().st_size != record["bytes"]:
                raise SystemExit(f"{case['id']}: reference auxiliary size p{snapshot['pass']} {name}")
            checked += 1
    for name, record in case["reference_final_aux"].items():
        path = Path(record["path"])
        if not path.is_file() or sha256(path) != record["sha256"]:
            raise SystemExit(f"{case['id']}: retained final auxiliary {name} changed")
    for number, files in case["reference_external_outputs"].items():
        for name, record in files.items():
            path = Path(record["path"])
            if not path.is_file() or sha256(path) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external output p{number} {name} changed")
            checked += 1
    for number, record in case["reference_engine_logs"].items():
        path = Path(record["path"])
        if not path.is_file() or sha256(path) != record["sha256"]:
            raise SystemExit(f"{case['id']}: reference log p{number} changed")
    for command in case["reference_external_commands"]:
        record = command["log"]
        path = Path(record["path"])
        if not path.is_file() or sha256(path) != record["sha256"]:
            raise SystemExit(f"{case['id']}: external command log changed")
    for record in case["source_owned_bbl"]:
        source_path = case["source"] / record["path"]
        if (not source_path.is_file() or source_path.stat().st_size != record["bytes"]
                or sha256(source_path) != record["sha256"]):
            raise SystemExit(f"{case['id']}: pinned source-owned bbl {record['path']} changed")
    return {"archive": case["archive_sha256"],
            "source": case["source_tree_sha256"],
            "prepared": case["prepared_tree_sha256"],
            "reference_pdf": case["reference_pdf_sha256"],
            "source_owned_bbl": case["source_owned_bbl"],
            "reference_final_aux": {name: value["sha256"]
                                    for name, value in case["reference_final_aux"].items()},
            "reference_aux_files_checked": checked}


def external_bytes(case: dict) -> tuple[dict[int, dict[str, bytes]], list[dict]]:
    installed: dict[int, dict[str, bytes]] = {}
    manifest = []
    for number, files in sorted(case["reference_external_outputs"].items()):
        installed[number] = {}
        for name, record in files.items():
            path = Path(record["path"])
            data = path.read_bytes()
            if digest_bytes(data) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external output p{number} {name} changed")
            installed[number][name] = data
            source_owned = False
            source_path = case["source"] / name
            if (source_path.is_file() and source_path.read_bytes() == data
                    and not any(command["pass"] == number
                                for command in case["reference_external_commands"])):
                source_owned = True
            manifest.append({"pass": number, "file": name,
                             "sha256": record["sha256"], "bytes": len(data),
                             "source_owned": source_owned})
    return installed, manifest


def save_aux_evidence(case: dict, snapshots: list[dict], case_dir: Path) -> dict:
    root = case_dir / "aux"
    if root.exists():
        shutil.rmtree(root)
    passes = []
    for snapshot in snapshots:
        number = snapshot["pass"]
        candidate_files = {}
        for name, data in sorted(snapshot["files"].items()):
            path = root / "candidate" / f"pass-{number}" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            candidate_files[name] = {"bytes": len(data), "sha256": digest_bytes(data),
                                     "path": str(path)}
        reference_snapshot = case["reference_aux_snapshots"][number - 1]
        reference_files = {}
        for name, record in sorted(reference_snapshot["files"].items()):
            data = Path(record["path"]).read_bytes()
            if digest_bytes(data) != record["sha256"]:
                raise SystemExit(f"{case['id']}: reference aux p{number} {name} changed")
            path = root / "reference" / f"pass-{number}" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            reference_files[name] = {"bytes": len(data), "sha256": record["sha256"],
                                     "path": str(path)}
        passes.append({"pass": number,
                       "candidate": candidate_files,
                       "candidate_presence": snapshot_presence(snapshot["files"]),
                       "reference": reference_files,
                       "reference_presence": reference_snapshot["presence"]})
    index = {"passes": passes, "suffixes": sorted(AUX_SUFFIXES)}
    write_json(case_dir / "aux-index.json", index)
    return index


def save_external_evidence(case: dict, installed: dict[int, dict[str, bytes]],
                           manifest: list[dict], case_dir: Path) -> dict:
    root = case_dir / "external"
    if root.exists():
        shutil.rmtree(root)
    source_owned = {entry["pass"]: entry["file"] for entry in manifest if entry["source_owned"]}
    passes = []
    for number, files in sorted(installed.items()):
        candidate_files = {}
        for name, data in sorted(files.items()):
            path = root / "candidate" / f"pass-{number}" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            candidate_files[name] = {"bytes": len(data), "sha256": digest_bytes(data),
                                     "path": str(path)}
        reference_files = {}
        for name, record in sorted(case["reference_external_outputs"].get(number, {}).items()):
            path = Path(record["path"])
            data = path.read_bytes()
            if digest_bytes(data) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external output p{number} {name} changed")
            target = root / "reference" / f"pass-{number}" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            reference_files[name] = {"bytes": len(data), "sha256": record["sha256"],
                                     "path": str(target)}
        passes.append({"pass": number, "candidate": candidate_files,
                       "reference": reference_files,
                       "source_owned": source_owned.get(number)})
    index = {"passes": passes, "manifest": manifest,
             "commands": case["reference_external_commands"],
             "source_owned_passes": sorted(source_owned)}
    write_json(case_dir / "external-index.json", index)
    return index


def aux_compare(case: dict, snapshots: list[dict], evidence: dict,
                directory: Path) -> dict:
    differences = []
    pass_results = []
    for index in range(len(evidence["passes"])):
        reference = evidence["passes"][index]["reference"]
        candidate = evidence["passes"][index]["candidate"]
        ref_names, cand_names = set(reference), set(candidate)
        missing = sorted(ref_names - cand_names)
        extra = sorted(cand_names - ref_names)
        changed = sorted(name for name in ref_names & cand_names
                         if reference[name]["sha256"] != candidate[name]["sha256"])
        byte_equal = sorted(name for name in ref_names & cand_names
                            if Path(reference[name]["path"]).read_bytes()
                            == Path(candidate[name]["path"]).read_bytes())
        byte_changed = sorted(set(ref_names & cand_names) - set(byte_equal))
        presence_ok = (evidence["passes"][index]["reference_presence"]
                       == evidence["passes"][index]["candidate_presence"])
        pass_results.append({
            "pass": index + 1, "reference_files": sorted(ref_names),
            "candidate_files": sorted(cand_names),
            "missing": missing, "extra": extra, "changed": changed,
            "present_byte_pairs": len(ref_names & cand_names),
            "equal_byte_pairs": len(byte_equal),
            "byte_changed": byte_changed,
            "exact_suffix_presence": not missing and not extra and presence_ok,
            "hashes_equal": not changed,
            "actual_bytes_equal": not byte_changed,
            "reference_presence": evidence["passes"][index]["reference_presence"],
            "candidate_presence": evidence["passes"][index]["candidate_presence"],
        })
        for name in missing:
            differences.append({"pass": index + 1, "file": name, "kind": "missing",
                                "reference_sha256": reference[name]["sha256"],
                                "candidate_sha256": None,
                                "reference_bytes": reference[name]["bytes"],
                                "candidate_bytes": None})
        for name in extra:
            differences.append({"pass": index + 1, "file": name, "kind": "extra",
                                "reference_sha256": None,
                                "candidate_sha256": candidate[name]["sha256"],
                                "reference_bytes": None,
                                "candidate_bytes": candidate[name]["bytes"]})
        for name in changed:
            differences.append({"pass": index + 1, "file": name, "kind": "changed",
                                "reference_sha256": reference[name]["sha256"],
                                "candidate_sha256": candidate[name]["sha256"],
                                "reference_bytes": reference[name]["bytes"],
                                "candidate_bytes": candidate[name]["bytes"]})
            target = directory / f"pass-{index + 1:02d}" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.with_name(target.name + ".reference").write_bytes(
                Path(reference[name]["path"]).read_bytes())
            target.with_name(target.name + ".candidate").write_bytes(
                Path(candidate[name]["path"]).read_bytes())
    for index in range(len(evidence["passes"]), case["passes"]):
        reference = case["reference_aux_snapshots"][index]
        pass_results.append({
            "pass": index + 1,
            "reference_files": sorted(reference["files"]),
            "candidate_files": [], "missing": sorted(reference["files"]),
            "extra": [], "changed": [], "exact_suffix_presence": False,
            "hashes_equal": False,
            "reference_presence": reference["presence"],
            "candidate_presence": {},
        })
        differences.append({"pass": index + 1, "file": "*", "kind": "missing_pass",
                            "reference_sha256": None, "candidate_sha256": None,
                            "reference_bytes": None, "candidate_bytes": None})
    final_reference = evidence["passes"][-1]["reference"] if evidence["passes"] else {}
    final_candidate = evidence["passes"][-1]["candidate"] if evidence["passes"] else {}
    final_byte_equal = (len(evidence["passes"]) == case["passes"]
                        and set(final_reference) == set(final_candidate)
                        and all(Path(final_reference[name]["path"]).read_bytes()
                                == Path(final_candidate[name]["path"]).read_bytes()
                                for name in final_reference))
    present_byte_pairs = sum(entry["present_byte_pairs"] for entry in pass_results)
    equal_byte_pairs = sum(entry["equal_byte_pairs"] for entry in pass_results)
    suffix_flags = sum(len(entry["reference_presence"]) for entry in pass_results)
    return {"passed": bool(case["passes"] and len(evidence["passes"]) == case["passes"]
                           and not differences and final_byte_equal
                           and present_byte_pairs == equal_byte_pairs),
            "passes": case["passes"], "passes_completed": len(evidence["passes"]),
            "difference_count": len(differences),
            "differences": differences[:200], "pass_results": pass_results,
            "final_aux_bytes_equal": final_byte_equal,
            "present_byte_pairs": present_byte_pairs,
            "equal_byte_pairs": equal_byte_pairs,
            "suffix_flags": suffix_flags,
            "suffixes": sorted(AUX_SUFFIXES)}


def validate_pdf(path: Path) -> dict:
    """Independent validity check mirroring the public comparer's early guards."""
    import pikepdf
    import pymupdf as fitz
    try:
        with fitz.open(path) as document:
            mupdf = {"is_pdf": document.is_pdf, "needs_pass": document.needs_pass,
                     "is_repaired": document.is_repaired, "pages": len(document)}
        with pikepdf.open(path, attempt_recovery=False) as document:
            pikepdf_pages = len(document.pages)
        valid = (mupdf["is_pdf"] and not mupdf["needs_pass"] and not mupdf["is_repaired"]
                 and mupdf["pages"] > 0 and pikepdf_pages == mupdf["pages"])
        return {"valid": valid, "pages": mupdf["pages"], "pikepdf_pages": pikepdf_pages,
                "needs_pass": mupdf["needs_pass"], "is_repaired": mupdf["is_repaired"]}
    except Exception as exc:
        return {"valid": False, "error": f"{type(exc).__name__}: {exc}"}


def first_gate_divergence(comparison: dict) -> dict | None:
    if comparison.get("issues"):
        issue = comparison["issues"][0]
        return {"kind": "document_or_structure", "issue": issue.get("kind"),
                "details": issue.get("differences", [])[:4]}
    if comparison.get("reference_pages") != comparison.get("candidate_pages"):
        return {"kind": "page_count", "reference": comparison.get("reference_pages"),
                "candidate": comparison.get("candidate_pages")}
    for page in comparison.get("pages", []):
        counts = {k: v for k, v in page.get("counts", {}).items() if v}
        if counts:
            details = page.get("details", [])[:4]
            return {"kind": "page", "page": page["page"], "counts": counts,
                    "details": details,
                    "reference_glyphs": page.get("reference_glyphs"),
                    "candidate_glyphs": page.get("candidate_glyphs")}
    return None


def first_target_divergence(comparison: dict) -> dict | None:
    for page in comparison.get("target_pages", []):
        if not page.get("identical"):
            return {"page": page["page"],
                    "reference_tokens": page.get("reference_tokens"),
                    "candidate_tokens": page.get("candidate_tokens"),
                    "first_different_byte": page.get("first_different_byte"),
                    "missing_from": page.get("missing_from")}
    return None


def font_divergence(comparison: dict) -> dict | None:
    for page in comparison.get("pages", []):
        for detail in page.get("details", []):
            if detail.get("kind") == "fonts":
                return {"page": page["page"],
                        "differences": detail.get("differences", [])[:4]}
    return None


def log_errors(log: Path) -> list[dict]:
    if not log.is_file():
        return [{"pass": None, "line": f"missing log {log}"}]
    errors = []
    for line in log.read_text(errors="replace").splitlines():
        stripped = line.strip()
        if (stripped.startswith("!") or "Fatal error occurred" in line
                or "Emergency stop" in line or stripped.startswith("Runaway argument")
                or re.match(r"^[^\s].*:\d+: ", line)):
            match = re.search(r"engine-pass-(\d+)", log.name)
            errors.append({"pass": int(match.group(1)) if match else None,
                           "line": stripped[:400]})
    return errors


def source_only_check(case: dict, candidate: Path) -> dict:
    source_aux = aux_files(case["source"])
    candidate_aux = aux_files(candidate)
    if candidate_aux != source_aux:
        raise RuntimeError("candidate workdir contains non-source auxiliary bytes before pass 1")
    main_pdf = candidate / (Path(case["main"]).stem + ".pdf")
    source_main_pdf = case["source"] / (Path(case["main"]).stem + ".pdf")
    if main_pdf.exists() != source_main_pdf.exists():
        raise RuntimeError("candidate workdir contains a seeded output PDF before pass 1")
    return {"source_owned_aux": sorted(source_aux),
            "candidate_initial_aux": sorted(candidate_aux),
            "prepass1_names_equal_pristine_source": sorted(source_aux) == sorted(candidate_aux),
            "prepass1_bytes_equal_pristine_source": candidate_aux == source_aux,
            "prepass1_sha256": {name: digest_bytes(data)
                                for name, data in sorted(source_aux.items())},
            "output_pdf_seed": main_pdf.exists(),
            "source_owned_aux_bytes": {name: len(data) for name, data in source_aux.items()}}


def save_pdf_evidence(case: dict, candidate_pdf: Path, case_dir: Path) -> dict:
    """Retain both PDFs' exact bytes as per-case evidence (read-only copies)."""
    root = case_dir / "pdf"
    root.mkdir(parents=True, exist_ok=True)
    reference_data = case["reference_pdf"].read_bytes()
    if (digest_bytes(reference_data) != case["reference_pdf_sha256"]
            or len(reference_data) != case["reference_pdf_bytes"]):
        raise RuntimeError("reference PDF changed before evidence copy")
    candidate_data = candidate_pdf.read_bytes()
    reference_path = root / "reference.pdf"
    candidate_path = root / "candidate.pdf"
    reference_path.write_bytes(reference_data)
    candidate_path.write_bytes(candidate_data)
    return {"reference": {"path": str(reference_path), "bytes": len(reference_data),
                          "sha256": digest_bytes(reference_data)},
            "candidate": {"path": str(candidate_path), "bytes": len(candidate_data),
                          "sha256": digest_bytes(candidate_data)}}


def execution_records() -> list[dict]:
    records = []
    for record in _EXECUTIONS:
        entry = dict(record)
        error = entry.get("error") or ""
        match = re.search(r"Command exited (\d+)", error)
        entry["exit_code"] = int(match.group(1)) if match else (0 if not error else None)
        entry["timed_out"] = "Timed out" in error
        records.append(entry)
    return records


def run_case(case: dict, output: Path, timeout: float) -> dict:
    case_dir = output / "cases" / case["id"]
    result_path = case_dir / "case.json"
    if result_path.exists():
        existing = json.loads(result_path.read_text())
        if existing.get("status") not in {"not_run", None}:
            print(f"{case['id']}: already recorded ({existing.get('status')})", flush=True)
            return existing
    if case_dir.exists():
        shutil.rmtree(case_dir)
    case_dir.mkdir(parents=True)
    started, clock = utc(), time.monotonic()
    engine_before = verify_engine()
    source_before = source_runtime_proof()
    verified = verify_reference_case(case)
    external, external_manifest = external_bytes(case)
    result = {"id": case["id"], "status": "not_run", "started_utc": started,
              "timeout_seconds": timeout, "passes_locked": case["passes"],
              "reference_pages": case["reference_pages"], "main": case["main"],
              "class": case["class"], "source": str(case["source"]),
              "source_tree_sha256": verified["source"],
              "prepared_tree_sha256": verified["prepared"],
              "archive_sha256": verified["archive"],
              "source_owned_bbl": verified.get("source_owned_bbl", []),
              "reference_pdf": str(case["reference_pdf"]),
              "reference_sha256": verified["reference_pdf"],
              "reference_aux_snapshots": [
                  {"pass": snapshot["pass"],
                   "sha256": {name: value["sha256"]
                              for name, value in snapshot["files"].items()},
                   "presence": snapshot["presence"]}
                  for snapshot in case["reference_aux_snapshots"]],
              "reference_external_commands": case["reference_external_commands"],
              "external_installed": external_manifest,
              "external_source_owned": sorted(
                  {entry["pass"] for entry in external_manifest if entry["source_owned"]}),
              "reference_warnings_count": case["reference_warnings_count"],
              "engine": {"binary_sha256": BINARY_SHA256,
                         "format_sha256": FORMAT_SHA256,
                         "engine_argv": ENGINE,
                         "source_runtime_proof": source_before},
              "engine_before": engine_before}
    write_json(case_dir / "input.json", result)
    phase = "prepare"
    captured: list[dict] = []
    try:
        prepared = case_dir / "prepared"
        preparation = prepare({"id": case["id"], "suite": "stage7-arxiv",
                               "source": case["source"], "main": case["main"]},
                              prepared, timeout=timeout, variant="unmodified")
        if preparation["prepared_tree_sha256"] != case["source_tree_sha256"]:
            raise RuntimeError("prepared candidate tree differs from pinned source")
        if (preparation["compile_fixes"] or preparation["converted_eps"]
                or preparation["replacements"] or preparation["latin_modern_injected"]):
            raise RuntimeError(f"unexpected preparation edits: {preparation}")
        result["preparation"] = preparation
        result["prepared_tree_before_sha256"] = tree_digest(prepared)
        candidate = case_dir / "candidate"
        shutil.copytree(prepared, candidate)
        phase = "source-only check"
        result["source_only"] = source_only_check(case, candidate)
        phase = "candidate"
        _CAPTURED_SNAPSHOTS.clear()
        _EXECUTIONS.clear()
        info = build(ENGINE, case["main"], candidate, timeout=timeout,
                     passes=case["passes"], external=external, run_tools=False)
        captured = list(_CAPTURED_SNAPSHOTS)
        result["candidate_invocations"] = execution_records()
        result["engine_exit"] = 0
        result["engine_passes"] = info["passes"]
        result["candidate_commands"] = info.get("commands", [])
        result["candidate_log"] = str(candidate / f"engine-pass-{info['passes']}.txt")
        result["candidate_pdf"] = str(candidate / info["pdf"])
        result["candidate_sha256"] = sha256(candidate / info["pdf"])
        result["candidate_bytes"] = (candidate / info["pdf"]).stat().st_size
        result["candidate_external_tool_runs"] = info.get("external_commands", [])
        result["external_replay_passes"] = sorted(
            number for number, files in external.items() if files)
        result["external_replay_files"] = external_manifest
        result["pdf_validation"] = validate_pdf(candidate / info["pdf"])
        result["pdf_valid"] = result["pdf_validation"]["valid"]
        result["candidate_pages"] = result["pdf_validation"].get("pages")
        if result["pdf_valid"]:
            result["pdf_evidence"] = save_pdf_evidence(case, candidate / info["pdf"], case_dir)
        result["candidate_warnings"] = info.get("warnings", [])[:20]
        result["candidate_warnings_count"] = len(info.get("warnings", []))
        phase = "log error scan"
        errors = []
        for number in range(1, info["passes"] + 1):
            errors.extend(log_errors(candidate / f"engine-pass-{number}.txt"))
        result["tex_error_count"] = len(errors)
        result["tex_errors_first"] = errors[:10]
        phase = "auxiliary evidence"
        evidence = save_aux_evidence(case, info["snapshots"], case_dir)
        save_external_evidence(case, external, external_manifest, case_dir)
        result["candidate_aux_snapshots"] = [
            {"pass": snapshot["pass"],
             "sha256": {name: digest_bytes(data)
                        for name, data in snapshot["files"].items()},
             "bytes": {name: len(data) for name, data in snapshot["files"].items()},
             "presence": snapshot_presence(snapshot["files"])}
            for snapshot in info["snapshots"]]
        result["aux_match_by_pass"] = [
            case["reference_aux_snapshots"][index]["files"].keys()
            == info["snapshots"][index]["files"].keys()
            and case["reference_aux_snapshots"][index]["presence"]
            == snapshot_presence(info["snapshots"][index]["files"])
            and {name: value["sha256"]
                 for name, value in case["reference_aux_snapshots"][index]["files"].items()}
            == {name: digest_bytes(data)
                for name, data in info["snapshots"][index]["files"].items()}
            for index in range(case["passes"])]
        phase = "auxiliary comparison"
        auxiliary = aux_compare(case, info["snapshots"], evidence, case_dir / "aux-diff")
        result["auxiliary"] = auxiliary
        if not result["pdf_valid"]:
            result["status"] = "candidate_invalid_pdf"
        else:
            phase = "comparison"
            comparison = compare_pdfs(case["reference_pdf"], candidate / info["pdf"],
                                      case_dir / "diff", dpi=144)
            result["comparison"] = comparison
            result["candidate_pages"] = comparison.get("candidate_pages")
            result["gate_pdf_passed"] = comparison["gate_passed"]
            result["gate_plus_aux_passed"] = comparison["gate_passed"] and auxiliary["passed"]
            result["target_passed"] = comparison["target_passed"]
            result["near_passed"] = comparison["near_passed"]
            result["visual_exact"] = comparison.get("visual_exact")
            result["structure_exact"] = comparison.get("structure_exact")
            result["byte_equal"] = comparison["byte_equal"]
            result["first_aux_difference"] = (auxiliary["differences"][0]
                                              if auxiliary["differences"] else None)
            result["first_gate_divergence"] = first_gate_divergence(comparison)
            result["first_target_divergence"] = first_target_divergence(comparison)
            result["first_font_divergence"] = font_divergence(comparison)
            if result["tex_error_count"]:
                result["status"] = "candidate_tex_error"
            else:
                result["status"] = ("passed" if result["gate_pdf_passed"]
                                    and result["target_passed"] and auxiliary["passed"]
                                    else "different")
    except BuildError as exc:
        message = str(exc)
        match = re.search(r"Command exited (\d+)", message)
        result.update(status="candidate_timeout" if "Timed out" in message
                      else "candidate_error",
                      engine_exit=int(match.group(1)) if match else None,
                      pdf_valid=False, error=message[-6000:],
                      candidate_log=str(exc.log) if exc.log else None)
        log_path = Path(exc.log) if exc.log else None
        errors = log_errors(log_path) if log_path else []
        result["tex_error_count"] = len(errors)
        result["tex_errors_first"] = errors[:10]
        result["candidate_invocations"] = execution_records()
        captured = list(_CAPTURED_SNAPSHOTS)
        try:
            result["auxiliary"] = aux_compare(case, captured, save_aux_evidence(
                case, captured, case_dir), case_dir / "aux-diff")
            save_external_evidence(case, external, external_manifest, case_dir)
        except Exception as inner:
            result["auxiliary_error"] = f"{type(inner).__name__}: {inner}"[-2000:]
    except Exception as exc:  # comparison/reference-integrity failures stay per case
        result.update(status=f"{phase.replace(' ', '_')}_error",
                      error=f"{type(exc).__name__}: {exc}"[-6000:])
        captured = list(_CAPTURED_SNAPSHOTS)
        if captured:
            try:
                result["auxiliary"] = aux_compare(case, captured, save_aux_evidence(
                    case, captured, case_dir), case_dir / "aux-diff")
            except Exception as inner:
                result["auxiliary_error"] = f"{type(inner).__name__}: {inner}"[-2000:]
    finally:
        elapsed = time.monotonic() - clock
        result["elapsed_seconds"] = round(elapsed, 3)
        result["finished_utc"] = utc()
        try:
            result["post_source_tree_sha256"] = tree_digest(case["source"])
            result["source_unchanged"] = (result["post_source_tree_sha256"]
                                          == case["source_tree_sha256"])
        except Exception as exc:
            result["source_unchanged"] = False
            result["source_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        prepared_path = case_dir / "prepared"
        if prepared_path.is_dir():
            try:
                result["prepared_unchanged"] = (tree_digest(prepared_path)
                                                == case["prepared_tree_sha256"])
            except Exception as exc:
                result["prepared_unchanged"] = False
                result["prepared_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        else:
            result["prepared_unchanged"] = None
        if result.get("source_unchanged") is False:
            result["status"] = "source_changed"
        if result.get("prepared_unchanged") is False:
            result["status"] = "prepared_changed"
        try:
            post_reference = verify_reference_case(case)
            result["reference_unchanged"] = stable(post_reference) == stable(verified)
            if not result["reference_unchanged"]:
                result["status"] = "reference_changed"
        except Exception as exc:
            result["reference_unchanged"] = False
            result["status"] = "reference_changed"
            result["reference_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        try:
            result["engine_after"] = verify_engine()
            result["engine_unchanged"] = (stable(result["engine_after"])
                                          == stable(engine_before))
            if not result["engine_unchanged"]:
                result["status"] = "engine_changed"
        except Exception as exc:
            result["engine_unchanged"] = False
            result["status"] = "engine_changed"
            result["engine_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        try:
            result["source_runtime_after"] = source_runtime_proof()
            result["trial_head_before"] = source_before["trial_head"]
            result["trial_head_after"] = result["source_runtime_after"]["trial_head"]
            result["source_runtime_unchanged"] = (
                stable(source_runtime_key(result["source_runtime_after"]))
                == stable(source_runtime_key(source_before)))
            if not result["source_runtime_unchanged"]:
                result["status"] = "source_runtime_changed"
        except Exception as exc:
            result["source_runtime_unchanged"] = False
            result["status"] = "source_runtime_changed"
            result["source_runtime_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        write_json(result_path, result)
        print(f"{case['id']}: {result['status']} gate={result.get('gate_pdf_passed')} "
              f"target={result.get('target_passed')} aux={result.get('auxiliary', {}).get('passed')} "
              f"err={result.get('tex_error_count')} {result['elapsed_seconds']}s", flush=True)
    return result


def aggregate(output: Path, cases: list[dict], preflight: dict,
              source_runtime: dict, engine: dict) -> dict:
    summaries = []
    for case in cases:
        path = output / "cases" / case["id"] / "case.json"
        if not path.exists():
            summaries.append({"id": case["id"], "status": "not_run",
                              "reference_pages": case["reference_pages"],
                              "passes": case["passes"]})
            continue
        record = json.loads(path.read_text())
        comparison = record.get("comparison") or {}
        auxiliary = record.get("auxiliary") or {}
        summaries.append({
            "id": case["id"], "status": record.get("status"),
            "class": record.get("class"), "passes": case["passes"],
            "reference_pages": case["reference_pages"],
            "candidate_pages": record.get("candidate_pages"),
            "gate_pdf_passed": record.get("gate_pdf_passed"),
            "gate_plus_aux_passed": record.get("gate_plus_aux_passed"),
            "target_passed": record.get("target_passed"),
            "near_passed": record.get("near_passed"),
            "visual_exact": record.get("visual_exact"),
            "structure_exact": record.get("structure_exact"),
            "aux_passed": auxiliary.get("passed"),
            "aux_passes_completed": auxiliary.get("passes_completed"),
            "aux_difference_count": auxiliary.get("difference_count"),
            "aux_suffix_flags": auxiliary.get("suffix_flags"),
            "aux_present_byte_pairs": auxiliary.get("present_byte_pairs"),
            "aux_equal_byte_pairs": auxiliary.get("equal_byte_pairs"),
            "aux_match_by_pass": record.get("aux_match_by_pass"),
            "final_aux_bytes_equal": auxiliary.get("final_aux_bytes_equal"),
            "byte_equal": record.get("byte_equal"),
            "engine_exit": record.get("engine_exit"),
            "engine_passes": record.get("engine_passes"),
            "candidate_commands": record.get("candidate_commands"),
            "pdf_valid": record.get("pdf_valid"),
            "tex_error_count": record.get("tex_error_count"),
            "candidate_external_tool_runs": record.get("candidate_external_tool_runs"),
            "external_replay_passes": record.get("external_replay_passes"),
            "external_source_owned": record.get("external_source_owned"),
            "reference_sha256": record.get("reference_sha256"),
            "candidate_sha256": record.get("candidate_sha256"),
            "candidate_bytes": record.get("candidate_bytes"),
            "reference_bytes": comparison.get("reference_bytes"),
            "candidate_warnings_count": record.get("candidate_warnings_count"),
            "first_aux_difference": record.get("first_aux_difference"),
            "first_gate_divergence": record.get("first_gate_divergence"),
            "first_target_divergence": record.get("first_target_divergence"),
            "first_font_divergence": record.get("first_font_divergence"),
            "source_only": record.get("source_only"),
            "elapsed_seconds": record.get("elapsed_seconds"),
            "source_unchanged": record.get("source_unchanged"),
            "prepared_unchanged": record.get("prepared_unchanged"),
            "reference_unchanged": record.get("reference_unchanged"),
            "error": record.get("error"),
            "case_json": str(output / "cases" / case["id"] / "case.json"),
            "candidate_log": record.get("candidate_log"),
            "candidate_pdf": record.get("candidate_pdf"),
        })
    measured = [c for c in summaries if c.get("gate_pdf_passed") is not None]
    verdict = [c for c in summaries if c.get("gate_pdf_passed") is not None]
    statuses = Counter(c["status"] for c in summaries)
    no_verdict = [c for c in summaries if c.get("status") in {
        "comparison_error", "candidate_invalid_pdf", "candidate_error",
        "candidate_timeout", "no_verdict"} or "error" in str(c.get("status"))]
    report = {
        "schema_version": 1, "generated_utc": utc(),
        "selection": {"stage7_reference_ready": [c["id"] for c in cases],
                      "pilot_cases": len(cases),
                      "intake_counts_not_pilot_counts": True,
                      "preflight_counts": preflight["counts"],
                      "unavailable": preflight["unavailable"],
                      "excluded": preflight["excluded"],
                      "source_owned_bbl_cases": preflight["source_owned_bbl_cases"],
                      "source_owned_bbl": preflight["source_owned_bbl"],
                      "generated_bbl": {ident: records
                                        for ident, records in GENERATED_BBL_EXPECTED.items()},
                      "dedup": preflight["dedup"]},
        "engine": {**engine, "source_runtime": source_runtime,
                   "note": "retained reviewed debug binary; no build, format rebuild or sibling binary"},
        "reference_protocol": {"note": REFERENCE,
                               "command": preflight["reference_command"],
                               "environment": preflight["reference_environment"],
                               "binary_sha256": preflight["reference_binary_sha256"],
                               "artifacts": "immutable stage-7 arXiv intake",
                               "reference_cache": str(REF_CACHE),
                               "source_lock_sha256": sha256(SOURCE_LOCK),
                               "reference_results_sha256": sha256(REFERENCE_RESULTS),
                               "raw_manifest_sha256": sha256(REF_CACHE / "logs/raw-sha256.txt"),
                               "passes_total": sum(c["passes"] for c in cases),
                               "pages_total": sum(c["reference_pages"] for c in cases),
                               "reference_external_tool_runs":
                                   preflight["reference_external_tool_runs"]},
        "counts": {
            "intake_selected": 30,
            "pilot_cases": len(cases),
            "reference_ready": len(cases),
            "reference_unavailable": len(preflight["unavailable"]),
            "excluded_not_pdflatex": len(preflight["excluded"]),
            "measured": len(measured),
            "verdict": len(verdict),
            "not_run": sum(1 for c in summaries if c["status"] == "not_run"),
            "engine_runs": sum(1 for c in summaries if c["status"] != "not_run"),
            "engine_exit_zero": sum(1 for c in summaries if c.get("engine_exit") == 0),
            "gate_target_aux_pass": sum(1 for c in summaries if c["status"] == "passed"),
            "gate_pdf_pass": sum(1 for c in summaries if c.get("gate_pdf_passed") is True),
            "gate_plus_aux_pass": sum(1 for c in summaries
                                      if c.get("gate_plus_aux_passed") is True),
            "target_pass": sum(1 for c in summaries if c.get("target_passed") is True),
            "aux_pass": sum(1 for c in summaries if c.get("aux_passed") is True),
            "aux_measured": sum(1 for c in summaries if c.get("aux_passed") is not None),
            "aux_passes_checked": sum(c["passes"] for c in summaries
                                      if c.get("aux_passed") is not None),
            "aux_suffix_flags_checked": sum(
                (c.get("aux_suffix_flags") or 0) for c in summaries),
            "aux_present_byte_pairs": sum(
                (c.get("aux_present_byte_pairs") or 0) for c in summaries),
            "aux_equal_byte_pairs": sum(
                (c.get("aux_equal_byte_pairs") or 0) for c in summaries),
            "pdf_valid": sum(1 for c in summaries if c.get("pdf_valid") is True),
            "tex_error_cases": sum(1 for c in summaries if (c.get("tex_error_count") or 0) > 0),
            "byte_equal": sum(1 for c in summaries if c.get("byte_equal") is True),
            "no_verdict": len(no_verdict),
            "errors": sum(1 for c in summaries if c["status"] and
                          ("error" in c["status"] or c["status"] in {
                              "candidate_timeout", "candidate_invalid_pdf",
                              "source_changed", "prepared_changed", "reference_changed"})),
            "statuses": dict(statuses),
            "reference_pages_locked": sum(c["reference_pages"] for c in cases),
            "reference_pages_measured": sum(c["reference_pages"] for c in measured),
            "reference_pages_with_verdict": sum(c["reference_pages"] for c in verdict),
            "candidate_pages_emitted": sum((c["candidate_pages"] or 0) for c in summaries
                                           if c["status"] != "not_run"),
            "candidate_pages_measured": sum((c["candidate_pages"] or 0) for c in measured),
            "candidate_external_tool_runs": sum(
                len(c.get("candidate_external_tool_runs") or []) for c in summaries),
            "reference_external_tool_runs": preflight["reference_external_tool_runs"],
            "source_owned_bbl_cases": len(preflight["source_owned_bbl_cases"]),
            "candidate_prepared_unchanged": sum(
                1 for c in summaries if c.get("prepared_unchanged") is True),
            "source_unchanged": sum(1 for c in summaries if c.get("source_unchanged") is True),
            "reference_unchanged": sum(
                1 for c in summaries if c.get("reference_unchanged") is True),
        },
        "cases": summaries,
        "raw_cache": str(output),
        "not_claimed": ["100-document engine acceptance",
                        "108 reference-ready as native passes",
                        "89 prior reference-ready rerun", "prior native pilot rerun",
                        "full combined corpus", "performance measurement",
                        "reference rerun or new reference hash",
                        "TRIP/e-TRIP", "normalization or gate exemptions",
                        "all-pages exactness beyond measured pages",
                        "whole-PDF byte identity", "font-6 or 14505 waiver change"],
    }
    write_json(output / "results.json", report)
    return report


def write_verification(output: Path, engine: dict, source_runtime: dict,
                       preflight_manifest: dict, post_manifest: dict,
                       cases: list[dict], preflight: dict) -> None:
    lines = [f"generated_utc {utc()}",
             f"trial_head {source_runtime['trial_head']}",
             f"tested_source {TESTED_SOURCE}",
             f"engine_merge {ENGINE_MERGE}",
             f"harness_source {HARNESS_SOURCE}",
             f"harness_diff_paths {len(source_runtime.get('harness_diff_paths', []))}",
             f"binary {engine['binary']}",
             f"binary_sha256 {engine['binary_sha256']}",
             f"binary_bytes {engine['binary_bytes']}",
             f"format {engine['format']}",
             f"format_sha256 {engine['format_sha256']}",
             f"format_bytes {engine['format_bytes']}",
             f"format_schema {engine['format_schema']}",
             f"reference_manifest_files {preflight_manifest['files']}",
             f"reference_manifest_self_entries {preflight_manifest['self_entries']}",
             f"reference_manifest_before_passed {preflight_manifest['passed']}",
             f"reference_manifest_after_passed {post_manifest['passed']}",
             f"reference_manifest_after_missing {len(post_manifest['missing'])}",
             f"reference_manifest_after_changed {len(post_manifest['changed'])}",
             f"source_lock_sha256 {sha256(SOURCE_LOCK)}",
             f"reference_results_sha256 {sha256(REFERENCE_RESULTS)}",
             f"intake_selected {preflight['counts']['intake_selected']}",
             f"pilot_cases {preflight['counts']['pilot_cases']}",
             f"reference_ready {preflight['counts']['reference_ready']}",
             f"reference_unavailable {preflight['counts']['reference_unavailable']}",
             f"excluded_not_pdflatex {preflight['counts']['excluded_not_pdflatex']}",
             f"ready_passes {preflight['counts']['ready_passes']}",
             f"ready_pages {preflight['counts']['ready_pages']}",
             f"reference_external_tool_runs {preflight['reference_external_tool_runs']}",
             f"source_owned_bbl_cases {','.join(preflight['source_owned_bbl_cases'])}"]
    for case in cases:
        path = output / "cases" / case["id"] / "case.json"
        if not path.exists():
            lines.append(f"case {case['id']} not_run")
            continue
        record = json.loads(path.read_text())
        lines.append(
            f"case {case['id']} status {record.get('status')} "
            f"passes {record.get('engine_passes')}/{case['passes']} "
            f"pages {record.get('candidate_pages')}/{case['reference_pages']} "
            f"engine_exit {record.get('engine_exit')} "
            f"source_unchanged {record.get('source_unchanged')} "
            f"prepared_unchanged {record.get('prepared_unchanged')} "
            f"reference_unchanged {record.get('reference_unchanged')} "
            f"aux {record.get('auxiliary', {}).get('passed')} "
            f"gate {record.get('gate_pdf_passed')} target {record.get('target_passed')} "
            f"tex_errors {record.get('tex_error_count')}")
    (output / "verification.txt").write_text("\n".join(lines) + "\n")


def preflight_record(cases: list[dict], engine: dict, source_runtime: dict,
                     preflight: dict, manifest: dict) -> dict:
    return {
        "schema_version": 1, "generated_utc": utc(),
        "purpose": ("Stage-7 arXiv native differential pilot run lock: retained reviewed "
                    "schema-33 runtime, immutable reference schedule, pristine pinned sources."),
        "branch": subprocess.run(["git", "-C", str(ROOT), "branch", "--show-current"],
                                 capture_output=True, text=True, check=True).stdout.strip(),
        "trial_head": source_runtime["trial_head"],
        "source_runtime_proof": source_runtime,
        "engine": engine,
        "reference": {
            "protocol": REFERENCE, "cache": str(REF_CACHE),
            "command": preflight["reference_command"],
            "environment": preflight["reference_environment"],
            "binary_sha256": preflight["reference_binary_sha256"],
            "source_lock_sha256": sha256(SOURCE_LOCK),
            "reference_results_sha256": sha256(REFERENCE_RESULTS),
            "stage7_commands_sha256": sha256(STAGE7_COMMANDS),
            "stage7_inventory_sha256": sha256(STAGE7_INVENTORY),
            "stage7_catalogue_sha256": sha256(STAGE7_CATALOGUE),
            "generated_bbl": {ident: records
                              for ident, records in GENERATED_BBL_EXPECTED.items()},
            "raw_manifest_sha256": manifest["manifest_sha256"],
            "raw_manifest_files": manifest["files"],
            "raw_manifest_self_entries": manifest["self_entries"],
            "raw_manifest_before_passed": manifest["passed"],
        },
        "disjointness": {
            "intake_selected": preflight["counts"]["intake_selected"],
            "pilot_cases": preflight["counts"]["pilot_cases"],
            "stage7_ready": preflight["counts"]["reference_ready"],
            "stage1_pinned": 23, "stage2_pinned": 20, "stage3_pinned": 20,
            "stage4_pinned": 20, "stage5_pinned": 20, "stage6_pinned": 30,
            "class_breadth": 8,
            "overlap": preflight["dedup"],
            "previous_native_pilots": ("stage-2/3/4/5/6 and class-breadth caches are disjoint; "
                                       "not inspected, polled or rerun"),
            "active_hpack_branch": "merged; not separately used or polled",
            "destination_gap_14505": "STILL RED; not inspected, retried or waived",
            "font6_gap": "user-deferred RED only in its old scope; not waived",
            "nested_destination_14505": "existing NOVERDICT/RED evidence unchanged",
        },
        "staging": [],
        "environment": engine["environment"],
        "cases": [{"id": case["id"], "class": case["class"], "pages": case["reference_pages"],
                   "passes": case["passes"], "main": case["main"],
                   "archive_sha256": case["archive_sha256"],
                   "source_tree_sha256": case["source_tree_sha256"],
                   "prepared_tree_sha256": case["prepared_tree_sha256"],
                   "reference_pdf_sha256": case["reference_pdf_sha256"],
                   "reference_external_commands": case["reference_external_commands"]}
                  for case in cases],
        "counts": preflight["counts"],
        "unavailable": preflight["unavailable"],
        "excluded": preflight["excluded"],
        "status": "started",
    }


def immutability_record(output: Path, cases: list[dict]) -> dict:
    records = {}
    for case in cases:
        path = output / "cases" / case["id"] / "case.json"
        if not path.exists():
            records[case["id"]] = {"status": "not_run"}
            continue
        record = json.loads(path.read_text())
        records[case["id"]] = {
            "source_unchanged": record.get("source_unchanged"),
            "prepared_unchanged": record.get("prepared_unchanged"),
            "reference_unchanged": record.get("reference_unchanged"),
            "engine_unchanged": record.get("engine_unchanged"),
            "source_runtime_unchanged": record.get("source_runtime_unchanged"),
            "source_tree_sha256": record.get("source_tree_sha256"),
            "post_source_tree_sha256": record.get("post_source_tree_sha256"),
            "prepared_tree_sha256": record.get("prepared_tree_sha256"),
            "reference_sha256": record.get("reference_sha256"),
            "reference_aux_snapshots_sha256": record.get("reference_aux_snapshots"),
            "binary_sha256": (record.get("engine_after") or {}).get("binary_sha256"),
            "format_sha256": (record.get("engine_after") or {}).get("format_sha256"),
        }
    summary = {
        "schema_version": 1, "generated_utc": utc(),
        "cases": records,
        "all_source_unchanged": all(v.get("source_unchanged") is True
                                    for v in records.values()),
        "all_prepared_unchanged": all(v.get("prepared_unchanged") is True
                                      for v in records.values()),
        "all_reference_unchanged": all(v.get("reference_unchanged") is True
                                       for v in records.values()),
        "all_engine_unchanged": all(v.get("engine_unchanged") is True
                                    for v in records.values()),
        "all_source_runtime_unchanged": all(v.get("source_runtime_unchanged") is True
                                            for v in records.values()),
    }
    write_json(output / "immutability.json", summary)
    return summary


def write_raw_manifest(output: Path) -> dict:
    entries = []
    for path in sorted(output.rglob("*")):
        if path.is_file() and path.name != "raw-sha256.txt":
            entries.append((sha256(path), path.relative_to(output).as_posix()))
    manifest = output / "raw-sha256.txt"
    manifest.write_text("".join(f"{digest}  {relative}\n"
                                for digest, relative in entries))
    missing, changed, self_entries = [], [], 0
    for digest, relative in entries:
        target = output / relative
        if not target.is_file():
            missing.append(relative)
        elif sha256(target) != digest:
            changed.append(relative)
    for line in manifest.read_text().splitlines():
        if line.endswith("  raw-sha256.txt"):
            self_entries += 1
    return {"files": len(entries), "self_entries": self_entries,
            "self_excluded": self_entries == 0,
            "missing": missing[:20], "changed": changed[:20],
            "manifest_sha256": sha256(manifest),
            "passed": not missing and not changed and self_entries == 0}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=CACHE)
    parser.add_argument("--ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--deadline-utc", default=None,
                        help="stop starting new cases at this UTC time")
    parser.add_argument("--preflight-only", action="store_true")
    args = parser.parse_args()
    os.environ["TMPDIR"] = "/var/tmp"
    engine = verify_engine()
    source_runtime = source_runtime_proof()
    manifest_before = raw_manifest_check()
    if not manifest_before["passed"]:
        raise SystemExit(f"stage-7 raw evidence manifest failed: {manifest_before}")
    cases, preflight = load_cases()
    selected_ids = args.ids or UNION_IDS
    by_id = {c["id"]: c for c in cases}
    unknown = set(selected_ids) - set(by_id)
    if unknown:
        parser.error(f"unknown ids: {sorted(unknown)}")
    cases = [by_id[ident] for ident in selected_ids]
    output = args.output.resolve()
    if output.is_relative_to(ROOT):
        parser.error("raw candidate output must stay outside git")
    output.mkdir(parents=True, exist_ok=True)
    union_proof = union_identity()
    if not union_proof["passed"]:
        raise SystemExit(f"union identity proof failed: {union_proof}")
    write_json(output / "engine.json", engine)
    write_json(output / "source-runtime.json", source_runtime)
    write_json(output / "union-identity.json", union_proof)
    run_lock = preflight_record(cases, engine, source_runtime, preflight, manifest_before)
    run_lock["union_identity"] = union_proof
    write_json(output / "run-lock.json", run_lock)
    write_json(output / "preflight.json", {"manifest": manifest_before,
                                           "preflight": preflight})
    if args.preflight_only:
        write_verification(output, engine, source_runtime, manifest_before,
                           manifest_before, cases, preflight)
        print(json.dumps({"engine": engine["binary_sha256"],
                          "format": engine["format_sha256"],
                          "manifest": manifest_before,
                          "preflight": preflight["counts"]}, indent=1), flush=True)
        return 0
    deadline = (datetime.strptime(args.deadline_utc, "%Y-%m-%dT%H:%M:%SZ")
                .replace(tzinfo=timezone.utc) if args.deadline_utc else None)
    # Block-level instrumentation: capture the exact per-pass auxiliary bytes
    # build returns (after any external-output install), without changing build.
    texbuild._aux_files = _remember_aux
    texbuild.execute = _timed_execute
    for index, case in enumerate(cases):
        if deadline is not None and datetime.now(timezone.utc) >= deadline:
            print(f"deadline reached before {case['id']}; remaining cases not_run", flush=True)
            break
        record = run_case(case, output, args.timeout)
        write_json(output / "progress.json", {
            "generated_utc": utc(), "completed": index + 1, "total": len(cases),
            "last": case["id"], "last_status": record.get("status"),
            "statuses": {c["id"]: (json.loads((output / "cases" / c["id"] / "case.json").read_text())
                                   .get("status")
                                   if (output / "cases" / c["id"] / "case.json").exists()
                                   else "not_run")
                         for c in cases}})
    texbuild._aux_files = _ORIGINAL_AUX_FILES
    texbuild.execute = _ORIGINAL_EXECUTE
    report = aggregate(output, cases, preflight, source_runtime, engine)
    manifest_after = raw_manifest_check()
    write_json(output / "postflight.json", {"manifest": manifest_after})
    write_verification(output, engine, source_runtime, manifest_before, manifest_after,
                       cases, preflight)
    run_lock.update(status="completed" if report["counts"]["not_run"] == 0 else "partial",
                    finished_utc=utc(), post_manifest=manifest_after,
                    results_sha256=sha256(output / "results.json"),
                    counts_actual=report["counts"])
    write_json(output / "run-lock.json", run_lock)
    immutability = immutability_record(output, cases)
    write_json(output / "immutability.json", immutability)
    raw_manifest = write_raw_manifest(output)
    print(json.dumps(report["counts"], indent=1), flush=True)
    print(json.dumps({"raw_manifest": raw_manifest, "immutability": {
        key: value for key, value in immutability.items() if key.startswith("all_")}},
        indent=1), flush=True)
    return 0 if manifest_after["passed"] and raw_manifest["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
