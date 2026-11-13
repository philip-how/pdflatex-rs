#!/usr/bin/env python3
"""Read-only CURRENT-engine recheck after the page-builder last-node fix.

Five previously differing stage-3 papers are rerun serially with the retained
debug engine built from exact source ``435ed21`` and the retained schema-32
format.  The first case is 14468, whose only remaining evidence gap was that
the earlier review retained primary ``.aux`` snapshots and final sidecars but
not every intermediate sidecar.  This run retains and compares every public
auxiliary suffix (``AUX_SUFFIXES``) at every locked pass, including the
external BibTeX ``.bbl`` installed at the locked pass, against the immutable
reference snapshots.  The other four cases are measured on the same new code.

Reference artifacts are the immutable stage-3 intake: they are verified, never
recompiled.  Candidate work dirs are fresh source-only copies; the locked
reference pass schedule and external BibTeX bytes are replayed at the exact
locked pass numbers.  The strict public comparer is used unchanged.

No engine, harness, source, package, format, golden or reference artifact is
written.  Raw candidate evidence stays outside git.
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
from texbench.build import AUX_SUFFIXES, REFERENCE, BuildError, build  # noqa: E402
from texbench.compare import compare_pdfs  # noqa: E402
from texbench.corpus import tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402
from texbench.runner import resolve_candidate  # noqa: E402

STAGE3 = ROOT / "docs/trial/corpus-expansion-stage3-arxiv-2026-11-13"
SOURCE_LOCK = STAGE3 / "source-lock.json"
REFERENCE_RESULTS = STAGE3 / "reference-results.json"
STAGE3_COMMANDS = STAGE3 / "commands.sh"
STAGE3_INVENTORY = STAGE3 / "reference_inventory.py"
REF_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13")
OLD_CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-residual-recheck-2026-11-13")
OLD_REPORT = ROOT / "docs/trial/STAGE3-RESIDUAL-RECHECK-2026-11-13.md"
OLD_HELPER = ROOT / "docs/trial/stage3-residual-recheck-2026-11-13"
OLD_RAW_MANIFEST = OLD_CACHE / "raw-sha256.txt"
OLD_RAW_MANIFEST_SHA256 = "ae2af012af2e5cba6a7f5cf17a0d7d310aea39cded24fa4e3d7b06e4bd1a5343"
DEFAULT_OUTPUT = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-lastnode-recheck-2026-11-13")
BINARY = Path("/var/tmp/lrs-diag-target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt")
BINARY_SHA256 = "856f4031a5a89fe483dfc20f53632a32d742b70efae81c3507f3ddc50a0235ca"
FORMAT_SHA256 = "32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d"
TESTED_SOURCE = "435ed218c799f06dcd514af75b27f2bbd6cc7564"
VERIFIED_FEATURE = "435ed218c799f06dcd514af75b27f2bbd6cc7564"
ENGINE_MERGE = "6ee4e72"
ENGINE_PATHS = ["crates/lrs-vm/src", "crates/lrs-kpse/src", "vendor", "Cargo.toml", "Cargo.lock"]
SOURCE_RELEVANT_PATHS = ENGINE_PATHS + ["bench/texbench"]
# The public resolve_candidate adapter is called with an explicit engine argv.
# The argv carries the same explicit -no-shell-escape policy as the current
# public "vm" branch and as build.REFERENCE.  No candidate shell/subprocess
# fallback exists.
ENGINE = [str(BINARY), "-no-shell-escape", f"-fmt={FORMAT}",
          "-interaction=nonstopmode", "{main}"]
SELECTED = ["arxiv-2611.14468", "arxiv-2611.14492", "arxiv-2611.14511",
            "arxiv-2611.14514", "arxiv-2611.14140"]
EXPECTED_PASSES = {"arxiv-2611.14468": 3, "arxiv-2611.14492": 4,
                   "arxiv-2611.14511": 4, "arxiv-2611.14514": 3,
                   "arxiv-2611.14140": 4}
EXPECTED_PAGES = {"arxiv-2611.14468": 30, "arxiv-2611.14492": 27,
                  "arxiv-2611.14511": 32, "arxiv-2611.14514": 55,
                  "arxiv-2611.14140": 52}
EXPECTED = {
    SOURCE_LOCK: "cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51",
    REFERENCE_RESULTS: "f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732",
    STAGE3_COMMANDS: "6e214bb6c64d3b259ee139115c607cfbd2bf68991dd340ee0ed925412639e0c8",
    STAGE3_INVENTORY: "f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5",
    REF_CACHE / "logs/raw-sha256.txt": "b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f",
}
OLD_EVIDENCE = [OLD_CACHE / "engine.json", OLD_CACHE / "source-runtime.json",
                OLD_CACHE / "run-lock.json", OLD_CACHE / "preflight.json",
                OLD_CACHE / "postflight.json", OLD_CACHE / "results.json",
                OLD_CACHE / "raw-sha256.txt", OLD_REPORT,
                *sorted(p for p in OLD_HELPER.iterdir() if p.is_file())]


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


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True,
                          text=True, check=check)


def tree_digest_for(rev: str, paths: list[str]) -> tuple[str, int]:
    result = git("ls-tree", "-r", "--full-tree", rev, "--", *paths)
    listings = [line for line in result.stdout.splitlines() if line.strip()]
    return digest_bytes("\n".join(listings).encode()), len(listings)


def engine_tree_digest(rev: str) -> tuple[str, int]:
    return tree_digest_for(rev, ENGINE_PATHS)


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
    head = git("rev-parse", "HEAD").stdout.strip()
    head_tree, head_entries = engine_tree_digest("HEAD")
    tested_tree, tested_entries = engine_tree_digest(TESTED_SOURCE)
    if head_tree != tested_tree:
        diff = git("diff", "--name-only", f"{TESTED_SOURCE}..HEAD", "--", *ENGINE_PATHS).stdout
        raise SystemExit(f"engine-relevant tree differs from {TESTED_SOURCE}: {diff[:2000]}")
    for rev in (VERIFIED_FEATURE, ENGINE_MERGE):
        if engine_tree_digest(rev)[0] != head_tree:
            raise SystemExit(f"engine tree differs from {rev}")
    relevant_tree, relevant_entries = tree_digest_for("HEAD", SOURCE_RELEVANT_PATHS)
    tested_relevant, _ = tree_digest_for(TESTED_SOURCE, SOURCE_RELEVANT_PATHS)
    if relevant_tree != tested_relevant:
        diff = git("diff", "--name-only", f"{TESTED_SOURCE}..HEAD",
                   "--", *SOURCE_RELEVANT_PATHS).stdout
        raise SystemExit(f"source-relevant tree differs from {TESTED_SOURCE}: {diff[:2000]}")
    template, label = resolve_candidate("vm", engine=ENGINE)
    if template != ENGINE or label != "vm":
        raise SystemExit(f"resolve_candidate adapter changed the argv: {template!r} {label!r}")
    if "-no-shell-escape" not in template or "-no-shell-escape" not in REFERENCE:
        raise SystemExit("explicit no-shell-escape policy missing")
    return {"binary": str(BINARY), "binary_sha256": binary_sha,
            "binary_bytes": BINARY.stat().st_size,
            "format": str(FORMAT), "format_sha256": format_sha,
            "format_bytes": FORMAT.stat().st_size,
            "format_magic": header[:8].decode(), "format_schema": version,
            "engine_argv": template, "candidate_label": label,
            "candidate_adapter": "texbench.runner.resolve_candidate",
            "reference_argv": REFERENCE,
            "shell_policy": "explicit -no-shell-escape on both reference and candidate; "
                            "candidate ran no external tools and has no shell/subprocess fallback",
            "timeout_seconds": 120, "max_passes": 4,
            "trial_head": head,
            "tested_source": TESTED_SOURCE,
            "verified_feature": VERIFIED_FEATURE,
            "engine_merge": ENGINE_MERGE,
            "engine_tree_sha256": head_tree,
            "engine_tree_entries": head_entries,
            "source_relevant_tree_sha256": relevant_tree,
            "source_relevant_tree_entries": relevant_entries,
            "engine_tree_checked_before_each_case": True,
            "source_relevant_checked_before_each_case": True,
            "environment": {"SOURCE_DATE_EPOCH": "946684800",
                            "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                            "LC_ALL": "C", "TMPDIR": os.environ.get("TMPDIR")}}


def source_runtime_proof() -> dict:
    diff = git("diff", "--name-only", f"{TESTED_SOURCE}..HEAD", "--", *SOURCE_RELEVANT_PATHS)
    names = [line for line in diff.stdout.splitlines() if line.strip()]
    if names:
        raise SystemExit(f"source-relevant source differs from tested {TESTED_SOURCE}: {names[:20]}")
    status = git("status", "--porcelain").stdout.splitlines()
    return {"trial_head": git("rev-parse", "HEAD").stdout.strip(),
            "tested_source": TESTED_SOURCE,
            "engine_tree_sha256": engine_tree_digest("HEAD")[0],
            "source_relevant_tree_sha256": tree_digest_for("HEAD", SOURCE_RELEVANT_PATHS)[0],
            "checkout_status": [line for line in status if line.strip()][:20],
            "diff_paths": [],
            "proof": f"git diff {TESTED_SOURCE}..HEAD -- {' '.join(SOURCE_RELEVANT_PATHS)} is empty"}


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


def old_evidence_hashes() -> dict:
    return {str(path): sha256(path) for path in OLD_EVIDENCE if path.is_file()}


def old_raw_check() -> dict:
    """Verify the prior 581-file candidate raw manifest, with no self entry."""
    lines = [line for line in OLD_RAW_MANIFEST.read_text().splitlines() if line.strip()]
    missing, changed, self_entries = [], [], 0
    for line in lines:
        digest, relative = line.split("  ", 1)
        if relative == "raw-sha256.txt":
            self_entries += 1
            continue
        target = OLD_CACHE / relative
        if not target.is_file():
            missing.append(relative)
        elif sha256(target) != digest:
            changed.append(relative)
    actual_files = sum(1 for path in OLD_CACHE.rglob("*") if path.is_file())
    manifest_sha = sha256(OLD_RAW_MANIFEST)
    return {"entries": len(lines), "self_entries": self_entries,
            "missing": missing[:20], "changed": changed[:20],
            "actual_files": actual_files, "manifest_sha256": manifest_sha,
            "passed": len(lines) == 581 and self_entries == 0 and actual_files == 582
                      and manifest_sha == OLD_RAW_MANIFEST_SHA256
                      and not missing and not changed}


def prior_summary() -> dict[str, dict]:
    """Read-only summary of the earlier recheck for measured comparisons."""
    data = json.loads((OLD_CACHE / "results.json").read_text())
    keep = ("status", "gate_pdf_passed", "gate_passed", "target_passed",
            "aux_passed", "aux_match_by_pass", "byte_equal", "candidate_sha256",
            "candidate_bytes", "reference_bytes", "first_gate_divergence",
            "first_target_divergence", "first_aux_difference",
            "candidate_pages", "tex_error_count")
    return {case["id"]: {key: case.get(key) for key in keep}
            for case in data["cases"] if case["id"] in SELECTED}


def load_cases() -> tuple[list[dict], dict]:
    for path, expected in EXPECTED.items():
        actual = sha256(path)
        if actual != expected:
            raise SystemExit(f"stage-3 artifact hash mismatch: {path} {actual} != {expected}")
    lock = json.loads(SOURCE_LOCK.read_text())
    results = json.loads(REFERENCE_RESULTS.read_text())
    by_id = {case["id"]: case for case in results["cases"]}
    items = {item["id"]: item for item in lock["items"]}
    cases = []
    for ident in SELECTED:
        item, case = items[ident], by_id[ident]
        if item.get("status") != "reference_ready" or case.get("status") != "reference_ready":
            raise SystemExit(f"{ident}: not reference-ready")
        if item["preparation"]["prepared_tree_sha256"] != item["filetree_sha256"]:
            raise SystemExit(f"{ident}: reference prepared tree not pristine")
        if item["preparation"]["compile_fixes"] or item["preparation"]["converted_eps"]:
            raise SystemExit(f"{ident}: reference preparation edited source")
        if case["preparation"]["prepared_tree_sha256"] != item["preparation"]["prepared_tree_sha256"]:
            raise SystemExit(f"{ident}: reference preparation disagree")
        if case["passes"] != EXPECTED_PASSES[ident]:
            raise SystemExit(f"{ident}: locked pass count changed: {case['passes']}")
        if case["pages"] != EXPECTED_PAGES[ident]:
            raise SystemExit(f"{ident}: locked page count changed: {case['pages']}")
        snapshots = []
        for record in case["passes_detail"]:
            snapshots.append({
                "pass": record["pass"],
                "files": {name: {"bytes": value["bytes"], "sha256": value["sha256"],
                                 "path": value["path"]}
                          for name, value in sorted(record["auxiliary"].items())}})
        if [snap["pass"] for snap in snapshots] != list(range(1, case["passes"] + 1)):
            raise SystemExit(f"{ident}: bad reference pass schedule")
        final_aux = {name: {"bytes": value["bytes"], "sha256": value["sha256"],
                            "path": value["path"]}
                     for name, value in case["auxiliary_final"].items()}
        if {name: value["sha256"] for name, value in final_aux.items()} != {
                name: value["sha256"] for name, value in snapshots[-1]["files"].items()}:
            raise SystemExit(f"{ident}: final auxiliary summary disagrees")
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
        base = REF_CACHE / "reference-work" / ident
        cases.append({
            "id": ident, "source": Path(item["source_path"]),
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
        })
    total_passes = sum(case["passes"] for case in cases)
    total_pages = sum(case["reference_pages"] for case in cases)
    if total_passes != 18 or total_pages != 196:
        raise SystemExit(f"locked selected totals changed: {total_passes} passes, {total_pages} pages")
    bibtex_runs = [(case["id"], command["argv"], command["pass"])
                   for case in cases for command in case["reference_external_commands"]]
    if len(bibtex_runs) != 5 or any(command[1][0] != "bibtex" or command[2] != 1
                                    for command in bibtex_runs):
        raise SystemExit(f"unexpected reference external tools: {bibtex_runs}")
    preflight = {
        "selected_ids": SELECTED,
        "counts": {"selected": 5, "ready_passes": total_passes, "ready_pages": total_pages,
                   "reference_bibtex_runs": len(bibtex_runs)},
        "reference_bibtex_detail": [{"id": ident, "argv": argv, "pass": number}
                                    for ident, argv, number in bibtex_runs],
        "reference_external_install_passes": {
            case["id"]: sorted(number for number, files in case["reference_external_outputs"].items()
                               if files) for case in cases},
        "reference_aux_snapshot_counts": {case["id"]: len(case["reference_aux_snapshots"])
                                          for case in cases},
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
            data = Path(record["path"]).read_bytes()
            if digest_bytes(data) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external output p{number} {name} changed")
            installed[number][name] = data
            manifest.append({"pass": number, "file": name,
                             "sha256": record["sha256"], "bytes": len(data)})
    return installed, manifest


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


def aux_compare(case: dict, evidence: dict, directory: Path) -> dict:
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
            return {"kind": "page", "page": page["page"], "counts": counts,
                    "details": page.get("details", [])[:4],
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


def log_errors(log: Path) -> list[dict]:
    if not log.is_file():
        return [{"pass": None, "line": f"missing log {log}"}]
    errors = []
    number = int(re.search(r"engine-pass-(\d+)", log.name).group(1)) \
        if re.search(r"engine-pass-(\d+)", log.name) else None
    for line in log.read_text(errors="replace").splitlines():
        stripped = line.strip()
        if (stripped.startswith("!") or "Fatal error occurred" in line
                or "Emergency stop" in line or stripped.startswith("Runaway argument")
                or re.match(r"^[^\s].*:\d+: ", line)):
            errors.append({"pass": number, "line": stripped[:400]})
    return errors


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
    engine = verify_engine()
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
              "engine": {"binary": str(BINARY), "binary_sha256": BINARY_SHA256,
                         "format": str(FORMAT), "format_sha256": FORMAT_SHA256,
                         "engine_tree_sha256": engine["engine_tree_sha256"],
                         "argv": engine["engine_argv"]}}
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
             "bytes": {name: len(data) for name, data in snapshot["files"].items()},
             "files": sorted(snapshot["files"])}
            for snapshot in info["snapshots"]]
        result["aux_match_by_pass"] = [
            case["reference_aux_snapshots"][index]["files"].keys()
            == info["snapshots"][index]["files"].keys()
            and {name: value["sha256"]
                 for name, value in case["reference_aux_snapshots"][index]["files"].items()}
            == {name: digest_bytes(data)
                for name, data in info["snapshots"][index]["files"].items()}
            for index in range(case["passes"])]
        result["aux_snapshot_detail"] = [
            {"pass": number,
             "reference_files": sorted(case["reference_aux_snapshots"][number - 1]["files"]),
             "candidate_files": sorted(info["snapshots"][number - 1]["files"]),
             "reference_sha256": {name: value["sha256"] for name, value in
                                  case["reference_aux_snapshots"][number - 1]["files"].items()},
             "candidate_sha256": info["snapshots"][number - 1]["sha256"],
             "reference_bytes": {name: value["bytes"] for name, value in
                                 case["reference_aux_snapshots"][number - 1]["files"].items()},
             "candidate_bytes": {name: len(data) for name, data in
                                 info["snapshots"][number - 1]["files"].items()}}
            for number in range(1, case["passes"] + 1)]
        installed_present = True
        for number, files in external.items():
            for name, data in files.items():
                if info["snapshots"][number - 1]["files"].get(name) != data:
                    installed_present = False
        result["external_install_evidence"] = {
            "passes": sorted(number for number, files in external.items() if files),
            "files": external_manifest,
            "installed_bytes_present_in_same_pass_snapshot": installed_present,
            "protocol": "public texbench.build: install locked external bytes after the "
                        "locked pass and before that pass auxiliary snapshot; run_tools=False",
        }
        phase = "auxiliary comparison"
        auxiliary = aux_compare(case, evidence, case_dir / "aux-diff")
        result["auxiliary"] = auxiliary
        result["every_pass_all_suffix_exact"] = auxiliary["passed"]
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
            result["full_pass"] = bool(result["gate_pdf_passed"]
                                       and result["target_passed"]
                                       and auxiliary["passed"])
            if result["tex_error_count"]:
                result["status"] = "candidate_tex_error"
            else:
                result["status"] = "passed" if result["full_pass"] else "different"
    except BuildError as exc:
        message = str(exc)
        match = re.search(r"Command exited (\d+)", message)
        result.update(status="candidate_timeout" if "Timed out" in message
                      else "candidate_error",
                      engine_exit=int(match.group(1)) if match else None,
                      pdf_valid=False, error=message[-6000:],
                      candidate_log=str(exc.log) if exc.log else None)
    except Exception as exc:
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


def diagnose_aux(case_record: dict, output: Path) -> dict | None:
    """Cheap evidence: exact first differing auxiliary line(s) and label context."""
    aux = case_record.get("auxiliary") or {}
    first = case_record.get("first_aux_difference")
    if not (aux.get("passed") is False and first and aux.get("differences")):
        return None
    first = aux["differences"][0]
    case_dir = output / "cases" / case_record["id"]
    number, name = first["pass"], first["file"]
    ref_path = case_dir / "aux" / "reference" / f"pass-{number}" / name
    cand_path = case_dir / "aux" / "candidate" / f"pass-{number}" / name
    ref_lines = ref_path.read_bytes().decode("latin-1").splitlines()
    cand_lines = cand_path.read_bytes().decode("latin-1").splitlines()
    differing = []
    for index in range(max(len(ref_lines), len(cand_lines))):
        ref_line = ref_lines[index] if index < len(ref_lines) else None
        cand_line = cand_lines[index] if index < len(cand_lines) else None
        if ref_line != cand_line:
            differing.append({"line": index + 1,
                              "reference": (ref_line or "")[:600],
                              "candidate": (cand_line or "")[:600]})
            if len(differing) >= 12:
                break
    labels = []
    for item in differing:
        for match in re.finditer(r"\\newlabel\{([^}]+)\}", item["reference"] or ""):
            label = match.group(1)
            if label.endswith("@cref"):
                label = label[:-5]
            if label not in labels:
                labels.append(label)
    source_hits = []
    source_root = Path(case_record["source"])
    for label in labels[:6]:
        for path in sorted(source_root.rglob("*")):
            if not path.is_file() or path.suffix not in {".tex", ".ltx", ".sty", ".cls"}:
                continue
            for line_number, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
                if f"\\label{{{label}}}" in line:
                    source_hits.append({"label": label,
                                        "file": path.relative_to(source_root).as_posix(),
                                        "line": line_number, "text": line.strip()[:300]})
    record = {"kind": "exact-aux-text-diff", "id": case_record["id"],
              "pass": number, "file": name,
              "reference_bytes": first["reference_bytes"],
              "candidate_bytes": first["candidate_bytes"],
              "reference_sha256": first["reference_sha256"],
              "candidate_sha256": first["candidate_sha256"],
              "first_differing_lines": differing,
              "newlabel_keys": labels,
              "source_label_hits": source_hits,
              "claim": "first differing auxiliary text only; no root-cause claim"}
    write_json(case_dir / "diagnostic.json", record)
    return record


def aggregate(output: Path, cases: list[dict], preflight: dict,
              source_runtime: dict, engine: dict, started: str,
              old_evidence_before: dict, old_evidence_after: dict,
              before_manifest: dict, old_raw_before: dict) -> dict:
    prior = prior_summary()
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
            "aux_snapshot_detail": record.get("aux_snapshot_detail"),
            "every_pass_all_suffix_exact": record.get("every_pass_all_suffix_exact"),
            "external_install_evidence": record.get("external_install_evidence"),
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
            "first_aux_difference": record.get("first_aux_difference"),
            "first_gate_divergence": record.get("first_gate_divergence"),
            "first_target_divergence": record.get("first_target_divergence"),
            "source_only": record.get("source_only"),
            "elapsed_seconds": record.get("elapsed_seconds"),
            "source_unchanged": record.get("source_unchanged"),
            "reference_unchanged": record.get("reference_unchanged"),
            "full_pass": bool(record.get("gate_pdf_passed")
                              and record.get("target_passed")
                              and auxiliary.get("passed")),
            "prior_recheck": prior.get(case["id"]),
            "error": record.get("error"),
            "case_json": str(path),
            "candidate_log": record.get("candidate_log"),
            "candidate_pdf": record.get("candidate_pdf"),
        })
    measured = [c for c in summaries if c.get("gate_passed") is not None]
    verdict = [c for c in summaries if c.get("gate_pdf_passed") is not None]
    statuses = Counter(c["status"] for c in summaries)
    total_passes = sum(c["passes"] for c in cases)
    total_pages = sum(c["reference_pages"] for c in cases)
    report = {
        "schema_version": 1, "generated_utc": utc(), "started_utc": started,
        "finished_utc": utc(),
        "selection": {"ids": SELECTED, "count": len(cases),
                      "preflight_counts": preflight["counts"],
                      "preflight": preflight,
                      "note": "only five previously differing stage-3 papers; no old pass rerun"},
        "engine": {**engine, "source_runtime": source_runtime,
                   "note": "retained current repair-union debug binary; no build, format rebuild or sibling binary"},
        "reference_protocol": {"note": "retained stage-3 pdfLaTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)",
                               "artifacts": "immutable stage-3 arXiv intake",
                               "reference_cache": str(REF_CACHE),
                               "source_lock_sha256": sha256(SOURCE_LOCK),
                               "reference_results_sha256": sha256(REFERENCE_RESULTS),
                               "raw_manifest_sha256": sha256(REF_CACHE / "logs/raw-sha256.txt"),
                               "passes_total": total_passes, "pages_total": total_pages,
                               "reference_bibtex_runs": preflight["counts"]["reference_bibtex_runs"]},
        "counts": {
            "selected": len(cases),
            "measured": len(measured),
            "verdict": len(verdict),
            "not_run": sum(1 for c in summaries if c["status"] == "not_run"),
            "passed": sum(1 for c in summaries if c["status"] == "passed"),
            "different": sum(1 for c in summaries if c["status"] == "different"),
            "candidate_error": sum(1 for c in summaries
                                   if str(c["status"]).startswith("candidate")),
            "gate_pdf_pass": sum(1 for c in summaries if c.get("gate_pdf_passed")),
            "gate_pass": sum(1 for c in summaries if c.get("gate_passed")),
            "target_pass": sum(1 for c in summaries if c.get("target_passed")),
            "every_pass_aux_pass": sum(1 for c in summaries if c.get("aux_passed")),
            "full_pass": sum(1 for c in summaries if c.get("full_pass")),
            "byte_equal": sum(1 for c in summaries if c.get("byte_equal")),
            "reference_passes": total_passes,
            "reference_pages": total_pages,
            "candidate_passes_measured": sum(c.get("engine_passes") or 0 for c in summaries),
            "candidate_pages_measured": sum(c.get("candidate_pages") or 0 for c in summaries),
            "status_counts": dict(statuses),
        },
        "immutability": {"reference_manifest_before": before_manifest,
                         "prior_recheck_raw_before": old_raw_before,
                         "prior_recheck_raw_after": old_raw_check(),
                         "prior_recheck_evidence_before": old_evidence_before,
                         "prior_recheck_evidence_after": old_evidence_after,
                         "prior_recheck_evidence_unchanged":
                             old_evidence_before == old_evidence_after,
                         "reference_raw_manifest_unchanged": True},
        "cases": summaries,
    }
    return report


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--ids", nargs="*", default=SELECTED)
    parser.add_argument("--preflight-only", action="store_true")
    parser.add_argument("--deadline-utc", default=None)
    args = parser.parse_args()
    if args.ids != SELECTED:
        raise SystemExit(f"this run is locked to exactly {SELECTED}")
    os.environ.setdefault("TMPDIR", "/var/tmp")
    output = args.output
    output.mkdir(parents=True, exist_ok=True)
    started = utc()
    old_before = old_evidence_hashes()
    old_raw_before = old_raw_check()
    if not old_raw_before["passed"]:
        raise SystemExit(f"prior 581-file raw evidence failed before run: {old_raw_before}")
    engine = verify_engine()
    source_runtime = source_runtime_proof()
    before_manifest = raw_manifest_check()
    if not before_manifest["passed"]:
        raise SystemExit(f"reference raw manifest failed before run: {before_manifest}")
    cases, preflight = load_cases()
    write_json(output / "engine.json", engine)
    write_json(output / "source-runtime.json", source_runtime)
    write_json(output / "preflight.json", preflight)
    write_json(output / "run-lock.json", {
        "schema_version": 1, "created_utc": utc(), "engine": engine,
        "source_runtime": source_runtime, "preflight": preflight,
        "reference_manifest_before": before_manifest,
        "prior_recheck_raw_before": old_raw_before,
        "prior_recheck_evidence_before": old_before,
        "selected": [{k: (str(v) if isinstance(v, Path) else v)
                      for k, v in case.items()
                      if k not in {"reference_aux_snapshots", "reference_final_aux",
                                   "reference_external_outputs", "reference_engine_logs",
                                   "reference_external_commands"}}
                     for case in cases],
        "reference_aux_snapshot_sha256": {
            case["id"]: [{"pass": snapshot["pass"],
                          "sha256": {name: value["sha256"]
                                     for name, value in snapshot["files"].items()}}
                         for snapshot in case["reference_aux_snapshots"]]
            for case in cases},
        "reference_external_sha256": {
            case["id"]: {str(number): {name: value["sha256"]
                                      for name, value in files.items()}
                         for number, files in case["reference_external_outputs"].items()}
            for case in cases},
    })
    print(f"preflight: {preflight['counts']} engine={engine['engine_tree_sha256'][:12]} "
          f"binary={engine['binary_sha256'][:12]}", flush=True)
    if args.preflight_only:
        write_json(output / "postflight.json", {
            "utc": utc(), "reference_manifest_after": raw_manifest_check(),
            "prior_recheck_raw_after": old_raw_check(),
            "prior_recheck_evidence_after": old_evidence_hashes(),
            "preflight_only": True})
        return 0
    deadline = None
    if args.deadline_utc:
        deadline = datetime.strptime(args.deadline_utc, "%Y-%m-%dT%H:%M:%SZ").replace(
            tzinfo=timezone.utc)
    for case in cases:
        if deadline and datetime.now(timezone.utc) >= deadline:
            print(f"{case['id']}: not started, deadline reached", flush=True)
            continue
        run_case(case, output, args.timeout)
    diagnostics = {}
    for case in cases:
        path = output / "cases" / case["id"] / "case.json"
        if path.exists():
            record = diagnose_aux(json.loads(path.read_text()), output)
            if record:
                diagnostics[case["id"]] = record
    after_manifest = raw_manifest_check()
    old_after = old_evidence_hashes()
    report = aggregate(output, cases, preflight, source_runtime, engine, started,
                       old_before, old_after, before_manifest, old_raw_before)
    report["immutability"]["reference_manifest_after"] = after_manifest
    report["immutability"]["reference_raw_manifest_unchanged"] = (
        before_manifest == after_manifest and after_manifest["passed"])
    report["diagnostics"] = diagnostics
    write_json(output / "results.json", report)
    write_json(output / "postflight.json", {
        "utc": utc(), "reference_manifest_after": after_manifest,
        "prior_recheck_raw_after": old_raw_check(),
        "prior_recheck_evidence_after": old_after,
        "reference_unchanged": before_manifest == after_manifest,
        "prior_recheck_evidence_unchanged": old_before == old_after,
        "results": str(output / "results.json")})
    print(json.dumps(report["counts"], indent=1), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
