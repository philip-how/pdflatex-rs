#!/usr/bin/env python3
"""Report-local driver for the 2026-11-13 class-breadth reference intake.

Reference-only: stages a handful of official CTAN/installed published
examples, checks their bytes against the downloaded package archives, and
compiles them with the pinned pdfLaTeX through the unchanged public
texbench.prepare/build APIs.  It never runs the native engine, edits a
source, installs a package, or changes the harness.

Every-pass auxiliary bytes and external-tool outputs are copied under the
raw cache so a future native replay can use exactly what the reference saw.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
import texbench.build as tb  # noqa: E402
from texbench.build import REFERENCE, BuildError, build, environment  # noqa: E402
from texbench.corpus import CorpusError, tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402

CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13")
DOWNLOADS = CACHE / "downloads"
SOURCES = CACHE / "sources"
CASES = SOURCES / "cases"
WORK = CACHE / "reference-work"
LOGS = CACHE / "logs"
LOCK = HERE / "source-lock.json"
RESULTS = HERE / "reference-results.json"

TIMINGS: list[dict] = []
_ORIGINAL_EXECUTE = tb.execute


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def timed_execute(argv, cwd, log, timeout):
    started = time.perf_counter()
    try:
        _ORIGINAL_EXECUTE(argv, cwd, log, timeout)
    finally:
        TIMINGS.append({"argv": [str(x) for x in argv],
                        "seconds": round(time.perf_counter() - started, 6),
                        "log": Path(log).name})


tb.execute = timed_execute

PACKAGES = {
    "memoir": {"version": "3.8.4b", "revision": "77682", "license": "LPPL-1.3c",
               "url": "https://mirrors.ctan.org/macros/latex/contrib/memoir.zip",
               "archive": "memoir.zip",
               "sha256": "499473806af6463fffdff0604b4a0a3850cac2e905f17e7d7505f7eb9f5a07fe"},
    "moderncv": {"version": "2.6.1", "revision": "79618", "license": "LPPL-1.3c",
                 "url": "https://mirrors.ctan.org/macros/latex/contrib/moderncv.zip",
                 "archive": "moderncv.zip",
                 "sha256": "9b50ba5c8e7de1c55e1252eaa0126f498fea2cd2d18236aab146f9f21d01ad59"},
    "tufte-latex": {"version": "3.5.2", "revision": "77682", "license": "Apache-2.0",
                    "url": "https://mirrors.ctan.org/macros/latex/contrib/tufte-latex.zip",
                    "archive": "tufte-latex.zip",
                    "sha256": "15d398ca1b1063ca40b1f577bc558dd3395f11c1ad6a000b77a3a70b524e04c2"},
    "exam": {"version": "2.704", "revision": "77682", "license": "LPPL-1.3",
             "url": "https://mirrors.ctan.org/macros/latex/contrib/exam.zip",
             "archive": "exam.zip",
             "sha256": "25d5eea405fe1f039f614bcc75ad34d16649eefe52084a51bf7925fe19a6de5d"},
    "dinbrief": {"version": "2000/03/02 class (no CTAN cat-version)", "revision": "79618",
                 "license": "LPPL-1.1",
                 "url": "https://mirrors.ctan.org/macros/latex/contrib/dinbrief.zip",
                 "archive": "dinbrief.zip",
                 "sha256": "bff2dfb2679bc3f8dd03afe5ba181de341f8291dce09e8211575692c969672cd"},
    "g-brief": {"version": "4.0.3", "revision": "77050", "license": "LPPL-1.0",
                "url": "https://mirrors.ctan.org/macros/latex/contrib/g-brief.zip",
                "archive": "g-brief.zip",
                "sha256": "4670f7a74c6d3d860642393df94f03dba52a428aab9852ab041ac1b102d37491"},
    "akletter": {"version": "1.5i", "revision": "79618", "license": "LPPL-1.0",
                 "url": "https://mirrors.ctan.org/macros/latex/contrib/akletter.zip",
                 "archive": "akletter.zip",
                 "sha256": "7b2c32b1006ed91fcb8e0f91c435728fe6ed14e4a336ebec938e26bc984d70f1"},
    "koma-script": {"version": "3.49.2", "revision": "80700", "license": "LPPL-1.3c",
                    "url": "https://mirrors.ctan.org/macros/latex/contrib/koma-script.zip",
                    "archive": "koma-script.zip",
                    "sha256": "19afb4ecae4810f8b0cc7f9e3e259b7e790bcab7c235dff9af77125fda7ac1d0"},
    "europecv": {"version": "2025-05-14 class date", "revision": "79618", "license": "LPPL-1.3c",
                 "url": "https://mirrors.ctan.org/macros/latex/contrib/europecv.zip",
                 "archive": "europecv.zip",
                 "sha256": "e43b1c76729755b988770bfe288b7ef7fd2aa7e334edd616e2a74729e7ca1c0c"},
}

# Each item names the staged files and, where possible, the exact member of
# the official package archive.  Derived examples are exact line slices of a
# published .dtx and record that derivation; no document text is changed.
ITEMS = [
    {"id": "ctan-memoir-trims", "package": "memoir", "class": "memoir",
     "family": "book/long-form", "main": "trims-example.tex",
     "dependencies": ["memoir", "babel", "blindtext"],
     "features": ["trim marks", "page layout", "multiple pages", "blindtext"],
     "members": {"trims-example.tex": "memoir/doc-src/trims-example.tex"}},
    {"id": "ctan-moderncv-template", "package": "moderncv", "class": "moderncv",
     "family": "curriculum vitae", "main": "template.tex",
     "dependencies": ["moderncv", "geometry", "lmodern", "babel", "inputenc",
                      "fontenc", "hyperref", "fontawesome5"],
     "features": ["CV", "photo", "signature", "social icons", "BibTeX",
                  "two-column lists"],
     "members": {"template.tex": "moderncv/template.tex",
                 "picture.jpg": "moderncv/picture.jpg",
                 "signature.png": "moderncv/signature.png",
                 "publications.bib": "moderncv/publications.bib"}},
    {"id": "ctan-europecv-template", "package": "europecv", "class": "europecv",
     "family": "curriculum vitae", "main": "cv_template_en.tex",
     "dependencies": ["europecv", "helvetica", "geometry", "babel", "url",
                      "bookmark", "hyperref"],
     "features": ["CV", "Europass layout", "sections", "hyperlinks",
                  "language table", "signature block"],
     "members": {"cv_template_en.tex": "europecv/templates/cv_template_en.tex"}},
    {"id": "ctan-tufte-handout", "package": "tufte-latex", "class": "tufte-handout",
     "family": "handout/article", "main": "sample-handout.tex",
     "dependencies": ["tufte-handout", "graphicx", "amsmath", "booktabs",
                      "units", "multicol", "lipsum", "fancyvrb", "natbib"],
     "features": ["sidenotes", "margin figures", "tables", "math", "BibTeX",
                  "verbatim", "multiple graphics"],
     "members": {"sample-handout.tex": "tufte-latex/sample-handout.tex",
                 "sample-handout.bib": "tufte-latex/sample-handout.bib",
                 "graphics/helix.pdf": "tufte-latex/graphics/helix.pdf",
                 "graphics/sine.pdf": "tufte-latex/graphics/sine.pdf",
                 "graphics/hilbertcurves.pdf": "tufte-latex/graphics/hilbertcurves.pdf"}},
    {"id": "ctan-tufte-book", "package": "tufte-latex", "class": "tufte-book",
     "family": "book", "main": "sample-book.tex",
     "dependencies": ["tufte-book", "graphicx", "booktabs", "lipsum",
                      "fancyvrb", "natbib", "hyperref", "xspace"],
     "features": ["book", "sidenotes", "margin figures", "tables", "BibTeX",
                  "verbatim", "multiple PDF graphics"],
     "members": {"sample-book.tex": "tufte-latex/sample-book.tex",
                 "sample-handout.bib": "tufte-latex/sample-handout.bib",
                 **{f"graphics/{p.name}": f"tufte-latex/graphics/{p.name}"
                    for p in (SOURCES / "tufte-latex/tufte-latex/graphics").glob("*.pdf")}}},
    {"id": "ctan-koma-scrlttr2-letter", "package": "koma-script", "class": "scrlttr2",
     "family": "letter", "main": "letter-example-07-en.tex",
     "dependencies": ["scrlttr2", "babel"],
     "features": ["letter", "folding marks", "enclosure", "cc", "postscript"],
     "installed_example": ("/home/philip/.TinyTeX/texmf-dist/doc/latex/"
                           "koma-script/examples/letter-example-07-en.tex"),
     "members": {}},
    {"id": "ctan-dinbrief-example", "package": "dinbrief", "class": "dinbrief",
     "family": "letter", "main": "example.tex",
     "dependencies": ["dinbrief", "german"], "features": ["letter", "DIN layout"],
     "derivation": {"archive_member": "dinbrief/dinbrief.dtx",
                    "lines": "661-700", "command":
                    "sed -n '661,700p' dinbrief.dtx"},
     "members": {}},
    {"id": "ctan-g-brief2-example", "package": "g-brief", "class": "g-brief2",
     "family": "letter", "main": "beispiel2.tex",
     "dependencies": ["g-brief2", "babel"],
     "features": ["letter", "window marks", "fold marks", "German layout"],
     "derivation": {"archive_member": "g-brief/g-brief.dtx",
                    "lines": "1493-1572", "command":
                    "sed -n '1493,1572p' g-brief.dtx"},
     "members": {}},
]

# Exam 2.704 ships only examdoc.tex (8,874 lines / 135-page manual); it is
# inventoried but deliberately not compiled as a budget gamble.
INVENTORY_ONLY = {"id": "ctan-exam-manual", "package": "exam", "class": "exam",
                  "family": "exam", "reason": "no_small_published_example_only_135_page_manual"}


def counts(items: list[dict]) -> dict:
    return {"downloaded_package_archives": len(PACKAGES),
            "downloaded_package_bytes": sum(
                (DOWNLOADS / p["archive"]).stat().st_size for p in PACKAGES.values()),
            "examples_attempted": len(items),
            "reference_ready": sum(x.get("status") == "reference_ready" for x in items),
            "reference_unavailable": sum(x.get("status") == "reference_unavailable" for x in items),
            "inventory_only": 1,
            "native_not_run": len(items)}


def package_entry(name: str) -> dict:
    p = PACKAGES[name]
    archive = DOWNLOADS / p["archive"]
    return {"package": name, "version": p["version"], "revision": p["revision"],
            "license": p["license"], "source_url": p["url"],
            "archive_path": str(archive), "archive_bytes": archive.stat().st_size,
            "archive_sha256": sha256(archive),
            "archive_sha256_expected": p["sha256"],
            "archive_verified": sha256(archive) == p["sha256"]}


def build_lock() -> dict:
    items = []
    for spec in ITEMS:
        source = CASES / spec["id"]
        files = []
        for rel in sorted(p.relative_to(source).as_posix() for p in source.rglob("*")
                          if p.is_file()):
            member = spec["members"].get(rel)
            member_path = None
            member_hash = None
            if member:
                member_path = SOURCES / spec["package"] / member.split("/", 1)[1] \
                    if (SOURCES / spec["package"] / member.split("/", 1)[1]).is_file() \
                    else SOURCES / spec["package"] / member
                # Extracted archives have one package-named top directory.
                if not member_path.is_file():
                    member_path = SOURCES / spec["package"] / member
                member_hash = sha256(member_path) if member_path.is_file() else None
            if spec.get("installed_example") and rel == spec["main"]:
                member_hash = sha256(Path(spec["installed_example"]))
            files.append({"path": rel, "bytes": (source / rel).stat().st_size,
                          "sha256": sha256(source / rel),
                          "archive_member": member,
                          "archive_member_sha256": member_hash})
        main_hash = next(f["sha256"] for f in files if f["path"] == spec["main"])
        item = {**{k: spec[k] for k in ("id", "class", "family", "main")},
                "kind": "official_ctan_example",
                "package": spec["package"], **package_entry(spec["package"]),
                "source_tree_path": str(source),
                "source_tree_sha256": tree_digest(source),
                "main_tex": spec["main"], "main_sha256": main_hash,
                "staged_files": files,
                "dependencies": spec["dependencies"],
                "features": spec["features"],
                "derivation": spec.get("derivation"),
                "installed_example": spec.get("installed_example"),
                "status": "not_run", "reason": None, "error_excerpt": None,
                "native_status": "not_run"}
        if spec.get("installed_example"):
            item["provenance_note"] = (
                "example .tex is shipped by the installed TeX Live 2026 "
                "koma-script doc tree; the CTAN package zip contains the "
                "prebuilt example PDFs but not these .tex sources")
        items.append(item)
    return {"schema_version": 1, "generated_utc": utc(),
            "selection_policy": (
                "New, non-duplicate official published class examples outside the "
                "existing article/amsart/book-KOMA/beamer/elsarticle intake; "
                "installed/local examples inspected first, official CTAN package "
                "archives only for missing doc sources; no native engine run."),
            "reference": reference_entry(),
            "packages": {name: package_entry(name) for name in PACKAGES},
            "inventory_only": INVENTORY_ONLY,
            "counts": counts(items), "items": items}


def merge_results(lock: dict) -> None:
    if not RESULTS.exists():
        return
    results = json.loads(RESULTS.read_text())
    cases = {x["id"]: x for x in results.get("cases", [])}
    for item in lock["items"]:
        case = cases.get(item["id"])
        if not case:
            continue
        item["status"] = case["status"]
        item["reason"] = case.get("reason")
        item["error_excerpt"] = case.get("error_excerpt")
        item["reference"] = {k: case.get(k) for k in
                             ("status", "reason", "passes", "converged", "pages",
                              "pdf_sha256", "auxiliary_sha256", "external_commands",
                              "timings")}
        item["reference_work"] = str(WORK / item["id"])
    lock["counts"] = counts(lock["items"])


def reference_entry() -> dict:
    binary = Path(shutil.which("pdflatex")).resolve()
    return {"command": REFERENCE, "binary": str(binary), "binary_sha256": sha256(binary),
            "version": subprocess.check_output(["pdflatex", "--version"], text=True).splitlines()[0],
            "environment": {k: environment().get(k) for k in
                            ("SOURCE_DATE_EPOCH", "FORCE_SOURCE_DATE", "TZ", "LC_ALL",
                             "openin_any", "openout_any", "TMPDIR")},
            "external_tools": {"bibtex": shutil.which("bibtex"),
                               "makeindex": shutil.which("makeindex"),
                               "biber": shutil.which("biber")}}


def pdf_info(pdf: Path) -> dict:
    try:
        import fitz
        with fitz.open(pdf) as doc:
            return {"valid": True, "pages": doc.page_count, "bytes": pdf.stat().st_size,
                    "sha256": sha256(pdf)}
    except Exception as exc:
        return {"valid": False, "error": f"{type(exc).__name__}: {exc}"[:500],
                "bytes": pdf.stat().st_size if pdf.exists() else 0}


def log_audit(log: Path) -> dict:
    text = log.read_text(errors="replace") if log.exists() else ""
    lines = text.splitlines()
    return {"path": str(log), "bytes": log.stat().st_size if log.exists() else 0,
            "sha256": sha256(log) if log.exists() else None,
            "error_lines": [x for x in lines if x.startswith("!") or "Fatal error occurred" in x][:10],
            "output_written": next((x for x in lines if x.startswith("Output written on")), None),
            "warning_lines": len([x for x in lines if "Warning" in x])}


def state_digest(files: dict[str, bytes]) -> str:
    h = hashlib.sha256()
    for name, data in sorted(files.items()):
        h.update(len(name.encode()).to_bytes(8, "big") + name.encode())
        h.update(len(data).to_bytes(8, "big") + data)
    return h.hexdigest()


def save_pass_artifacts(base: Path, info: dict) -> list[dict]:
    saved = []
    for snapshot in info["snapshots"]:
        entry = {"pass": snapshot["pass"], "sha256": snapshot["sha256"],
                 "state_sha256": state_digest(snapshot["files"]), "files": []}
        for name, data in sorted(snapshot["files"].items()):
            out = base / "pass-aux" / f"pass-{snapshot['pass']}" / name
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(data)
            entry["files"].append({"path": name, "bytes": len(data),
                                   "sha256": sha256_bytes(data)})
        saved.append(entry)
    return saved


def save_external_artifacts(base: Path, info: dict) -> list[dict]:
    saved = []
    for number, files in sorted(info["external_outputs"].items()):
        entry = {"pass": number, "files": []}
        for name, data in sorted(files.items()):
            out = base / "external-outputs" / f"pass-{number}" / name
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(data)
            entry["files"].append({"path": name, "bytes": len(data),
                                   "sha256": sha256_bytes(data)})
        saved.append(entry)
    return saved


def compile_cases(ids: list[str], timeout: float, max_passes: int) -> None:
    lock = build_lock() if not LOCK.exists() else json.loads(LOCK.read_text())
    results = json.loads(RESULTS.read_text()) if RESULTS.exists() else {
        "schema_version": 1, "generated_utc": utc(), "reference": reference_entry(),
        "cases": []}
    done = {x["id"] for x in results["cases"]}
    for spec in ITEMS:
        ident = spec["id"]
        if ids and ident not in ids:
            continue
        if ident in done:
            print(f"{ident}: already compiled")
            continue
        item = next(x for x in lock["items"] if x["id"] == ident)
        base = WORK / ident
        if base.exists():
            shutil.rmtree(base)
        base.mkdir(parents=True)
        case = {"id": ident, "suite": "class-breadth", "source": CASES / ident,
                "main": spec["main"], "features": spec["features"]}
        entry = {"id": ident, "class": spec["class"], "timeout_seconds": timeout,
                 "max_passes": max_passes, "status": "not_run", "native_status": "not_run"}
        TIMINGS.clear()
        try:
            entry["preparation"] = prepare(case, base / "prepared", timeout=timeout,
                                           variant="unmodified")
            assert entry["preparation"]["prepared_tree_sha256"] == item["source_tree_sha256"]
            work = base / "work"
            shutil.copytree(base / "prepared", work)
            started = time.perf_counter()
            info = build(REFERENCE, spec["main"], work, timeout=timeout,
                         max_passes=max_passes, run_tools=True)
            entry["build_seconds"] = round(time.perf_counter() - started, 6)
            pdf = work / (Path(spec["main"]).stem + ".pdf")
            pages = pdf_info(pdf)
            final_log = work / f"engine-pass-{info['passes']}.txt"
            entry.update({
                "status": "reference_ready" if (pages.get("valid") and pages.get("pages")
                                                and info["converged"]) else "reference_unavailable",
                "passes": info["passes"], "converged": info["converged"],
                "pages": pages.get("pages"), "pdf": str(pdf),
                "pdf_bytes": pages.get("bytes"), "pdf_sha256": pages.get("sha256"),
                "pdf_valid": pages.get("valid"),
                "auxiliary_sha256": info["auxiliary_sha256"],
                "aux_state_sha256": state_digest(
                    {name: data for name, data in info["snapshots"][-1]["files"].items()}),
                "aux_snapshots": save_pass_artifacts(base, info),
                "external_commands": [{"tool": c["tool"], "argv": c["argv"],
                                       "pass": c["pass"]} for c in info["external_commands"]],
                "external_outputs": save_external_artifacts(base, info),
                "engine_logs": [log_audit(work / f"engine-pass-{n}")
                                for n in range(1, info["passes"] + 1)],
                "final_log_audit": log_audit(final_log),
                "timings": TIMINGS.copy(), "warnings": info.get("warnings", [])[:20],
                "reason": None, "error_excerpt": None})
            entry["aux_converged"] = (info["converged"] and len(info["snapshots"]) >= 2
                                      and info["snapshots"][-1]["sha256"]
                                      == info["snapshots"][-2]["sha256"])
            if entry["status"] != "reference_ready":
                entry["reason"] = "pdf_or_convergence_check_failed"
            print(f"{ident}: {entry['status']} {entry['pages']}p "
                  f"{entry['passes']}pass {entry.get('pdf_sha256')}")
        except (BuildError, CorpusError, ValueError, OSError) as exc:
            message = str(exc)
            entry.update({"status": "reference_unavailable",
                          "reason": classify(message),
                          "error_excerpt": message[-4000:],
                          "timings": TIMINGS.copy()})
            failed_log = Path(exc.log) if isinstance(exc, BuildError) and exc.log else None
            if failed_log and failed_log.exists():
                entry["failure_log"] = log_audit(failed_log)
            work = base / "work"
            if work.exists():
                entry["failure_aux"] = [
                    {"path": p.relative_to(work).as_posix(), "bytes": p.stat().st_size,
                     "sha256": sha256(p)}
                    for p in sorted(work.rglob("*")) if p.is_file()
                    and p.suffix in {".aux", ".toc", ".lof", ".lot", ".out", ".bbl",
                                     ".idx", ".ind", ".bcf", ".nav", ".snm"}]
            print(f"{ident}: UNAVAILABLE {entry['reason']}")
        item["status"] = entry["status"]
        item["reason"] = entry.get("reason")
        item["error_excerpt"] = entry.get("error_excerpt")
        item["reference"] = {k: entry.get(k) for k in
                             ("status", "reason", "passes", "converged", "pages",
                              "pdf_sha256", "auxiliary_sha256", "external_commands",
                              "timings")}
        item["reference_work"] = str(base)
        results["cases"].append(entry)
        results["generated_utc"] = utc()
        lock["counts"] = counts(lock["items"])
        RESULTS.write_text(json.dumps(results, indent=1) + "\n")
        LOCK.write_text(json.dumps(lock, indent=1) + "\n")


def classify(error: str) -> str:
    low = error.lower()
    checks = [("missing_package_fontawesome6", "fontawesome6.sty"),
              ("missing_german_package", "german.sty"),
              ("missing_babel_german", "ngerman"),
              ("missing_babel_german", "germanb.ldf"),
              ("missing_bibtex_style", "couldn't open style file"),
              ("missing_bib_database", "couldn't open database file"),
              ("eps_requires_conversion_without_shell_escape", "eps-converted-to"),
              ("timeout", "timed out"),
              ("unresolved_references_or_citations", "undefined"),
              ("auxiliary_files_did_not_converge", "did not converge")]
    for reason, needle in checks:
        if needle in low:
            return reason
    return "reference_compile_error"


def verify() -> None:
    lock = json.loads(LOCK.read_text())
    for package, p in lock["packages"].items():
        archive = Path(p["archive_path"])
        assert archive.is_file(), package
        assert sha256(archive) == p["archive_sha256"] == p["archive_sha256_expected"], package
        print(f"{package}: archive ok {p['archive_bytes']}B")
    for item in lock["items"]:
        assert tree_digest(Path(item["source_tree_path"])) == item["source_tree_sha256"], item["id"]
        assert sha256(Path(item["source_tree_path"]) / item["main_tex"]) == item["main_sha256"], item["id"]
        for f in item["staged_files"]:
            assert sha256(Path(item["source_tree_path"]) / f["path"]) == f["sha256"], f["path"]
        print(f"{item['id']}: source tree + main ok")


def replay(ident: str, timeout: float) -> None:
    lock = json.loads(LOCK.read_text())
    results = json.loads(RESULTS.read_text())
    item = next(x for x in lock["items"] if x["id"] == ident)
    expected = next(x for x in results["cases"] if x["id"] == ident)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    base = CACHE / f"replay-{stamp}" / ident
    base.mkdir(parents=True)
    case = {"id": ident, "suite": "class-breadth", "source": Path(item["source_tree_path"]),
            "main": item["main_tex"], "features": item["features"]}
    TIMINGS.clear()
    prep = prepare(case, base / "prepared", timeout=timeout, variant="unmodified")
    work = base / "work"
    shutil.copytree(base / "prepared", work)
    info = build(REFERENCE, item["main_tex"], work, timeout=timeout, max_passes=4,
                 run_tools=True)
    pdf = work / (Path(item["main_tex"]).stem + ".pdf")
    got = {"passes": info["passes"], "pdf_sha256": sha256(pdf),
           "auxiliary_sha256": info["auxiliary_sha256"]}
    want = {"passes": expected["passes"], "pdf_sha256": expected["pdf_sha256"],
            "auxiliary_sha256": expected["auxiliary_sha256"]}
    assert prep["prepared_tree_sha256"] == item["source_tree_sha256"]
    assert got == want, (got, want)
    results["replay"] = {"id": ident, "when_utc": utc(), "got": got,
                         "matches": True, "work": str(base), "timings": TIMINGS.copy()}
    RESULTS.write_text(json.dumps(results, indent=1) + "\n")
    print(f"{ident}: replay identical {got['passes']}pass {got['pdf_sha256']}")


def audit() -> None:
    lock = json.loads(LOCK.read_text())
    results = json.loads(RESULTS.read_text())
    cases = {x["id"]: x for x in results["cases"]}
    for item in lock["items"]:
        case = cases[item["id"]]
        if case["status"] != "reference_ready":
            continue
        log = case["final_log_audit"]
        assert not log["error_lines"], (item["id"], log["error_lines"])
        assert log["output_written"], item["id"]
        assert case["pdf_valid"] and case["pages"] and case["pdf_bytes"], item["id"]
        assert sha256(Path(case["pdf"])) == case["pdf_sha256"], item["id"]
        assert case["aux_converged"], item["id"]
        assert case["preparation"]["prepared_tree_sha256"] == item["source_tree_sha256"], item["id"]
        assert tree_digest(Path(item["source_tree_path"])) == item["source_tree_sha256"], item["id"]
        print(f"{item['id']}: audit ok {case['pages']}p {case['passes']}pass")


def raw_manifest() -> None:
    LOGS.mkdir(parents=True, exist_ok=True)
    out = LOGS / "raw-sha256.txt"
    lines = []
    for path in sorted(CACHE.rglob("*")):
        if not path.is_file() or path == out:
            continue
        lines.append(f"{sha256(path)}  {path.relative_to(CACHE).as_posix()}")
    out.write_text("\n".join(lines) + "\n")
    print(f"{out}: {len(lines)} files {sha256(out)}")


def main() -> int:
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["lock", "compile", "verify", "replay", "audit", "manifest"])
    parser.add_argument("ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--max-passes", type=int, default=4)
    args = parser.parse_args()
    if args.mode == "lock":
        lock = build_lock()
        merge_results(lock)
        LOCK.write_text(json.dumps(lock, indent=1) + "\n")
        print(json.dumps(lock["counts"], indent=1))
    elif args.mode == "compile":
        compile_cases(args.ids, args.timeout, args.max_passes)
    elif args.mode == "verify":
        verify()
    elif args.mode == "replay":
        replay(args.ids[0], args.timeout)
    elif args.mode == "audit":
        audit()
    else:
        raw_manifest()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
