#!/usr/bin/env python3
"""One consolidated current-engine readiness checkpoint over 108 real documents.

The inventory is built from the committed intake locks before any engine
outcome is observed and is hashed in ``--preflight`` mode.  ``--run`` refuses
to continue unless the recomputed inventory is identical.

Reference evidence policy:

* stage 3-7 reference-work retains per-pass auxiliary files and the intake
  result JSON retains their hashes/suffix presence; those bytes are reused
  read-only.
* original-eight, stage-1, stage-2 and class-breadth intakes retain only final
  auxiliary bytes (stage-2/class retain per-pass hashes).  Their missing
  per-pass reference bytes/presence are rehydrated narrowly into a NEW cache
  with the same pinned oracle, source, flags and locked pass schedule; the old
  final PDF/hash and every available locked auxiliary hash are verified.  The
  original caches are never modified.

Candidate runs use the retained reviewed union binary and genuine schema-33
format, a fresh source-only workdir, the exact locked pass count, locked
external bytes installed only after their producing pass and before that
pass's snapshot, and the unchanged public comparer.  No build, suite rerun,
source edit, harness edit, package install or new reference campaign occurs.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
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

TRIAL = ROOT / "docs/trial"
ORIGINAL_RAW = Path("/home/philip/Developer/latex-rs-artifacts/corpus-checkpoint-2026-11-13/raw/all")
STAGES = {
    "stage1": TRIAL / "corpus-expansion-stage1-2026-11-13",
    "stage2": TRIAL / "corpus-expansion-stage2-2026-11-13",
    "class": TRIAL / "corpus-class-breadth-intake-2026-11-13",
    "stage3": TRIAL / "corpus-expansion-stage3-arxiv-2026-11-13",
    "stage4": TRIAL / "corpus-expansion-stage4-arxiv-2026-11-13",
    "stage5": TRIAL / "corpus-expansion-stage5-arxiv-2026-11-13",
    "stage6": TRIAL / "corpus-expansion-stage6-arxiv-2026-11-13",
    "stage7": TRIAL / "corpus-expansion-stage7-arxiv-2026-11-13",
}
REF_CACHES = {
    "stage1": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage1-2026-11-13"),
    "stage2": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13"),
    "class": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13"),
    "stage3": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13"),
    "stage4": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13"),
    "stage5": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13"),
    "stage6": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13"),
    "stage7": Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13"),
}
OUTPUT_DEFAULT = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13")

BINARY = Path("/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt")
BINARY_SHA256 = "fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c"
BINARY_BYTES = 64312352
FORMAT_SHA256 = "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
FORMAT_BYTES = 11326570
FORMAT_SCHEMA = 33
TESTED_SOURCE = "f1bad165414a2a4854a28535ef4960cef9ea6ffb"
TESTED_TREE = "40c362dcedc909ba855301cf47204d2af090aecc"
ENGINE_MERGE = "31058ec"
HARNESS_SOURCE = "b88bcaf3071916135ff849d2189cc0bc80fa8807"
HARNESS_PATHS = ["bench/texbench/texbench", "bench/texbench/tests"]
HARNESS_FILES = ["bench/texbench/texbench/compare.py", "bench/texbench/texbench/build.py",
                 "bench/texbench/texbench/prepare.py", "bench/texbench/texbench/corpus.py"]
ENGINE = [str(BINARY), f"-fmt={FORMAT}", "-no-shell-escape",
          "-interaction=nonstopmode", "{main}"]
REFERENCE = ["pdflatex", "-no-shell-escape", "-interaction=nonstopmode",
             "-halt-on-error", "-file-line-error", "-recorder", "-synctex=1", "{main}"]
AUX_SUFFIXES = sorted({".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx",
                       ".ind", ".bcf", ".nav", ".snm"})
ORIGINAL_EIGHT = ["attention", "resnet", "adam", "gan", "bert", "higgs", "shor", "ricci"]
KNOWN = {"arxiv-2611.14505": "known RED: table.8 destination/link difference (unchanged)",
         "arxiv-2301.08149": "known public-comparer form-budget NOVERDICT (unchanged)"}
_CAPTURED: list[dict] = []
_EXECUTIONS: list[dict] = []
_ORIG_AUX_FILES = texbuild._aux_files
_ORIG_EXECUTE = texbuild.execute


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def dsha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=1, sort_keys=False) + "\n")
    temporary.replace(path)


def stable(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def remember_aux(work: Path) -> dict[str, bytes]:
    files = _ORIG_AUX_FILES(work)
    _CAPTURED.append({name: bytes(data) for name, data in files.items()})
    return files


def timed_execute(argv: list[str], cwd: Path, log: Path, timeout: float) -> None:
    record = {"argv": list(argv), "cwd": str(cwd), "log": str(log), "started_utc": utc()}
    clock = time.monotonic()
    try:
        _ORIG_EXECUTE(argv, cwd, log, timeout)
        record["error"] = None
    except BaseException as exc:
        record["error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        raise
    finally:
        record["duration_seconds"] = round(time.monotonic() - clock, 6)
        record["finished_utc"] = utc()
        _EXECUTIONS.append(record)


def presence(files: dict) -> dict[str, bool]:
    suffixes = {Path(name).suffix for name in files}
    return {suffix: suffix in suffixes for suffix in AUX_SUFFIXES}


def first_bang(text: str) -> str | None:
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("!"):
            return stripped[:400]
    return None


def verify_engine() -> dict:
    for path, expected, size in ((BINARY, BINARY_SHA256, BINARY_BYTES),
                                 (FORMAT, FORMAT_SHA256, FORMAT_BYTES)):
        if not path.is_file():
            raise SystemExit(f"retained engine/format unavailable: {path}")
        actual = sha256(path)
        if actual != expected or path.stat().st_size != size:
            raise SystemExit(f"retained artifact changed: {path} {actual}")
    header = FORMAT.read_bytes()[:12]
    if header[:8] != b"LRSFMT01":
        raise SystemExit(f"format magic mismatch: {header[:8]!r}")
    schema = int.from_bytes(header[8:12], "little")
    if schema != FORMAT_SCHEMA:
        raise SystemExit(f"format schema mismatch: {schema}")
    return {"binary": str(BINARY), "binary_sha256": BINARY_SHA256,
            "binary_bytes": BINARY_BYTES, "format": str(FORMAT),
            "format_sha256": FORMAT_SHA256, "format_bytes": FORMAT_BYTES,
            "format_magic": "LRSFMT01", "format_schema": schema,
            "engine_argv": ENGINE, "timeout_seconds": 120,
            "environment": {"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                            "TZ": "UTC", "LC_ALL": "C", "TMPDIR": "/var/tmp"}}


def git_diff(source: str, paths: list[str]) -> list[str]:
    result = subprocess.run(["git", "-C", str(ROOT), "diff", "--name-only", f"{source}..HEAD",
                             "--", *paths], capture_output=True, text=True, check=False)
    if result.returncode:
        raise SystemExit(f"git diff failed for {source}: {result.stderr[-1000:]}")
    return [line for line in result.stdout.splitlines() if line.strip()]


def source_runtime_proof() -> dict:
    head = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True).stdout.strip()
    engine_paths = ["crates/lrs-vm/src", "crates/lrs-kpse/src", "vendor",
                    "Cargo.toml", "Cargo.lock"]
    engine_diff = git_diff(TESTED_SOURCE, engine_paths)
    harness_diff = git_diff(HARNESS_SOURCE, HARNESS_PATHS)
    scripts_diff = git_diff(TESTED_SOURCE, ["scripts"])
    if engine_diff or harness_diff or scripts_diff:
        raise SystemExit(f"source/harness differs from reviewed baseline: "
                         f"engine={engine_diff} harness={harness_diff} scripts={scripts_diff}")
    return {"trial_head": head, "tested_source": TESTED_SOURCE,
            "tested_tree": TESTED_TREE, "engine_merge": ENGINE_MERGE,
            "harness_source": HARNESS_SOURCE, "harness_paths": HARNESS_PATHS,
            "harness_file_sha256": {name: sha256(ROOT / name) for name in HARNESS_FILES},
            "engine_diff_paths": [], "harness_diff_paths": [], "scripts_diff_paths": [],
            "proof": ("git diff f1bad16..HEAD over engine paths and scripts, and git diff "
                      "harness_source..HEAD over bench/texbench/texbench+tests, are empty")}


# ---------------------------------------------------------------- inventory

def case_skeleton(ident: str, group: str) -> dict:
    return {"id": ident, "group": group, "rehydrate": False,
            "reference_aux": None, "reference_final_aux": {},
            "reference_external": {}, "reference_external_commands": [],
            "source_owned_bbl": []}


def load_original_eight() -> list[dict]:
    report = json.loads((ORIGINAL_RAW / "report.json").read_text())
    by_id = {case["id"]: case for case in report["cases"]}
    lock = json.loads((ROOT / "bench/texbench/corpus/sources.lock.json").read_text())["papers"]
    cases = []
    for ident in ORIGINAL_EIGHT:
        record = by_id[ident]
        paper = lock[ident]
        source = ROOT / "bench/texbench/.cache/sources" / ident
        reference_pdf = ORIGINAL_RAW / ident / "reference" / record["reference"]["pdf"]
        final_aux = {}
        for name, digest in record["reference"]["auxiliary_sha256"].items():
            path = ORIGINAL_RAW / ident / "reference" / name
            if path.is_file():
                data = path.read_bytes()
                if dsha(data) != digest:
                    raise SystemExit(f"{ident}: retained reference aux changed: {name}")
            elif digest == dsha(b""):
                data = b""
            else:
                raise SystemExit(f"{ident}: retained reference aux missing: {name}")
            final_aux[name] = {"bytes": len(data), "sha256": digest, "path": str(path)}
        case = case_skeleton(ident, "original-eight")
        case.update({
            "source": str(source), "main": paper["main"],
            "source_tree_sha256": record["source_tree_sha256"],
            "prepared_tree_sha256": record["preparation"]["prepared_tree_sha256"],
            "variant": record["variant"],
            "archive": str(ROOT / "bench/texbench/.cache/downloads" / f"{ident}.source"),
            "passes": record["passes"], "pages": record["comparison"]["reference_pages"],
            "reference_pdf": str(reference_pdf),
            "reference_pdf_sha256": sha256(reference_pdf),
            "reference_pdf_bytes": reference_pdf.stat().st_size,
            "reference_final_aux": final_aux, "rehydrate": True,
            "arxiv": paper["arxiv"],
            "reference_recipe": "rehydrate per-pass aux from pinned pdfLaTeX; verify retained final PDF/aux",
        })
        cases.append(case)
    return cases


_PDF_SHA_CACHE: dict[Path, str] = {}


def find_pdf_by_sha(root: Path, digest: str) -> Path:
    matches = []
    for path in sorted(root.rglob("*.pdf")):
        if not path.is_file():
            continue
        cached = _PDF_SHA_CACHE.get(path)
        actual = cached or sha256(path)
        _PDF_SHA_CACHE[path] = actual
        if actual == digest:
            matches.append(path)
    if len(matches) != 1:
        raise SystemExit(f"expected exactly one PDF with SHA {digest} under {root}, got {matches}")
    return matches[0]


def final_aux_from_work(work: Path) -> dict:
    return {p.name: {"bytes": p.stat().st_size, "sha256": sha256(p), "path": str(p)}
            for p in sorted(work.iterdir())
            if p.is_file() and p.suffix in AUX_SUFFIXES}


def load_stage1() -> list[dict]:
    pilot = json.loads((STAGES["stage1"] / "pilot.json").read_text())
    lock = json.loads((STAGES["stage1"] / "sources.lock.json").read_text())
    lock_by_id = {item["id"]: item for item in lock["items"]}
    # pilot identities are either the bare arXiv revision or a CTAN slug.
    arxiv_to_item = {item.get("revision", "").split("v")[0]: item for item in lock["items"]
                     if item.get("kind") == "arxiv"}
    ctan_to_item = {item["id"]: item for item in lock["items"] if item.get("kind") == "ctan"}
    cases = []
    for record in pilot["cases"]:
        ident = record["id"]
        item = lock_by_id.get(ident) or arxiv_to_item.get(ident) or ctan_to_item.get(f"ctan-{ident}")
        if item is None:
            # Pilot ids may be a friendly name (e.g. dropout for 1207.0580);
            # the pinned source-tree hash is the authoritative join key.
            item = next((value for value in lock["items"]
                         if value.get("filetree_sha256") == record["source_tree_sha256"]), None)
        source = Path(record["source_path"])
        reference_pdf = find_pdf_by_sha(REF_CACHES["stage1"] / "reference-work",
                                        record["reference_sha256"])
        case = case_skeleton(ident, "stage1")
        case.update({
            "source": str(source), "main": record["main_tex"],
            "source_tree_sha256": record["source_tree_sha256"],
            "prepared_tree_sha256": record["prepared_tree_sha256"],
            "variant": record["variant"], "passes": record["passes"],
            "pages": record["reference_pages"],
            "reference_pdf": str(reference_pdf),
            "reference_pdf_sha256": record["reference_sha256"],
            "reference_pdf_bytes": reference_pdf.stat().st_size,
            "reference_final_aux": final_aux_from_work(reference_pdf.parent),
            "rehydrate": True,
            "arxiv": (item.get("revision") if item and item.get("kind") == "arxiv"
                      else None),
            "archive": item.get("archive_path") if item else None,
            "reference_recipe": "rehydrate per-pass aux from pinned pdfLaTeX; verify retained final PDF",
        })
        cases.append(case)
    return cases


def locate_ref_file(work: Path, name: str, digest: str | None) -> Path | None:
    candidate = work / name
    if candidate.is_file() and (digest is None or sha256(candidate) == digest):
        return candidate
    for path in sorted(work.rglob(Path(name).name)):
        if path.is_file() and (digest is None or sha256(path) == digest):
            return path
    return None


def normalize_external(group: str, raw, work: Path) -> dict[int, dict[str, dict]]:
    result: dict[int, dict[str, dict]] = {}
    if isinstance(raw, dict):
        for number, files in raw.items():
            for name, value in files.items():
                path = Path(value["path"])
                data = path.read_bytes()
                if dsha(data) != value["sha256"] or len(data) != value["bytes"]:
                    raise SystemExit(f"external output changed: {path}")
                result.setdefault(int(number), {})[name] = {
                    "bytes": len(data), "sha256": value["sha256"], "path": str(path)}
    elif isinstance(raw, list):
        for entry in raw:
            number = int(entry["pass"])
            files = entry.get("files", {})
            if isinstance(files, dict):
                iterable = [{"path": name, "sha256": digest, "bytes": None}
                            for name, digest in files.items()]
            else:
                iterable = files
            for value in iterable:
                name = value.get("path") or value.get("name")
                digest = value.get("sha256")
                path = locate_ref_file(work, name, digest)
                if path is None:
                    raise SystemExit(f"external output byte source missing: {work} {name} {digest}")
                data = path.read_bytes()
                if dsha(data) != digest:
                    raise SystemExit(f"external output hash mismatch: {path}")
                result.setdefault(number, {})[name] = {
                    "bytes": len(data), "sha256": digest, "path": str(path)}
    return result


def aux_from_snapshots(snapshots, work: Path) -> list[dict]:
    passes = []
    for entry in snapshots:
        number = int(entry["pass"])
        hashes = entry.get("sha256") or {
            record["path"]: record["sha256"] for record in entry.get("files", [])}
        files, missing = {}, []
        for name, digest in hashes.items():
            path = locate_ref_file(work, name, digest)
            if path is None:
                missing.append(name)
                continue
            data = path.read_bytes()
            files[name] = {"bytes": len(data), "sha256": digest, "path": str(path)}
        passes.append({"pass": number, "files": files,
                       "hashes": dict(hashes), "missing_bytes": missing,
                       "presence": {suffix: any(Path(name).suffix == suffix for name in hashes)
                                    for suffix in AUX_SUFFIXES}})
    return passes


def load_stage_readiness(group: str) -> list[dict]:
    base = STAGES[group]
    lock = json.loads((base / "source-lock.json").read_text())
    results = json.loads((base / "reference-results.json").read_text())
    by_id = {case["id"]: case for case in results["cases"]}
    cases = []
    for item in lock["items"]:
        if item.get("status") != "reference_ready":
            continue
        ident = item["id"]
        record = by_id[ident]
        source = Path(item.get("source_path") or item.get("source_tree_path"))
        work = REF_CACHES[group] / "reference-work" / ident / "work"
        reference_pdf = Path(record["pdf"])
        if not reference_pdf.is_file():
            raise SystemExit(f"{ident}: reference PDF missing: {reference_pdf}")
        digest = record.get("pdf_sha256")
        if digest and sha256(reference_pdf) != digest:
            raise SystemExit(f"{ident}: reference PDF changed")
        prepared = item.get("preparation") or record.get("preparation") or {}
        prepared_sha = prepared.get("prepared_tree_sha256")
        if not prepared_sha:
            raise SystemExit(f"{ident}: no prepared-tree hash")
        final_aux_raw = record.get("auxiliary_final")
        if final_aux_raw:
            final_aux = {name: dict(value) for name, value in final_aux_raw.items()}
            for name, value in final_aux.items():
                path = Path(value["path"])
                if not path.is_file() or sha256(path) != value["sha256"]:
                    raise SystemExit(f"{ident}: final aux changed: {name}")
        else:
            snapshots = record.get("aux_snapshots") or []
            last = snapshots[-1] if snapshots else {}
            final_aux = {}
            hashes = last.get("sha256") or {
                value["path"]: value["sha256"] for value in last.get("files", [])}
            for name, value_digest in hashes.items():
                path = locate_ref_file(work, name, value_digest)
                if path is None:
                    raise SystemExit(f"{ident}: final aux missing: {name}")
                final_aux[name] = {"bytes": path.stat().st_size,
                                   "sha256": value_digest, "path": str(path)}
        if record.get("passes_detail"):
            reference_aux = []
            for entry in record["passes_detail"]:
                files = {name: dict(value) for name, value in entry["auxiliary"].items()}
                for name, value in files.items():
                    path = Path(value["path"])
                    if not path.is_file() or sha256(path) != value["sha256"]:
                        raise SystemExit(f"{ident}: pass aux changed: {name}")
                supplied = entry.get("auxiliary_suffix_presence")
                ref_presence = ({suffix: bool(value) for suffix, value in supplied.items()}
                                if supplied else presence(files))
                reference_aux.append({"pass": entry["pass"], "files": files,
                                      "presence": ref_presence,
                                      "hashes": {name: value["sha256"]
                                                 for name, value in files.items()},
                                      "missing_bytes": []})
        else:
            reference_aux = aux_from_snapshots(
                record.get("aux_snapshots") or [], work)
        external = normalize_external(group, record.get("external_outputs") or {}, work)
        external_commands = record.get("external_commands") or []
        case = case_skeleton(ident, group)
        case.update({
            "source": str(source), "main": item["main_tex"],
            "source_tree_sha256": item.get("filetree_sha256"),
            "prepared_tree_sha256": prepared_sha,
            "variant": prepared.get("variant", "unmodified"),
            "archive": item.get("archive_path"),
            "archive_sha256": item.get("archive_sha256"),
            "archive_bytes": item.get("archive_bytes"),
            "passes": record["passes"], "pages": record["pages"],
            "reference_pdf": str(reference_pdf),
            "reference_pdf_sha256": digest or sha256(reference_pdf),
            "reference_pdf_bytes": reference_pdf.stat().st_size,
            "reference_aux": reference_aux, "reference_final_aux": final_aux,
            "reference_external": external,
            "reference_external_commands": external_commands,
            "source_owned_bbl": item.get("source_owned_bbl") or [],
            "arxiv": item.get("arxiv"),
            "rehydrate": group in {"stage2", "class"},
            "reference_recipe": ("rehydrate per-pass aux from pinned pdfLaTeX; verify locked "
                                 "per-pass hashes, final PDF and external bytes"
                                 if group in {"stage2", "class"}
                                 else "reuse retained per-pass reference bytes"),
        })
        cases.append(case)
    return cases


def build_inventory() -> tuple[list[dict], dict]:
    original = load_original_eight()
    stage1 = load_stage1()
    groups = {"original-eight": original, "stage1": stage1}
    for group in ("stage2", "class", "stage3", "stage4", "stage5", "stage6", "stage7"):
        groups[group] = load_stage_readiness(group)
    cases = []
    for group in ("original-eight", "stage1", "stage2", "class",
                  "stage3", "stage4", "stage5", "stage6", "stage7"):
        cases.extend(groups[group])
    if len(cases) != 108:
        raise SystemExit(f"inventory is {len(cases)} cases, expected exactly 108")
    ids = [case["id"] for case in cases]
    if len(set(ids)) != 108:
        duplicates = [ident for ident, count in Counter(ids).items() if count > 1]
        raise SystemExit(f"duplicate case ids: {duplicates}")
    normalized = {}
    for case in cases:
        arxiv = case.get("arxiv")
        if arxiv:
            key = re.sub(r"v\d+$", "", arxiv)
            normalized.setdefault(key, []).append(case["id"])
    overlaps = {key: value for key, value in normalized.items() if len(value) > 1}
    if overlaps:
        raise SystemExit(f"duplicate normalized arXiv ids: {overlaps}")
    counts = Counter(case["group"] for case in cases)
    payload = {
        "schema_version": 1,
        "constructed_utc": utc(),
        "declared_total": len(cases),
        "group_counts": {group: counts[group] for group in
                         ("original-eight", "stage1", "stage2", "class",
                          "stage3", "stage4", "stage5", "stage6", "stage7")},
        "expected_group_counts": {"original-eight": 8, "stage1": 13, "stage2": 12,
                                  "class": 5, "stage3": 11, "stage4": 16,
                                  "stage5": 11, "stage6": 13, "stage7": 19},
        "unique_ids": len(set(ids)),
        "normalized_arxiv_ids": {key: value[0] for key, value in sorted(normalized.items())},
        "variant_counts": dict(Counter(case["variant"] for case in cases)),
        "rehydrate_cases": [case["id"] for case in cases if case["rehydrate"]],
        "retained_evidence_cases": [case["id"] for case in cases if not case["rehydrate"]],
        "known_boundaries": KNOWN,
        "five_generated_smokes_excluded": True,
        "cases": [{key: case.get(key) for key in
                   ("id", "group", "main", "variant", "passes", "pages",
                    "source_tree_sha256", "prepared_tree_sha256",
                    "reference_pdf_sha256", "source_owned_bbl", "rehydrate")}
                  for case in cases],
    }
    if counts != Counter(payload["expected_group_counts"]):
        raise SystemExit(f"unexpected group counts: {dict(counts)}")
    return cases, payload


# ------------------------------------------------------------ reference

def prepare_tree(case: dict, destination: Path, timeout: float) -> dict:
    """Stage the exact pinned prepared variant, without re-running prep tools.

    All stage cases are pristine (prepared tree == source tree).  GAN/Higgs use
    the retained checkpoint prepared tree, which is the exact tree both engines
    compiled in the locked reference run (compile fix + staged EPS PDFs).  This
    avoids regenerating non-deterministic EPS conversion output.
    """
    if case["id"] in {"gan", "higgs"}:
        retained = ORIGINAL_RAW / case["id"] / "prepared"
        shutil.copytree(retained, destination)
        info = {"variant": "unmodified+compile-fix", "compile_fixes": [],
                "replacements": [], "converted_eps": [],
                "latin_modern_injected": False,
                "prepared_tree_sha256": tree_digest(destination),
                "preparation_source": str(retained),
                "note": "retained checkpoint prepared tree (recorded compile fix/eps staging)"}
        if case["variant"] != "unmodified+compile-fix":
            raise RuntimeError("GAN/Higgs compile-fix label mismatch")
    else:
        shutil.copytree(Path(case["source"]), destination)
        info = {"variant": "unmodified", "compile_fixes": [],
                "replacements": [], "converted_eps": [],
                "latin_modern_injected": False,
                "prepared_tree_sha256": tree_digest(destination),
                "preparation_source": case["source"]}
    if info["prepared_tree_sha256"] != case["prepared_tree_sha256"]:
        raise RuntimeError(f"prepared tree mismatch: {info['prepared_tree_sha256']} != "
                           f"{case['prepared_tree_sha256']}")
    return info


def save_reference_snapshots(case: dict, snapshots: list[dict], root: Path) -> list[dict]:
    result = []
    for snapshot in snapshots:
        files = {}
        pass_dir = root / f"pass-{snapshot['pass']}"
        for name, data in sorted(snapshot["files"].items()):
            path = pass_dir / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            files[name] = {"bytes": len(data), "sha256": dsha(data), "path": str(path)}
        result.append({"pass": snapshot["pass"], "files": files,
                       "presence": presence(snapshot["files"]),
                       "hashes": {name: value["sha256"] for name, value in files.items()},
                       "missing_bytes": []})
    return result


def rehydrate_reference(case: dict, output: Path, timeout: float) -> dict:
    root = output / "reference-rehydrated" / case["id"]
    if root.exists():
        shutil.rmtree(root)
    work = root / "work"
    root.mkdir(parents=True)
    prepared = root / "prepared"
    preparation = prepare_tree(case, prepared, timeout)
    shutil.copytree(prepared, work)
    _CAPTURED.clear()
    _EXECUTIONS.clear()
    texbuild._aux_files = remember_aux
    try:
        info = build(REFERENCE, case["main"], work, timeout=timeout,
                     passes=case["passes"], run_tools=True)
    finally:
        texbuild._aux_files = _ORIG_AUX_FILES
    snapshots = [{"pass": index + 1, "files": files}
                 for index, files in enumerate(_CAPTURED)]
    if len(snapshots) != case["passes"]:
        raise RuntimeError(f"rehydrated {len(snapshots)} snapshots, expected {case['passes']}")
    reference_aux = save_reference_snapshots(case, snapshots, root / "aux")
    pdf = work / info["pdf"]
    pdf_sha = sha256(pdf)
    old_pdf = Path(case["reference_pdf"])
    old_sha = sha256(old_pdf)
    if old_sha != case["reference_pdf_sha256"]:
        raise RuntimeError("retained reference PDF changed before rehydration")
    checks = {"pdf_match": pdf_sha == old_sha,
              "pdf_bytes_match": pdf.stat().st_size == old_pdf.stat().st_size,
              "final_aux": {}, "per_pass": {}, "external": {}}
    if not checks["pdf_match"] or not checks["pdf_bytes_match"]:
        raise RuntimeError(f"rehydrated reference PDF differs: {pdf_sha} != {old_sha}")
    for name, record in case["reference_final_aux"].items():
        old = Path(record["path"])
        if not old.is_file():
            checks["final_aux"][name] = "missing-old"
            continue
        data = old.read_bytes()
        checks["final_aux"][name] = {
            "old_sha256": dsha(data),
            "rehydrated_sha256": reference_aux[-1]["hashes"].get(name),
            "exact": dsha(data) == reference_aux[-1]["hashes"].get(name),
        }
    if case["reference_aux"]:
        for old, new in zip(case["reference_aux"], reference_aux):
            checks["per_pass"][str(old["pass"])] = {
                "hashes_exact": old["hashes"] == new["hashes"],
                "presence_exact": old["presence"] == new["presence"],
            }
    for number, files in case["reference_external"].items():
        new_files = info["external_outputs"].get(number, {})
        checks["external"][str(number)] = {
            name: {"old_sha256": record["sha256"],
                   "rehydrated_sha256": dsha(new_files.get(name, b"")),
                   "exact": dsha(new_files.get(name, b"")) == record["sha256"]}
            for name, record in files.items()}
    final_aux_failed = [name for name, value in checks["final_aux"].items()
                        if isinstance(value, dict) and not value["exact"]]
    pass_failed = [number for number, value in checks["per_pass"].items()
                   if not value["hashes_exact"] or not value["presence_exact"]]
    external_failed = [number for number, files in checks["external"].items()
                       if any(not value["exact"] for value in files.values())]
    ok = (not final_aux_failed and not pass_failed and not external_failed
          and all(checks["final_aux"].values()))
    external = {}
    for number, files in info["external_outputs"].items():
        external[number] = {name: {"bytes": len(data), "sha256": dsha(data),
                                    "path": str(work / name)}
                            for name, data in files.items()}
    record = {
        "id": case["id"], "ok": ok, "preparation": preparation,
        "reference_aux": reference_aux, "reference_final_aux": reference_aux[-1]["files"],
        "reference_external": external,
        "external_commands": info.get("external_commands", []),
        "checks": checks,
        "reference_pdf_sha256": pdf_sha,
        "reference_pdf_bytes": pdf.stat().st_size,
        "rehydrated_pdf": str(pdf),
        "rehydrated_utc": utc(),
        "engine": REFERENCE,
        "environment": {"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                        "TZ": "UTC", "LC_ALL": "C", "TMPDIR": "/var/tmp"},
    }
    write_json(root / "rehydration.json", record)
    return record


def verify_retained_reference(case: dict) -> dict:
    expected_source = case["source_tree_sha256"] or case["prepared_tree_sha256"]
    if tree_digest(Path(case["source"])) != expected_source:
        raise SystemExit(f"{case['id']}: pinned source changed")
    if case.get("archive") and Path(case["archive"]).is_file():
        if case.get("archive_sha256") and sha256(Path(case["archive"])) != case["archive_sha256"]:
            raise SystemExit(f"{case['id']}: archive changed")
    pdf = Path(case["reference_pdf"])
    if sha256(pdf) != case["reference_pdf_sha256"]:
        raise SystemExit(f"{case['id']}: reference PDF changed")
    checked = 0
    for snapshot in case["reference_aux"] or []:
        for name, value in snapshot["files"].items():
            path = Path(value["path"])
            if not path.is_file() or sha256(path) != value["sha256"]:
                raise SystemExit(f"{case['id']}: reference aux changed p{snapshot['pass']} {name}")
            checked += 1
    for name, value in case["reference_final_aux"].items():
        path = Path(value["path"])
        if path.is_file() and sha256(path) != value["sha256"]:
            raise SystemExit(f"{case['id']}: final aux changed {name}")
    for number, files in case["reference_external"].items():
        for name, value in files.items():
            path = Path(value["path"])
            if not path.is_file() or sha256(path) != value["sha256"]:
                raise SystemExit(f"{case['id']}: external output changed p{number} {name}")
    return {"reference_pdf": case["reference_pdf_sha256"], "aux_files_checked": checked}


def external_bytes(case: dict) -> tuple[dict[int, dict[str, bytes]], list[dict]]:
    installed, manifest = {}, []
    for number, files in sorted(case["reference_external"].items()):
        installed[number] = {}
        for name, value in files.items():
            path = Path(value["path"])
            data = path.read_bytes()
            if dsha(data) != value["sha256"]:
                raise SystemExit(f"{case['id']}: external output changed p{number} {name}")
            installed[number][name] = data
            manifest.append({"pass": number, "file": name, "sha256": value["sha256"],
                             "bytes": len(data)})
    return installed, manifest


# ---------------------------------------------------------------- candidate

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
        counts = {key: value for key, value in page.get("counts", {}).items() if value}
        if counts:
            return {"kind": "page", "page": page["page"], "counts": counts,
                    "details": page.get("details", [])[:4],
                    "reference_glyphs": page.get("reference_glyphs"),
                    "candidate_glyphs": page.get("candidate_glyphs")}
    return None


def first_target_divergence(comparison: dict) -> dict | None:
    for page in comparison.get("target_pages", []):
        if not page.get("identical"):
            return {"page": page.get("page"),
                    "reference_tokens": page.get("reference_tokens"),
                    "candidate_tokens": page.get("candidate_tokens"),
                    "first_different_byte": page.get("first_different_byte"),
                    "missing_from": page.get("missing_from")}
    return None


def font_divergence(comparison: dict) -> dict | None:
    for page in comparison.get("pages", []):
        for detail in page.get("details", []):
            if detail.get("kind") == "fonts":
                return {"page": page["page"], "differences": detail.get("differences", [])[:4]}
    return None


def log_errors(log: Path) -> list[dict]:
    if not log.is_file():
        return [{"pass": None, "line": f"missing log {log}"}]
    errors = []
    for line in log.read_text(errors="replace").splitlines():
        stripped = line.strip()
        if (stripped == "!" or stripped.startswith("! ")
                or "Fatal error occurred" in line
                or "Emergency stop" in line or stripped.startswith("Runaway argument")
                or re.match(r"^[^\s].*:\d+: ", line)):
            match = re.search(r"engine-pass-(\d+)", log.name)
            errors.append({"pass": int(match.group(1)) if match else None,
                           "line": stripped[:400]})
    return errors


def aux_compare(case: dict, candidate_snapshots: list[dict], evidence_root: Path) -> dict:
    differences, pass_results = [], []
    for index in range(len(candidate_snapshots)):
        reference = case["reference_aux"][index]
        candidate_files = candidate_snapshots[index]["files"]
        ref_hashes = {name: value["sha256"] for name, value in reference["files"].items()}
        cand_hashes = {name: dsha(data) for name, data in candidate_files.items()}
        missing = sorted(set(ref_hashes) - set(cand_hashes))
        extra = sorted(set(cand_hashes) - set(ref_hashes))
        changed = sorted(name for name in set(ref_hashes) & set(cand_hashes)
                         if ref_hashes[name] != cand_hashes[name])
        cand_presence = presence(candidate_files)
        exact_presence = reference["presence"] == cand_presence
        pass_results.append({
            "pass": index + 1, "reference_files": sorted(ref_hashes),
            "candidate_files": sorted(cand_hashes), "missing": missing, "extra": extra,
            "changed": changed, "exact_suffix_presence": exact_presence and not missing and not extra,
            "hashes_equal": not changed,
            "reference_presence": reference["presence"],
            "candidate_presence": cand_presence,
        })
        for name in missing:
            differences.append({"pass": index + 1, "file": name, "kind": "missing",
                                "reference_sha256": ref_hashes[name]})
        for name in extra:
            differences.append({"pass": index + 1, "file": name, "kind": "extra",
                                "candidate_sha256": cand_hashes[name]})
        for name in changed:
            differences.append({"pass": index + 1, "file": name, "kind": "changed",
                                "reference_sha256": ref_hashes[name],
                                "candidate_sha256": cand_hashes[name],
                                "reference_bytes": reference["files"][name]["bytes"],
                                "candidate_bytes": len(candidate_files[name])})
            target = evidence_root / f"pass-{index + 1:02d}" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.with_name(target.name + ".reference").write_bytes(
                Path(reference["files"][name]["path"]).read_bytes())
            target.with_name(target.name + ".candidate").write_bytes(candidate_files[name])
        if not exact_presence:
            differences.append({"pass": index + 1, "file": "*", "kind": "suffix_presence",
                                "reference": reference["presence"],
                                "candidate": cand_presence})
    final_equal = (len(candidate_snapshots) == case["passes"]
                   and all(not p["missing"] and not p["extra"] and not p["changed"]
                           and p["exact_suffix_presence"] for p in pass_results))
    return {"passed": bool(case["passes"] and len(candidate_snapshots) == case["passes"]
                           and not differences and final_equal),
            "passes": case["passes"], "passes_completed": len(candidate_snapshots),
            "difference_count": len(differences), "differences": differences[:200],
            "pass_results": pass_results, "final_aux_bytes_equal": final_equal,
            "suffixes": AUX_SUFFIXES}


def save_aux_evidence(case: dict, candidate_snapshots: list[dict], case_dir: Path) -> dict:
    root = case_dir / "aux"
    if root.exists():
        shutil.rmtree(root)
    passes = []
    for index, snapshot in enumerate(candidate_snapshots):
        number = index + 1
        candidate_files = {}
        for name, data in sorted(snapshot["files"].items()):
            path = root / "candidate" / f"pass-{number}" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            candidate_files[name] = {"bytes": len(data), "sha256": dsha(data), "path": str(path)}
        reference = case["reference_aux"][index]
        reference_files = {}
        for name, value in sorted(reference["files"].items()):
            path = root / "reference" / f"pass-{number}" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            data = Path(value["path"]).read_bytes()
            path.write_bytes(data)
            reference_files[name] = {"bytes": len(data), "sha256": value["sha256"],
                                     "path": str(path)}
        passes.append({"pass": number, "candidate": candidate_files,
                       "candidate_presence": presence(snapshot["files"]),
                       "reference": reference_files,
                       "reference_presence": reference["presence"]})
    index = {"passes": passes, "suffixes": AUX_SUFFIXES}
    write_json(case_dir / "aux-index.json", index)
    return index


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
    verified = verify_retained_reference(case)
    external, external_manifest = external_bytes(case)
    result = {
        "id": case["id"], "group": case["group"], "status": "not_run",
        "started_utc": started, "timeout_seconds": timeout,
        "passes_locked": case["passes"], "reference_pages": case["pages"],
        "main": case["main"], "variant": case["variant"],
        "source": case["source"],
        "source_tree_sha256": (case["source_tree_sha256"]
                               or case["prepared_tree_sha256"]),
        "prepared_tree_sha256": case["prepared_tree_sha256"],
        "archive": case.get("archive"), "archive_sha256": case.get("archive_sha256"),
        "source_owned_bbl": case["source_owned_bbl"],
        "reference_pdf": case["reference_pdf"],
        "reference_sha256": verified["reference_pdf"],
        "reference_aux_snapshots": [
            {"pass": snapshot["pass"],
             "sha256": {name: value["sha256"] for name, value in snapshot["files"].items()},
             "presence": snapshot["presence"]}
            for snapshot in case["reference_aux"]],
        "reference_external_commands": case["reference_external_commands"],
        "external_installed": external_manifest,
        "known_boundary": KNOWN.get(case["id"]),
        "engine": {"binary_sha256": BINARY_SHA256, "format_sha256": FORMAT_SHA256,
                   "engine_argv": ENGINE, "source_runtime_proof": source_before},
        "engine_before": engine_before,
    }
    write_json(case_dir / "input.json", result)
    phase = "prepare"
    captured: list[dict] = []
    try:
        prepared = case_dir / "prepared"
        preparation = prepare_tree(case, prepared, timeout)
        result["preparation"] = preparation
        result["prepared_tree_before_sha256"] = tree_digest(prepared)
        candidate = case_dir / "candidate"
        shutil.copytree(prepared, candidate)
        phase = "source-only check"
        source_aux = {p.relative_to(candidate).as_posix(): p.read_bytes()
                      for p in sorted(candidate.rglob("*"))
                      if p.is_file() and p.suffix in AUX_SUFFIXES}
        main_pdf = candidate / (Path(case["main"]).stem + ".pdf")
        if main_pdf.exists():
            raise RuntimeError("candidate workdir contains a seeded output PDF before pass 1")
        result["source_only"] = {
            "prepass1_aux": sorted(source_aux),
            "prepass1_sha256": {name: dsha(data) for name, data in sorted(source_aux.items())},
            "output_pdf_seed": False,
        }
        phase = "candidate"
        _CAPTURED.clear()
        _EXECUTIONS.clear()
        info = build(ENGINE, case["main"], candidate, timeout=timeout,
                     passes=case["passes"], external=external, run_tools=False)
        captured = list(_CAPTURED)
        result["candidate_invocations"] = execution_records()
        result["engine_exit"] = 0
        result["engine_passes"] = info["passes"]
        result["candidate_commands"] = info.get("commands", [])
        result["candidate_log"] = str(candidate / f"engine-pass-{info['passes']}.txt")
        result["candidate_pdf"] = str(candidate / info["pdf"])
        result["candidate_sha256"] = sha256(candidate / info["pdf"])
        result["candidate_bytes"] = (candidate / info["pdf"]).stat().st_size
        result["candidate_external_tool_runs"] = info.get("external_commands", [])
        result["pdf_validation"] = validate_pdf(candidate / info["pdf"])
        result["pdf_valid"] = result["pdf_validation"]["valid"]
        result["candidate_pages"] = result["pdf_validation"].get("pages")
        result["candidate_warnings_count"] = len(info.get("warnings", []))
        result["candidate_warnings"] = info.get("warnings", [])[:20]
        errors = []
        for number in range(1, info["passes"] + 1):
            errors.extend(log_errors(candidate / f"engine-pass-{number}.txt"))
        result["tex_error_count"] = len(errors)
        result["tex_errors_first"] = errors[:10]
        phase = "auxiliary evidence"
        save_aux_evidence(case, info["snapshots"], case_dir)
        result["candidate_aux_snapshots"] = [
            {"pass": snapshot["pass"],
             "sha256": {name: dsha(data) for name, data in snapshot["files"].items()},
             "bytes": {name: len(data) for name, data in snapshot["files"].items()},
             "presence": presence(snapshot["files"])}
            for snapshot in info["snapshots"]]
        phase = "auxiliary comparison"
        auxiliary = aux_compare(case, info["snapshots"], case_dir / "aux-diff")
        result["auxiliary"] = auxiliary
        if not result["pdf_valid"]:
            result["status"] = "candidate_invalid_pdf"
        else:
            phase = "comparison"
            comparison = compare_pdfs(Path(case["reference_pdf"]),
                                      candidate / info["pdf"], case_dir / "diff", dpi=144)
            result["comparison"] = comparison
            result["candidate_pages"] = comparison.get("candidate_pages")
            result["gate_pdf_passed"] = comparison["gate_passed"]
            result["gate_plus_aux_passed"] = (comparison["gate_passed"]
                                              and auxiliary["passed"])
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
        captured = [{"pass": index + 1, "files": files}
                    for index, files in enumerate(_CAPTURED)]
        try:
            result["auxiliary"] = aux_compare(case, captured, case_dir / "aux-diff")
            save_aux_evidence(case, captured, case_dir)
        except Exception as inner:
            result["auxiliary_error"] = f"{type(inner).__name__}: {inner}"[-2000:]
    except ValueError as exc:
        message = str(exc)
        if "inspection budget" in message.lower() or "budget" in message.lower():
            result.update(status="no_verdict", pdf_valid=True,
                          no_verdict_reason=message[-2000:],
                          auxiliary=result.get("auxiliary"))
            result["candidate_invocations"] = execution_records()
        else:
            result.update(status=f"{phase.replace(' ', '_')}_error",
                          error=f"{type(exc).__name__}: {message}"[-6000:])
    except Exception as exc:
        result.update(status=f"{phase.replace(' ', '_')}_error",
                      error=f"{type(exc).__name__}: {exc}"[-6000:])
        captured = [{"pass": index + 1, "files": files}
                    for index, files in enumerate(_CAPTURED)]
        if captured:
            try:
                result["auxiliary"] = aux_compare(case, captured, case_dir / "aux-diff")
                save_aux_evidence(case, captured, case_dir)
            except Exception as inner:
                result["auxiliary_error"] = f"{type(inner).__name__}: {inner}"[-2000:]
    finally:
        result["elapsed_seconds"] = round(time.monotonic() - clock, 3)
        result["finished_utc"] = utc()
        try:
            result["post_source_tree_sha256"] = tree_digest(Path(case["source"]))
            expected_source = (case["source_tree_sha256"]
                               or case["prepared_tree_sha256"])
            result["source_unchanged"] = (result["post_source_tree_sha256"]
                                          == expected_source)
        except Exception as exc:
            result["source_unchanged"] = False
            result["source_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        if (case_dir / "prepared").is_dir():
            result["prepared_unchanged"] = (tree_digest(case_dir / "prepared")
                                            == case["prepared_tree_sha256"])
        else:
            result["prepared_unchanged"] = None
        if result.get("source_unchanged") is False:
            result["status"] = "source_changed"
        if result.get("prepared_unchanged") is False:
            result["status"] = "prepared_changed"
        try:
            post_reference = verify_retained_reference(case)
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
            after = source_runtime_proof()
            result["source_runtime_unchanged"] = (
                stable({k: v for k, v in after.items() if k != "trial_head"})
                == stable({k: v for k, v in source_before.items() if k != "trial_head"}))
            result["trial_head_before"] = source_before["trial_head"]
            result["trial_head_after"] = after["trial_head"]
            if not result["source_runtime_unchanged"]:
                result["status"] = "source_runtime_changed"
        except Exception as exc:
            result["source_runtime_unchanged"] = False
            result["status"] = "source_runtime_changed"
            result["source_runtime_error"] = f"{type(exc).__name__}: {exc}"[-2000:]
        write_json(result_path, result)
        print(f"{case['id']}: {result['status']} gate={result.get('gate_pdf_passed')} "
              f"target={result.get('target_passed')} "
              f"aux={(result.get('auxiliary') or {}).get('passed')} "
              f"err={result.get('tex_error_count')} {result['elapsed_seconds']}s", flush=True)
    return result


def aggregate(output: Path, cases: list[dict], inventory: dict, engine: dict,
              source_runtime: dict, rehydration: dict) -> dict:
    summaries = []
    for case in cases:
        path = output / "cases" / case["id"] / "case.json"
        if not path.exists():
            summaries.append({"id": case["id"], "group": case["group"],
                              "status": "not_run", "passes": case["passes"],
                              "reference_pages": case["pages"], "variant": case["variant"],
                              "known_boundary": KNOWN.get(case["id"])})
            continue
        record = json.loads(path.read_text())
        comparison = record.get("comparison") or {}
        auxiliary = record.get("auxiliary") or {}
        summaries.append({
            "id": record.get("id"), "group": case["group"], "status": record.get("status"),
            "variant": case["variant"], "passes": case["passes"],
            "reference_pages": case["pages"], "candidate_pages": record.get("candidate_pages"),
            "gate_pdf_passed": record.get("gate_pdf_passed"),
            "gate_plus_aux_passed": record.get("gate_plus_aux_passed"),
            "target_passed": record.get("target_passed"),
            "near_passed": record.get("near_passed"),
            "visual_exact": record.get("visual_exact"),
            "structure_exact": record.get("structure_exact"),
            "aux_passed": auxiliary.get("passed"),
            "aux_passes_completed": auxiliary.get("passes_completed"),
            "aux_difference_count": auxiliary.get("difference_count"),
            "final_aux_bytes_equal": auxiliary.get("final_aux_bytes_equal"),
            "byte_equal": record.get("byte_equal"),
            "engine_exit": record.get("engine_exit"), "engine_passes": record.get("engine_passes"),
            "pdf_valid": record.get("pdf_valid"), "tex_error_count": record.get("tex_error_count"),
            "candidate_external_tool_runs": record.get("candidate_external_tool_runs"),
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
            "source_owned_bbl": record.get("source_owned_bbl"),
            "known_boundary": record.get("known_boundary"),
            "no_verdict_reason": record.get("no_verdict_reason"),
            "elapsed_seconds": record.get("elapsed_seconds"),
            "source_unchanged": record.get("source_unchanged"),
            "prepared_unchanged": record.get("prepared_unchanged"),
            "reference_unchanged": record.get("reference_unchanged"),
            "engine_unchanged": record.get("engine_unchanged"),
            "source_runtime_unchanged": record.get("source_runtime_unchanged"),
            "error": record.get("error"),
            "case_json": str(output / "cases" / case["id"] / "case.json"),
            "candidate_log": record.get("candidate_log"),
            "candidate_pdf": record.get("candidate_pdf"),
        })
    statuses = Counter(summary["status"] for summary in summaries)
    no_verdict = [summary for summary in summaries
                  if summary["status"] == "no_verdict"
                  or "error" in str(summary["status"])]
    measured = [summary for summary in summaries
                if summary["status"] not in {"not_run", "reference_rehydration_mismatch"}]
    report = {
        "schema_version": 1, "generated_utc": utc(),
        "purpose": ("One consolidated current-engine readiness checkpoint over the complete "
                    "declared 108 real-document reference-ready inventory. Not a cherry-picked "
                    "success count and not a performance measurement."),
        "inventory": {key: value for key, value in inventory.items() if key != "cases"},
        "inventory_sha256": inventory["inventory_sha256"],
        "engine": {**engine, "source_runtime": source_runtime,
                   "note": "retained reviewed debug union binary; no build or format rebuild"},
        "reference": {
            "protocol": "pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)",
            "command": REFERENCE,
            "environment": {"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                            "TZ": "UTC", "LC_ALL": "C", "TMPDIR": "/var/tmp"},
            "retained_evidence_cases": inventory["retained_evidence_cases"],
            "rehydrated_cases": inventory["rehydrate_cases"],
            "rehydration": rehydration,
        },
        "counts": {
            "declared": 108, "measured": len(measured), "verdict": len(measured) - len(no_verdict),
            "not_run": sum(1 for summary in summaries if summary["status"] == "not_run"),
            "engine_exit_zero": sum(1 for summary in summaries
                                    if summary.get("engine_exit") == 0),
            "gate_target_aux_pass": sum(1 for summary in summaries
                                        if summary["status"] == "passed"),
            "gate_pdf_pass": sum(1 for summary in summaries
                                 if summary.get("gate_pdf_passed") is True),
            "gate_plus_aux_pass": sum(1 for summary in summaries
                                      if summary.get("gate_plus_aux_passed") is True),
            "target_pass": sum(1 for summary in summaries
                               if summary.get("target_passed") is True),
            "aux_pass": sum(1 for summary in summaries
                            if summary.get("aux_passed") is True),
            "aux_measured": sum(1 for summary in summaries
                                if summary.get("aux_passed") is not None),
            "aux_passes_checked": sum(summary["passes"] for summary in summaries
                                      if summary.get("aux_passed") is not None),
            "pdf_valid": sum(1 for summary in summaries
                             if summary.get("pdf_valid") is True),
            "tex_error_cases": sum(1 for summary in summaries
                                   if (summary.get("tex_error_count") or 0) > 0),
            "byte_equal": sum(1 for summary in summaries
                              if summary.get("byte_equal") is True),
            "no_verdict": len(no_verdict),
            "no_verdict_cases": [summary["id"] for summary in no_verdict],
            "reference_pages_locked": sum(case["pages"] for case in cases),
            "candidate_pages_emitted": sum((summary["candidate_pages"] or 0)
                                           for summary in summaries
                                           if summary["status"] != "not_run"),
            "candidate_pages_with_verdict": sum((summary["candidate_pages"] or 0)
                                                for summary in summaries
                                                if summary["status"] not in
                                                {"not_run", "no_verdict",
                                                 "reference_rehydration_mismatch"}),
            "candidate_external_tool_runs": sum(
                len(summary.get("candidate_external_tool_runs") or [])
                for summary in summaries),
            "statuses": dict(statuses),
            "variant_counts": inventory["variant_counts"],
            "group_counts": inventory["group_counts"],
        },
        "cases": summaries,
        "not_claimed": ["100-document full parity", "100% gate-level milestone exit",
                        "performance measurement", "reference rerun as a new campaign",
                        "font-6 waiver change", "14505 or 08149 waiver",
                        "all-pages exactness beyond measured pages",
                        "whole-PDF byte identity"],
    }
    write_json(output / "results.json", report)
    return report


def write_verification(output: Path, report: dict, source_runtime: dict) -> None:
    lines = [f"generated_utc {utc()}", f"trial_head {source_runtime['trial_head']}",
             f"tested_source {TESTED_SOURCE}", f"tested_tree {TESTED_TREE}",
             f"engine_merge {ENGINE_MERGE}", f"harness_source {HARNESS_SOURCE}",
             f"binary_sha256 {BINARY_SHA256}", f"format_sha256 {FORMAT_SHA256}",
             f"declared {report['counts']['declared']}",
             f"measured {report['counts']['measured']}",
             f"verdict {report['counts']['verdict']}",
             f"not_run {report['counts']['not_run']}",
             f"gate_target_aux_pass {report['counts']['gate_target_aux_pass']}",
             f"gate_pdf_pass {report['counts']['gate_pdf_pass']}",
             f"target_pass {report['counts']['target_pass']}",
             f"aux_pass {report['counts']['aux_pass']}",
             f"no_verdict {report['counts']['no_verdict']}",
             f"tex_error_cases {report['counts']['tex_error_cases']}",
             f"reference_pages_locked {report['counts']['reference_pages_locked']}",
             f"candidate_pages_emitted {report['counts']['candidate_pages_emitted']}"]
    for summary in report["cases"]:
        lines.append(f"case {summary['id']} group {summary['group']} status {summary['status']} "
                     f"passes {summary.get('engine_passes')}/{summary['passes']} "
                     f"pages {summary.get('candidate_pages')}/{summary['reference_pages']} "
                     f"gate {summary.get('gate_pdf_passed')} "
                     f"target {summary.get('target_passed')} "
                     f"aux {summary.get('aux_passed')} "
                     f"errors {summary.get('tex_error_count')}")
    (output / "verification.txt").write_text("\n".join(lines) + "\n")


def write_raw_manifest(output: Path) -> dict:
    entries = []
    for path in sorted(output.rglob("*")):
        if path.is_file() and path.name != "raw-sha256.txt":
            entries.append((sha256(path), path.relative_to(output).as_posix()))
    manifest = output / "raw-sha256.txt"
    manifest.write_text("".join(f"{digest}  {relative}\n" for digest, relative in entries))
    return {"files": len(entries), "manifest_sha256": sha256(manifest),
            "self_excluded": all(not relative.endswith("raw-sha256.txt")
                                 for _, relative in entries)}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=OUTPUT_DEFAULT)
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--preflight", action="store_true")
    parser.add_argument("--aggregate-only", action="store_true")
    parser.add_argument("--ids", nargs="*")
    parser.add_argument("--deadline-utc", default=None)
    args = parser.parse_args()
    os.environ["TMPDIR"] = "/var/tmp"
    output = args.output.resolve()
    if output.is_relative_to(ROOT):
        parser.error("raw output must stay outside git")
    output.mkdir(parents=True, exist_ok=True)
    engine = verify_engine()
    source_runtime = source_runtime_proof()
    cases, inventory = build_inventory()
    stable_payload = {key: value for key, value in inventory.items()
                      if key not in {"constructed_utc", "inventory_sha256"}}
    canonical = json.dumps(stable_payload, sort_keys=True, separators=(",", ":"))
    inventory["inventory_sha256"] = hashlib.sha256(canonical.encode()).hexdigest()
    write_json(output / "engine.json", engine)
    write_json(output / "source-runtime.json", source_runtime)
    if args.preflight:
        write_json(output / "inventory.json", inventory)
        write_json(output / "inventory-lock.json", {
            "generated_utc": utc(), "inventory_sha256": inventory["inventory_sha256"],
            "declared_total": inventory["declared_total"],
            "group_counts": inventory["group_counts"],
            "variant_counts": inventory["variant_counts"],
            "rehydrate_cases": inventory["rehydrate_cases"],
            "retained_evidence_cases": inventory["retained_evidence_cases"],
        })
        print(json.dumps({"declared": inventory["declared_total"],
                          "group_counts": inventory["group_counts"],
                          "variant_counts": inventory["variant_counts"],
                          "inventory_sha256": inventory["inventory_sha256"],
                          "engine": {"binary": BINARY_SHA256, "format": FORMAT_SHA256},
                          "head": source_runtime["trial_head"]}, indent=1), flush=True)
        return 0
    lock_path = output / "inventory-lock.json"
    if not lock_path.is_file():
        raise SystemExit("run --preflight first to lock the inventory")
    lock = json.loads(lock_path.read_text())
    if lock["inventory_sha256"] != inventory["inventory_sha256"]:
        raise SystemExit("inventory changed since lock; refusing to run")
    selected = cases
    if args.ids:
        by_id = {case["id"]: case for case in cases}
        unknown = set(args.ids) - set(by_id)
        if unknown:
            parser.error(f"unknown ids: {sorted(unknown)}")
        selected = [by_id[ident] for ident in args.ids]
    rehydration = {}
    if (output / "rehydration.json").is_file():
        rehydration = json.loads((output / "rehydration.json").read_text())
    if not args.aggregate_only:
        for case in selected:
            if not case["rehydrate"]:
                continue
            print(f"rehydrate reference {case['id']}", flush=True)
            record = rehydrate_reference(case, output, args.timeout)
            if not record["ok"]:
                raise SystemExit(f"{case['id']}: reference rehydration evidence mismatch")
            case["reference_aux"] = record["reference_aux"]
            case["reference_final_aux"] = record["reference_final_aux"]
            case["reference_external"] = record["reference_external"]
            case["reference_pdf"] = record["rehydrated_pdf"]
            case["reference_pdf_sha256"] = record["reference_pdf_sha256"]
            case["reference_pdf_bytes"] = record["reference_pdf_bytes"]
            rehydration[case["id"]] = {
                "ok": record["ok"], "pdf_sha256": record["reference_pdf_sha256"],
                "passes": len(record["reference_aux"]),
                "external_commands": len(record["external_commands"]),
                "checks": record["checks"],
            }
            write_json(output / "rehydration.json", rehydration)
        deadline = (datetime.strptime(args.deadline_utc, "%Y-%m-%dT%H:%M:%SZ")
                    .replace(tzinfo=timezone.utc) if args.deadline_utc else None)
        texbuild._aux_files = remember_aux
        texbuild.execute = timed_execute
        try:
            for index, case in enumerate(selected):
                if deadline is not None and datetime.now(timezone.utc) >= deadline:
                    print(f"deadline reached before {case['id']}; remaining cases not_run",
                          flush=True)
                    break
                run_case(case, output, args.timeout)
                write_json(output / "progress.json", {
                    "generated_utc": utc(), "completed": index + 1, "total": len(selected),
                    "last": case["id"],
                    "statuses": {item["id"]: (json.loads(
                        (output / "cases" / item["id"] / "case.json").read_text()).get("status")
                        if (output / "cases" / item["id"] / "case.json").exists()
                        else "not_run") for item in cases}})
        finally:
            texbuild._aux_files = _ORIG_AUX_FILES
            texbuild.execute = _ORIG_EXECUTE
    report = aggregate(output, cases, inventory, engine, source_runtime, rehydration)
    write_json(output / "postflight.json", {
        "inventory_sha256": inventory["inventory_sha256"],
        "inventory_lock_sha256": sha256(lock_path),
        "engine_after": verify_engine(),
        "source_runtime_after": source_runtime_proof(),
    })
    write_verification(output, report, source_runtime)
    raw_manifest = write_raw_manifest(output)
    report["raw_manifest"] = raw_manifest
    write_json(output / "results.json", report)
    # manifest covers results too; regenerate self-excluding file after rewrite
    raw_manifest = write_raw_manifest(output)
    report["raw_manifest"] = raw_manifest
    print(json.dumps(report["counts"], indent=1), flush=True)
    print(json.dumps(raw_manifest, indent=1), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
