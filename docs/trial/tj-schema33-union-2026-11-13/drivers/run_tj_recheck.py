#!/usr/bin/env python3
"""Fresh source-only replay of the three remaining TJ-array targets.

Runs exactly 2611.14492, 2611.14514 and 2611.14032 with the public
``texbench`` prepare/build/compare helpers, the locked reference pass schedule
and the immutable external outputs.  Every pass snapshot is compared with the
reference over the complete public ``AUX_SUFFIXES`` set; the unchanged strict
PDF comparer checks the gate and target.  Reference artifacts are verified,
never recompiled.  Raw candidate evidence stays outside git.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = Path('/home/philip/.t3/worktrees/latex-rs/t3-4570e39a')
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import AUX_SUFFIXES, BuildError, build  # noqa: E402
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
OUTPUT = Path("/home/philip/.cache/latex-rs-build-tmp/merge-tj-union-2026-11-13/tj")
BINARY = Path("/home/philip/.t3/worktrees/latex-rs/t3-4570e39a/target/debug/lrs-vm")
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt")
BINARY_SHA256 = "5b9982ef420c0ee0c5b089c7605b5c88998bbdfa31f7b9aee4c9ff57af65d692"
FORMAT_SHA256 = "c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96"
TESTED_ENGINE_COMMIT = "b7a3036f4a06ff27e76ebdb419053cf433fc3f6a"
SELECTED = ["arxiv-2611.14492", "arxiv-2611.14514", "arxiv-2611.14032"]
EXPECTED_PASSES = {"arxiv-2611.14492": 4, "arxiv-2611.14514": 3,
                   "arxiv-2611.14032": 3}
EXPECTED_PAGES = {"arxiv-2611.14492": 27, "arxiv-2611.14514": 55,
                  "arxiv-2611.14032": 39}
ENGINE_PATHS = ["crates/lrs-vm/src", "crates/lrs-kpse/src", "vendor", "Cargo.toml", "Cargo.lock"]
EXPECTED = {
    SOURCE_LOCK: "cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51",
    REFERENCE_RESULTS: "f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732",
    STAGE3_COMMANDS: "6e214bb6c64d3b259ee139115c607cfbd2bf68991dd340ee0ed925412639e0c8",
    STAGE3_INVENTORY: "f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5",
    REF_CACHE / "logs/raw-sha256.txt": "b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f",
}
ENGINE = [str(BINARY), "-no-shell-escape", f"-fmt={FORMAT}",
          "-interaction=nonstopmode", "{main}"]
ENVIRONMENT = {"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
               "TZ": "UTC", "LC_ALL": "C", "TMPDIR": "/var/tmp"}


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=1) + "\n")


def git(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True,
                          text=True, check=True)


def tree_digest_for(rev: str, paths: list[str]) -> tuple[str, int]:
    listing = [line for line in git("ls-tree", "-r", "--full-tree", rev, "--",
                                    *paths).stdout.splitlines() if line.strip()]
    return digest("\n".join(listing).encode()), len(listing)


def verify_engine() -> dict:
    head = git("rev-parse", "HEAD").stdout.strip()
    if head != TESTED_ENGINE_COMMIT:
        raise SystemExit(f"tested head changed: {head} != {TESTED_ENGINE_COMMIT}")
    if sha256(BINARY) != BINARY_SHA256:
        raise SystemExit("binary hash changed")
    if sha256(FORMAT) != FORMAT_SHA256:
        raise SystemExit("format hash changed")
    header = FORMAT.read_bytes()[:12]
    if header[:8] != b"LRSFMT01" or int.from_bytes(header[8:12], "little") != 33:
        raise SystemExit("format magic/schema changed")
    engine_tree, entries = tree_digest_for(head, ENGINE_PATHS)
    template, label = resolve_candidate("vm", engine=ENGINE)
    if template != ENGINE or label != "vm":
        raise SystemExit("resolve_candidate changed the candidate argv")
    return {"binary": str(BINARY), "binary_sha256": BINARY_SHA256,
            "binary_bytes": BINARY.stat().st_size,
            "format": str(FORMAT), "format_sha256": FORMAT_SHA256,
            "format_bytes": FORMAT.stat().st_size,
            "format_magic": header[:8].decode(), "format_schema": 33,
            "engine_argv": template, "candidate_label": label,
            "candidate_adapter": "texbench.runner.resolve_candidate",
            "shell_policy": "explicit -no-shell-escape; no external tool run by candidate",
            "trial_head": head, "tested_engine_commit": TESTED_ENGINE_COMMIT,
            "engine_tree_sha256": engine_tree, "engine_tree_entries": entries,
            "environment": ENVIRONMENT}


def load_cases() -> list[dict]:
    for path, expected in EXPECTED.items():
        actual = sha256(path)
        if actual != expected:
            raise SystemExit(f"immutable artifact hash mismatch: {path} {actual}")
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
            raise SystemExit(f"{ident}: reference preparation not pristine")
        if case["passes"] != EXPECTED_PASSES[ident] or case["pages"] != EXPECTED_PAGES[ident]:
            raise SystemExit(f"{ident}: locked schedule changed")
        snapshots = [{
            "pass": record["pass"],
            "files": {name: {"bytes": value["bytes"], "sha256": value["sha256"],
                             "path": value["path"]}
                      for name, value in sorted(record["auxiliary"].items())}}
            for record in case["passes_detail"]]
        external = {int(number): {name: {"bytes": value["bytes"],
                                         "sha256": value["sha256"],
                                         "path": value["path"]}
                                  for name, value in sorted(files.items())}
                    for number, files in case.get("external_outputs", {}).items()}
        base = REF_CACHE / "reference-work" / ident
        cases.append({
            "id": ident, "source": Path(item["source_path"]),
            "main": item["main_tex"], "class": item["class"],
            "source_tree_sha256": item["filetree_sha256"],
            "prepared_tree_sha256": item["preparation"]["prepared_tree_sha256"],
            "archive": Path(item["archive_path"]),
            "archive_sha256": item["archive_sha256"], "archive_bytes": item["archive_bytes"],
            "reference_prepared": base / "prepared", "reference_work": base / "work",
            "reference_pdf": Path(case["pdf"]),
            "reference_pdf_sha256": case["pdf_sha256"],
            "reference_pdf_bytes": case["pdf_bytes"],
            "passes": case["passes"], "reference_pages": case["pages"],
            "reference_aux_snapshots": snapshots,
            "reference_external_commands": case.get("external_commands", []),
            "reference_external_outputs": external,
        })
    total_passes = sum(c["passes"] for c in cases)
    total_pages = sum(c["reference_pages"] for c in cases)
    if (total_passes, total_pages) != (10, 121):
        raise SystemExit(f"locked totals changed: {total_passes}/{total_pages}")
    return cases


def verify_reference_case(case: dict) -> dict:
    if tree_digest(case["source"]) != case["source_tree_sha256"]:
        raise SystemExit(f"{case['id']}: pinned source changed")
    if tree_digest(case["reference_prepared"]) != case["prepared_tree_sha256"]:
        raise SystemExit(f"{case['id']}: retained reference prepared tree changed")
    if sha256(case["archive"]) != case["archive_sha256"]:
        raise SystemExit(f"{case['id']}: pinned archive changed")
    if sha256(case["reference_pdf"]) != case["reference_pdf_sha256"]:
        raise SystemExit(f"{case['id']}: reference PDF changed")
    checked = 0
    for snapshot in case["reference_aux_snapshots"]:
        for name, record in snapshot["files"].items():
            path = Path(record["path"])
            if not path.is_file() or sha256(path) != record["sha256"]:
                raise SystemExit(f"{case['id']}: reference aux p{snapshot['pass']} {name} changed")
            checked += 1
    for number, files in case["reference_external_outputs"].items():
        for name, record in files.items():
            path = Path(record["path"])
            if not path.is_file() or sha256(path) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external p{number} {name} changed")
            checked += 1
    return {"source": case["source_tree_sha256"], "prepared": case["prepared_tree_sha256"],
            "archive": case["archive_sha256"],
            "reference_pdf": case["reference_pdf_sha256"],
            "reference_aux_files_checked": checked}


def external_bytes(case: dict) -> tuple[dict[int, dict[str, bytes]], list[dict]]:
    installed, manifest = {}, []
    for number, files in sorted(case["reference_external_outputs"].items()):
        installed[number] = {}
        for name, record in files.items():
            data = Path(record["path"]).read_bytes()
            if digest(data) != record["sha256"]:
                raise SystemExit(f"{case['id']}: external p{number} {name} changed")
            installed[number][name] = data
            manifest.append({"pass": number, "file": name,
                             "sha256": record["sha256"], "bytes": len(data)})
    return installed, manifest


def aux_in_tree(tree: Path) -> dict[str, bytes]:
    return {p.relative_to(tree).as_posix(): p.read_bytes()
            for p in sorted(tree.rglob("*"))
            if p.is_file() and p.suffix in AUX_SUFFIXES}


def run_case(case: dict, output: Path, timeout: float) -> dict:
    case_dir = output / "cases" / case["id"]
    if case_dir.exists():
        shutil.rmtree(case_dir)
    case_dir.mkdir(parents=True)
    started, clock = utc(), time.monotonic()
    verified = verify_reference_case(case)
    external, external_manifest = external_bytes(case)
    result = {"id": case["id"], "status": "not_run", "started_utc": started,
              "passes_locked": case["passes"], "reference_pages": case["reference_pages"],
              "main": case["main"], "class": case["class"],
              "source": str(case["source"]),
              "source_tree_sha256": case["source_tree_sha256"],
              "prepared_tree_sha256": case["prepared_tree_sha256"],
              "archive_sha256": case["archive_sha256"],
              "reference_pdf": str(case["reference_pdf"]),
              "reference_sha256": case["reference_pdf_sha256"],
              "reference_bytes": case["reference_pdf_bytes"],
              "reference_aux_snapshots": [
                  {"pass": s["pass"],
                   "sha256": {n: v["sha256"] for n, v in s["files"].items()},
                   "bytes": {n: v["bytes"] for n, v in s["files"].items()}}
                  for s in case["reference_aux_snapshots"]],
              "external_installed": external_manifest}
    write_json(case_dir / "input.json", result)
    phase = "prepare"
    try:
        prepared = case_dir / "prepared"
        preparation = prepare({"id": case["id"], "suite": "stage3-arxiv",
                               "source": case["source"], "main": case["main"]},
                              prepared, timeout=timeout, variant="unmodified")
        if preparation["prepared_tree_sha256"] != case["source_tree_sha256"]:
            raise RuntimeError("prepared tree differs from pristine source")
        if (preparation["compile_fixes"] or preparation["converted_eps"]
                or preparation["replacements"] or preparation["latin_modern_injected"]):
            raise RuntimeError(f"unexpected preparation edits: {preparation}")
        result["preparation"] = preparation
        candidate = case_dir / "candidate"
        shutil.copytree(prepared, candidate)
        phase = "source-only check"
        initial_aux = aux_in_tree(candidate)
        source_aux = aux_in_tree(case["source"])
        if initial_aux != source_aux:
            raise RuntimeError("candidate contains non-source auxiliary bytes before pass 1")
        result["source_only"] = {
            "source_owned_aux": sorted(source_aux),
            "candidate_initial_aux": sorted(initial_aux),
            "output_pdf_seed": (candidate / (Path(case["main"]).stem + ".pdf")).exists()}
        phase = "candidate"
        build_started = time.time()
        info = build(ENGINE, case["main"], candidate, timeout=timeout,
                     passes=case["passes"], external=external, run_tools=False)
        result["engine_exit"] = 0
        result["engine_passes"] = info["passes"]
        result["candidate_pdf"] = str(candidate / info["pdf"])
        result["candidate_sha256"] = sha256(candidate / info["pdf"])
        result["candidate_bytes"] = (candidate / info["pdf"]).stat().st_size
        result["candidate_external_tool_runs"] = info.get("external_commands", [])
        result["candidate_warnings_count"] = len(info.get("warnings", []))
        # Per-pass walltime is derived from the pass logs' mtimes; total is exact.
        logs = [candidate / f"engine-pass-{n}.txt" for n in range(1, info["passes"] + 1)]
        stamps = [p.stat().st_mtime for p in logs]
        result["pass_walltimes_seconds"] = [
            round(stamps[i] - (stamps[i - 1] if i else build_started), 3)
            for i in range(len(stamps))]
        result["elapsed_seconds_total"] = round(time.monotonic() - clock, 3)
        errors = []
        for number in range(1, info["passes"] + 1):
            for line in logs[number - 1].read_text(errors="replace").splitlines():
                stripped = line.strip()
                if (stripped.startswith("!") or "Emergency stop" in line
                        or "Fatal error occurred" in line
                        or stripped.startswith("Runaway argument")):
                    errors.append({"pass": number, "line": stripped[:400]})
        result["tex_error_count"] = len(errors)
        result["tex_errors_first"] = errors[:10]
        evidence = []
        for snapshot in info["snapshots"]:
            number = snapshot["pass"]
            stored = {}
            for name, data in sorted(snapshot["files"].items()):
                path = case_dir / "aux" / "candidate" / f"pass-{number}" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
                stored[name] = {"bytes": len(data), "sha256": digest(data), "path": str(path)}
            reference = case["reference_aux_snapshots"][number - 1]["files"]
            ref_stored = {}
            for name, record in sorted(reference.items()):
                data = Path(record["path"]).read_bytes()
                if digest(data) != record["sha256"]:
                    raise SystemExit(f"{case['id']}: reference aux p{number} {name} changed")
                path = case_dir / "aux" / "reference" / f"pass-{number}" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
                ref_stored[name] = {"bytes": record["bytes"], "sha256": record["sha256"],
                                    "path": str(path)}
            evidence.append({"pass": number, "candidate": stored, "reference": ref_stored})
        write_json(case_dir / "aux-index.json", {
            "passes": evidence, "suffixes": sorted(AUX_SUFFIXES)})
        pass_results, differences = [], []
        for index in range(case["passes"]):
            reference = evidence[index]["reference"]
            cand = evidence[index]["candidate"]
            missing = sorted(set(reference) - set(cand))
            extra = sorted(set(cand) - set(reference))
            changed = sorted(n for n in set(reference) & set(cand)
                             if reference[n]["sha256"] != cand[n]["sha256"])
            pass_results.append({
                "pass": index + 1,
                "reference_files": sorted(reference),
                "candidate_files": sorted(cand),
                "missing": missing, "extra": extra, "changed": changed,
                "exact_suffix_presence": not missing and not extra,
                "hashes_equal": not changed})
            for kind, names in (("missing", missing), ("extra", extra), ("changed", changed)):
                for name in names:
                    differences.append({"pass": index + 1, "file": name, "kind": kind})
        final_candidate = evidence[-1]["candidate"]
        final_reference = evidence[-1]["reference"]
        final_equal = (set(final_candidate) == set(final_reference)
                       and all(final_candidate[name]["sha256"] == final_reference[name]["sha256"]
                               and final_candidate[name]["bytes"] == final_reference[name]["bytes"]
                               for name in final_candidate))
        auxiliary = {"passed": not differences and final_equal,
                     "difference_count": len(differences),
                     "differences": differences[:100],
                     "pass_results": pass_results,
                     "final_aux_bytes_equal": final_equal,
                     "suffixes": sorted(AUX_SUFFIXES)}
        result["auxiliary"] = auxiliary
        result["every_pass_all_suffix_exact"] = auxiliary["passed"]
        result["aux_match_by_pass"] = [p["exact_suffix_presence"] and p["hashes_equal"]
                                       for p in pass_results]
        result["candidate_aux_snapshots"] = [
            {"pass": s["pass"],
             "sha256": {n: v["sha256"] for n, v in s["candidate"].items()},
             "bytes": {n: v["bytes"] for n, v in s["candidate"].items()}}
            for s in evidence]
        installed_present = all(
            info["snapshots"][number - 1]["files"].get(name) == data
            for number, files in external.items() for name, data in files.items())
        result["external_install_evidence"] = {
            "passes": sorted(n for n, f in external.items() if f),
            "files": external_manifest,
            "installed_bytes_present_in_same_pass_snapshot": installed_present,
            "protocol": "public texbench.build installs the locked bytes after each "
                        "locked pass and before that pass auxiliary snapshot; run_tools=False"}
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
        first_target = next((p for p in comparison.get("target_pages", [])
                             if not p.get("identical")), None)
        result["first_target_divergence"] = ({k: first_target.get(k) for k in
            ("page", "reference_tokens", "candidate_tokens", "first_different_byte")}
            if first_target else None)
        result["full_pass"] = bool(result["gate_pdf_passed"]
                                   and result["target_passed"] and auxiliary["passed"])
        if result["tex_error_count"]:
            result["status"] = "candidate_tex_error"
        elif not comparison.get("candidate_pages"):
            result["status"] = "candidate_invalid_pdf"
        else:
            result["status"] = "passed" if result["full_pass"] else "different"
    except BuildError as exc:
        result.update(status="candidate_error", error=str(exc)[-6000:],
                      candidate_log=str(exc.log) if exc.log else None)
    except Exception as exc:
        result.update(status=f"{phase.replace(' ', '_')}_error",
                      error=f"{type(exc).__name__}: {exc}"[-6000:])
    finally:
        result["finished_utc"] = utc()
        result["post_source_tree_sha256"] = tree_digest(case["source"])
        result["source_unchanged"] = result["post_source_tree_sha256"] == case["source_tree_sha256"]
        result["post_reference_pdf_sha256"] = sha256(case["reference_pdf"])
        result["reference_unchanged"] = (result["post_reference_pdf_sha256"]
                                         == case["reference_pdf_sha256"])
        write_json(case_dir / "case.json", result)
        print(f"{case['id']}: {result['status']} gate={result.get('gate_passed')} "
              f"target={result.get('target_passed')} aux={result.get('auxiliary', {}).get('passed')} "
              f"{result.get('elapsed_seconds_total')}s", flush=True)
    return result


def manifest(output: Path) -> dict:
    path = output / "raw-sha256.txt"
    lines = []
    count = 0
    for file in sorted(output.rglob("*")):
        if not file.is_file() or file == path:
            continue
        lines.append(f"{sha256(file)}  {file.relative_to(output).as_posix()}")
        count += 1
    path.write_text("\n".join(lines) + "\n")
    return {"files": count, "self_entries": 0, "manifest_sha256": sha256(path)}


def aggregate(cases: list[dict], engine: dict, started: str) -> dict:
    records = [json.loads((OUTPUT / "cases" / c["id"] / "case.json").read_text())
               for c in cases]
    summaries = []
    for case, record in zip(cases, records):
        summaries.append({k: record.get(k) for k in (
            "id", "status", "class", "passes_locked", "reference_pages",
            "candidate_pages", "gate_pdf_passed", "gate_passed", "target_passed",
            "near_passed", "visual_exact", "structure_exact", "byte_equal",
            "every_pass_all_suffix_exact", "aux_match_by_pass", "auxiliary",
            "external_install_evidence", "engine_exit", "engine_passes",
            "candidate_sha256", "candidate_bytes", "reference_sha256",
            "reference_bytes", "candidate_warnings_count", "tex_error_count",
            "pass_walltimes_seconds", "elapsed_seconds_total", "first_target_divergence",
            "source_only", "preparation", "source_unchanged", "reference_unchanged",
            "candidate_external_tool_runs", "error")})
        summaries[-1]["reference_bytes"] = case["reference_pdf_bytes"]
        summaries[-1]["candidate_pdf"] = record.get("candidate_pdf")
        summaries[-1]["candidate_log"] = (str(OUTPUT / "cases" / case["id"]
                                              / "candidate" / "engine-pass-4.txt")
                                          if case["passes"] == 4 else
                                          str(OUTPUT / "cases" / case["id"]
                                              / "candidate" / "engine-pass-3.txt"))
    total_passes = sum(c["passes"] for c in cases)
    total_pages = sum(c["reference_pages"] for c in cases)
    workaround = {
        "schema_version": 1, "started_utc": started, "finished_utc": utc(),
        "selection": {"ids": SELECTED, "count": len(cases)},
        "engine": engine,
        "environment": ENVIRONMENT,
        "reference_protocol": {
            "note": "immutable stage-3 pdfLaTeX 1.40.29 intake; verified, not rerun",
            "reference_cache": str(REF_CACHE),
            "source_lock_sha256": sha256(SOURCE_LOCK),
            "reference_results_sha256": sha256(REFERENCE_RESULTS),
            "raw_manifest_sha256": sha256(REF_CACHE / "logs/raw-sha256.txt"),
            "passes_total": total_passes, "pages_total": total_pages},
        "counts": {
            "selected": len(cases), "measured": len(records),
            "passed": sum(r["status"] == "passed" for r in records),
            "different": sum(r["status"] == "different" for r in records),
            "gate_pdf_pass": sum(bool(r.get("gate_pdf_passed")) for r in records),
            "gate_pass": sum(bool(r.get("gate_passed")) for r in records),
            "target_pass": sum(bool(r.get("target_passed")) for r in records),
            "every_pass_aux_pass": sum(bool(r.get("every_pass_all_suffix_exact"))
                                       for r in records),
            "full_pass": sum(bool(r.get("full_pass")) for r in records),
            "byte_equal": sum(bool(r.get("byte_equal")) for r in records),
            "candidate_passes_measured": sum(r.get("engine_passes") or 0 for r in records),
            "candidate_pages_measured": sum(r.get("candidate_pages") or 0 for r in records),
            "reference_passes": total_passes, "reference_pages": total_pages,
        },
        "cases": summaries,
    }
    write_json(OUTPUT / "results.json", workaround)
    return workaround


def main() -> int:
    os.environ.update(ENVIRONMENT)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    started = utc()
    engine = verify_engine()
    cases = load_cases()
    write_json(OUTPUT / "engine.json", engine)
    write_json(OUTPUT / "run-lock.json", {
        "created_utc": utc(), "engine": engine, "selected": SELECTED,
        "passes": EXPECTED_PASSES, "pages": EXPECTED_PAGES,
        "reference_aux_snapshot_sha256": {
            c["id"]: [{"pass": s["pass"],
                       "sha256": {n: v["sha256"] for n, v in s["files"].items()}}
                      for s in c["reference_aux_snapshots"]] for c in cases},
        "reference_external_sha256": {
            c["id"]: {str(n): {name: v["sha256"] for name, v in files.items()}
                      for n, files in c["reference_external_outputs"].items()}
            for c in cases}})
    for case in cases:
        run_case(case, OUTPUT, 120.0)
    report = aggregate(cases, engine, started)
    raw = manifest(OUTPUT)
    print(json.dumps({**report["counts"], "raw_manifest": raw}, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
