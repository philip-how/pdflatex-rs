#!/usr/bin/env python3
"""Report-local native differential pilot for the 12 stage-2 ready documents.

The reference side is *reused*, not recompiled: the stage-2 reference intake
already locked the pass schedule, every-pass auxiliary hashes, external-tool
outputs and PDF hashes.  This driver verifies those retained artifacts, stages
the pristine pinned source with the public texbench prepare/build APIs, runs the
retained reviewed native binary and format, and compares every pass's
auxiliary files plus the final PDFs with the public texbench comparer.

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
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import BuildError, build  # noqa: E402
from texbench.compare import compare_pdfs  # noqa: E402
from texbench.corpus import tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402

STAGE2 = ROOT / "docs/trial/corpus-expansion-stage2-2026-11-13"
SOURCE_LOCK = STAGE2 / "source-lock.json"
REFERENCE_RESULTS = STAGE2 / "reference-results.json"
REF_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13")
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13")
BINARY = Path("/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-target/release/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt")
BINARY_SHA256 = "76fd59affe5dec18b4ab9b869dedb52084391b18dee8f3604c866353cc09a01a"
FORMAT_SHA256 = "32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d"
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-interaction=nonstopmode", "{main}"]
REFERENCE = "retained stage-2 pdfLaTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)"
AUX_SUFFIXES = [".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx", ".ind", ".bcf", ".nav", ".snm"]
LOG_ERROR = re.compile(r"(?m)^(?:!.*|.*:\d+:.*|.*Fatal error occurred.*|.*Emergency stop.*|.*Runaway argument.*)$")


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
            "engine_argv": ENGINE, "environment": {
                "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                "TZ": "UTC", "LC_ALL": "C", "TMPDIR": os.environ.get("TMPDIR")}}


def load_cases() -> list[dict]:
    lock = json.loads(SOURCE_LOCK.read_text())
    results = json.loads(REFERENCE_RESULTS.read_text())
    by_id = {case["id"]: case for case in results["cases"]}
    cases = []
    for item in lock["items"]:
        if item.get("status") != "reference_ready":
            continue
        case = by_id[item["id"]]
        if case.get("status") != "reference_ready" or item.get("native_status") != "not_run":
            raise SystemExit(f"inconsistent stage-2 status for {item['id']}")
        work = REF_CACHE / "reference-work" / item["id"] / "work"
        pdf = work / (Path(item["main_tex"]).stem + ".pdf")
        cases.append({
            "id": item["id"], "source": Path(item["source_path"]),
            "prepared": REF_CACHE / "reference-work" / item["id"] / "prepared",
            "reference_work": work, "reference_pdf": pdf,
            "main": item["main_tex"], "class": item.get("class"),
            "source_tree_sha256": item["filetree_sha256"],
            "prepared_tree_sha256": case["preparation"]["prepared_tree_sha256"],
            "passes": case["passes"], "reference_pages": case["pages"],
            "reference_pdf_sha256": case["pdf_sha256"],
            "reference_aux_snapshots": case["aux_snapshots"],
            "reference_auxiliary_sha256": case["auxiliary_sha256"],
            "reference_external_commands": case.get("external_commands", []),
            "reference_external_outputs": case.get("external_outputs", []),
            "reference_warnings": case.get("warnings", []),
            "reference_log": case.get("reference_log"),
            "archive": Path(item["archive_path"]),
            "archive_sha256": item["archive_sha256"],
        })
    if len(cases) != 12:
        raise SystemExit(f"expected 12 reference-ready cases, found {len(cases)}")
    return cases


def verify_reference(case: dict) -> dict:
    if tree_digest(case["source"]) != case["source_tree_sha256"]:
        raise SystemExit(f"{case['id']}: pinned source tree changed")
    if tree_digest(case["prepared"]) != case["prepared_tree_sha256"]:
        raise SystemExit(f"{case['id']}: retained prepared tree changed")
    if case["prepared_tree_sha256"] != case["source_tree_sha256"]:
        raise SystemExit(f"{case['id']}: prepared tree differs from pristine source")
    if sha256(case["archive"]) != case["archive_sha256"]:
        raise SystemExit(f"{case['id']}: pinned archive changed")
    if not case["reference_pdf"].is_file():
        raise SystemExit(f"{case['id']}: retained reference PDF missing")
    if sha256(case["reference_pdf"]) != case["reference_pdf_sha256"]:
        raise SystemExit(f"{case['id']}: retained reference PDF changed")
    final = case["reference_aux_snapshots"][-1]["sha256"]
    for name, expected in final.items():
        path = case["reference_work"] / name
        if not path.is_file() or sha256(path) != expected:
            raise SystemExit(f"{case['id']}: retained final auxiliary {name} changed")
    return {"archive": case["archive_sha256"], "source": case["source_tree_sha256"],
            "prepared": case["prepared_tree_sha256"],
            "reference_pdf": case["reference_pdf_sha256"],
            "reference_final_aux": final}


def external_bytes(case: dict) -> tuple[dict[int, dict[str, bytes]], list[dict]]:
    installed: dict[int, dict[str, bytes]] = {}
    manifest = []
    for entry in case["reference_external_outputs"]:
        number = int(entry["pass"])
        files = entry.get("files", {})
        if not files:
            continue
        installed[number] = {}
        for name, expected in files.items():
            path = case["reference_work"] / name
            if not path.is_file():
                raise SystemExit(f"{case['id']}: external output {name} missing")
            data = path.read_bytes()
            if digest_bytes(data) != expected:
                raise SystemExit(f"{case['id']}: external output {name} changed")
            installed[number][name] = data
            manifest.append({"pass": number, "file": name, "sha256": expected,
                             "bytes": len(data)})
    return installed, manifest


def aux_compare(case: dict, info: dict, directory: Path) -> dict:
    differences = []
    for index in range(case["passes"]):
        reference = case["reference_aux_snapshots"][index]["sha256"]
        candidate = info["snapshots"][index]["sha256"]
        files = info["snapshots"][index]["files"]
        for name in sorted(set(reference) | set(candidate)):
            if reference.get(name) == candidate.get(name):
                continue
            entry = {"pass": index + 1, "file": name,
                     "reference_sha256": reference.get(name),
                     "candidate_sha256": candidate.get(name),
                     "reference_bytes": None, "candidate_bytes": None}
            if index == case["passes"] - 1 and name in reference:
                retained = case["reference_work"] / name
                if retained.is_file():
                    retained_bytes = retained.read_bytes()
                    if digest_bytes(retained_bytes) == reference[name]:
                        entry["reference_bytes"] = len(retained_bytes)
                        target = directory / f"pass-{index + 1:02d}" / (name + ".reference")
                        target.parent.mkdir(parents=True, exist_ok=True)
                        target.write_bytes(retained_bytes)
            data = files.get(name)
            if data is not None:
                entry["candidate_bytes"] = len(data)
                target = directory / f"pass-{index + 1:02d}" / (name + ".candidate")
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
            differences.append(entry)
    final_byte_equal = True
    final_reference = case["reference_aux_snapshots"][-1]["sha256"]
    final_candidate_files = info["snapshots"][-1]["files"]
    for name, expected in final_reference.items():
        retained = case["reference_work"] / name
        data = final_candidate_files.get(name)
        if not retained.is_file() or data is None or retained.read_bytes() != data:
            final_byte_equal = False
    return {"passed": bool(case["passes"] and not differences),
            "passes": case["passes"], "difference_count": len(differences),
            "differences": differences[:100],
            "final_aux_bytes_equal": final_byte_equal,
            "suffixes": AUX_SUFFIXES}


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
    external, external_manifest = external_bytes(case)
    result = {"id": case["id"], "status": "not_run", "started_utc": started,
              "timeout_seconds": timeout, "passes": case["passes"],
              "reference_pages": case["reference_pages"], "main": case["main"],
              "class": case["class"], "source": str(case["source"]),
              "source_tree_sha256": verified["source"],
              "prepared_tree_sha256": verified["prepared"],
              "archive_sha256": verified["archive"],
              "reference_pdf": str(case["reference_pdf"]),
              "reference_sha256": verified["reference_pdf"],
              "reference_aux_snapshots": case["reference_aux_snapshots"],
              "reference_external_commands": case["reference_external_commands"],
              "external_installed": external_manifest,
              "reference_warnings_count": len(case["reference_warnings"]),
              "engine": {"binary_sha256": BINARY_SHA256,
                         "format_sha256": FORMAT_SHA256}}
    write_json(case_dir / "input.json", result)
    phase = "prepare"
    try:
        prepared = case_dir / "prepared"
        preparation = prepare({"id": case["id"], "suite": "stage2",
                               "source": case["source"], "main": case["main"]},
                              prepared, timeout=timeout, variant="unmodified")
        if preparation["prepared_tree_sha256"] != case["source_tree_sha256"]:
            raise RuntimeError("prepared candidate tree differs from pinned source")
        if preparation["compile_fixes"] or preparation["converted_eps"]:
            raise RuntimeError(f"unexpected preparation edits: {preparation}")
        result["preparation"] = preparation
        candidate = case_dir / "candidate"
        shutil.copytree(prepared, candidate)
        phase = "candidate"
        info = build(ENGINE, case["main"], candidate, timeout=timeout,
                     passes=case["passes"], external=external, run_tools=False)
        result["engine_exit"] = 0
        result["candidate_log"] = str(candidate / f"engine-pass-{info['passes']}.txt")
        result["candidate_pdf"] = str(candidate / info["pdf"])
        result["candidate_sha256"] = sha256(candidate / info["pdf"])
        result["candidate_bytes"] = (candidate / info["pdf"]).stat().st_size
        result["pdf_validation"] = validate_pdf(candidate / info["pdf"])
        result["pdf_valid"] = result["pdf_validation"]["valid"]
        result["candidate_pages"] = result["pdf_validation"].get("pages")
        result["candidate_warnings"] = info.get("warnings", [])[:20]
        result["candidate_warnings_count"] = len(info.get("warnings", []))
        log_text = (candidate / f"engine-pass-{info['passes']}.txt").read_text(errors="replace")
        errors = LOG_ERROR.findall(log_text)
        result["candidate_log_error_count"] = len(errors)
        result["candidate_log_errors_first"] = errors[:10]
        phase = "auxiliary comparison"
        auxiliary = aux_compare(case, info, case_dir / "aux-diff")
        result["auxiliary"] = auxiliary
        result["candidate_aux_snapshots"] = [
            {"pass": snapshot["pass"], "sha256": snapshot["sha256"]}
            for snapshot in info["snapshots"]]
        result["aux_match_by_pass"] = [
            case["reference_aux_snapshots"][index]["sha256"]
            == info["snapshots"][index]["sha256"]
            for index in range(case["passes"])]
        phase = "comparison"
        comparison = compare_pdfs(case["reference_pdf"], candidate / info["pdf"],
                                  case_dir / "diff", dpi=144)
        result["comparison"] = comparison
        result["pdf_valid"] = True
        result["candidate_pages"] = comparison.get("candidate_pages")
        result["gate_passed"] = comparison["gate_passed"] and auxiliary["passed"]
        result["target_passed"] = comparison["target_passed"]
        result["near_passed"] = comparison["near_passed"]
        result["byte_equal"] = comparison["byte_equal"]
        result["first_aux_difference"] = (auxiliary["differences"][0]
                                          if auxiliary["differences"] else None)
        result["first_gate_divergence"] = first_gate_divergence(comparison)
        result["first_target_divergence"] = first_target_divergence(comparison)
        result["first_font_divergence"] = font_divergence(comparison)
        result["status"] = "passed" if result["gate_passed"] else "different"
    except BuildError as exc:
        result.update(status="candidate_timeout" if "Timed out" in str(exc)
                      else "candidate_error",
                      engine_exit=None, pdf_valid=False, error=str(exc)[-6000:],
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
        if (result.get("candidate_pdf") and result.get("comparison") is None
                and "pdf_validation" not in result):
            result["pdf_valid"] = False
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
        comparison = record.get("comparison") or {}
        auxiliary = record.get("auxiliary") or {}
        summaries.append({
            "id": case["id"], "status": record.get("status"),
            "class": record.get("class"), "passes": case["passes"],
            "reference_pages": case["reference_pages"],
            "candidate_pages": record.get("candidate_pages"),
            "gate_passed": record.get("gate_passed"),
            "target_passed": record.get("target_passed"),
            "near_passed": record.get("near_passed"),
            "aux_passed": auxiliary.get("passed"),
            "aux_difference_count": auxiliary.get("difference_count"),
            "aux_match_by_pass": record.get("aux_match_by_pass"),
            "final_aux_bytes_equal": auxiliary.get("final_aux_bytes_equal"),
            "byte_equal": record.get("byte_equal"),
            "engine_exit": record.get("engine_exit"),
            "pdf_valid": record.get("pdf_valid"),
            "reference_sha256": record.get("reference_sha256"),
            "candidate_sha256": record.get("candidate_sha256"),
            "candidate_bytes": record.get("candidate_bytes"),
            "reference_bytes": comparison.get("reference_bytes"),
            "candidate_warnings_count": record.get("candidate_warnings_count"),
            "candidate_log_error_count": record.get("candidate_log_error_count"),
            "first_aux_difference": record.get("first_aux_difference"),
            "first_gate_divergence": record.get("first_gate_divergence"),
            "first_target_divergence": record.get("first_target_divergence"),
            "first_font_divergence": record.get("first_font_divergence"),
            "elapsed_seconds": record.get("elapsed_seconds"),
            "source_unchanged": record.get("source_unchanged"),
            "error": record.get("error"),
            "case_json": str(output / "cases" / case["id"] / "case.json"),
            "candidate_log": record.get("candidate_log"),
            "candidate_pdf": record.get("candidate_pdf"),
        })
    measured = [c for c in summaries if c.get("gate_passed") is not None]
    statuses = {}
    for case in summaries:
        statuses[case["status"]] = statuses.get(case["status"], 0) + 1
    report = {
        "schema_version": 1, "generated_utc": utc(),
        "selection": {"stage2_reference_ready": [c["id"] for c in cases],
                      "count": len(cases)},
        "engine": {"binary": str(BINARY), "binary_sha256": BINARY_SHA256,
                   "format": str(FORMAT), "format_sha256": FORMAT_SHA256,
                   "argv": ENGINE, "timeout_seconds": 120,
                   "note": "retained reviewed release; no build, format rebuild or sibling binary"},
        "reference_protocol": {"note": REFERENCE,
                               "artifacts": "immutable stage-2 reference intake",
                               "reference_cache": str(REF_CACHE),
                               "passes_total": sum(c["passes"] for c in cases),
                               "pages_total": sum(c["reference_pages"] for c in cases)},
        "counts": {
            "selected": len(cases),
            "measured": len(measured),
            "not_run": sum(1 for c in summaries if c["status"] == "not_run"),
            "engine_runs": sum(1 for c in summaries if c["status"] != "not_run"),
            "gate_target_aux_pass": sum(1 for c in measured if c["gate_passed"]),
            "gate_pass": sum(1 for c in measured if c["gate_passed"] is True),
            "target_pass": sum(1 for c in measured if c["target_passed"] is True),
            "aux_pass": sum(1 for c in summaries if c["aux_passed"] is True),
            "aux_measured": sum(1 for c in summaries if c["aux_passed"] is not None),
            "pdf_valid": sum(1 for c in summaries if c["pdf_valid"] is True),
            "byte_equal": sum(1 for c in measured if c["byte_equal"] is True),
            "errors": sum(1 for c in summaries if c["status"] in {
                "candidate_error", "candidate_timeout", "comparison_error",
                "prepare_error", "auxiliary_comparison_error", "source_changed"}),
            "statuses": statuses,
            "reference_pages_locked": sum(c["reference_pages"] for c in cases),
            "reference_pages_measured": sum(c["reference_pages"] for c in measured),
            "candidate_pages_emitted": sum((c["candidate_pages"] or 0) for c in summaries
                                           if c["status"] != "not_run"),
            "candidate_pages_measured": sum((c["candidate_pages"] or 0) for c in measured),
        },
        "cases": summaries,
        "raw_cache": str(output),
        "not_claimed": ["100-document milestone", "performance measurement",
                        "reference rerun or new reference hash", "TRIP/e-TRIP",
                        "normalization or gate exemptions", "all-pages exactness beyond measured pages"],
    }
    write_json(output / "results.json", report)
    return report


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=CACHE)
    parser.add_argument("--ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--deadline-utc", default=None,
                        help="optional stop-starting-new-cases UTC deadline, e.g. 2026-11-13T00:20:00Z")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()
    os.environ["TMPDIR"] = "/var/tmp"
    engine = verify_engine()
    cases = load_cases()
    if args.ids:
        by_id = {c["id"]: c for c in cases}
        unknown = set(args.ids) - set(by_id)
        if unknown:
            parser.error(f"unknown ids: {sorted(unknown)}")
        cases = [by_id[ident] for ident in args.ids]
    output = args.output.resolve()
    if output.is_relative_to(ROOT):
        parser.error("raw candidate output must stay outside git")
    output.mkdir(parents=True, exist_ok=True)
    write_json(output / "engine.json", engine)
    if args.deadline_utc:
        deadline = datetime.strptime(args.deadline_utc, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    else:
        deadline = None
    for case in cases:
        if args.force:
            shutil.rmtree(output / "cases" / case["id"], ignore_errors=True)
        if deadline is not None and datetime.now(timezone.utc) >= deadline:
            print(f"deadline reached before {case['id']}; remaining cases not_run", flush=True)
            break
        run_case(case, output, args.timeout)
        aggregate(output, load_cases())
    report = aggregate(output, load_cases())
    print(json.dumps(report["counts"], indent=1), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
