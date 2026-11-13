#!/usr/bin/env python3
"""Report-local native differential pilot for five new class-breadth cases.

The reference side is reused from the immutable class-breadth intake: exact
pass schedule, every-pass auxiliary bytes/hashes, external BibTeX/makeindex
outputs and PDF hashes.  This driver verifies those artifacts, stages the
pristine pinned source with the public texbench prepare/build APIs, runs the
retained reviewed native binary and schema-32 format, and compares every pass's
auxiliary files plus the final PDFs with the public strict texbench comparer.

It never edits the harness, a source, the engine, the format or a reference
artifact.  Raw candidate work stays outside git.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import time
from datetime import datetime, timezone
from pathlib import Path, PurePosixPath

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import BuildError, build  # noqa: E402
from texbench.compare import compare_pdfs  # noqa: E402
from texbench.corpus import tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402

INTAKE = ROOT / "docs/trial/corpus-class-breadth-intake-2026-11-13"
SOURCE_LOCK = INTAKE / "source-lock.json"
REFERENCE_RESULTS = INTAKE / "reference-results.json"
REF_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13")
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/class-breadth-native-pilot-2026-11-13")
BINARY = Path("/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt")
BINARY_SHA256 = "3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f"
FORMAT_SHA256 = "32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d"
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-interaction=nonstopmode", "{main}"]
EXPECTED = {
    "ctan-memoir-trims": (4, 2),
    "ctan-tufte-handout": (5, 3),
    "ctan-tufte-book": (42, 3),
    "ctan-koma-scrlttr2-letter": (1, 2),
    "ctan-europecv-template": (2, 2),
}
ORDER = list(EXPECTED)
AUX_SUFFIXES = [".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx", ".ind", ".bcf", ".nav", ".snm"]
LOG_ERROR = re.compile(r"(?m)^(?:!.*|.*:\d+:.*|.*Fatal error occurred.*|.*Emergency stop.*|.*Runaway argument.*)$")


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def digest_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def state_digest(files: dict[str, bytes]) -> str:
    h = hashlib.sha256()
    for name, data in sorted(files.items()):
        h.update(len(name.encode()).to_bytes(8, "big") + name.encode())
        h.update(len(data).to_bytes(8, "big") + data)
    return h.hexdigest()


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=1) + "\n")
    temporary.replace(path)


def verify_engine() -> dict:
    missing = [str(p) for p in (BINARY, FORMAT) if not p.is_file()]
    if missing:
        raise SystemExit(f"retained engine/format unavailable: {missing}")
    binary_sha, format_sha = sha256(BINARY), sha256(FORMAT)
    if binary_sha != BINARY_SHA256:
        raise SystemExit(f"binary hash mismatch: {binary_sha}")
    if format_sha != FORMAT_SHA256:
        raise SystemExit(f"format hash mismatch: {format_sha}")
    return {"binary": str(BINARY), "binary_sha256": binary_sha,
            "binary_bytes": BINARY.stat().st_size,
            "format": str(FORMAT), "format_sha256": format_sha,
            "format_bytes": FORMAT.stat().st_size,
            "engine_argv": ENGINE,
            "environment": {
                "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                "TZ": "UTC", "LC_ALL": "C", "TMPDIR": "/var/tmp",
                "openin_any": "p", "openout_any": "p"}}


def load_cases(ids: list[str] | None = None) -> list[dict]:
    lock = json.loads(SOURCE_LOCK.read_text())
    results = json.loads(REFERENCE_RESULTS.read_text())
    by_id = {case["id"]: case for case in results["cases"]}
    items = {item["id"]: item for item in lock["items"]}
    cases = []
    wanted = ids or ORDER
    if set(wanted) != set(ORDER) or len(wanted) != len(ORDER):
        raise SystemExit(f"pilot is locked to exactly {ORDER}; got {wanted}")
    for ident in wanted:
        item = items.get(ident)
        case = by_id.get(ident)
        if item is None or case is None:
            raise SystemExit(f"missing locked reference case {ident}")
        if item.get("status") != "reference_ready" or case.get("status") != "reference_ready":
            raise SystemExit(f"{ident}: not reference_ready")
        if item.get("native_status") != "not_run" or case.get("native_status") != "not_run":
            raise SystemExit(f"{ident}: native_status is not the locked not_run")
        pages, passes = EXPECTED[ident]
        if case["pages"] != pages or case["passes"] != passes or not case.get("converged"):
            raise SystemExit(f"{ident}: locked schedule mismatch")
        work = REF_CACHE / "reference-work" / ident / "work"
        pdf = work / (Path(item["main_tex"]).stem + ".pdf")
        external = []
        for entry in case.get("external_outputs", []):
            files = entry.get("files", [])
            if isinstance(files, dict):
                files = [{"path": name, "sha256": value} for name, value in files.items()]
            if files:
                external.append({"pass": int(entry["pass"]), "files": files})
        cases.append({
            "id": ident, "class": item.get("class"), "main": item["main_tex"],
            "source": Path(item["source_tree_path"]),
            "source_tree_sha256": item["source_tree_sha256"],
            "source_main_sha256": item["main_sha256"],
            "reference_root": REF_CACHE / "reference-work" / ident,
            "prepared": REF_CACHE / "reference-work" / ident / "prepared",
            "reference_work": work, "reference_pdf": pdf,
            "prepared_tree_sha256": case["preparation"]["prepared_tree_sha256"],
            "passes": case["passes"], "reference_pages": case["pages"],
            "reference_pdf_sha256": case["pdf_sha256"],
            "reference_pdf_bytes": case["pdf_bytes"],
            "reference_aux_snapshots": case["aux_snapshots"],
            "reference_auxiliary_sha256": case["auxiliary_sha256"],
            "reference_external_commands": case.get("external_commands", []),
            "reference_external_outputs": external,
            "reference_warnings": case.get("warnings", []),
            "reference_final_log": case.get("final_log_audit"),
            "reference_timings": case.get("timings", []),
            "archive": Path(item["archive_path"]),
            "archive_sha256": item["archive_sha256"],
            "archive_bytes": item["archive_bytes"],
        })
    return cases


def _locked_files(snapshot: dict) -> dict[str, dict]:
    return {entry["path"]: entry for entry in snapshot.get("files", [])}


def verify_reference(case: dict) -> dict:
    ident = case["id"]
    if tree_digest(case["source"]) != case["source_tree_sha256"]:
        raise SystemExit(f"{ident}: pinned source tree changed")
    if sha256(case["source"] / case["main"]) != case["source_main_sha256"]:
        raise SystemExit(f"{ident}: pinned main TeX changed")
    if tree_digest(case["prepared"]) != case["prepared_tree_sha256"]:
        raise SystemExit(f"{ident}: retained prepared tree changed")
    if case["prepared_tree_sha256"] != case["source_tree_sha256"]:
        raise SystemExit(f"{ident}: prepared tree differs from pristine source")
    if sha256(case["archive"]) != case["archive_sha256"]:
        raise SystemExit(f"{ident}: pinned archive changed")
    if case["archive"].stat().st_size != case["archive_bytes"]:
        raise SystemExit(f"{ident}: pinned archive size changed")
    if not case["reference_pdf"].is_file():
        raise SystemExit(f"{ident}: retained reference PDF missing")
    if sha256(case["reference_pdf"]) != case["reference_pdf_sha256"]:
        raise SystemExit(f"{ident}: retained reference PDF changed")
    if case["reference_pdf"].stat().st_size != case["reference_pdf_bytes"]:
        raise SystemExit(f"{ident}: retained reference PDF size changed")
    pass_aux = []
    for index in range(case["passes"]):
        snapshot = case["reference_aux_snapshots"][index]
        locked = _locked_files(snapshot)
        directory = case["reference_root"] / "pass-aux" / f"pass-{index + 1}"
        retained = {p.relative_to(directory).as_posix(): p.read_bytes()
                    for p in sorted(directory.rglob("*")) if p.is_file()}
        if set(retained) != set(locked):
            raise SystemExit(f"{ident}: retained pass-{index + 1} aux file set changed")
        for name, data in retained.items():
            if len(data) != locked[name]["bytes"] or digest_bytes(data) != locked[name]["sha256"]:
                raise SystemExit(f"{ident}: retained pass-{index + 1} aux {name} changed")
        if state_digest(retained) != snapshot["state_sha256"]:
            raise SystemExit(f"{ident}: retained pass-{index + 1} aux state digest changed")
        pass_aux.append({"pass": index + 1, "state_sha256": state_digest(retained),
                         "files": [{"path": name, "bytes": len(data),
                                    "sha256": digest_bytes(data)} for name, data in sorted(retained.items())]})
    external = []
    for entry in case["reference_external_outputs"]:
        number = entry["pass"]
        directory = case["reference_root"] / "external-outputs" / f"pass-{number}"
        retained = {p.relative_to(directory).as_posix(): p.read_bytes()
                    for p in sorted(directory.rglob("*")) if p.is_file()}
        locked = {item["path"]: item for item in entry["files"]}
        if set(retained) != set(locked):
            raise SystemExit(f"{ident}: retained external pass-{number} file set changed")
        for name, data in retained.items():
            if len(data) != locked[name]["bytes"] or digest_bytes(data) != locked[name]["sha256"]:
                raise SystemExit(f"{ident}: retained external {name} changed")
        external.append({"pass": number,
                         "files": [{"path": name, "bytes": len(data),
                                    "sha256": digest_bytes(data)} for name, data in sorted(retained.items())]})
    if case["reference_external_commands"] and not external:
        raise SystemExit(f"{ident}: external commands without locked outputs")
    return {"archive": case["archive_sha256"], "source": case["source_tree_sha256"],
            "main": case["source_main_sha256"],
            "prepared": case["prepared_tree_sha256"],
            "reference_pdf": case["reference_pdf_sha256"],
            "reference_pdf_bytes": case["reference_pdf_bytes"],
            "passes": case["passes"], "pass_aux": pass_aux, "external": external}


def locked_external(case: dict) -> dict[int, dict[str, bytes]]:
    installed: dict[int, dict[str, bytes]] = {}
    for entry in case["reference_external_outputs"]:
        number = int(entry["pass"])
        files = {}
        for item in entry["files"]:
            path = case["reference_root"] / "external-outputs" / f"pass-{number}" / item["path"]
            data = path.read_bytes()
            if len(data) != item["bytes"] or digest_bytes(data) != item["sha256"]:
                raise SystemExit(f"{case['id']}: external output {item['path']} changed")
            files[item["path"]] = data
        if files:
            if installed.get(number, files) != files:
                raise SystemExit(f"{case['id']}: external pass-{number} bytes disagree")
            installed[number] = files
    return installed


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


def aux_compare(case: dict, info: dict, directory: Path) -> dict:
    differences = []
    passes = []
    if len(info["snapshots"]) != case["passes"]:
        differences.append({"kind": "pass_count", "reference": case["passes"],
                            "candidate": len(info["snapshots"])})
    for index in range(min(case["passes"], len(info["snapshots"]))):
        reference = case["reference_aux_snapshots"][index]
        locked = _locked_files(reference)
        snapshot = info["snapshots"][index]
        candidate = snapshot["files"]
        suffixes = sorted({PurePosixPath(name).suffix for name in set(locked) | set(candidate)})
        suffix_state = {suffix: {"reference": any(PurePosixPath(name).suffix == suffix for name in locked),
                                 "candidate": any(PurePosixPath(name).suffix == suffix for name in candidate),
                                 "match": (any(PurePosixPath(name).suffix == suffix for name in locked)
                                           == any(PurePosixPath(name).suffix == suffix for name in candidate))}
                        for suffix in suffixes}
        retained_dir = case["reference_root"] / "pass-aux" / f"pass-{index + 1}"
        retained = {p.relative_to(retained_dir).as_posix(): p.read_bytes()
                    for p in sorted(retained_dir.rglob("*")) if p.is_file()}
        candidate_state = state_digest(candidate)
        retained_state = state_digest(retained)
        entry = {"pass": index + 1,
                 "reference_state_sha256": reference["state_sha256"],
                 "candidate_state_sha256": candidate_state,
                 "state_match": candidate_state == reference["state_sha256"],
                 "retained_state_sha256": retained_state,
                 "retained_bytes_equal": candidate == retained,
                 "reference_suffixes": [s for s in AUX_SUFFIXES
                                        if any(PurePosixPath(name).suffix == s for name in locked)],
                 "candidate_suffixes": [s for s in AUX_SUFFIXES
                                        if any(PurePosixPath(name).suffix == s for name in candidate)],
                 "suffix_state": suffix_state,
                 "files": []}
        for name in sorted(set(locked) | set(candidate)):
            data = candidate.get(name)
            target = directory / f"pass-{index + 1:02d}" / name
            if data is not None:
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
            file_entry = {"path": name,
                          "reference_bytes": locked.get(name, {}).get("bytes"),
                          "candidate_bytes": len(data) if data is not None else None,
                          "reference_sha256": locked.get(name, {}).get("sha256"),
                          "candidate_sha256": digest_bytes(data) if data is not None else None,
                          "match": (name in locked and data is not None
                                    and len(data) == locked[name]["bytes"]
                                    and digest_bytes(data) == locked[name]["sha256"])}
            if not file_entry["match"]:
                differences.append({"kind": "aux_file", "pass": index + 1, **file_entry})
            entry["files"].append(file_entry)
        if prefix := [suffix for suffix, state in suffix_state.items() if not state["match"]]:
            differences.append({"kind": "suffix_presence", "pass": index + 1,
                                "suffixes": prefix})
        if not entry["state_match"]:
            differences.append({"kind": "aux_state", "pass": index + 1,
                                "reference": reference["state_sha256"],
                                "candidate": candidate_state})
        if not entry["retained_bytes_equal"]:
            differences.append({"kind": "retained_aux_bytes", "pass": index + 1})
        passes.append(entry)
    final_match = True
    if case["reference_aux_snapshots"] and info["snapshots"]:
        final_reference = _locked_files(case["reference_aux_snapshots"][-1])
        final_candidate = info["snapshots"][-1]["files"]
        final_match = (set(final_reference) == set(final_candidate)
                       and all(digest_bytes(final_candidate[name]) == final_reference[name]["sha256"]
                               and len(final_candidate[name]) == final_reference[name]["bytes"]
                               for name in final_reference))
    return {"passed": bool(case["passes"] and not differences
                           and len(info["snapshots"]) == case["passes"] and final_match),
            "passes": case["passes"], "difference_count": len(differences),
            "differences": differences[:100],
            "final_aux_bytes_equal": final_match,
            "suffixes": AUX_SUFFIXES, "per_pass": passes}


def log_audit(path: Path) -> dict:
    text = path.read_text(errors="replace") if path.exists() else ""
    lines = text.splitlines()
    return {"path": str(path), "bytes": path.stat().st_size if path.exists() else 0,
            "sha256": sha256(path) if path.exists() else None,
            "error_lines": [x for x in lines if x.startswith("!") or "Fatal error occurred" in x][:20],
            "output_written": next((x for x in lines if x.startswith("Output written on")), None),
            "warning_lines": len([x for x in lines if "Warning" in x])}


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
            return {"kind": "page", "page": page["page"], "counts": counts,
                    "details": page.get("details", [])[:4],
                    "raster": page.get("raster"),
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


def run_case(case: dict, output: Path, timeout: float) -> dict:
    case_dir = output / "cases" / case["id"]
    result_path = case_dir / "case.json"
    if result_path.exists():
        existing = json.loads(result_path.read_text())
        print(f"{case['id']}: already recorded ({existing.get('status')})", flush=True)
        return existing
    if case_dir.exists():
        shutil.rmtree(case_dir)
    case_dir.mkdir(parents=True)
    started, clock = utc(), time.monotonic()
    verified = verify_reference(case)
    external = locked_external(case)
    result = {"id": case["id"], "status": "not_run", "started_utc": started,
              "timeout_seconds": timeout, "passes": case["passes"],
              "reference_pages": case["reference_pages"], "main": case["main"],
              "class": case["class"], "source": str(case["source"]),
              "source_tree_sha256": verified["source"],
              "source_main_sha256": verified["main"],
              "prepared_tree_sha256": verified["prepared"],
              "archive_sha256": verified["archive"],
              "reference_pdf": str(case["reference_pdf"]),
              "reference_sha256": verified["reference_pdf"],
              "reference_bytes": verified["reference_pdf_bytes"],
              "reference_aux_snapshots": verified["pass_aux"],
              "reference_external": verified["external"],
              "reference_external_commands": case["reference_external_commands"],
              "reference_warnings_count": len(case["reference_warnings"]),
              "engine": {"binary_sha256": BINARY_SHA256,
                         "format_sha256": FORMAT_SHA256,
                         "argv": ENGINE},
              "environment": {"SOURCE_DATE_EPOCH": "946684800",
                              "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                              "LC_ALL": "C", "TMPDIR": "/var/tmp",
                              "openin_any": "p", "openout_any": "p"}}
    write_json(case_dir / "input.json", result)
    phase = "prepare"
    try:
        prepared = case_dir / "prepared"
        preparation = prepare({"id": case["id"], "suite": "class-breadth",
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
        before = {p.relative_to(candidate).as_posix() for p in candidate.rglob("*") if p.is_file()}
        aux_before = sorted(name for name in before if PurePosixPath(name).suffix in AUX_SUFFIXES)
        result["pre_pass1"] = {"tree_sha256": tree_digest(candidate),
                               "files": sorted(before), "aux_suffix_files": aux_before,
                               "source_only": not aux_before}
        if aux_before:
            raise RuntimeError(f"pre-pass1 workdir contains auxiliary files: {aux_before}")
        for number, files in sorted(external.items()):
            directory = case_dir / "external-installed" / f"pass-{number}"
            directory.mkdir(parents=True, exist_ok=True)
            for name, data in files.items():
                (directory / name).write_bytes(data)
        phase = "candidate"
        info = build(ENGINE, case["main"], candidate, timeout=timeout,
                     passes=case["passes"], external=external, run_tools=False)
        result["engine_exit"] = 0
        result["passes_attempted"] = case["passes"]
        result["passes_not_run"] = 0
        result["candidate_pdf_produced"] = True
        if info["passes"] != case["passes"]:
            raise RuntimeError(f"engine ran {info['passes']} passes, expected {case['passes']}")
        result["candidate_logs"] = [log_audit(candidate / f"engine-pass-{number}.txt")
                                    for number in range(1, case["passes"] + 1)]
        result["candidate_log_error_count"] = sum(len(x["error_lines"])
                                                  for x in result["candidate_logs"])
        result["candidate_warning_count"] = len(info.get("warnings", []))
        result["candidate_warnings"] = info.get("warnings", [])[:20]
        result["candidate_pdf"] = str(candidate / info["pdf"])
        result["candidate_sha256"] = sha256(candidate / info["pdf"])
        result["candidate_bytes"] = (candidate / info["pdf"]).stat().st_size
        result["pdf_validation"] = validate_pdf(candidate / info["pdf"])
        result["pdf_valid"] = result["pdf_validation"]["valid"]
        result["candidate_pages"] = result["pdf_validation"].get("pages")
        phase = "auxiliary comparison"
        auxiliary = aux_compare(case, info, case_dir / "aux-diff")
        result["auxiliary"] = auxiliary
        result["candidate_aux_snapshots"] = [
            {"pass": snapshot["pass"], "state_sha256": state_digest(snapshot["files"]),
             "files": [{"path": name, "bytes": len(data), "sha256": digest_bytes(data)}
                       for name, data in sorted(snapshot["files"].items())]}
            for snapshot in info["snapshots"]]
        result["aux_match_by_pass"] = [
            (case["reference_aux_snapshots"][index]["state_sha256"]
             == state_digest(info["snapshots"][index]["files"]))
            for index in range(min(case["passes"], len(info["snapshots"])))]
        if not result["pdf_valid"]:
            result["status"] = "invalid_pdf"
            return result
        phase = "comparison"
        comparison = compare_pdfs(case["reference_pdf"], candidate / info["pdf"],
                                  case_dir / "diff", dpi=144)
        write_json(case_dir / "comparison.json", comparison)
        page_summaries = []
        for page in comparison.get("pages", []):
            counts = page.get("counts", {})
            page_summaries.append({
                "page": page.get("page"),
                "counts": {k: v for k, v in counts.items() if v},
                "raster_exact": page.get("raster", {}).get("exact"),
                "raster_near": page.get("raster", {}).get("near"),
                "target_identical": next((x.get("identical") for x in comparison.get("target_pages", [])
                                          if x.get("page") == page.get("page")), None)})
        result["page_summaries"] = page_summaries
        result["comparison_summary"] = {
            "gate_passed": comparison["gate_passed"],
            "target_passed": comparison["target_passed"],
            "near_passed": comparison["near_passed"],
            "structure_exact": comparison.get("structure_exact"),
            "visual_exact": comparison.get("visual_exact"),
            "byte_equal": comparison["byte_equal"],
            "reference_pages": comparison.get("reference_pages"),
            "candidate_pages": comparison.get("candidate_pages"),
            "reference_bytes": comparison.get("reference_bytes"),
            "candidate_bytes": comparison.get("candidate_bytes"),
            "first_different_byte": comparison.get("first_different_byte"),
            "pages_raster_exact": sum(1 for page in page_summaries if page["raster_exact"]),
            "pages_raster_near": sum(1 for page in page_summaries if page["raster_near"]),
            "pages_target_identical": sum(1 for page in page_summaries if page["target_identical"]),
            "pages_gate_structure_clean": sum(1 for page in page_summaries
                                              if not any(k != "raster" for k in page["counts"])),
        }
        result["gate_passed"] = comparison["gate_passed"] and auxiliary["passed"]
        result["target_passed"] = comparison["target_passed"]
        result["near_passed"] = comparison["near_passed"]
        result["byte_equal"] = comparison["byte_equal"]
        result["first_aux_difference"] = (auxiliary["differences"][0]
                                          if auxiliary["differences"] else None)
        result["first_gate_divergence"] = first_gate_divergence(comparison)
        result["first_target_divergence"] = first_target_divergence(comparison)
        result["first_font_divergence"] = font_divergence(comparison)
        result["status"] = ("passed" if (result["gate_passed"] and result["target_passed"]
                                         and result["pdf_valid"]
                                         and result["candidate_log_error_count"] == 0)
                            else "different")
    except BuildError as exc:
        attempted = sorted((case_dir / "candidate").glob("engine-pass-*.txt"))
        match = re.search(r"Command exited (\d+)", str(exc))
        candidate_pdf = case_dir / "candidate" / (Path(case["main"]).stem + ".pdf")
        result.update(status="candidate_timeout" if "Timed out" in str(exc)
                      else "candidate_error",
                      engine_exit=int(match.group(1)) if match else None,
                      pdf_valid=False, error=str(exc)[-6000:],
                      candidate_log=str(exc.log) if exc.log else None,
                      passes_attempted=len(attempted),
                      passes_not_run=max(0, case["passes"] - len(attempted)),
                      candidate_pdf_produced=candidate_pdf.is_file(),
                      candidate_logs=[log_audit(path) for path in attempted])
        result["candidate_log_error_count"] = sum(len(x["error_lines"])
                                                  for x in result["candidate_logs"])
        result["candidate_warning_count"] = sum(x["warning_lines"]
                                                for x in result["candidate_logs"])
        first_errors = [x for entry in result["candidate_logs"]
                        for x in entry["error_lines"]]
        result["first_error"] = first_errors[0] if first_errors else None
        if exc.log and Path(exc.log).is_file():
            result["failure_log"] = log_audit(Path(exc.log))
        if candidate_pdf.is_file():
            result["failure_pdf_validation"] = validate_pdf(candidate_pdf)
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
        write_json(result_path, result)
        print(f"{case['id']}: {result['status']} gate={result.get('gate_passed')} "
              f"target={result.get('target_passed')} aux={result.get('auxiliary', {}).get('passed')} "
              f"{result['elapsed_seconds']}s", flush=True)
    return result


def aggregate(output: Path, cases: list[dict]) -> dict:
    summaries = []
    for case in cases:
        path = output / "cases" / case["id"] / "case.json"
        if not path.exists():
            summaries.append({"id": case["id"], "status": "not_run",
                              "reference_pages": case["reference_pages"],
                              "passes": case["passes"]})
            continue
        record = json.loads(path.read_text())
        comparison = record.get("comparison_summary") or {}
        auxiliary = record.get("auxiliary") or {}
        summaries.append({
            "id": case["id"], "status": record.get("status"),
            "class": record.get("class"), "passes": case["passes"],
            "reference_pages": case["reference_pages"],
            "candidate_pages": record.get("candidate_pages"),
            "passes_attempted": record.get("passes_attempted"),
            "passes_not_run": record.get("passes_not_run"),
            "gate_passed": record.get("gate_passed"),
            "target_passed": record.get("target_passed"),
            "near_passed": record.get("near_passed"),
            "structure_exact": comparison.get("structure_exact"),
            "visual_exact": comparison.get("visual_exact"),
            "aux_passed": auxiliary.get("passed"),
            "aux_difference_count": auxiliary.get("difference_count"),
            "aux_match_by_pass": record.get("aux_match_by_pass"),
            "final_aux_bytes_equal": auxiliary.get("final_aux_bytes_equal"),
            "byte_equal": record.get("byte_equal"),
            "engine_exit": record.get("engine_exit"),
            "candidate_pdf_produced": record.get("candidate_pdf_produced"),
            "first_error": record.get("first_error"),
            "pdf_valid": record.get("pdf_valid"),
            "reference_sha256": record.get("reference_sha256"),
            "candidate_sha256": record.get("candidate_sha256"),
            "candidate_bytes": record.get("candidate_bytes"),
            "reference_bytes": comparison.get("reference_bytes"),
            "candidate_warning_count": record.get("candidate_warning_count"),
            "candidate_log_error_count": record.get("candidate_log_error_count"),
            "pages_raster_exact": comparison.get("pages_raster_exact"),
            "pages_raster_near": comparison.get("pages_raster_near"),
            "pages_target_identical": comparison.get("pages_target_identical"),
            "pages_gate_structure_clean": comparison.get("pages_gate_structure_clean"),
            "first_aux_difference": record.get("first_aux_difference"),
            "first_gate_divergence": record.get("first_gate_divergence"),
            "first_target_divergence": record.get("first_target_divergence"),
            "first_font_divergence": record.get("first_font_divergence"),
            "elapsed_seconds": record.get("elapsed_seconds"),
            "source_unchanged": record.get("source_unchanged"),
            "pre_pass1_source_only": (record.get("pre_pass1") or {}).get("source_only"),
            "error": record.get("error"),
            "case_json": str(output / "cases" / case["id"] / "case.json"),
            "candidate_logs": record.get("candidate_logs"),
            "candidate_pdf": record.get("candidate_pdf"),
        })
    measured = [c for c in summaries if c.get("gate_passed") is not None]
    statuses = {}
    for case in summaries:
        statuses[case["status"]] = statuses.get(case["status"], 0) + 1
    total_passes = sum(c["passes"] for c in cases)
    measured_passes = sum(len(c.get("aux_match_by_pass") or []) for c in summaries)
    aux_passes_matched = sum(sum(1 for x in (c.get("aux_match_by_pass") or []) if x)
                             for c in summaries)
    report = {
        "schema_version": 1, "generated_utc": utc(),
        "selection": {"class_breadth_reference_ready": [c["id"] for c in cases],
                      "count": len(cases)},
        "engine": {"binary": str(BINARY), "binary_sha256": BINARY_SHA256,
                   "binary_bytes": BINARY.stat().st_size,
                   "format": str(FORMAT), "format_sha256": FORMAT_SHA256,
                   "format_bytes": FORMAT.stat().st_size,
                   "argv": ENGINE, "timeout_seconds": 120,
                   "note": "retained reviewed current engine; no build, format rebuild or sibling binary"},
        "reference_protocol": {
            "note": "reused immutable class-breadth intake; no reference rerun",
            "reference_cache": str(REF_CACHE),
            "source_lock_sha256": sha256(SOURCE_LOCK),
            "reference_results_sha256": sha256(REFERENCE_RESULTS),
            "passes_total": total_passes,
            "pages_total": sum(c["reference_pages"] for c in cases)},
        "counts": {
            "selected": len(cases),
            "measured": len(measured),
            "not_run": sum(1 for c in summaries if c["status"] == "not_run"),
            "engine_runs": sum(1 for c in summaries if c["status"] != "not_run"),
            "gate_pass": sum(1 for c in measured if c["gate_passed"] is True),
            "target_pass": sum(1 for c in measured if c["target_passed"] is True),
            "gate_and_target_pass": sum(1 for c in measured
                                        if c["gate_passed"] is True and c["target_passed"] is True),
            "aux_pass": sum(1 for c in summaries if c.get("aux_passed") is True),
            "aux_measured": sum(1 for c in summaries if c.get("aux_passed") is not None),
            "aux_passes_matched": aux_passes_matched,
            "passes_measured": measured_passes,
            "pdf_valid": sum(1 for c in summaries if c.get("pdf_valid") is True),
            "byte_equal": sum(1 for c in measured if c.get("byte_equal") is True),
            "errors": sum(1 for c in summaries if c["status"] in {
                "candidate_error", "candidate_timeout", "comparison_error",
                "prepare_error", "auxiliary_comparison_error", "source_changed",
                "invalid_pdf"}),
            "engine_exit_zero": sum(1 for c in summaries if c.get("engine_exit") == 0),
            "engine_exit_nonzero": sum(1 for c in summaries
                                       if c.get("engine_exit") not in (None, 0)),
            "engine_exit_unrecorded": sum(1 for c in summaries
                                          if c.get("engine_exit") is None
                                          and c["status"] != "not_run"),
            "passes_attempted": sum(c.get("passes_attempted") or 0 for c in summaries),
            "passes_not_run": sum(c.get("passes_not_run") or 0 for c in summaries),
            "candidate_pdfs_produced": sum(1 for c in summaries
                                           if c.get("candidate_pdf_produced") is True),
            "statuses": statuses,
            "reference_pages_locked": sum(c["reference_pages"] for c in cases),
            "reference_pages_measured": sum(c["reference_pages"] for c in measured),
            "candidate_pages_emitted": sum((c.get("candidate_pages") or 0) for c in summaries
                                           if c["status"] != "not_run"),
            "candidate_pages_measured": sum((c.get("candidate_pages") or 0) for c in measured),
            "passes_locked": total_passes,
            "passes_emitted": sum(c["passes"] for c in summaries if c["status"] != "not_run"),
            "candidate_log_error_lines": sum((c.get("candidate_log_error_count") or 0)
                                             for c in summaries),
        },
        "cases": summaries,
        "diagnostics": (json.loads((output / "diagnostic" / "diagnostic.json").read_text())
                        if (output / "diagnostic" / "diagnostic.json").is_file() else None),
        "raw_cache": str(output),
        "not_claimed": ["100-document milestone", "performance measurement",
                        "reference rerun or new reference hash", "TRIP/e-TRIP",
                        "normalization or gate exemptions",
                        "all-pages exactness beyond measured pages"],
    }
    write_json(output / "results.json", report)
    return report


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=CACHE)
    parser.add_argument("--ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()
    os.environ["TMPDIR"] = "/var/tmp"
    engine = verify_engine()
    cases = load_cases(args.ids)
    output = args.output.resolve()
    if output.is_relative_to(ROOT):
        parser.error("raw candidate output must stay outside git")
    output.mkdir(parents=True, exist_ok=True)
    write_json(output / "engine.json", engine)
    reference_verify = {"generated_utc": utc(),
                        "cases": [{"id": case["id"], **verify_reference(case)}
                                  for case in cases]}
    write_json(output / "reference-verify.json", reference_verify)
    for case in cases:
        if args.force:
            shutil.rmtree(output / "cases" / case["id"], ignore_errors=True)
        run_case(case, output, args.timeout)
        aggregate(output, load_cases())
    report = aggregate(output, load_cases())
    print(json.dumps(report["counts"], indent=1), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
