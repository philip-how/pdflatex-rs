#!/usr/bin/env python3
"""One-case acceptance run for arXiv:2301.05280 after the line-break fix.

This is a *bounded* single-paper run, not a corpus run.  It re-prepares the
pristine pinned source with the unchanged public ``prepare`` API, forces the
exact two-pass reference schedule with the unchanged public ``build`` API,
runs the fixed native binary with the retained schema-33 format, compares the
final PDF with the unchanged public ``compare_pdfs`` gates, and checks every
pass's eleven auxiliary suffix flags, names, bytes and SHA-256 values against
the immutable stage-6 reference results.  No external tool is run.

Raw output must stay outside git.  The default output is
``/home/philip/.cache/latex-rs-build-tmp/bibliography-linebreak-05280-2026-11-13``.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import build, AUX_SUFFIXES  # noqa: E402
from texbench.compare import compare_pdfs  # noqa: E402
from texbench.corpus import tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402

STAGE6 = ROOT / "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13"
SOURCE_LOCK = STAGE6 / "source-lock.json"
REFERENCE_RESULTS = STAGE6 / "reference-results.json"
REF_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13")
OUT = Path(os.environ.get(
    "LRS_BIBLIOGRAPHY_05280_OUT",
    "/home/philip/.cache/latex-rs-build-tmp/bibliography-linebreak-05280-2026-11-13",
))
CASE_ID = "arxiv-2301.05280"

BINARY = Path("/home/philip/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt")
BINARY_SHA256 = "caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9"
FORMAT_SHA256 = "a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224"
FORMAT_SCHEMA = 33
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-no-shell-escape",
          "-interaction=nonstopmode", "{main}"]

EXPECTED_STAGE6 = {
    SOURCE_LOCK: "d386771e4e95b0ac966a0f2a75f7a084bf9e37b2123d4f5e5e0d74198ed7c43a",
    REFERENCE_RESULTS: "c4269de3777fcbda306341ac35591fe782be3dbc9ea80fcb8aa478e2daf531ad",
    REF_CACHE / "logs/raw-sha256.txt": "6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3",
}


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=1) + "\n")


def suffix_flags(files: dict[str, bytes]) -> dict[str, bool]:
    return {suffix: any(Path(name).suffix == suffix for name in files)
            for suffix in sorted(AUX_SUFFIXES)}


def load_case() -> tuple[dict, dict]:
    lock = json.loads(SOURCE_LOCK.read_text())
    result = json.loads(REFERENCE_RESULTS.read_text())
    lock_item = next(item for item in lock["items"] if item["id"] == CASE_ID)
    ref_case = next(case for case in result["cases"] if case["id"] == CASE_ID)
    if ref_case["status"] != "reference_ready":
        raise SystemExit(f"{CASE_ID}: not reference-ready")
    if ref_case["passes"] != 2 or ref_case["pages"] != 20:
        raise SystemExit(f"{CASE_ID}: unexpected reference schedule/pages")
    return lock_item, ref_case


def immutable_check(tag: str) -> dict:
    for path, expected in EXPECTED_STAGE6.items():
        actual = sha256(path)
        if actual != expected:
            raise SystemExit(f"{tag}: immutable file changed: {path} {actual}")
    return {"tag": tag, "files": {str(path): sha256(path) for path in EXPECTED_STAGE6},
            "reference_manifest": sha256(REF_CACHE / "logs/raw-sha256.txt")}


def validate_pdf(path: Path) -> dict:
    import fitz
    import pikepdf
    with fitz.open(path) as document:
        pages = document.page_count
        needs_pass = document.needs_pass
        repaired = document.is_repaired
    with pikepdf.open(path) as document:
        pike_pages = len(document.pages)
    return {"valid": pages > 0 and pages == pike_pages and not needs_pass,
            "pages": pages, "pikepdf_pages": pike_pages,
            "needs_pass": needs_pass, "is_repaired": repaired}


def first_divergence(comparison: dict) -> dict | None:
    if comparison.get("issues"):
        issue = comparison["issues"][0]
        return {"kind": "document_or_structure", "issue": issue.get("kind"),
                "details": issue.get("differences", [])[:4]}
    for page in comparison.get("pages", []):
        counts = {key: value for key, value in page.get("counts", {}).items() if value}
        if counts:
            return {"kind": "page", "page": page["page"], "counts": counts,
                    "details": page.get("details", [])[:4]}
    return None


def main() -> int:
    actual_start = utc()
    started = time.monotonic()
    os.environ["TMPDIR"] = "/var/tmp"
    if OUT.is_relative_to(ROOT):
        raise SystemExit("raw output must stay outside git")
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    before = immutable_check("before")
    for path, expected in ((BINARY, BINARY_SHA256), (FORMAT, FORMAT_SHA256)):
        actual = sha256(path)
        if actual != expected:
            raise SystemExit(f"retained artifact changed: {path} {actual}")
    header = FORMAT.read_bytes()[:8]
    if header != b"LRSFMT01" or len(FORMAT.read_bytes()) != 11326528:
        raise SystemExit("format header/size mismatch")
    lock_item, ref_case = load_case()
    source = Path(lock_item["source_path"])
    main_tex = lock_item["main_tex"]
    reference_pdf = Path(ref_case["pdf"])

    record: dict = {
        "case": CASE_ID,
        "actual_start_utc": actual_start,
        "binary": {"path": str(BINARY), "sha256": sha256(BINARY),
                   "bytes": BINARY.stat().st_size},
        "format": {"path": str(FORMAT), "sha256": sha256(FORMAT),
                   "bytes": FORMAT.stat().st_size, "schema": FORMAT_SCHEMA},
        "source_lock_sha256": sha256(SOURCE_LOCK),
        "reference_results_sha256": sha256(REFERENCE_RESULTS),
        "reference_manifest_sha256": sha256(REF_CACHE / "logs/raw-manifest.txt")
        if (REF_CACHE / "logs/raw-manifest.txt").exists()
        else sha256(REF_CACHE / "logs/raw-sha256.txt"),
        "reference": {"pdf": str(reference_pdf),
                      "sha256": sha256(reference_pdf),
                      "bytes": reference_pdf.stat().st_size,
                      "pages": ref_case["pages"], "passes": ref_case["passes"]},
        "external_tool_runs": [],
        "immutable_before": before,
    }
    write_json(OUT / "input.json", record)

    # 1. Fresh pristine source, unchanged public prepare API.
    prepared = OUT / "prepared"
    preparation = prepare({"id": CASE_ID, "suite": "stage6-arxiv",
                           "source": source, "main": main_tex},
                          prepared, timeout=120.0, variant="unmodified")
    if preparation["prepared_tree_sha256"] != lock_item["filetree_sha256"]:
        raise SystemExit("prepared tree differs from pinned source tree")
    if (preparation["compile_fixes"] or preparation["converted_eps"]
            or preparation["replacements"] or preparation["latin_modern_injected"]):
        raise SystemExit(f"unexpected preparation edits: {preparation}")
    if tree_digest(prepared) != lock_item["filetree_sha256"]:
        raise SystemExit("prepared tree digest mismatch")
    record["preparation"] = preparation
    record["prepared_tree_sha256"] = tree_digest(prepared)

    # 2. Candidate starts source-only (05280 has no source-owned .bbl).
    candidate = OUT / "candidate"
    shutil.copytree(prepared, candidate)
    initial_aux = {path.relative_to(candidate).as_posix(): path.read_bytes()
                   for path in sorted(candidate.rglob("*"))
                   if path.is_file() and path.suffix in AUX_SUFFIXES}
    source_aux = {path.relative_to(source).as_posix(): path.read_bytes()
                  for path in sorted(source.rglob("*"))
                  if path.is_file() and path.suffix in AUX_SUFFIXES}
    record["source_only"] = {
        "source_owned_aux": sorted(source_aux),
        "candidate_initial_aux": sorted(initial_aux),
        "prepass1_names_equal_pristine_source": sorted(initial_aux) == sorted(source_aux),
        "prepass1_bytes_equal_pristine_source": initial_aux == source_aux,
        "output_pdf_seed": (candidate / (Path(main_tex).stem + ".pdf")).exists(),
    }
    if initial_aux != source_aux:
        raise SystemExit("candidate workdir is not source-only before pass 1")

    # 3. Two locked passes with the fixed binary and the retained format.
    build_started = utc()
    info = build(ENGINE, main_tex, candidate, timeout=120.0, passes=2,
                 external={}, run_tools=False)
    record["passes_requested"] = 2
    record["passes_completed"] = info["passes"]
    record["build_started_utc"] = build_started
    record["build_finished_utc"] = utc()
    record["engine_commands"] = info["commands"]
    record["engine_external_tool_runs"] = info["external_commands"]
    if info["external_commands"]:
        raise SystemExit("candidate ran external tools")
    pdf = candidate / info["pdf"]
    record["candidate"] = {"pdf": str(pdf), "sha256": sha256(pdf),
                           "bytes": pdf.stat().st_size}
    record["pdf_validation"] = validate_pdf(pdf)
    if not record["pdf_validation"]["valid"] or record["pdf_validation"]["pages"] != 20:
        raise SystemExit(f"candidate PDF invalid: {record['pdf_validation']}")

    # 4. Every locked pass: all eleven suffix flags, names, bytes and hashes.
    reference_snapshots = ref_case["passes_detail"]
    per_pass = []
    for index, snapshot in enumerate(info["snapshots"]):
        reference = reference_snapshots[index]
        reference_files = reference["auxiliary"]
        reference_presence = reference["auxiliary_suffix_presence"]
        candidate_presence = suffix_flags(snapshot["files"])
        reference_names = sorted(reference_files)
        candidate_names = sorted(snapshot["files"])
        name_equal = reference_names == candidate_names
        presence_equal = reference_presence == candidate_presence
        bytes_equal = name_equal and all(
            len(snapshot["files"][name]) == reference_files[name]["bytes"]
            for name in reference_names)
        hashes_equal = name_equal and all(
            digest(snapshot["files"][name]) == reference_files[name]["sha256"]
            for name in reference_names)
        entry = {
            "pass": index + 1,
            "reference_files": reference_names,
            "candidate_files": candidate_names,
            "reference_suffix_presence": reference_presence,
            "candidate_suffix_presence": candidate_presence,
            "names_equal": name_equal,
            "suffix_presence_equal": presence_equal,
            "bytes": {name: {"reference": reference_files[name]["bytes"],
                             "candidate": len(snapshot["files"][name])}
                      for name in reference_names if name in snapshot["files"]},
            "sha256": {name: {"reference": reference_files[name]["sha256"],
                              "candidate": digest(snapshot["files"][name])}
                       for name in reference_names if name in snapshot["files"]},
            "bytes_equal": bytes_equal,
            "sha256_equal": hashes_equal,
            "passed": name_equal and presence_equal and bytes_equal and hashes_equal,
        }
        per_pass.append(entry)
        if not entry["passed"]:
            record["auxiliary_passes"] = per_pass
            write_json(OUT / "results.json", record)
            raise SystemExit(f"pass {index + 1}: auxiliary mismatch")
    record["auxiliary_passes"] = per_pass

    # 5. Unchanged public comparer: gate, target and raster at 144 dpi.
    comparison = compare_pdfs(reference_pdf, pdf, OUT / "diff", dpi=144)
    record["comparison"] = {
        "gate_passed": comparison["gate_passed"],
        "target_passed": comparison["target_passed"],
        "near_passed": comparison["near_passed"],
        "byte_equal": comparison["byte_equal"],
        "first_different_byte": comparison.get("first_different_byte"),
        "reference_pages": comparison.get("reference_pages"),
        "candidate_pages": comparison.get("candidate_pages"),
        "reference_sha256": comparison.get("reference_sha256"),
        "candidate_sha256": comparison.get("candidate_sha256"),
        "first_gate_divergence": first_divergence(comparison),
        "target_pages_different": [
            page["page"] for page in comparison.get("target_pages", [])
            if not page.get("identical")][:10],
    }
    record["pdf_gate_and_target_passed"] = (
        comparison["gate_passed"] and comparison["target_passed"])
    record["status"] = ("passed" if record["pdf_gate_and_target_passed"]
                        and all(entry["passed"] for entry in per_pass)
                        else "different")
    record["actual_finish_utc"] = utc()
    record["elapsed_seconds"] = round(time.monotonic() - started, 3)
    record["immutable_after"] = immutable_check("after")
    record["source_unchanged"] = tree_digest(source) == lock_item["filetree_sha256"]
    record["prepared_unchanged"] = tree_digest(prepared) == lock_item["filetree_sha256"]
    if not record["source_unchanged"] or not record["prepared_unchanged"]:
        record["status"] = "source_changed"
    write_json(OUT / "results.json", record)

    # 6. Self-excluded raw manifest.
    manifest = OUT / "raw-sha256.txt"
    manifest.unlink(missing_ok=True)
    lines = []
    for path in sorted(OUT.rglob("*")):
        if path.is_file() and path != manifest:
            lines.append(f"{sha256(path)}  {path.relative_to(OUT).as_posix()}\n")
    manifest.write_text("".join(lines))
    checked = 0
    for line in manifest.read_text().splitlines():
        expected, name = line.split("  ", 1)
        if sha256(OUT / name) != expected:
            raise SystemExit(f"raw manifest self-check failed: {name}")
        checked += 1
    print(json.dumps({
        "status": record["status"],
        "gate": comparison["gate_passed"],
        "target": comparison["target_passed"],
        "aux_passes": [entry["passed"] for entry in per_pass],
        "passes": info["passes"],
        "pages": record["pdf_validation"]["pages"],
        "candidate_sha256": record["candidate"]["sha256"],
        "reference_sha256": record["reference"]["sha256"],
        "first_gate_divergence": record["comparison"]["first_gate_divergence"],
        "first_different_byte": record["comparison"]["first_different_byte"],
        "raw_manifest_entries": checked,
        "raw_manifest_sha256": sha256(manifest),
    }, indent=1))
    return 0 if record["status"] == "passed" else 1


if __name__ == "__main__":
    raise SystemExit(main())
