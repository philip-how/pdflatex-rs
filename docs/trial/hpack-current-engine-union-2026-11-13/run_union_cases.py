#!/usr/bin/env python3
"""Bounded four-case every-pass evidence for the HPACK current-engine union.

Reference side is reused, never recompiled.  Each locked reference case is
hash-verified first, then a fresh pristine source tree is prepared with the
public texbench APIs, the union binary runs the exact locked pass count with
explicit no-shell-escape, the locked external outputs are installed after the
exact reference pass (never before pass 1 merely to seed the run), and every
pass's complete 11-suffix auxiliary presence/bytes/hashes are compared.

Raw evidence stays outside git under /var/tmp/hpack-union-2026-11-13.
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

BINARY = ROOT / "target/debug/lrs-vm"
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt")
_PIN = {"binary_sha256": None}  # pinned on first verify for this batch
FORMAT_SHA256 = "c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96"
FORMAT_BYTES = 11326404
FORMAT_SCHEMA = 33
CACHE = Path("/var/tmp/hpack-union-2026-11-13")
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-no-shell-escape",
          "-interaction=nonstopmode", "{main}"]
AUX_SUFFIXES = {".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx", ".ind",
                ".bcf", ".nav", ".snm"}

# (stage, id, locked passes, locked final pages).  Hash expectations that are
# part of the request are asserted explicitly below.
CASES = [
    (3, "arxiv-2611.14140", 4, 52),
    (4, "arxiv-2611.13962", 3, 25),
    (5, "arxiv-2611.14508", 2, 23),
    (4, "arxiv-2611.14162", 2, 26),
]
REQUESTED = {
    "arxiv-2611.14140": {"main": "Main.tex", "bibtex_pass": 1,
                         "external": {"Main.bbl": (8125, "f37fbbe2a38944f5b4c08d4c2ece522be3f012ca398d05e0966881cafb17b876")},
                         "source_owned": False,
                         "pass1_aux": ("Main.aux", 23164,
                                       "63728922bd900f3b270375fcf71a376bfc4b62cf3d42e3cb0b8f8003ebed7770")},
    "arxiv-2611.13962": {"main": "ms.tex", "bibtex_pass": None,
                         "external": {"ms.bbl": (5342, "cafe1ab33c6a")},
                         "source_owned": True, "pass1_aux": None},
    "arxiv-2611.14508": {"main": "main.tex", "bibtex_pass": None,
                         "external": {"main.bbl": (13668, "82f89014cff1")},
                         "source_owned": True, "pass1_aux": None},
    "arxiv-2611.14162": {"main": "PB-2q-2_arX1v.tex", "bibtex_pass": None,
                         "external": {}, "source_owned": False, "pass1_aux": None},
}


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def digest_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=1, default=str) + "\n")
    temporary.replace(path)


def aux_files(tree: Path) -> dict[str, bytes]:
    return {p.relative_to(tree).as_posix(): p.read_bytes()
            for p in sorted(tree.rglob("*"))
            if p.is_file() and p.suffix in AUX_SUFFIXES}


def presence(names) -> dict[str, bool]:
    suffixes = {Path(name).suffix for name in names}
    return {suffix: (suffix in suffixes) for suffix in sorted(AUX_SUFFIXES)}


def verify_engine() -> dict:
    if not BINARY.is_file():
        raise SystemExit(f"union binary missing: {BINARY}")
    binary_sha = sha256(BINARY)
    if _PIN["binary_sha256"] is None:
        _PIN["binary_sha256"] = binary_sha
    if binary_sha != _PIN["binary_sha256"]:
        raise SystemExit(f"binary hash mismatch: {binary_sha}")
    if sha256(FORMAT) != FORMAT_SHA256:
        raise SystemExit("format hash mismatch")
    if FORMAT.stat().st_size != FORMAT_BYTES:
        raise SystemExit("format size mismatch")
    header = FORMAT.read_bytes()[:12]
    if header[:8] != b"LRSFMT01" or int.from_bytes(header[8:12], "little") != FORMAT_SCHEMA:
        raise SystemExit("format schema mismatch")
    return {"binary": str(BINARY), "binary_sha256": binary_sha,
            "binary_bytes": BINARY.stat().st_size,
            "format": str(FORMAT), "format_sha256": FORMAT_SHA256,
            "format_bytes": FORMAT_BYTES, "format_schema": FORMAT_SCHEMA,
            "engine_argv": ENGINE, "timeout_seconds": 120,
            "environment": {"SOURCE_DATE_EPOCH": "946684800",
                            "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                            "LC_ALL": "C", "TMPDIR": os.environ.get("TMPDIR")}}


def load_cases() -> list[dict]:
    loaded = []
    for stage, ident, passes, pages in CASES:
        base = ROOT / f"docs/trial/corpus-expansion-stage{stage}-arxiv-2026-11-13"
        lock = json.loads((base / "source-lock.json").read_text())
        results = json.loads((base / "reference-results.json").read_text())
        item = {entry["id"]: entry for entry in lock["items"]}[ident]
        case = {entry["id"]: entry for entry in results["cases"]}[ident]
        req = REQUESTED[ident]
        if case["passes"] != passes or case["pages"] != pages:
            raise SystemExit(f"{ident}: locked schedule changed")
        if item["status"] != "reference_ready" or item["native_status"] != "not_run":
            raise SystemExit(f"{ident}: unexpected lock status")
        if item["main_tex"] != req["main"]:
            raise SystemExit(f"{ident}: main input changed")
        if item["preparation"]["prepared_tree_sha256"] != item["filetree_sha256"]:
            raise SystemExit(f"{ident}: prepared tree is not pristine")
        if (item["preparation"]["compile_fixes"] or item["preparation"]["converted_eps"]
                or item["preparation"]["replacements"]
                or item["preparation"]["latin_modern_injected"]):
            raise SystemExit(f"{ident}: preparation edited source")
        source = Path(item["source_path"])
        archive = Path(item["archive_path"])
        ref = Path("/home/philip/.cache/latex-rs-build-tmp") / f"corpus-stage{stage}-arxiv-2026-11-13/reference-work" / ident
        # Reference integrity: prepared tree, PDF, every pass aux byte/hash,
        # final aux, external outputs, logs and external-command logs.
        if tree_digest(source) != item["filetree_sha256"]:
            raise SystemExit(f"{ident}: pinned source changed")
        if tree_digest(ref / "prepared") != item["filetree_sha256"]:
            raise SystemExit(f"{ident}: reference prepared changed")
        if sha256(archive) != item["archive_sha256"]:
            raise SystemExit(f"{ident}: archive changed")
        if sha256(Path(case["pdf"])) != case["pdf_sha256"]:
            raise SystemExit(f"{ident}: reference PDF changed")
        snapshots = []
        for record in case["passes_detail"]:
            files = {}
            for name, value in record["auxiliary"].items():
                path = Path(value["path"])
                if not path.is_file() or sha256(path) != value["sha256"]:
                    raise SystemExit(f"{ident}: reference aux p{record['pass']} changed")
                files[name] = {"bytes": value["bytes"], "sha256": value["sha256"],
                               "path": str(path)}
            recorded_presence = record.get("auxiliary_suffix_presence")
            derived = presence(files)
            if recorded_presence is not None and recorded_presence != derived:
                raise SystemExit(f"{ident}: locked reference suffix presence disagree")
            snapshots.append({"pass": record["pass"], "files": files,
                              "presence": derived})
        external = {}
        manifest = []
        for number, files in sorted(case.get("external_outputs", {}).items()):
            number = int(number)
            external[number] = {}
            for name, value in files.items():
                path = Path(value["path"])
                if not path.is_file() or sha256(path) != value["sha256"]:
                    raise SystemExit(f"{ident}: external output changed")
                external[number][name] = {"bytes": value["bytes"],
                                          "sha256": value["sha256"], "path": str(path)}
                manifest.append({"pass": number, "file": name,
                                 "bytes": value["bytes"], "sha256": value["sha256"]})
        commands = case.get("external_commands", [])
        for command in commands:
            log = Path(command["log"]["path"])
            if not log.is_file() or sha256(log) != command["log"]["sha256"]:
                raise SystemExit(f"{ident}: external command log changed")
        bibtex = [(command["argv"], command["pass"]) for command in commands]
        if req["bibtex_pass"] is None:
            if commands:
                raise SystemExit(f"{ident}: unexpected external command {commands}")
        else:
            if bibtex != [(["bibtex", "Main"], req["bibtex_pass"])]:
                raise SystemExit(f"{ident}: unexpected external schedule {bibtex}")
        for name, (size, digest) in req["external"].items():
            entry = external[1][name]
            if entry["bytes"] != size or not entry["sha256"].startswith(digest):
                raise SystemExit(f"{ident}: external bytes differ {name}")
            source_path = source / name
            exists_source = source_path.is_file()
            if req["source_owned"]:
                if not exists_source or sha256(source_path) != entry["sha256"]:
                    raise SystemExit(f"{ident}: source-owned external missing/changed")
            elif exists_source:
                raise SystemExit(f"{ident}: prepared source unexpectedly owns {name}")
        if req["pass1_aux"]:
            name, size, digest = req["pass1_aux"]
            entry = snapshots[0]["files"][name]
            if entry["bytes"] != size or entry["sha256"] != digest:
                raise SystemExit(f"{ident}: locked reference pass1 aux changed")
        loaded.append({"stage": stage, "id": ident, "base": base, "item": item,
                       "case": case, "source": source, "archive": archive,
                       "ref": ref, "ref_pdf": Path(case["pdf"]),
                       "passes": passes, "pages": pages,
                       "snapshots": snapshots, "external": external,
                       "external_manifest": manifest,
                       "commands": commands, "requested": req})
    if sum(case["passes"] for case in loaded) != 11:
        raise SystemExit("expected exactly 11 locked passes")
    if sum(case["pages"] for case in loaded) != 126:
        raise SystemExit("expected exactly 126 locked pages")
    return loaded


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


def validate_pdf(path: Path) -> dict:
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
        return {"valid": valid, "pages": mupdf["pages"], "pikepdf_pages": pikepdf_pages}
    except Exception as exc:
        return {"valid": False, "error": f"{type(exc).__name__}: {exc}"[-1000:]}


def source_only_check(case: dict, candidate: Path) -> dict:
    source_aux = aux_files(case["source"])
    candidate_aux = aux_files(candidate)
    if candidate_aux != source_aux:
        raise RuntimeError("candidate workdir contains non-source auxiliary bytes before pass 1")
    main_pdf = candidate / (Path(case["item"]["main_tex"]).stem + ".pdf")
    source_pdf = case["source"] / main_pdf.name
    if main_pdf.exists() != source_pdf.exists():
        raise RuntimeError("candidate workdir contains a seeded output PDF before pass 1")
    req = case["requested"]
    if not req["source_owned"] and candidate_aux:
        raise RuntimeError(f"unexpected pre-pass-1 auxiliary: {sorted(candidate_aux)}")
    if case["id"] == "arxiv-2611.14140":
        for name in ("Main.bbl", "Main.pdf", "Main.aux"):
            if (candidate / name).exists():
                raise RuntimeError(f"generated {name} seeded before pass 1")
    return {"source_owned_aux": sorted(source_aux),
            "candidate_initial_aux": sorted(candidate_aux),
            "output_pdf_seed": main_pdf.exists(),
            "source_owned_aux_bytes": {name: len(data) for name, data in source_aux.items()}}


def run_case(case: dict, output: Path, timeout: float) -> dict:
    ident = case["id"]
    case_dir = output / "cases" / ident
    if case_dir.exists():
        shutil.rmtree(case_dir)
    case_dir.mkdir(parents=True)
    started, clock = utc(), time.monotonic()
    engine_before = verify_engine()
    ref_files_before = {}
    for snapshot in case["snapshots"]:
        for name, value in snapshot["files"].items():
            ref_files_before[f"p{snapshot['pass']}/{name}"] = sha256(Path(value["path"]))
    for number, files in case["external"].items():
        for name, value in files.items():
            ref_files_before[f"ext{number}/{name}"] = sha256(Path(value["path"]))
    result = {"id": ident, "stage": case["stage"], "status": "not_run",
              "started_utc": started, "timeout_seconds": timeout,
              "passes_locked": case["passes"], "reference_pages": case["pages"],
              "main": case["item"]["main_tex"], "class": case["item"].get("class"),
              "source": str(case["source"]),
              "source_tree_sha256": case["item"]["filetree_sha256"],
              "archive_sha256": case["item"]["archive_sha256"],
              "reference_pdf": str(case["ref_pdf"]),
              "reference_sha256": case["case"]["pdf_sha256"],
              "reference_external_commands": case["commands"],
              "reference_external": case["external_manifest"],
              "reference_aux_snapshots": [
                  {"pass": snapshot["pass"],
                   "sha256": {name: value["sha256"] for name, value in snapshot["files"].items()},
                   "presence": snapshot["presence"]}
                  for snapshot in case["snapshots"]],
              "engine": engine_before}
    prepared = case_dir / "prepared"
    candidate = case_dir / "candidate"
    phase = "prepare"
    pass_pdfs = case_dir / "pass-pdfs"
    pass_pdfs.mkdir()
    try:
        preparation = prepare({"id": ident, "suite": f"stage{case['stage']}-arxiv",
                               "source": case["source"], "main": case["item"]["main_tex"]},
                              prepared, timeout=timeout, variant="unmodified")
        if preparation["prepared_tree_sha256"] != case["item"]["filetree_sha256"]:
            raise RuntimeError("prepared candidate tree differs from pinned source")
        if (preparation["compile_fixes"] or preparation["converted_eps"]
                or preparation["replacements"] or preparation["latin_modern_injected"]):
            raise RuntimeError(f"unexpected preparation edits: {preparation}")
        result["preparation"] = preparation
        shutil.copytree(prepared, candidate)
        phase = "source-only check"
        result["source_only"] = source_only_check(case, candidate)
        external = {number: {name: Path(value["path"]).read_bytes()
                             for name, value in files.items()}
                    for number, files in case["external"].items()}
        phase = "candidate"
        original_execute = texbuild.execute
        captured = {}

        def execute_capture(argv, cwd, log, timeout_value):
            original_execute(argv, cwd, log, timeout_value)
            match = re.search(r"engine-pass-(\d+)", Path(log).name)
            pdf = Path(cwd) / (Path(case["item"]["main_tex"]).stem + ".pdf")
            if match and pdf.is_file():
                target = pass_pdfs / f"pass-{int(match.group(1))}.pdf"
                shutil.copy2(pdf, target)
                captured[int(match.group(1))] = target

        texbuild.execute = execute_capture
        try:
            info = build(ENGINE, case["item"]["main_tex"], candidate, timeout=timeout,
                         passes=case["passes"], external=external, run_tools=False)
        finally:
            texbuild.execute = original_execute
        result["engine_exit"] = 0
        result["engine_passes"] = info["passes"]
        result["candidate_commands"] = info.get("commands", [])
        result["candidate_log"] = str(candidate / f"engine-pass-{info['passes']}.txt")
        final_pdf = candidate / info["pdf"]
        result["candidate_pdf"] = str(final_pdf)
        result["candidate_sha256"] = sha256(final_pdf)
        result["candidate_bytes"] = final_pdf.stat().st_size
        result["candidate_external_tool_runs"] = info.get("external_commands", [])
        if result["candidate_external_tool_runs"]:
            raise RuntimeError("candidate unexpectedly ran an external tool")
        result["external_installed"] = case["external_manifest"]
        result["pass_pdf_validation"] = {
            number: validate_pdf(path) for number, path in sorted(captured.items())}
        result["pdf_validation"] = validate_pdf(final_pdf)
        result["pdf_valid"] = result["pdf_validation"]["valid"]
        result["candidate_pages"] = result["pdf_validation"].get("pages")
        errors = []
        for number in range(1, info["passes"] + 1):
            errors.extend(log_errors(candidate / f"engine-pass-{number}.txt"))
        result["tex_error_count"] = len(errors)
        result["tex_errors_first"] = errors[:10]
        # Save every candidate pass byte tree and compare all 11 suffixes.
        aux_root = case_dir / "aux"
        differences = []
        pass_rows = []
        snapshots = info["snapshots"]
        for index, snapshot in enumerate(snapshots):
            number = snapshot["pass"]
            reference = case["snapshots"][index]
            cand_files = snapshot["files"]
            ref_names, cand_names = set(reference["files"]), set(cand_files)
            missing = sorted(ref_names - cand_names)
            extra = sorted(cand_names - ref_names)
            changed = sorted(name for name in ref_names & cand_names
                             if reference["files"][name]["sha256"]
                             != digest_bytes(cand_files[name]))
            for name, data in sorted(cand_files.items()):
                path = aux_root / "candidate" / f"pass-{number}" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            for name, value in sorted(reference["files"].items()):
                path = aux_root / "reference" / f"pass-{number}" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                data = Path(value["path"]).read_bytes()
                if digest_bytes(data) != value["sha256"]:
                    raise RuntimeError("reference aux bytes changed during run")
                path.write_bytes(data)
            cand_presence = presence(cand_files)
            presence_ok = cand_presence == reference["presence"]
            bytes_equal = all(
                (aux_root / "candidate" / f"pass-{number}" / name).read_bytes()
                == (aux_root / "reference" / f"pass-{number}" / name).read_bytes()
                for name in ref_names & cand_names)
            pass_ok = not missing and not extra and not changed and presence_ok and bytes_equal
            pass_rows.append({
                "pass": number, "reference_files": sorted(ref_names),
                "candidate_files": sorted(cand_names), "missing": missing,
                "extra": extra, "changed": changed,
                "reference_presence": reference["presence"],
                "candidate_presence": cand_presence,
                "exact_suffix_presence": presence_ok,
                "hashes_equal": not changed,
                "bytes_equal": bytes_equal,
                "pass_pages": result["pass_pdf_validation"].get(number, {}).get("pages"),
                "passed": pass_ok})
            for name in missing:
                differences.append({"pass": number, "file": name, "kind": "missing"})
            for name in extra:
                differences.append({"pass": number, "file": name, "kind": "extra"})
            for name in changed:
                differences.append({"pass": number, "file": name, "kind": "changed"})
            if not presence_ok:
                differences.append({"pass": number, "file": "*", "kind": "suffix_presence",
                                    "reference": reference["presence"],
                                    "candidate": cand_presence})
            if not bytes_equal:
                differences.append({"pass": number, "file": "*", "kind": "bytes"})
        result["aux_passes"] = pass_rows
        result["aux_passed"] = (len(snapshots) == case["passes"]
                                and all(row["passed"] for row in pass_rows))
        result["aux_difference_count"] = len(differences)
        result["aux_differences"] = differences[:200]
        result["aux_suffixes"] = sorted(AUX_SUFFIXES)
        write_json(case_dir / "aux-index.json", {"passes": pass_rows,
                                                 "suffixes": sorted(AUX_SUFFIXES)})
        phase = "comparison"
        comparison = compare_pdfs(case["ref_pdf"], final_pdf,
                                  case_dir / "compare", dpi=144)
        result["comparison"] = comparison
        result["gate_pdf_passed"] = comparison["gate_passed"]
        result["gate_plus_aux_passed"] = comparison["gate_passed"] and result["aux_passed"]
        result["target_passed"] = comparison["target_passed"]
        result["near_passed"] = comparison["near_passed"]
        result["byte_equal"] = comparison["byte_equal"]
        result["candidate_pages"] = comparison.get("candidate_pages")
        if result["tex_error_count"]:
            result["status"] = "candidate_tex_error"
        else:
            result["status"] = ("passed" if result["gate_pdf_passed"]
                                and result["target_passed"] and result["aux_passed"]
                                else "different")
    except BuildError as exc:
        result.update(status="candidate_timeout" if "Timed out" in str(exc)
                      else "candidate_error", engine_exit=None, pdf_valid=False,
                      error=str(exc)[-6000:],
                      candidate_log=str(exc.log) if exc.log else None)
    except Exception as exc:
        result.update(status=f"{phase.replace(' ', '_')}_error",
                      error=f"{type(exc).__name__}: {exc}"[-6000:])
    finally:
        result["elapsed_seconds"] = round(time.monotonic() - clock, 3)
        result["finished_utc"] = utc()
        try:
            result["post_source_tree_sha256"] = tree_digest(case["source"])
            result["source_unchanged"] = (result["post_source_tree_sha256"]
                                          == case["item"]["filetree_sha256"])
        except Exception as exc:
            result["source_unchanged"] = False
            result["source_error"] = str(exc)[-500:]
        try:
            result["prepared_reference_unchanged"] = (
                tree_digest(case["ref"] / "prepared") == case["item"]["filetree_sha256"])
        except Exception as exc:
            result["prepared_reference_unchanged"] = False
            result["reference_error"] = str(exc)[-500:]
        after = {}
        for snapshot in case["snapshots"]:
            for name, value in snapshot["files"].items():
                after[f"p{snapshot['pass']}/{name}"] = sha256(Path(value["path"]))
        for number, files in case["external"].items():
            for name, value in files.items():
                after[f"ext{number}/{name}"] = sha256(Path(value["path"]))
        result["reference_files_unchanged"] = (after == ref_files_before)
        result["reference_unchanged"] = (result["prepared_reference_unchanged"]
                                         and result["reference_files_unchanged"]
                                         and sha256(case["ref_pdf"]) == case["case"]["pdf_sha256"])
        if result["source_unchanged"] is False:
            result["status"] = "source_changed"
        if result["reference_unchanged"] is False:
            result["status"] = "reference_changed"
        try:
            result["engine_after"] = verify_engine()
            result["engine_unchanged"] = (
                result["engine_after"]["binary_sha256"] == engine_before["binary_sha256"]
                and result["engine_after"]["format_sha256"] == engine_before["format_sha256"])
            if not result["engine_unchanged"]:
                result["status"] = "engine_changed"
        except Exception as exc:
            result["engine_unchanged"] = False
            result["engine_error"] = str(exc)[-500:]
        write_json(case_dir / "case.json", result)
        print(f"{ident}: {result['status']} gate={result.get('gate_pdf_passed')} "
              f"target={result.get('target_passed')} aux={result.get('aux_passed')} "
              f"passes={result.get('engine_passes')} pages={result.get('candidate_pages')} "
              f"err={result.get('tex_error_count')} {result['elapsed_seconds']}s", flush=True)
    return result


def write_tsv(rows: list[list[str]], path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join("\t".join(str(v) for v in row) for row in rows) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=CACHE)
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--ids", nargs="*")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    engine = verify_engine()
    cases = load_cases()
    if args.ids:
        wanted = set(args.ids)
        cases = [case for case in cases if case["id"] in wanted]
        if len(cases) != len(wanted):
            raise SystemExit("unknown case id in --ids")
    summaries = []
    for case in cases:
        record = run_case(case, output, args.timeout)
        summaries.append(record)
    summary = {
        "schema_version": 1, "generated_utc": utc(),
        "engine": engine,
        "selection": [case["id"] for case in cases],
        "counts": {
            "cases": len(summaries),
            "passes_locked": sum(case["passes"] for case in cases),
            "passes_measured": sum(record.get("engine_passes") or 0 for record in summaries),
            "reference_pages_locked": sum(case["pages"] for case in cases),
            "candidate_pages_final": sum(record.get("candidate_pages") or 0 for record in summaries),
            "gate_pdf_pass": sum(1 for record in summaries if record.get("gate_pdf_passed") is True),
            "target_pass": sum(1 for record in summaries if record.get("target_passed") is True),
            "aux_pass": sum(1 for record in summaries if record.get("aux_passed") is True),
            "gate_target_aux_pass": sum(1 for record in summaries if record.get("status") == "passed"),
            "aux_passes_checked": sum(len(record.get("aux_passes") or []) for record in summaries),
            "pdf_valid": sum(1 for record in summaries if record.get("pdf_valid") is True),
            "tex_error_cases": sum(1 for record in summaries if (record.get("tex_error_count") or 0) > 0),
            "statuses": dict(Counter(record["status"] for record in summaries)),
        },
        "cases": summaries,
        "raw_cache": str(output),
    }
    write_json(output / "results.json", summary)
    tsv = [["case", "passes", "final_pages", "gate", "target", "aux", "status",
            "candidate_sha256"]]
    for record in summaries:
        tsv.append([record["id"], record.get("engine_passes"),
                    record.get("candidate_pages"), record.get("gate_pdf_passed"),
                    record.get("target_passed"), record.get("aux_passed"),
                    record.get("status"), record.get("candidate_sha256")])
    write_tsv(tsv, output / "summary.tsv")
    aux_rows = [["case", "pass", "file", "presence", "candidate_bytes",
                 "candidate_sha256", "reference_sha256", "bytes_equal"]]
    for record in summaries:
        for row in record.get("aux_passes") or []:
            for name in sorted(set(row["reference_files"]) | set(row["candidate_files"])):
                cand_path = output / "cases" / record["id"] / "aux" / "candidate" / f"pass-{row['pass']}" / name
                ref_path = output / "cases" / record["id"] / "aux" / "reference" / f"pass-{row['pass']}" / name
                cdata = cand_path.read_bytes() if cand_path.is_file() else None
                rdata = ref_path.read_bytes() if ref_path.is_file() else None
                aux_rows.append([record["id"], row["pass"], name,
                                 Path(name).suffix in {s for s, v in row["candidate_presence"].items() if v},
                                 len(cdata) if cdata is not None else "",
                                 digest_bytes(cdata) if cdata is not None else "",
                                 digest_bytes(rdata) if rdata is not None else "",
                                 cdata == rdata if cdata is not None and rdata is not None else False])
    write_tsv(aux_rows, output / "aux-proof.tsv")
    print(json.dumps(summary["counts"], indent=1), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
