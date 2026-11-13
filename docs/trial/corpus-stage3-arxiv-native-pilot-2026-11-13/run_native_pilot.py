#!/usr/bin/env python3
"""Report-local native differential pilot for the 11 stage-3 arXiv ready cases.

The reference side is reused, never recompiled: the stage-3 intake locked the
pass schedule, every-pass auxiliary bytes, external BibTeX outputs, logs and
PDF hashes.  This driver verifies every reference artifact, stages the pristine
pinned source with the public texbench prepare/build APIs, runs the retained
reviewed native binary and schema-32 format, installs the retained external
outputs after the exact reference passes, and compares every candidate pass's
auxiliary bytes and the final PDF with the public texbench comparer.

It edits no harness, engine, source, format or reference artifact.  Raw
candidate work stays outside git.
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

STAGE3 = ROOT / "docs/trial/corpus-expansion-stage3-arxiv-2026-11-13"
SOURCE_LOCK = STAGE3 / "source-lock.json"
REFERENCE_RESULTS = STAGE3 / "reference-results.json"
STAGE3_COMMANDS = STAGE3 / "commands.sh"
STAGE3_INVENTORY = STAGE3 / "reference_inventory.py"
STAGE1_LOCK = ROOT / "docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json"
STAGE2_LOCK = ROOT / "docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json"
CLASS_LOCK = ROOT / "docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json"
REF_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13")
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-native-pilot-2026-11-13")
BINARY = Path("/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt")
BINARY_SHA256 = "3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f"
FORMAT_SHA256 = "32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d"
TESTED_SOURCE = "e7960bc2df6d12c6b174240a4cfc564243922e9d"
ENGINE_MERGE = "7a6930cdf97b89e5b070f213a009afd2088d921b"
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-interaction=nonstopmode", "{main}"]
REFERENCE = "retained stage-3 pdfLaTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)"
AUX_SUFFIXES = {".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx", ".ind", ".bcf", ".nav", ".snm"}
EXPECTED = {
    SOURCE_LOCK: "cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51",
    REFERENCE_RESULTS: "f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732",
    STAGE3_COMMANDS: "6e214bb6c64d3b259ee139115c607cfbd2bf68991dd340ee0ed925412639e0c8",
    STAGE3_INVENTORY: "f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5",
    REF_CACHE / "logs/raw-sha256.txt": "b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f",
}
ORIGINAL_EIGHT = ["1207.7214", "1406.2661", "1412.6980", "1512.03385",
                  "1706.03762", "1810.04805", "math/0211159", "quant-ph/9508027"]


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


def aux_files(tree: Path) -> dict[str, bytes]:
    return {p.relative_to(tree).as_posix(): p.read_bytes()
            for p in sorted(tree.rglob("*"))
            if p.is_file() and p.suffix in AUX_SUFFIXES}


def verify_engine() -> dict:
    missing = [str(p) for p in (BINARY, FORMAT) if not p.is_file()]
    if missing:
        raise SystemExit(f"retained engine/format unavailable: {missing}")
    binary_sha, format_sha = sha256(BINARY), sha256(FORMAT)
    if binary_sha != BINARY_SHA256:
        raise SystemExit(f"binary hash mismatch: {binary_sha}")
    if format_sha != FORMAT_SHA256:
        raise SystemExit(f"format hash mismatch: {format_sha}")
    header = FORMAT.read_bytes()[:12]
    if header[:8] != b"LRSFMT01":
        raise SystemExit(f"format magic mismatch: {header[:8]!r}")
    version = int.from_bytes(header[8:12], "little")
    if version != 32:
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


def source_runtime_proof() -> dict:
    command = ["git", "-C", str(ROOT), "diff", "--name-only", f"{TESTED_SOURCE}..HEAD",
               "--", "crates/lrs-vm/src", "crates/lrs-kpse/src", "vendor",
               "Cargo.toml", "Cargo.lock"]
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    names = [line for line in result.stdout.splitlines() if line.strip()]
    head = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True).stdout.strip()
    if result.returncode or names:
        raise SystemExit(f"engine source differs from tested {TESTED_SOURCE}: {names[:20]}")
    merge_check = subprocess.run(
        ["git", "-C", str(ROOT), "diff", "--name-only", f"{TESTED_SOURCE}..{ENGINE_MERGE}",
         "--", "crates/lrs-vm/src", "crates/lrs-kpse/src", "vendor",
         "Cargo.toml", "Cargo.lock"], capture_output=True, text=True, check=False)
    merge_names = [line for line in merge_check.stdout.splitlines() if line.strip()]
    if merge_check.returncode or merge_names:
        raise SystemExit(f"engine merge {ENGINE_MERGE} differs from tested source: {merge_names[:20]}")
    return {"trial_head": head, "tested_source": TESTED_SOURCE,
            "engine_merge": ENGINE_MERGE, "diff_paths": [],
            "proof": (f"git diff {TESTED_SOURCE}..HEAD -- crates/lrs-vm/src "
                      "crates/lrs-kpse/src vendor Cargo.toml Cargo.lock is empty")}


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
            "passed": len(lines) == 1251 and self_entries == 0 and not missing and not changed}


def lock_ids(path: Path) -> set[str]:
    data = json.loads(path.read_text())
    return {item["id"] for item in data["items"]}


def load_cases() -> tuple[list[dict], dict]:
    for path, expected in EXPECTED.items():
        actual = sha256(path)
        if actual != expected:
            raise SystemExit(f"stage-3 artifact hash mismatch: {path} {actual} != {expected}")
    lock = json.loads(SOURCE_LOCK.read_text())
    results = json.loads(REFERENCE_RESULTS.read_text())
    by_id = {case["id"]: case for case in results["cases"]}
    items = lock["items"]
    ids = [item["id"] for item in items]
    statuses = Counter(item["status"] for item in items)
    if len(items) != 20 or len(set(ids)) != 20 or statuses != Counter({
            "reference_ready": 11, "reference_unavailable": 8,
            "excluded_not_pdflatex": 1}):
        raise SystemExit(f"unexpected stage-3 status counts: {dict(statuses)}")
    if any(item.get("native_status") != "not_run" for item in items):
        raise SystemExit("a stage-3 native_status is not not_run")
    unavailable = [{"id": item["id"], "reason": item.get("reason"),
                    "first_failure": (item.get("error_excerpt") or "").splitlines()[:1]}
                   for item in items if item["status"] == "reference_unavailable"]
    excluded = [{"id": item["id"], "declared_compiler": item.get("declared_compiler"),
                 "reason": item.get("reason")}
                for item in items if item["status"] == "excluded_not_pdflatex"]
    ready_items = [item for item in items if item["status"] == "reference_ready"]
    ready_cases = [by_id[item["id"]] for item in ready_items]
    if len(ready_items) != 11 or len(ready_cases) != 11:
        raise SystemExit("expected exactly 11 reference-ready cases")
    total_passes = sum(case["passes"] for case in ready_cases)
    total_pages = sum(case["pages"] for case in ready_cases)
    if total_passes != 35 or total_pages != 382:
        raise SystemExit(f"reference totals changed: {total_passes} passes, {total_pages} pages")
    for item, case in zip(ready_items, ready_cases):
        if case.get("status") != "reference_ready" or case.get("native_status") != "not_run":
            raise SystemExit(f"inconsistent ready status for {item['id']}")
        if item.get("native_status") != "not_run":
            raise SystemExit(f"native already run for {item['id']}")
        if item["preparation"]["prepared_tree_sha256"] != item["filetree_sha256"]:
            raise SystemExit(f"prepared tree is not pristine for {item['id']}")
        if item["preparation"]["compile_fixes"] or item["preparation"]["converted_eps"]:
            raise SystemExit(f"reference preparation edited source for {item['id']}")
        if case["preparation"]["prepared_tree_sha256"] != item["preparation"]["prepared_tree_sha256"]:
            raise SystemExit(f"reference preparation disagree for {item['id']}")
    overlaps = {
        "stage1": sorted(set(ids) & lock_ids(STAGE1_LOCK)),
        "stage2": sorted(set(ids) & lock_ids(STAGE2_LOCK)),
        "class_breadth": sorted(set(ids) & lock_ids(CLASS_LOCK)),
        "original_eight": sorted(set(ids) & set(ORIGINAL_EIGHT)),
    }
    if any(overlaps.values()):
        raise SystemExit(f"stage-3 IDs are not new/deduplicated: {overlaps}")
    cases = []
    for item, case in zip(ready_items, ready_cases):
        base = REF_CACHE / "reference-work" / item["id"]
        snapshots = []
        for record in case["passes_detail"]:
            snapshots.append({
                "pass": record["pass"],
                "files": {name: {"bytes": value["bytes"], "sha256": value["sha256"],
                                 "path": value["path"]}
                          for name, value in sorted(record["auxiliary"].items())}})
        if [snap["pass"] for snap in snapshots] != list(range(1, case["passes"] + 1)):
            raise SystemExit(f"{item['id']}: bad reference pass schedule")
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
            "source_tree_sha256": item["filetree_sha256"],
            "prepared_tree_sha256": item["preparation"]["prepared_tree_sha256"],
            "archive": Path(item["archive_path"]),
            "archive_sha256": item["archive_sha256"], "archive_bytes": item["archive_bytes"],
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
    bibtex_runs = [(case["id"], command["argv"], command["pass"])
                   for case in cases for command in case["reference_external_commands"]]
    if len(bibtex_runs) != 6 or any(command[1][0] != "bibtex" or command[2] != 1
                                    for command in bibtex_runs):
        raise SystemExit(f"unexpected reference external tools: {bibtex_runs}")
    preflight = {
        "counts": {"selected": 20, "reference_ready": 11,
                   "reference_unavailable": 8, "excluded_not_pdflatex": 1,
                   "native_not_run": 20, "ready_passes": total_passes,
                   "ready_pages": total_pages},
        "unavailable": unavailable, "excluded": excluded,
        "dedup": {name: {"overlap": value} for name, value in overlaps.items()},
        "reference_bibtex_runs": len(bibtex_runs),
        "reference_bibtex_detail": [{"id": ident, "argv": argv, "pass": number}
                                    for ident, argv, number in bibtex_runs],
    }
    return cases, preflight


def verify_reference_case(case: dict) -> dict:
    if tree_digest(case["source"]) != case["source_tree_sha256"]:
        raise SystemExit(f"{case['id']}: pinned source tree changed")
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
    return {"archive": case["archive_sha256"],
            "source": case["source_tree_sha256"],
            "prepared": case["prepared_tree_sha256"],
            "reference_pdf": case["reference_pdf_sha256"],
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
            manifest.append({"pass": number, "file": name,
                             "sha256": record["sha256"], "bytes": len(data)})
    return installed, manifest


def save_aux_evidence(case: dict, info: dict, case_dir: Path) -> dict:
    root = case_dir / "aux"
    if root.exists():
        shutil.rmtree(root)
    passes = []
    for snapshot in info["snapshots"]:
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
        passes.append({"pass": number, "candidate": candidate_files,
                       "reference": reference_files})
    index = {"passes": passes, "suffixes": sorted(AUX_SUFFIXES)}
    write_json(case_dir / "aux-index.json", index)
    return index


def aux_compare(case: dict, info: dict, evidence: dict, directory: Path) -> dict:
    differences = []
    pass_results = []
    for index in range(case["passes"]):
        reference = evidence["passes"][index]["reference"]
        candidate = evidence["passes"][index]["candidate"]
        ref_names, cand_names = set(reference), set(candidate)
        missing = sorted(ref_names - cand_names)
        extra = sorted(cand_names - ref_names)
        changed = sorted(name for name in ref_names & cand_names
                         if reference[name]["sha256"] != candidate[name]["sha256"])
        pass_results.append({
            "pass": index + 1, "reference_files": sorted(ref_names),
            "candidate_files": sorted(cand_names),
            "missing": missing, "extra": extra, "changed": changed,
            "exact_suffix_presence": not missing and not extra,
            "hashes_equal": not changed,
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
    final_reference = evidence["passes"][-1]["reference"]
    final_candidate = evidence["passes"][-1]["candidate"]
    final_byte_equal = (set(final_reference) == set(final_candidate)
                        and all(Path(final_reference[name]["path"]).read_bytes()
                                == Path(final_candidate[name]["path"]).read_bytes()
                                for name in final_reference))
    return {"passed": bool(case["passes"] and not differences and final_byte_equal),
            "passes": case["passes"], "difference_count": len(differences),
            "differences": differences[:200], "pass_results": pass_results,
            "final_aux_bytes_equal": final_byte_equal,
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
            errors.append({"pass": int(re.search(r"engine-pass-(\d+)", log.name).group(1))
                           if re.search(r"engine-pass-(\d+)", log.name) else None,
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
            "output_pdf_seed": main_pdf.exists(),
            "source_owned_aux_bytes": {name: len(data) for name, data in source_aux.items()}}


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
    verified = verify_reference_case(case)
    external, external_manifest = external_bytes(case)
    result = {"id": case["id"], "status": "not_run", "started_utc": started,
              "timeout_seconds": timeout, "passes_locked": case["passes"],
              "reference_pages": case["reference_pages"], "main": case["main"],
              "class": case["class"], "source": str(case["source"]),
              "source_tree_sha256": verified["source"],
              "prepared_tree_sha256": verified["prepared"],
              "archive_sha256": verified["archive"],
              "reference_pdf": str(case["reference_pdf"]),
              "reference_sha256": verified["reference_pdf"],
              "reference_aux_snapshots": [
                  {"pass": snapshot["pass"],
                   "sha256": {name: value["sha256"]
                              for name, value in snapshot["files"].items()}}
                  for snapshot in case["reference_aux_snapshots"]],
              "reference_external_commands": case["reference_external_commands"],
              "external_installed": external_manifest,
              "reference_warnings_count": case["reference_warnings_count"],
              "engine": {"binary_sha256": BINARY_SHA256,
                         "format_sha256": FORMAT_SHA256}}
    write_json(case_dir / "input.json", result)
    phase = "prepare"
    try:
        prepared = case_dir / "prepared"
        preparation = prepare({"id": case["id"], "suite": "stage3-arxiv",
                               "source": case["source"], "main": case["main"]},
                              prepared, timeout=timeout, variant="unmodified")
        if preparation["prepared_tree_sha256"] != case["source_tree_sha256"]:
            raise RuntimeError("prepared candidate tree differs from pinned source")
        if (preparation["compile_fixes"] or preparation["converted_eps"]
                or preparation["replacements"] or preparation["latin_modern_injected"]):
            raise RuntimeError(f"unexpected preparation edits: {preparation}")
        result["preparation"] = preparation
        candidate = case_dir / "candidate"
        shutil.copytree(prepared, candidate)
        phase = "source-only check"
        result["source_only"] = source_only_check(case, candidate)
        phase = "candidate"
        info = build(ENGINE, case["main"], candidate, timeout=timeout,
                     passes=case["passes"], external=external, run_tools=False)
        result["engine_exit"] = 0
        result["engine_passes"] = info["passes"]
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
        result["candidate_warnings"] = info.get("warnings", [])[:20]
        result["candidate_warnings_count"] = len(info.get("warnings", []))
        phase = "log error scan"
        errors = []
        for number in range(1, info["passes"] + 1):
            errors.extend(log_errors(candidate / f"engine-pass-{number}.txt"))
        result["tex_error_count"] = len(errors)
        result["tex_errors_first"] = errors[:10]
        phase = "auxiliary evidence"
        evidence = save_aux_evidence(case, info, case_dir)
        result["candidate_aux_snapshots"] = [
            {"pass": snapshot["pass"],
             "sha256": {name: digest_bytes(data)
                        for name, data in snapshot["files"].items()},
             "bytes": {name: len(data) for name, data in snapshot["files"].items()}}
            for snapshot in info["snapshots"]]
        result["aux_match_by_pass"] = [
            case["reference_aux_snapshots"][index]["files"].keys()
            == info["snapshots"][index]["files"].keys()
            and {name: value["sha256"]
                 for name, value in case["reference_aux_snapshots"][index]["files"].items()}
            == {name: digest_bytes(data)
                for name, data in info["snapshots"][index]["files"].items()}
            for index in range(case["passes"])]
        phase = "auxiliary comparison"
        auxiliary = aux_compare(case, info, evidence, case_dir / "aux-diff")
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
            result["gate_passed"] = comparison["gate_passed"] and auxiliary["passed"]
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
    except Exception as exc:  # comparison/reference-integrity failures stay per case
        result.update(status=f"{phase.replace(' ', '_')}_error",
                      error=f"{type(exc).__name__}: {exc}"[-6000:])
    finally:
        elapsed = time.monotonic() - clock
        result["elapsed_seconds"] = round(elapsed, 3)
        result["finished_utc"] = utc()
        result["post_source_tree_sha256"] = tree_digest(case["source"])
        result["source_unchanged"] = result["post_source_tree_sha256"] == case["source_tree_sha256"]
        if not result.get("source_unchanged"):
            result["status"] = "source_changed"
        try:
            post_reference = verify_reference_case(case)
            result["reference_unchanged"] = stable(post_reference) == stable(verified)
            if not result["reference_unchanged"]:
                result["status"] = "reference_changed"
        except Exception as exc:
            result["reference_unchanged"] = False
            result["status"] = "reference_changed"
            result["reference_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        write_json(result_path, result)
        print(f"{case['id']}: {result['status']} gate={result.get('gate_passed')} "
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
            "gate_passed": record.get("gate_passed"),
            "target_passed": record.get("target_passed"),
            "near_passed": record.get("near_passed"),
            "visual_exact": record.get("visual_exact"),
            "structure_exact": record.get("structure_exact"),
            "aux_passed": auxiliary.get("passed"),
            "aux_difference_count": auxiliary.get("difference_count"),
            "aux_match_by_pass": record.get("aux_match_by_pass"),
            "final_aux_bytes_equal": auxiliary.get("final_aux_bytes_equal"),
            "byte_equal": record.get("byte_equal"),
            "engine_exit": record.get("engine_exit"),
            "engine_passes": record.get("engine_passes"),
            "pdf_valid": record.get("pdf_valid"),
            "tex_error_count": record.get("tex_error_count"),
            "candidate_external_tool_runs": record.get("candidate_external_tool_runs"),
            "external_replay_passes": record.get("external_replay_passes"),
            "reference_sha256": record.get("reference_sha256"),
            "candidate_sha256": record.get("candidate_sha256"),
            "candidate_bytes": record.get("candidate_bytes"),
            "reference_bytes": comparison.get("reference_bytes"),
            "candidate_warnings_count": record.get("candidate_warnings_count"),
            "candidate_log_error_count": record.get("tex_error_count"),
            "first_aux_difference": record.get("first_aux_difference"),
            "first_gate_divergence": record.get("first_gate_divergence"),
            "first_target_divergence": record.get("first_target_divergence"),
            "first_font_divergence": record.get("first_font_divergence"),
            "source_only": record.get("source_only"),
            "elapsed_seconds": record.get("elapsed_seconds"),
            "source_unchanged": record.get("source_unchanged"),
            "reference_unchanged": record.get("reference_unchanged"),
            "error": record.get("error"),
            "case_json": str(output / "cases" / case["id"] / "case.json"),
            "candidate_log": record.get("candidate_log"),
            "candidate_pdf": record.get("candidate_pdf"),
        })
    measured = [c for c in summaries if c.get("gate_passed") is not None]
    verdict = [c for c in summaries if c.get("gate_pdf_passed") is not None]
    statuses = Counter(c["status"] for c in summaries)
    report = {
        "schema_version": 1, "generated_utc": utc(),
        "selection": {"stage3_reference_ready": [c["id"] for c in cases],
                      "count": len(cases),
                      "preflight_counts": preflight["counts"],
                      "unavailable": preflight["unavailable"],
                      "excluded": preflight["excluded"],
                      "dedup": preflight["dedup"]},
        "engine": {**engine, "source_runtime": source_runtime,
                   "note": "retained reviewed debug binary; no build, format rebuild or sibling binary"},
        "reference_protocol": {"note": REFERENCE,
                               "artifacts": "immutable stage-3 arXiv intake",
                               "reference_cache": str(REF_CACHE),
                               "source_lock_sha256": sha256(SOURCE_LOCK),
                               "reference_results_sha256": sha256(REFERENCE_RESULTS),
                               "raw_manifest_sha256": sha256(REF_CACHE / "logs/raw-sha256.txt"),
                               "passes_total": sum(c["passes"] for c in cases),
                               "pages_total": sum(c["reference_pages"] for c in cases),
                               "reference_bibtex_runs": preflight["reference_bibtex_runs"]},
        "counts": {
            "selected": len(cases),
            "measured": len(measured),
            "verdict": len(verdict),
            "not_run": sum(1 for c in summaries if c["status"] == "not_run"),
            "engine_runs": sum(1 for c in summaries if c["status"] != "not_run"),
            "engine_exit_zero": sum(1 for c in summaries if c.get("engine_exit") == 0),
            "gate_target_aux_pass": sum(1 for c in summaries if c["status"] == "passed"),
            "gate_pass": sum(1 for c in summaries if c.get("gate_passed") is True),
            "gate_pdf_pass": sum(1 for c in summaries if c.get("gate_pdf_passed") is True),
            "target_pass": sum(1 for c in summaries if c.get("target_passed") is True),
            "aux_pass": sum(1 for c in summaries if c.get("aux_passed") is True),
            "aux_measured": sum(1 for c in summaries if c.get("aux_passed") is not None),
            "aux_passes_checked": sum(c["passes"] for c in summaries
                                      if c.get("aux_passed") is not None),
            "pdf_valid": sum(1 for c in summaries if c.get("pdf_valid") is True),
            "tex_error_cases": sum(1 for c in summaries if (c.get("tex_error_count") or 0) > 0),
            "byte_equal": sum(1 for c in summaries if c.get("byte_equal") is True),
            "errors": sum(1 for c in summaries if c["status"] and
                          ("error" in c["status"] or c["status"] in {
                              "candidate_timeout", "source_changed", "reference_changed"})),
            "statuses": dict(statuses),
            "reference_pages_locked": sum(c["reference_pages"] for c in cases),
            "reference_pages_measured": sum(c["reference_pages"] for c in measured),
            "reference_pages_with_verdict": sum(c["reference_pages"] for c in verdict),
            "candidate_pages_emitted": sum((c["candidate_pages"] or 0) for c in summaries
                                           if c["status"] != "not_run"),
            "candidate_pages_measured": sum((c["candidate_pages"] or 0) for c in measured),
            "candidate_external_tool_runs": sum(
                len(c.get("candidate_external_tool_runs") or []) for c in summaries),
        },
        "cases": summaries,
        "raw_cache": str(output),
        "not_claimed": ["100-document milestone", "49 native passes", "full combined corpus",
                        "performance measurement", "reference rerun or new reference hash",
                        "TRIP/e-TRIP", "normalization or gate exemptions",
                        "all-pages exactness beyond measured pages",
                        "whole-PDF byte identity"],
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
             f"binary {engine['binary']}",
             f"binary_sha256 {engine['binary_sha256']}",
             f"format {engine['format']}",
             f"format_sha256 {engine['format_sha256']}",
             f"format_schema {engine['format_schema']}",
             f"reference_manifest_files {preflight_manifest['files']}",
             f"reference_manifest_self_entries {preflight_manifest['self_entries']}",
             f"reference_manifest_before_passed {preflight_manifest['passed']}",
             f"reference_manifest_after_passed {post_manifest['passed']}",
             f"reference_manifest_after_missing {len(post_manifest['missing'])}",
             f"reference_manifest_after_changed {len(post_manifest['changed'])}",
             f"source_lock_sha256 {sha256(SOURCE_LOCK)}",
             f"reference_results_sha256 {sha256(REFERENCE_RESULTS)}",
             f"reference_ready {preflight['counts']['reference_ready']}",
             f"reference_unavailable {preflight['counts']['reference_unavailable']}",
             f"excluded_not_pdflatex {preflight['counts']['excluded_not_pdflatex']}",
             f"ready_passes {preflight['counts']['ready_passes']}",
             f"ready_pages {preflight['counts']['ready_pages']}",
             f"reference_bibtex_runs {preflight['reference_bibtex_runs']}"]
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
            f"source_unchanged {record.get('source_unchanged')} "
            f"reference_unchanged {record.get('reference_unchanged')} "
            f"aux {record.get('auxiliary', {}).get('passed')} "
            f"gate {record.get('gate_passed')} target {record.get('target_passed')} "
            f"tex_errors {record.get('tex_error_count')}")
    (output / "verification.txt").write_text("\n".join(lines) + "\n")


def preflight_record(cases: list[dict], engine: dict, source_runtime: dict,
                     preflight: dict, manifest: dict) -> dict:
    return {
        "schema_version": 1, "generated_utc": utc(),
        "purpose": ("Stage-3 arXiv native differential pilot run lock: retained reviewed "
                    "runtime, immutable reference schedule, pristine pinned sources."),
        "branch": subprocess.run(["git", "-C", str(ROOT), "branch", "--show-current"],
                                 capture_output=True, text=True, check=True).stdout.strip(),
        "trial_head": source_runtime["trial_head"],
        "source_runtime_proof": source_runtime,
        "engine": engine,
        "reference": {
            "protocol": REFERENCE, "cache": str(REF_CACHE),
            "source_lock_sha256": sha256(SOURCE_LOCK),
            "reference_results_sha256": sha256(REFERENCE_RESULTS),
            "stage3_commands_sha256": sha256(STAGE3_COMMANDS),
            "stage3_inventory_sha256": sha256(STAGE3_INVENTORY),
            "raw_manifest_sha256": manifest["manifest_sha256"],
            "raw_manifest_files": manifest["files"],
            "raw_manifest_self_entries": manifest["self_entries"],
            "raw_manifest_before_passed": manifest["passed"],
        },
        "disjointness": {
            "stage3_ids": preflight["counts"]["selected"],
            "stage3_ready": preflight["counts"]["reference_ready"],
            "stage1_pinned": 23, "stage2_pinned": 20, "class_breadth": 8,
            "overlap": preflight["dedup"],
            "sibling_class_native_pilot": "disjoint source/cache; not inspected or polled",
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
        raise SystemExit(f"stage-3 raw evidence manifest failed: {manifest_before}")
    cases, preflight = load_cases()
    if args.ids:
        by_id = {c["id"]: c for c in cases}
        unknown = set(args.ids) - set(by_id)
        if unknown:
            parser.error(f"unknown ids: {sorted(unknown)}")
        cases = [by_id[ident] for ident in args.ids]
    else:
        cases = sorted(cases, key=lambda c: (c["reference_pages"], c["id"]))
    output = args.output.resolve()
    if output.is_relative_to(ROOT):
        parser.error("raw candidate output must stay outside git")
    output.mkdir(parents=True, exist_ok=True)
    write_json(output / "engine.json", engine)
    write_json(output / "source-runtime.json", source_runtime)
    run_lock = preflight_record(cases, engine, source_runtime, preflight, manifest_before)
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
    for case in cases:
        if deadline is not None and datetime.now(timezone.utc) >= deadline:
            print(f"deadline reached before {case['id']}; remaining cases not_run", flush=True)
            break
        run_case(case, output, args.timeout)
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
    print(json.dumps(report["counts"], indent=1), flush=True)
    return 0 if manifest_after["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
