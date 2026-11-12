#!/usr/bin/env python3
"""Report-local reference inventory for the stage-2 corpus expansion.

Reference-only: downloads pinned official arXiv sources, extracts them with the
existing public texbench helpers, and compiles the pristine main input with the
pinned pdfLaTeX reference.  It never runs the native engine, edits a source,
or changes the harness.  Raw archives/trees/PDFs/logs stay outside git.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import socket
import sys
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import REFERENCE, BuildError, build, environment  # noqa: E402
from texbench.corpus import CorpusError, extract_source, find_main, tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402

CANDIDATES = ROOT / "docs/trial/corpus-expansion-stage1-2026-11-13/candidates.json"
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13")
LOCK = HERE / "source-lock.json"
RESULTS = HERE / "reference-results.json"
UA = "texbench-stage2/0.1 (LaTeX compatibility research; reference-only)"
MAX_ARCHIVE = 20 * 1024 * 1024


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_lock() -> dict:
    if LOCK.exists():
        return json.loads(LOCK.read_text())
    return {"schema_version": 1, "generated_utc": utc(),
            "selection_policy": ("New, distinct, non-duplicate real pdfLaTeX documents from the "
                                 "stage-1 80-entry metadata inventory (five catalogued subject "
                                 "groups), selected by subject/dependency breadth before any "
                                 "source download or compilation; no native engine run or "
                                 "success-based cherry-picking."),
            "items": []}


def save_lock(lock: dict) -> None:
    lock["generated_utc"] = utc()
    lock["counts"] = counts(lock)
    LOCK.write_text(json.dumps(lock, indent=1) + "\n")


def counts(lock: dict) -> dict:
    items = lock["items"]
    ready = sum(1 for x in items if x.get("status") == "reference_ready")
    return {"downloaded": len(items),
            "archive_pinned": sum(1 for x in items if x.get("archive_sha256")),
            "declared_pdflatex": sum(1 for x in items if x.get("declared_compiler") == "pdflatex"),
            "eligible_pdflatex_compiled": sum(
                1 for x in items if x.get("declared_compiler") == "pdflatex"
                and x.get("status") in ("reference_ready", "reference_unavailable")),
            "reference_compiled": ready, "reference_ready": ready,
            "reference_unavailable": sum(
                1 for x in items if x.get("status") == "reference_unavailable"),
            "excluded_not_pdflatex": sum(
                1 for x in items if x.get("status") == "excluded_not_pdflatex"),
            "inventory_not_compiled": sum(
                1 for x in items if x.get("status") == "inventory_only"),
            "native_not_run": len(items),
            "distinct_ready_including_stage1_21": ready + 21}


def item_by_id(lock: dict, ident: str) -> dict:
    for item in lock["items"]:
        if item["id"] == ident:
            return item
    raise SystemExit(f"unknown item: {ident}")


def candidates() -> dict[str, dict]:
    return {x["id"]: x for x in json.loads(CANDIDATES.read_text())["items"]}


def get(url: str, limit: int | None = None) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(request, timeout=90) as response:
        data = response.read((limit + 1) if limit else None)
    if limit and len(data) > limit:
        raise ValueError("response exceeds size limit")
    return data


def fetch(ids: list[str], delay: float) -> None:
    lock, catalog = load_lock(), candidates()
    known = {x["id"] for x in lock["items"]}
    for index, ident in enumerate(ids):
        if ident not in catalog:
            raise SystemExit(f"not in stage-1 inventory: {ident}")
        entry = catalog[ident]
        if ident in known:
            print(f"{ident}: already pinned")
            continue
        if index:
            time.sleep(delay)
        url = entry["source_url"]
        archive = CACHE / "downloads" / f"{ident}.source"
        source = CACHE / "sources" / ident
        item = {"id": ident, "kind": "arxiv", "arxiv": entry["arxiv"],
                "revision": entry["revision"], "title": entry["title"],
                "category": None, "license": None, "license_url": None,
                "source_url": url, "archive_path": str(archive),
                "source_path": str(source), "archive_bytes": None,
                "archive_sha256": None, "filetree_sha256": None, "main_tex": None,
                "class": None, "dependencies": [], "features": [],
                "status": "inventory_only", "reason": None, "error_excerpt": None,
                "native_status": "not_run"}
        try:
            data = get(url, MAX_ARCHIVE + 1)
            archive.parent.mkdir(parents=True, exist_ok=True)
            archive.write_bytes(data)
            item["archive_bytes"] = len(data)
            item["archive_sha256"] = hashlib.sha256(data).hexdigest()
            if source.exists():
                shutil.rmtree(source)
            extract_source(data, source)
            item["filetree_sha256"] = tree_digest(source)
            try:
                item["main_tex"] = find_main(source)
            except CorpusError as exc:
                item["status"] = "reference_unavailable"
                item["reason"] = "main_input_not_unique"
                item["error_excerpt"] = str(exc)[:1500]
            print(f"{ident}: {item['archive_bytes']}B {item['main_tex']}")
        except Exception as exc:  # network, size, archive safety
            item["status"] = "reference_unavailable"
            item["reason"] = "source_fetch_or_extract_failed"
            item["error_excerpt"] = f"{type(exc).__name__}: {exc}"[:1500]
            print(f"{ident}: FETCH FAILED {item['error_excerpt'][:120]}")
        lock["items"].append(item)
        save_lock(lock)


def metadata(ids: list[str], delay: float) -> None:
    lock = load_lock()
    for index, ident in enumerate(ids):
        item = item_by_id(lock, ident)
        if index:
            time.sleep(delay)
        try:
            html = get(f"https://arxiv.org/abs/{item['revision']}").decode("utf-8", "replace")
            subject = re.search(r'primary-subject">([^<]+)', html)
            if subject:
                raw = subject.group(1).strip()
                match = re.search(r"\(([^)]+)\)", raw)
                item["category"] = match.group(1) if match else raw
            license_block = re.search(
                r'<div class="abs-license">\s*<a href="([^"]+)"[^>]*>(.*?)</a>', html, re.S)
            if license_block:
                url = license_block.group(1)
                text = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "",
                                                  license_block.group(2))).strip()
                item["license_url"] = url
                match = re.search(r"creativecommons\.org/licenses/([a-z-]+)/([0-9.]+)", url)
                if match:
                    item["license"] = f"CC-{match.group(1).upper()}-{match.group(2)}"
                elif "nonexclusive-distrib" in url:
                    item["license"] = "arXiv-nonexclusive-distrib-1.0"
                elif "assumed-1991-2003" in url:
                    item["license"] = "arXiv-assumed-1991-2003"
                else:
                    item["license"] = url if text in ("", "view license") else text
            print(f"{ident}: {item['category']} {item['license']}")
        except Exception as exc:
            item["license"] = item.get("license") or "unverified: abs page fetch failed"
            item["error_excerpt"] = ((item.get("error_excerpt") or "") +
                                     f"\nmetadata: {type(exc).__name__}: {exc}")[:1500]
            print(f"{ident}: METADATA FAILED {exc}")
        save_lock(lock)


def scan_source(source: Path, main: str) -> tuple[str, list[str], list[str]]:
    text = (source / main).read_text(errors="replace")
    cls = re.search(r"\\documentclass(?:\[[^\]]*\])?\{([^}]+)\}", text)
    packages = set()
    for tex in source.rglob("*.tex"):
        body = tex.read_text(errors="replace")
        packages.update(re.findall(r"\\(?:usepackage|RequirePackage)(?:\[[^\]]*\])?\{([^}]+)\}", body))
    deps = sorted({cls.group(1).strip() if cls else "unknown"} |
                  {p.strip() for group in packages for p in group.split(",")})
    features = []
    checks = [("figures", r"\\includegraphics|\\begin\{figure"), ("tables", r"\\begin\{(?:tabular|table|longtable)"),
              ("bibliography", r"\\bibliography|\\printbibliography|\\begin\{thebibliography"),
              ("math", r"\\begin\{(?:equation|align|gather)|\\\["), ("tikz", r"\\begin\{tikzpicture\}"),
              ("hyperlinks", r"\\href|\\hyperref"), ("theorems", r"\\newtheorem|\\begin\{theorem\}"),
              ("algorithms", r"\\begin\{algorithm"), ("colors", r"\\textcolor|\\color\{")]
    for name, pattern in checks:
        if re.search(pattern, text):
            features.append(name)
    return (cls.group(1).strip() if cls else "unknown"), deps, features


def classify(error: str) -> str:
    low = error.lower()
    checks = [("missing_bib_database", "couldn't open database file"),
              ("missing_bibtex_style", "couldn't open style file"),
              ("missing_babel_french_language", "unknown option 'french'"),
              ("bibliography_style_conflict", "not compatible with author-year citations"),
              ("missing_package_bbm", "bbm.sty"),
              ("eps_requires_conversion_without_shell_escape", "eps-converted-to"),
              ("package_definition_conflict", "already defined"),
              ("missing_class_or_package", "file `"),
              ("missing_class_or_package", "not found"),
              ("timeout", "timed out"),
              ("unresolved_references_or_citations", "unresolved"),
              ("auxiliary_files_did_not_converge", "did not converge")]
    for reason, needle in checks:
        if needle in low:
            return reason
    return "reference_compile_error"


def compile_cases(ids: list[str], timeout: float, max_passes: int) -> None:
    lock = load_lock()
    results = json.loads(RESULTS.read_text()) if RESULTS.exists() else {
        "schema_version": 1, "generated_utc": utc(), "reference": {
            "command": REFERENCE, "binary": shutil.which("pdflatex"),
            "binary_sha256": sha256(Path(shutil.which("pdflatex")).resolve()),
            "version": os.popen("pdflatex --version").read().splitlines()[0],
            "environment": {k: environment().get(k) for k in
                            ("SOURCE_DATE_EPOCH", "FORCE_SOURCE_DATE", "TZ", "LC_ALL", "TMPDIR")}},
        "cases": []}
    done = {x["id"] for x in results["cases"]}
    for ident in ids:
        if ident in done:
            print(f"{ident}: already compiled")
            continue
        item = item_by_id(lock, ident)
        case = {"id": ident, "suite": "stage2", "source": Path(item["source_path"]),
                "main": item["main_tex"], "features": []}
        base = CACHE / "reference-work" / ident
        entry = {"id": ident, "timeout_seconds": timeout, "max_passes": max_passes,
                 "status": "not_run", "native_status": "not_run"}
        try:
            if not item.get("main_tex"):
                raise CorpusError(item.get("error_excerpt") or "no unique main input")
            item["class"], item["dependencies"], item["features"] = scan_source(
                Path(item["source_path"]), item["main_tex"])
            if base.exists():
                shutil.rmtree(base)
            base.mkdir(parents=True)
            entry["preparation"] = prepare(case, base / "prepared", timeout=timeout,
                                           variant="unmodified")
            work = base / "work"
            shutil.copytree(base / "prepared", work)
            info = build(REFERENCE, item["main_tex"], work, timeout=timeout,
                         max_passes=max_passes, run_tools=True)
            pdf = work / (Path(item["main_tex"]).stem + ".pdf")
            pages = None
            try:
                import fitz
                with fitz.open(pdf) as doc:
                    pages = doc.page_count
            except Exception:
                pass
            external = [{"tool": c["tool"], "argv": c["argv"], "pass": c["pass"]}
                        for c in info.get("external_commands", [])]
            entry.update({
                "status": "reference_ready", "passes": info["passes"],
                "converged": info["converged"], "pages": pages,
                "pdf": str(pdf), "pdf_sha256": sha256(pdf),
                "auxiliary_sha256": info["auxiliary_sha256"],
                "aux_snapshots": [{"pass": s["pass"], "sha256": s["sha256"]}
                                  for s in info["snapshots"]],
                "external_commands": external,
                "external_outputs": [{"pass": p, "files": {n: hashlib.sha256(d).hexdigest()
                                                             for n, d in files.items()}}
                                     for p, files in sorted(info["external_outputs"].items())
                                     if files],
                "warnings": info.get("warnings", [])[:20],
                "reference_log": str(work / f"engine-pass-{info['passes']}.txt"),
                "reason": None, "error_excerpt": None})
            item["status"] = "reference_ready"
            item["reason"] = None
            item["error_excerpt"] = None
            print(f"{ident}: READY {pages}p {info['passes']}pass "
                  f"{len(external)}tool {entry['pdf_sha256'][:12]}")
        except (BuildError, CorpusError, ValueError, OSError) as exc:
            message = str(exc)
            entry.update({"status": "reference_unavailable",
                          "reason": classify(message),
                          "error_excerpt": message[-4000:]})
            item["status"] = "reference_unavailable"
            item["reason"] = entry["reason"]
            item["error_excerpt"] = message[-1500:]
            print(f"{ident}: UNAVAILABLE {entry['reason']}")
        results["cases"].append(entry)
        item["reference"] = {k: entry.get(k) for k in
                             ("status", "reason", "passes", "converged", "pages",
                              "pdf_sha256", "auxiliary_sha256", "external_commands")}
        item["reference_work"] = str(base)
        RESULTS.write_text(json.dumps(results, indent=1) + "\n")
        save_lock(lock)


def verify() -> None:
    lock = load_lock()
    for item in lock["items"]:
        archive = Path(item["archive_path"])
        if not item.get("archive_sha256"):
            print(f"{item['id']}: no archive ({item.get('reason')})")
            continue
        assert archive.is_file(), item["id"]
        assert sha256(archive) == item["archive_sha256"], item["id"]
        source = Path(item["source_path"])
        assert tree_digest(source) == item["filetree_sha256"], item["id"]
        print(f"{item['id']}: archive+tree ok")


def replay(ident: str, timeout: float) -> None:
    lock = load_lock()
    item = item_by_id(lock, ident)
    if item.get("status") != "reference_ready":
        raise SystemExit(f"{ident} is not reference-ready")
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    base = CACHE / f"replay-{stamp}" / ident
    base.mkdir(parents=True)
    case = {"id": ident, "suite": "stage2", "source": Path(item["source_path"]),
            "main": item["main_tex"], "features": []}
    prepare(case, base / "prepared", timeout=timeout, variant="unmodified")
    work = base / "work"
    shutil.copytree(base / "prepared", work)
    info = build(REFERENCE, item["main_tex"], work, timeout=timeout, max_passes=4,
                 run_tools=True)
    pdf = work / (Path(item["main_tex"]).stem + ".pdf")
    got = {"passes": info["passes"], "pdf_sha256": sha256(pdf),
           "auxiliary_sha256": info["auxiliary_sha256"]}
    expected = {"passes": item["reference"]["passes"],
                "pdf_sha256": item["reference"]["pdf_sha256"],
                "auxiliary_sha256": item["reference"]["auxiliary_sha256"]}
    assert got == expected, (got, expected)
    print(f"{ident}: replay identical {got['passes']}pass {got['pdf_sha256']}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["fetch", "metadata", "compile", "verify", "replay", "show"])
    parser.add_argument("ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--max-passes", type=int, default=4)
    parser.add_argument("--delay", type=float, default=3)
    args = parser.parse_args()
    if args.mode == "fetch":
        fetch(args.ids, args.delay)
    elif args.mode == "metadata":
        metadata(args.ids, args.delay)
    elif args.mode == "compile":
        compile_cases(args.ids, args.timeout, args.max_passes)
    elif args.mode == "verify":
        verify()
    elif args.mode == "replay":
        replay(args.ids[0], args.timeout)
    else:
        print(json.dumps(counts(load_lock()), indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
