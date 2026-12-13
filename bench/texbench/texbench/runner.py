"""Fail-closed corpus runner: reference schedule, candidate replay, comparison."""

from __future__ import annotations

import importlib.metadata
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess

from .build import (REFERENCE, BuildError, CandidateMissing, AUX_SUFFIXES, build,
                    environment)
from .compare import compare_pdfs, first_byte_difference
from .corpus import ROOT, CorpusError, read_manifest, tree_digest
from .prepare import VARIANTS, prepare
from .report import brief, write_reports


def repo_root() -> Path:
    return ROOT.parent.parent


def resolve_candidate(candidate: str, engine: list[str] | None = None,
                      format_path: Path | None = None) -> tuple[list[str], str]:
    """Return (argv template, label).  Missing executables fail with a clear message."""
    if engine:
        return engine, candidate or "custom"
    root = repo_root()
    if candidate == "old":
        binary = root / "target/release/lrs"
        if not binary.is_file():
            raise CandidateMissing(f"candidate missing: {binary}")
        return [str(binary), "build", "{main}", "-o", "{pdf}"], "old"
    if candidate in {"vm", "vm-pgo"}:
        if candidate == "vm-pgo":
            target_dir = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
            binary = target_dir / "pgo/pdflatex-rs"
        else:
            binary = root / "target/release/pdflatex-rs"
        if not binary.is_file():
            raise CandidateMissing(f"candidate missing: {binary}")
        fmt = Path(
            format_path
            or os.environ.get("LRS_REAL_FORMAT")
            or Path.home() / ".cache/latex-rs-build-tmp/schema34/pdflatex.lfmt"
        )
        if not fmt.is_file():
            raise CandidateMissing(f"candidate missing: format file {fmt}")
        # Match build.REFERENCE: the pinned reference is always invoked with
        # -no-shell-escape.  The candidate must run under the same launch
        # policy so \pdfshellescape and package shell probes see the same
        # profile; the engine does not execute shell commands.
        return [str(binary), "-no-shell-escape", f"-fmt={fmt}",
                "-interaction=nonstopmode", "{main}"], candidate
    raise ValueError(f"Unknown candidate: {candidate}")


def load_cases(suite: str, cache: Path, selected: list[str] | None) -> list[dict]:
    cases = []
    if suite in {"all", "smoke"}:
        data = json.loads((ROOT / "fixtures/manifest.json").read_text())
        cases.extend({**f, "suite": "smoke", "source": ROOT / "fixtures"} for f in data["fixtures"])
    if suite in {"all", "papers"}:
        path = ROOT / "corpus/sources.lock.json"
        lock = json.loads(path.read_text())["papers"] if path.exists() else {}
        for paper in read_manifest(ROOT / "corpus/papers.json"):
            entry = lock.get(paper["id"], {})
            cases.append({**paper, "suite": "papers", "source": cache / "sources" / paper["id"],
                          "main": entry.get("main"), "lock": entry})
    if selected:
        unknown = set(selected) - {c["id"] for c in cases}
        if unknown:
            raise ValueError(f"Unknown cases for {suite}: {sorted(unknown)}")
        cases = [c for c in cases if c["id"] in selected]
    if not cases:
        raise ValueError("No cases selected")
    return cases


def source_locations(comparison: dict, reference: Path, main: str, work: Path) -> None:
    binary = shutil.which("synctex")
    if not binary:
        comparison["source_mapping"] = "unavailable: synctex executable not installed"
        return
    pdf = reference / (Path(main).stem + ".pdf")
    if not pdf.with_suffix(".synctex.gz").exists() and not pdf.with_suffix(".synctex").exists():
        comparison["source_mapping"] = "unavailable: no reference SyncTeX data"
        return
    comparison["source_mapping"] = "SyncTeX gives nearby source locations, not a proven root cause"
    for page in comparison["pages"]:
        boxes = [d["bbox"] for d in page.get("details", []) if d.get("bbox")][:3]
        if not boxes and page.get("raster", {}).get("bbox_points"):
            boxes = [page["raster"]["bbox_points"]]
        locations = []
        for box in boxes:
            x, y = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
            try:
                result = subprocess.run([binary, "edit", "-o", f"{page['page']}:{x}:{y}:{pdf}"],
                                        capture_output=True, text=True, timeout=10, env=environment())
            except (OSError, subprocess.TimeoutExpired):
                continue
            for match in re.finditer(r"Input:(.+)\nLine:(\d+)\nColumn:([^\n]+)", result.stdout):
                path, line = Path(match[1]), int(match[2])
                if not path.is_absolute():
                    path = work / path
                try:
                    relative = path.resolve().relative_to(work.resolve())
                    source = reference / relative
                    text = source.read_text(errors="replace").splitlines()
                    location = {"file": relative.as_posix(), "line": line,
                                "excerpt": text[line - 1][:240] if 0 < line <= len(text) else "",
                                "method": "synctex-nearest"}
                    if location not in locations:
                        locations.append(location)
                except (ValueError, OSError):
                    continue
        page["source_locations"] = locations


def provenance(engine: list[str], reference: list[str], dpi: int, variant: str,
               candidate: str) -> dict:
    def version(binary: str) -> str:
        try:
            return subprocess.run([binary, "--version"], capture_output=True, text=True,
                                  timeout=10).stdout[:2000]
        except (OSError, subprocess.TimeoutExpired) as exc:
            return str(exc)

    def package(name: str) -> str:
        try:
            return importlib.metadata.version(name)
        except importlib.metadata.PackageNotFoundError:
            return "missing"

    return {"python": platform.python_version(), "platform": platform.platform(),
            "pymupdf": package("PyMuPDF"), "pillow": package("Pillow"),
            "pikepdf": package("pikepdf"), "fonttools": package("fonttools"),
            "reference_command": reference, "candidate_command": engine,
            "candidate": candidate, "dpi": dpi, "source_variant": variant,
            "position_tolerance_bp": 0.001,
            "pdf_decimal_digits": 3,
            "pdflatex_version": version(reference[0]), "bibtex_version": version("bibtex"),
            "biber_version": version("biber"), "makeindex_version": version("makeindex"),
            "epstopdf_version": version("epstopdf"), "ghostscript_version": version("gs"),
            "environment": {k: environment()[k] for k in ["SOURCE_DATE_EPOCH", "FORCE_SOURCE_DATE", "TZ", "LC_ALL"]}}


def compare_auxiliary(reference: dict, candidate: dict, passes: int, output: Path) -> dict:
    """Byte-compare .aux/.toc/.out/.lof/.lot/.bbl and friends after every pass."""
    differences = []
    directory = output / "aux-diff"
    for number in range(1, passes + 1):
        reference_files = reference["snapshots"][number - 1]["files"] if number <= len(reference["snapshots"]) else {}
        candidate_files = candidate["snapshots"][number - 1]["files"] if number <= len(candidate["snapshots"]) else {}
        for name in sorted(set(reference_files) | set(candidate_files)):
            a, b = reference_files.get(name), candidate_files.get(name)
            if a == b:
                continue
            difference = {"pass": number, "file": name,
                          "reference_sha256": None if a is None else hashlib.sha256(a).hexdigest(),
                          "candidate_sha256": None if b is None else hashlib.sha256(b).hexdigest(),
                          "reference_bytes": None if a is None else len(a),
                          "candidate_bytes": None if b is None else len(b),
                          "first_different_byte": None if a is None or b is None else first_byte_difference(a, b)}
            differences.append(difference)
            evidence = directory / f"pass-{number:02d}" / name
            evidence.parent.mkdir(parents=True, exist_ok=True)
            if a is not None:
                (evidence.parent / (evidence.name + ".reference")).write_bytes(a)
            if b is not None:
                (evidence.parent / (evidence.name + ".candidate")).write_bytes(b)
    return {"passed": bool(passes and not differences), "passes": passes,
            "difference_count": len(differences),
            "differences": differences[:100],
            "suffixes": sorted(AUX_SUFFIXES)}


def _report_case(result: dict) -> dict:
    """Strip in-memory byte snapshots before writing JSON."""
    for name in ("reference", "candidate"):
        info = result.get(name)
        if not isinstance(info, dict):
            continue
        info.pop("snapshots", None)
        info.pop("external_outputs", None)
    return result


def run(cases: list[dict], engine: list[str] | None, output: Path, *, dpi: int = 144,
        timeout: float = 120, max_passes: int = 4, reference: list[str] | None = None,
        variant: str = "unmodified", candidate: str = "old",
        format_path: Path | None = None) -> dict:
    if variant not in VARIANTS:
        raise ValueError(f"Unknown source variant: {variant}")
    if max_passes < 2 or max_passes > 4:
        raise ValueError("max-passes must be between 2 and 4")
    reference = reference or REFERENCE
    output = output.resolve()
    if not cases:
        raise ValueError("No cases selected")
    for case in cases:
        if output.is_relative_to(case["source"].resolve()):
            raise ValueError(f"Output cannot be inside a source tree: {case['source']}")
    if output.exists():
        raise ValueError(f"Output already exists: {output}; choose a fresh --output to preserve evidence")
    try:
        engine, label = resolve_candidate(candidate, engine, format_path)
    except CandidateMissing as exc:
        # Clean, per-case failure rather than a traceback or a partial run.
        output.mkdir(parents=True)
        marker = output / "INCOMPLETE"
        marker.write_text("This run has not finished. Do not treat it as passing.\n")
        report = {"schema_version": 2, "contract": "latex-gate-v1", "complete": False,
                  "variant": variant, "candidate": candidate,
                  "selection": {"case_ids": [c["id"] for c in cases]},
                  "provenance": {"candidate": candidate, "candidate_command": None,
                                 "reference_command": reference, "source_variant": variant},
                  "cases": [{"id": c["id"], "suite": c["suite"], "status": "candidate_error",
                             "variant": variant, "features": c.get("features", []),
                             "error": str(exc)} for c in cases]}
        write_reports(report, output)
        report["complete"] = True
        write_reports(report, output)
        marker.unlink()
        return report
    output.mkdir(parents=True)
    # Marker prevents accidental reuse and makes partial/interrupted runs explicit.
    marker = output / "INCOMPLETE"
    marker.write_text("This run has not finished. Do not treat it as passing.\n")
    report = {"schema_version": 2, "contract": "latex-gate-v1", "complete": False,
              "variant": variant, "candidate": candidate,
              "selection": {"case_ids": [c["id"] for c in cases]},
              "provenance": provenance(engine, reference, dpi, variant, candidate),
              "cases": [{"id": c["id"], "suite": c["suite"], "status": "not_run",
                         "variant": variant, "features": c.get("features", [])}
                        for c in cases]}
    write_reports(report, output)
    for case, result in zip(cases, report["cases"]):
        base = output / case["id"]
        work = base / "work"
        phase = "source"
        try:
            source = case["source"].resolve()
            if not source.is_dir() or not case.get("main"):
                raise CorpusError("Source missing; run texbench fetch before the paper suite")
            sha = tree_digest(source)
            if case["suite"] == "papers":
                if case["lock"].get("arxiv") != case["arxiv"] or case["lock"].get("tree_sha256") != sha:
                    raise CorpusError("Source tree differs from committed lock; fetch pristine sources")
                result["source_lock"] = case["lock"]
            result["source_tree_sha256"] = sha
            base.mkdir(parents=True)
            phase = "preparation"
            result["preparation"] = prepare(case, base / "prepared", timeout=timeout, variant=variant)
            result["variant"] = result["preparation"]["variant"]
            source = base / "prepared"

            # 1. Reference: determine the pass count and external-tool outputs.
            phase = "reference"
            if work.exists():
                shutil.rmtree(work)
            shutil.copytree(source, work)
            reference_info = build(reference, case["main"], work, timeout=timeout,
                                   max_passes=max_passes, run_tools=True)
            shutil.copytree(work, base / "reference")
            result["reference"] = reference_info
            result["passes"] = reference_info["passes"]

            # 2. Candidate: exactly the reference's passes, with identical
            #    external tool outputs installed after every pass.
            phase = "candidate"
            if work.exists():
                shutil.rmtree(work)
            shutil.copytree(source, work)
            candidate_info = build(engine, case["main"], work, timeout=timeout,
                                   passes=reference_info["passes"],
                                   external=reference_info["external_outputs"],
                                   run_tools=False)
            shutil.copytree(work, base / "candidate")
            result["candidate"] = candidate_info

            phase = "auxiliary comparison"
            result["auxiliary"] = compare_auxiliary(reference_info, candidate_info,
                                                    reference_info["passes"], base)

            phase = "comparison"
            result["comparison"] = compare_pdfs(base / "reference" / reference_info["pdf"],
                                                base / "candidate" / candidate_info["pdf"],
                                                base / "diff", dpi=dpi)
            source_locations(result["comparison"], base / "reference", case["main"], work)
            result["gate_passed"] = result["comparison"]["gate_passed"] and result["auxiliary"]["passed"]
            result["target_passed"] = result["comparison"]["target_passed"]
            result["near_passed"] = result["comparison"]["near_passed"]
            result["byte_equal"] = result["comparison"]["byte_equal"]
            result["status"] = "passed" if result["gate_passed"] else "different"
        except Exception as exc:
            # Per-case tool/corpus/parse failures remain in the denominator and
            # do not prevent later cases from producing useful evidence.
            result.update(status=f"{phase.replace(' ', '_')}_error",
                          error=f"{type(exc).__name__}: {exc}")
            if work.exists() and not (base / phase.replace(" ", "_")).exists():
                shutil.copytree(work, base / phase.replace(" ", "_"), dirs_exist_ok=True)
        finally:
            if work.exists():
                shutil.rmtree(work)
        print(f"{result['id']}: {result['status']}", flush=True)
        if result["status"] != "passed":
            print(brief(result)[:2500], flush=True)
        _report_case(result)
        write_reports(report, output)
    report["complete"] = True
    write_reports(report, output)
    marker.unlink()
    return report
