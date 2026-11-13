#!/usr/bin/env python3
"""Report-local reference-only intake for the stage-5 arXiv corpus batch.

This driver is deliberately outside the harness.  It uses the existing public
``texbench.prepare.prepare`` and ``texbench.build.build`` APIs unchanged,
downloads official arXiv source archives sequentially, and compiles the
pristine main input with the pinned pdfLaTeX reference.  It never runs the
native engine, edits a source, installs a package, or changes the harness.

Raw archives, extracted trees, reference work trees, per-pass auxiliary bytes,
per-pass logs and PDFs live under the HOME cache, never in git.  The stage-5
selection is exactly the final 20 untouched IDs from the metadata remainder
left by the stage-2, stage-3 and stage-4 locks, and is recorded before any
stage-5 source archive is downloaded.  It is not a new catalogue search.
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
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))

from texbench.build import (AUX_SUFFIXES, REFERENCE, BuildError, build,  # noqa: E402
                            environment)
from texbench.corpus import CorpusError, extract_source, find_main, tree_digest  # noqa: E402
from texbench.prepare import prepare  # noqa: E402
import texbench.build as texbuild  # noqa: E402

CANDIDATES = ROOT / "docs/trial/corpus-expansion-stage1-2026-11-13/candidates.json"
STAGE1_LOCK = ROOT / "docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json"
STAGE2_LOCK = ROOT / "docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json"
STAGE3_LOCK = ROOT / "docs/trial/corpus-expansion-stage3-arxiv-2026-11-13/source-lock.json"
STAGE4_LOCK = ROOT / "docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/source-lock.json"
CLASS_LOCK = ROOT / "docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json"
ORIGINAL_LOCK = ROOT / "bench/texbench/corpus/sources.lock.json"
BASE_HEAD = "0def38456db46f6093b0569583e86a7e914deede"
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13")
LOCK = HERE / "source-lock.json"
RESULTS = HERE / "reference-results.json"
UA = "texbench-stage5/0.1 (LaTeX compatibility research; reference-only)"
EXPECTED_REFERENCE_SHA = "1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b"
MAX_ARCHIVE = 20 * 1024 * 1024
MAX_BATCH_BYTES = 100 * 1024 * 1024
MAX_ITEMS = 20

# The exact 20 IDs left metadata-only after the stage-2, stage-3 and stage-4
# locks, i.e. the complete final remainder of the original 100-entry arXiv
# catalogue.  This is an exhaustive remainder, not a new subject search: every
# entry is selected before any stage-5 source download or compilation.  No
# native outcome, source inspection or archive size was used.
SELECTION = [
    ("arxiv-2611.13327", "stat", "causal mediation for competing-event time-to-event endpoints"),
    ("arxiv-2611.13400", "cs.CL", "orthographic depth across languages and lexicon size"),
    ("arxiv-2611.13423", "stat", "high-dimensional nonsparse regression under covariate shift"),
    ("arxiv-2611.13433", "stat", "Bloc Basu bivariate exponential regression means"),
    ("arxiv-2611.13451", "stat", "economics of selection in ranking and selection"),
    ("arxiv-2611.13460", "stat", "sufficient dimension reduction with multimodal predictors"),
    ("arxiv-2611.14244", "cs.AI", "anti-corruption expertise of draft legislation"),
    ("arxiv-2611.14252", "cs.CL", "semantic chains from reachable facts to justified answers"),
    ("arxiv-2611.14309", "cs.AI", "massive multitask decision-making benchmark"),
    ("arxiv-2611.14325", "cs.CL", "point-in-time encoders for earnings calls"),
    ("arxiv-2611.14387", "cs.CL", "overlapping block denoising for diffusion language models"),
    ("arxiv-2611.14424", "cs.LG", "denoising input uncertainty in neural processes"),
    ("arxiv-2611.14425", "cs.LG", "sampling-frequency invariance of time-series foundation models"),
    ("arxiv-2611.14462", "cs.LG", "tabular foundation models for energetic-material properties"),
    ("arxiv-2611.14467", "cs.LG", "policy-optimization coverage collapse and reference resets"),
    ("arxiv-2611.14491", "cs.LG", "multi-task time-series pretraining for generalized analytics"),
    ("arxiv-2611.14493", "cs.AI", "agent evaluation frameworks in enterprise analytics"),
    ("arxiv-2611.14504", "cs.LG", "molecular-interaction foundation-model capabilities"),
    ("arxiv-2611.14505", "cs.AI", "continual skill acquisition over a working lifetime"),
    ("arxiv-2611.14508", "cs.NE", "connectome structure-function claims against physiology"),
]
SELECTION_IDS = [x[0] for x in SELECTION]

INVOCATIONS: list[dict] = []
_ORIGINAL_EXECUTE = texbuild.execute


def utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_path(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


class ArchiveLimitExceeded(Exception):
    """The response is larger than the per-archive intake limit."""


def get(url: str, limit: int | None = None,
        too_large: type[Exception] | None = None) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(request, timeout=90) as response:
        data = response.read((limit + 1) if limit else None)
    if limit and len(data) > limit:
        if too_large is not None:
            raise too_large(f"response exceeds {limit} bytes")
        raise ValueError("response exceeds size limit")
    return data


def _timed_execute(argv, cwd, log, timeout):
    """Time one harness invocation without changing its argv, cwd or env."""
    record = {"argv": [str(a) for a in argv], "cwd": str(cwd), "log": str(log),
              "started_utc": utc()}
    start = time.monotonic()
    try:
        return _ORIGINAL_EXECUTE(argv, cwd, log, timeout)
    except BaseException as exc:
        record["error"] = f"{type(exc).__name__}: {exc}"[:500]
        raise
    finally:
        record["duration_seconds"] = round(time.monotonic() - start, 6)
        record["finished_utc"] = utc()
        INVOCATIONS.append(record)


texbuild.execute = _timed_execute


def load_json(path: Path) -> dict:
    return json.loads(path.read_text())


def catalog() -> dict[str, dict]:
    return {x["id"]: x for x in load_json(CANDIDATES)["items"]}


def selection_spec(ident: str) -> dict:
    for item in SELECTION:
        if item[0] == ident:
            return {"id": item[0], "category": item[1], "rationale": item[2]}
    raise SystemExit(f"not in this batch's selection: {ident}")


def exclusion_sets() -> dict:
    stage1 = load_json(STAGE1_LOCK)
    stage2 = load_json(STAGE2_LOCK)
    stage3 = load_json(STAGE3_LOCK)
    stage4 = load_json(STAGE4_LOCK)
    classlock = load_json(CLASS_LOCK)
    original = load_json(ORIGINAL_LOCK)
    stage1_ids = sorted({x["id"] for x in stage1["items"]})
    stage2_ids = sorted({x["id"] for x in stage2["items"]})
    stage3_ids = sorted({x["id"] for x in stage3["items"]})
    stage4_ids = sorted({x["id"] for x in stage4["items"]})
    class_ids = sorted({x["id"] for x in classlock["items"]})
    all_locked = sorted(set(stage1_ids) | set(stage2_ids) | set(stage3_ids) |
                        set(stage4_ids) | set(class_ids))

    def arxiv_base(item: dict) -> str | None:
        revision = item.get("arxiv")
        if revision:
            return revision.rsplit("v", 1)[0]
        # The stage-1 lock predates the explicit arxiv field and uses
        # arxiv-<id> item IDs; the id itself is the version-stripped key.
        ident = item.get("id", "")
        return ident[len("arxiv-"):] if ident.startswith("arxiv-") else None

    all_locked_arxiv = sorted({
        base for source in (stage1, stage2, stage3, stage4)
        for x in source["items"] if (base := arxiv_base(x))})
    original_arxiv = sorted({x["arxiv"].rsplit("v", 1)[0] for x in original["papers"].values()})
    original_names = sorted(original["papers"])
    return {"stage1_locked_ids": stage1_ids, "stage2_locked_ids": stage2_ids,
            "stage3_locked_ids": stage3_ids, "stage4_locked_ids": stage4_ids,
            "class_locked_ids": class_ids,
            "all_prior_locked_ids": all_locked,
            "all_prior_locked_arxiv": all_locked_arxiv,
            "original_eight_arxiv": original_arxiv,
            "original_eight_names": original_names}


def counts(lock: dict) -> dict:
    items = lock.get("items", [])
    ready = sum(1 for x in items if x.get("status") == "reference_ready")
    return {
        "selected": len(lock.get("selection", [])),
        "downloaded": sum(1 for x in items if x.get("archive_sha256")),
        "archive_pinned": sum(1 for x in items if x.get("archive_sha256")),
        "source_tree_pinned": sum(1 for x in items if x.get("filetree_sha256")),
        "declared_pdflatex": sum(1 for x in items if x.get("declared_compiler") == "pdflatex"),
        "declared_xelatex_or_lualatex": sum(
            1 for x in items
            if x.get("declared_compiler") in ("xelatex", "lualatex", "xelatex-dev")),
        "reference_ready": ready,
        "reference_unavailable": sum(
            1 for x in items if x.get("status") == "reference_unavailable"),
        "excluded_not_pdflatex": sum(
            1 for x in items if x.get("status") == "excluded_not_pdflatex"),
        "not_downloaded": sum(1 for x in items if x.get("status") == "not_downloaded"),
        "pinned_not_compiled": sum(
            1 for x in items if x.get("status") in ("pinned", "inventory_only")),
        "native_not_run": len(items),
        "archive_bytes_total": sum(x.get("archive_bytes") or 0 for x in items),
        "archive_bytes_max": max((x.get("archive_bytes") or 0 for x in items), default=0),
        "max_archive_bytes": MAX_ARCHIVE,
        "batch_limit_bytes": MAX_BATCH_BYTES,
        "metadata_remaining_before_batch": 20,
        "metadata_remaining_after_selection": 0,
        "existing_reference_ready": 65,
        "new_ready_only": ready,
        "distinct_ready_existing_65_plus_this_batch": ready + 65,
        "ready_pages_total": sum(x.get("reference", {}).get("pages") or 0
                                 for x in items if x.get("status") == "reference_ready"),
        "ready_passes_total": sum(x.get("reference", {}).get("passes") or 0
                                  for x in items if x.get("status") == "reference_ready"),
        "ready_external_invocations": sum(
            len(x.get("reference", {}).get("external_commands") or [])
            for x in items if x.get("status") == "reference_ready"),
    }


def save_lock(lock: dict) -> None:
    lock["generated_utc"] = utc()
    lock["counts"] = counts(lock)
    LOCK.write_text(json.dumps(lock, indent=1) + "\n")


def init_lock() -> None:
    if LOCK.exists():
        print(f"source-lock already exists: {LOCK}")
        return
    exclusions = exclusion_sets()
    cat = catalog()
    prior_ids = set(exclusions["all_prior_locked_ids"])
    prior_arxiv = set(exclusions["all_prior_locked_arxiv"])
    original = set(exclusions["original_eight_arxiv"])
    remaining = []
    for entry in cat.values():
        if entry.get("status") != "catalogued_metadata_only":
            continue
        arxiv_id = entry["arxiv"].rsplit("v", 1)[0]
        if (entry["id"] in prior_ids or arxiv_id in prior_arxiv
                or arxiv_id in original):
            continue
        remaining.append(entry["id"])
    if len(remaining) != 20:
        raise SystemExit(f"expected exactly the 20-entry remaining metadata set, got {len(remaining)}")
    missing = sorted(set(SELECTION_IDS) - set(remaining))
    if missing:
        raise SystemExit(f"selection is not entirely unpinned remaining metadata: {missing}")
    extra = sorted(set(remaining) - set(SELECTION_IDS))
    if extra:
        raise SystemExit(f"stage-5 must consume the complete final metadata remainder: {extra}")
    if len(SELECTION_IDS) != len(set(SELECTION_IDS)) or len(SELECTION_IDS) != MAX_ITEMS:
        raise SystemExit("selection must be exactly 20 unique items")
    selected_arxiv = {cat[x]["arxiv"].rsplit("v", 1)[0] for x in SELECTION_IDS}
    if selected_arxiv & (prior_arxiv | original):
        raise SystemExit("selection duplicates a previously pinned arxiv ID")
    selected = []
    for ident in SELECTION_IDS:
        spec = selection_spec(ident)
        entry = cat[ident]
        selected.append({"id": ident, "arxiv": entry["arxiv"],
                         "revision": entry["revision"], "title": entry["title"],
                         "published": entry.get("published"),
                         "source_url": entry["source_url"],
                         "primary_category": spec["category"],
                         "rationale": spec["rationale"]})
    lock = {
        "schema_version": 1,
        "generated_utc": utc(),
        "selection_policy": (
            "The exact final 20 distinct, version-stripped real arXiv IDs left "
            "metadata-only after the stage-1, stage-2, stage-3 and stage-4 locks and "
            "the eight original papers. This is the complete remainder of the original "
            "100-entry arXiv catalogue, not a new catalogue search and not a subject "
            "subset. Every remaining ID is selected before any stage-5 source archive "
            "download or compilation; no native engine outcome, source inspection, "
            "archive size, generated variant, minimal probe, cosmetic/source variant or "
            "previously pinned/attempted/unavailable ID was used."),
        "source_inventory": "docs/trial/corpus-expansion-stage1-2026-11-13/candidates.json",
        "selection_is_before_compile": True,
        "metadata_remainder_after_this_batch": 0,
        "max_archive_bytes": MAX_ARCHIVE,
        "max_batch_archive_bytes": MAX_BATCH_BYTES,
        "batch_limit_bytes": MAX_BATCH_BYTES,
        "exclusions": {
            "stage1_locked_ids": exclusions["stage1_locked_ids"],
            "stage2_locked_ids": exclusions["stage2_locked_ids"],
            "stage3_locked_ids": exclusions["stage3_locked_ids"],
            "stage4_locked_ids": exclusions["stage4_locked_ids"],
            "class_locked_ids": exclusions["class_locked_ids"],
            "all_prior_locked_ids_count": len(exclusions["all_prior_locked_ids"]),
            "all_prior_locked_arxiv_count": len(exclusions["all_prior_locked_arxiv"]),
            "original_eight_arxiv": exclusions["original_eight_arxiv"],
            "original_eight_names": exclusions["original_eight_names"],
            "remaining_metadata_candidates": len(remaining),
            "selected_new_ids": len(SELECTION_IDS),
            "metadata_remaining_after_selection": 0,
        },
        "selection": selected,
        "items": [],
    }
    save_lock(lock)
    print(f"initialized {LOCK} with {len(selected)} selected IDs; "
          f"{len(remaining)} metadata candidates remained eligible")


def load_lock() -> dict:
    if not LOCK.exists():
        raise SystemExit("source-lock.json is absent; run init first")
    return load_json(LOCK)


def reclassify() -> None:
    """Make PDF-only / ambiguous-tree reasons explicit without recompiling."""
    lock = load_lock()
    for item in lock["items"]:
        archive = Path(item["archive_path"]) if item.get("archive_path") else None
        if (item.get("status") != "excluded_not_pdflatex"
                and archive and archive.is_file()
                and archive.read_bytes()[:5] == b"%PDF-"):
            item["status"] = "reference_unavailable"
            item["reason"] = "source_is_pdf_only_not_tex"
            item["error_excerpt"] = (
                "official arXiv /src returned a PDF document, not a TeX source "
                "archive; there is no source tree to extract or compile")
        elif (item.get("status") == "reference_unavailable"
              and item.get("reason") == "source_fetch_or_extract_failed"
              and item.get("archive_sha256") and not item.get("main_tex")):
            item["reason"] = "source_archive_not_tex"
    save_lock(lock)
    print(json.dumps(counts(lock), indent=1))


def refine_failures() -> None:
    """Reclassify already-recorded compile failures by resource kind.

    This only rewrites the reason label from the stored first actual error; it
    does not recompile, retry or reinterpret a ready case.
    """
    lock, results = load_lock(), load_json(RESULTS)
    for case in results["cases"]:
        if case.get("status") != "reference_unavailable":
            continue
        if case.get("reason") not in ("missing_package_or_class",
                                      "reference_compile_error"):
            continue
        text = ((case.get("error_first_line") or "") + "\n"
                + (case.get("error_excerpt") or ""))
        refined = classify(text)
        case["reason"] = refined
        item_by_id(lock, case["id"])["reason"] = refined
        print(f"{case['id']}: {refined} | {case.get('error_first_line')}")
    save_lock(lock)
    save_results(results)
    print(json.dumps(counts(lock), indent=1))


def item_by_id(lock: dict, ident: str) -> dict:
    for item in lock["items"]:
        if item["id"] == ident:
            return item
    raise SystemExit(f"unknown item: {ident}")


def read_readme(source: Path) -> dict:
    path = source / "00README.json"
    if not path.is_file():
        return {"declared_compiler": None, "texlive_version": None,
                "declared_toplevel": [], "readme_sha256": None}
    data = load_json(path)
    process = data.get("process") or {}
    compiler = process.get("compiler")
    compiler = compiler.strip().lower() if isinstance(compiler, str) else None
    toplevel = sorted(s.get("filename", "") for s in data.get("sources", [])
                      if isinstance(s, dict) and s.get("usage") == "toplevel")
    return {"declared_compiler": compiler,
            "texlive_version": data.get("texlive_version"),
            "declared_toplevel": [x for x in toplevel if x],
            "readme_sha256": sha256_path(path)}


def fetch(ids: list[str], delay: float) -> None:
    lock, cat = load_lock(), catalog()
    selected = set(lock["selection"][i]["id"] for i in range(len(lock["selection"])))
    known = {x["id"] for x in lock["items"]}
    total_bytes = sum(x.get("archive_bytes") or 0 for x in lock["items"])
    for index, ident in enumerate(ids):
        if ident not in selected:
            raise SystemExit(f"refusing to fetch outside the pre-registered selection: {ident}")
        if ident not in cat:
            raise SystemExit(f"not in the stage-1 inventory: {ident}")
        if ident in known and item_by_id(lock, ident).get("archive_sha256"):
            print(f"{ident}: already pinned")
            continue
        if index:
            time.sleep(delay)
        entry = cat[ident]
        spec = selection_spec(ident)
        archive = CACHE / "downloads" / f"{ident}.source"
        source = CACHE / "sources" / ident
        item = {"id": ident, "kind": "arxiv", "arxiv": entry["arxiv"],
                "revision": entry["revision"], "title": entry["title"],
                "published": entry.get("published"),
                "category": spec["category"], "license": None, "license_url": None,
                "source_url": entry["source_url"], "archive_path": str(archive),
                "source_path": str(source), "archive_bytes": None,
                "archive_sha256": None, "filetree_sha256": None, "main_tex": None,
                "main_sha256": None, "declared_compiler": None, "texlive_version": None,
                "declared_toplevel": [], "readme_sha256": None, "class": None,
                "dependencies": [], "features": [], "status": "inventory_only",
                "reason": None, "error_excerpt": None, "native_status": "not_run",
                "pinned_utc": utc(), "reference": None, "reference_work": None,
                "preparation": None}
        try:
            try:
                data = get(entry["source_url"], MAX_ARCHIVE + 1,
                           too_large=ArchiveLimitExceeded)
            except ArchiveLimitExceeded as exc:
                item["status"] = "not_downloaded"
                item["reason"] = "archive_exceeds_per_archive_limit"
                item["error_excerpt"] = (
                    f"intake limit: {exc}; per-archive limit is {MAX_ARCHIVE} bytes; "
                    "no archive bytes written and no reference compile attempted")
                print(f"{ident}: NOT DOWNLOADED per-archive limit")
                data = None
            if data is None:
                pass
            elif total_bytes + len(data) > MAX_BATCH_BYTES:
                item["status"] = "not_downloaded"
                item["reason"] = "cumulative_archive_limit"
                item["error_excerpt"] = (
                    f"intake limit: archive would raise batch total above "
                    f"{MAX_BATCH_BYTES} bytes; no archive bytes written and no "
                    "reference compile attempted")
                print(f"{ident}: NOT DOWNLOADED cumulative limit")
            else:
                archive.parent.mkdir(parents=True, exist_ok=True)
                archive.write_bytes(data)
                total_bytes += len(data)
                item["archive_bytes"] = len(data)
                item["archive_sha256"] = sha256_bytes(data)
                if source.exists():
                    shutil.rmtree(source)
                extract_source(data, source)
                item["filetree_sha256"] = tree_digest(source)
                readme = read_readme(source)
                item.update(readme)
                try:
                    item["main_tex"] = find_main(source)
                    item["main_sha256"] = sha256_path(source / item["main_tex"])
                except CorpusError as exc:
                    item["status"] = "reference_unavailable"
                    item["reason"] = "main_input_not_unique"
                    item["error_excerpt"] = str(exc)[:1500]
                compiler = item["declared_compiler"]
                if item["status"] not in ("reference_unavailable", "not_downloaded"):
                    if compiler and compiler != "pdflatex":
                        item["status"] = "excluded_not_pdflatex"
                        item["reason"] = f"declared_compiler_{compiler}"
                        item["error_excerpt"] = (
                            f"arXiv 00README.json declares compiler {compiler}; "
                            "not a pdfLaTeX document, so no pdfLaTeX reference was attempted.")
                    else:
                        item["status"] = "pinned"
                print(f"{ident}: {item['archive_bytes']}B {item['main_tex']} "
                      f"{item['declared_compiler'] or 'no-readme'} {item['status']}")
        except Exception as exc:  # network, size, archive safety, malformed readme
            item["status"] = "reference_unavailable"
            item["reason"] = "source_fetch_or_extract_failed"
            item["error_excerpt"] = f"{type(exc).__name__}: {exc}"[:1500]
            print(f"{ident}: FETCH FAILED {item['error_excerpt'][:120]}")
        if ident in known:
            old = item_by_id(lock, ident)
            old.update(item)
        else:
            lock["items"].append(item)
            known.add(ident)
        save_lock(lock)
    print(json.dumps(counts(lock), indent=1))


def metadata(ids: list[str], delay: float) -> None:
    lock = load_lock()
    for index, ident in enumerate(ids):
        item = item_by_id(lock, ident)
        if index:
            time.sleep(delay)
        try:
            html = get(f"https://arxiv.org/abs/{item['revision']}", 5 * 1024 * 1024)
            raw = CACHE / "logs" / f"abs-{ident}.html"
            raw.parent.mkdir(parents=True, exist_ok=True)
            raw.write_bytes(html)
            text = html.decode("utf-8", "replace")
            subject = re.search(r'primary-subject">([^<]+)', text)
            if subject:
                raw_subject = subject.group(1).strip()
                match = re.search(r"\(([^)]+)\)", raw_subject)
                item["category"] = match.group(1) if match else raw_subject
            license_block = re.search(
                r'<div class="abs-license">\s*<a href="([^"]+)"[^>]*>(.*?)</a>', text, re.S)
            if license_block:
                url = license_block.group(1)
                label = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "",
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
                    item["license"] = url if label in ("", "view license") else label
            else:
                item["license"] = "unverified: abs page license block not parsed"
            item["metadata_url"] = f"https://arxiv.org/abs/{item['revision']}"
            item["metadata_bytes"] = len(html)
            item["metadata_sha256"] = sha256_bytes(html)
            print(f"{ident}: {item['category']} {item['license']}")
        except Exception as exc:
            item["license"] = item.get("license") or "unverified: abs page fetch failed"
            item["error_excerpt"] = ((item.get("error_excerpt") or "") +
                                     f"\nmetadata: {type(exc).__name__}: {exc}")[:1500]
            print(f"{ident}: METADATA FAILED {type(exc).__name__}")
        save_lock(lock)
    print(json.dumps(counts(lock), indent=1))


def scan_source(source: Path, main: str) -> tuple[str, list[str], list[str]]:
    text = (source / main).read_text(errors="replace")
    cls = re.search(r"\\documentclass(?:\[[^\]]*\])?\{([^}]+)\}", text)
    packages = set()
    for tex in source.rglob("*.tex"):
        body = tex.read_text(errors="replace")
        packages.update(re.findall(
            r"\\(?:usepackage|RequirePackage)(?:\[[^\]]*\])?\{([^}]+)\}", body))
    deps = sorted({cls.group(1).strip() if cls else "unknown"} |
                  {p.strip() for group in packages for p in group.split(",")})
    features = []
    checks = [("figures", r"\\includegraphics|\\begin\{figure"),
              ("tables", r"\\begin\{(?:tabular|table|longtable)"),
              ("bibliography", r"\\bibliography|\\printbibliography|\\begin\{thebibliography"),
              ("math", r"\\begin\{(?:equation|align|gather)|\\\["),
              ("tikz", r"\\begin\{tikzpicture\}"),
              ("hyperlinks", r"\\href|\\hyperref"),
              ("theorems", r"\\newtheorem|\\begin\{theorem\}"),
              ("algorithms", r"\\begin\{algorithm"),
              ("colors", r"\\textcolor|\\color\{"),
              ("index", r"\\makeindex|\\printindex")]
    for name, pattern in checks:
        if re.search(pattern, text):
            features.append(name)
    return (cls.group(1).strip() if cls else "unknown"), deps, features


def classify(error: str) -> str:
    low = error.lower()
    checks = [("biber_not_installed", "no such file or directory: 'biber'"),
              ("biber_not_installed", "cannot start: biber"),
              ("minted_requires_shell_escape", "cannot highlight code"),
              ("minted_requires_shell_escape", "minted executable is unavailable"),
              ("missing_bib_database", "couldn't open database file"),
              ("missing_bibtex_style", "couldn't open style file"),
              ("missing_babel_french_language", "unknown option 'french'"),
              ("missing_babel_latin_language", "unknown option 'latin'"),
              ("missing_revtex4_2_class", "revtex4-2.cls"),
              ("bibliography_style_conflict", "not compatible with author-year citations"),
              ("eps_requires_conversion_without_shell_escape", "eps-converted-to"),
              ("package_definition_conflict", "already defined"),
              ("timeout", "timed out"),
              ("unresolved_references_or_citations", "unresolved"),
              ("auxiliary_files_did_not_converge", "did not converge"),
              ("pdf_not_valid", "pdf could not be opened"),
              ("prepared_tree_differs_from_source", "prepared tree differs from pristine")]
    for reason, needle in checks:
        if needle in low:
            return reason
    if re.search(r"encoding file [`'][^`']+\.(?:def|fd)[`'] not found", error, re.I):
        return "missing_font_encoding"
    if re.search(r"file [`'][^`']+\.cls[`'] not found", error, re.I):
        return "missing_class"
    if re.search(r"file [`'][^`']+\.sty[`'] not found", error, re.I):
        return "missing_package"
    if re.search(r"file [`'][^`']+\.(?:png|jpe?g|pdf|eps|ps|bmp|tiff?)[`'] not found",
                 error, re.I):
        return "missing_image"
    if re.search(r"file [`'][^`']+[`'] not found", error, re.I):
        return "missing_package_or_class"
    return "reference_compile_error"


def first_failure(error: str) -> str:
    lines = [x.strip() for x in error.splitlines() if x.strip()]
    for predicate in (lambda x: x.startswith("!"),
                      lambda x: "error:" in x.lower(),
                      lambda x: "not found" in x.lower(),
                      lambda x: "couldn't open" in x.lower(),
                      lambda x: "revtex4-2.cls" in x.lower(),
                      lambda x: "no pages of output" in x.lower(),
                      lambda x: "exited" in x.lower()):
        for line in lines:
            if predicate(line):
                return line[:400]
    return lines[0][:400] if lines else ""


def reference_provenance() -> dict:
    which = shutil.which("pdflatex")
    if not which:
        raise SystemExit("pdflatex is not on PATH")
    realpath = Path(which).resolve()
    digest = sha256_path(realpath)
    if digest != EXPECTED_REFERENCE_SHA:
        raise SystemExit(f"pinned reference SHA mismatch: {digest}")
    version = subprocess.run(["pdflatex", "--version"], capture_output=True, text=True,
                             check=False).stdout.splitlines()
    if not version or "3.141592653-2.6-1.40.29" not in version[0]:
        raise SystemExit(f"unexpected pdflatex version: {version[:1]}")
    def tool_version(name: str) -> str:
        try:
            if name == "makeindex":
                # makeindex has no version flag; EOF on stdin prints its banner.
                result = subprocess.run([name], capture_output=True, text=True,
                                        stdin=subprocess.DEVNULL, check=False)
            else:
                result = subprocess.run([name, "--version"], capture_output=True, text=True,
                                        check=False)
            return (result.stdout or result.stderr).splitlines()[0]
        except FileNotFoundError:
            return "not installed"
    env = environment()
    keys = ("SOURCE_DATE_EPOCH", "FORCE_SOURCE_DATE", "TZ", "LC_ALL",
            "openin_any", "openout_any", "TMPDIR")
    return {
        "engine": "pdfLaTeX 3.141592653-2.6-1.40.29 (TeX Live 2026), no shell escape",
        "binary": which, "binary_realpath": str(realpath),
        "binary_sha256": digest,
        "binary_sha1": hashlib.sha1(realpath.read_bytes()).hexdigest(),
        "version": version[:3],
        "command": REFERENCE,
        "environment_effective": {k: env.get(k) for k in keys},
        "environment_note": ("texbench.build.environment() sets these for every "
                             "engine/tool invocation; TMPDIR is /var/tmp."),
        "tools": {"bibtex": tool_version("bibtex"),
                  "makeindex": tool_version("makeindex"),
                  "biber": tool_version("biber")},
        "python": sys.version.splitlines()[0],
        "base_head": BASE_HEAD,
        "harness": "bench/texbench unchanged; public prepare/build APIs only",
        "timing_note": ("report-local wrapper around texbench.build.execute records "
                        "exact invocation wall-clock duration; argv/cwd/env unchanged"),
        "generated_utc": utc(),
        "raw_cache": str(CACHE),
    }


def load_results() -> dict:
    if RESULTS.exists():
        return load_json(RESULTS)
    return {"schema_version": 1, "generated_utc": utc(),
            "reference": reference_provenance(), "cases": []}


def save_results(results: dict) -> None:
    results["generated_utc"] = utc()
    results["counts"] = counts(load_lock())
    RESULTS.write_text(json.dumps(results, indent=1) + "\n")


def timing_for(log_name: str) -> dict:
    for record in INVOCATIONS:
        if Path(record["log"]).name == log_name:
            return {k: record.get(k) for k in
                    ("duration_seconds", "started_utc", "finished_utc", "error")}
    return {}


def save_pass_artifacts(base: Path, info: dict, work: Path) -> dict:
    aux_root = base / "aux"
    external_root = base / "external"
    if aux_root.exists():
        shutil.rmtree(aux_root)
    if external_root.exists():
        shutil.rmtree(external_root)
    passes = []
    for snapshot in info["snapshots"]:
        number = snapshot["pass"]
        pass_dir = aux_root / f"pass-{number}"
        files = {}
        for relative, data in sorted(snapshot["files"].items()):
            path = pass_dir / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            files[relative] = {"bytes": len(data), "sha256": sha256_bytes(data),
                               "path": str(path)}
        engine_log = work / f"engine-pass-{number}.txt"
        present = {p.suffix for p in (work.rglob("*")) if p.is_file()}
        passes.append({"pass": number, "auxiliary": files,
                       "auxiliary_suffix_presence": {
                           suffix: (suffix in present) for suffix in sorted(AUX_SUFFIXES)},
                       "engine_log": {"path": str(engine_log),
                                      "bytes": engine_log.stat().st_size,
                                      "sha256": sha256_path(engine_log)},
                       "engine_timing": timing_for(engine_log.name)})
    external_by_pass = {}
    for number, files in sorted(info["external_outputs"].items()):
        pass_dir = external_root / f"pass-{number}"
        saved = {}
        for relative, data in sorted(files.items()):
            path = pass_dir / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            saved[relative] = {"bytes": len(data), "sha256": sha256_bytes(data),
                               "path": str(path)}
        external_by_pass[str(number)] = saved
    commands = []
    for command in info.get("external_commands", []):
        log = work / command["log"]
        commands.append({"tool": command["tool"], "argv": command["argv"],
                         "pass": command["pass"],
                         "log": {"path": str(log), "bytes": log.stat().st_size,
                                 "sha256": sha256_path(log)},
                         "timing": timing_for(log.name)})
    return {"passes_detail": passes, "external_commands": commands,
            "external_outputs": external_by_pass}


def artifact_map_from_case(case: dict) -> list[dict]:
    return case.get("passes_detail", [])


def compile_cases(ids: list[str], timeout: float, max_passes: int) -> None:
    lock = load_lock()
    results = load_results()
    done = {x["id"] for x in results["cases"]}
    for ident in ids:
        if ident in done:
            print(f"{ident}: already recorded")
            continue
        item = item_by_id(lock, ident)
        base = CACHE / "reference-work" / ident
        entry = {"id": ident, "suite": "stage5-arxiv", "timeout_seconds": timeout,
                 "max_passes": max_passes, "status": "not_run",
                 "native_status": "not_run", "declared_compiler": item.get("declared_compiler"),
                 "reason": None, "error_excerpt": None}
        if item.get("status") == "excluded_not_pdflatex":
            entry.update({"status": "excluded_not_pdflatex",
                          "reason": item.get("reason"),
                          "error_excerpt": item.get("error_excerpt")})
            results["cases"].append(entry)
            save_results(results)
            print(f"{ident}: EXCLUDED {item.get('reason')}")
            continue
        if not item.get("archive_sha256"):
            entry.update({"status": "not_downloaded",
                          "reason": item.get("reason") or "not_downloaded",
                          "error_excerpt": item.get("error_excerpt")})
            results["cases"].append(entry)
            save_results(results)
            print(f"{ident}: NOT RUN {entry['reason']}")
            continue
        if not item.get("main_tex"):
            entry.update({"status": "reference_unavailable",
                          "reason": item.get("reason") or "main_input_not_unique",
                          "error_excerpt": item.get("error_excerpt")})
            results["cases"].append(entry)
            save_results(results)
            print(f"{ident}: UNAVAILABLE {entry['reason']}")
            continue
        try:
            if base.exists():
                shutil.rmtree(base)
            base.mkdir(parents=True)
            item["class"], item["dependencies"], item["features"] = scan_source(
                Path(item["source_path"]), item["main_tex"])
            case = {"id": ident, "suite": "stage5-arxiv",
                    "source": Path(item["source_path"]), "main": item["main_tex"],
                    "features": item["features"]}
            preparation = prepare(case, base / "prepared", timeout=timeout,
                                  variant="unmodified")
            item["preparation"] = preparation
            entry["preparation"] = preparation
            if (preparation["variant"] != "unmodified"
                    or preparation["compile_fixes"] or preparation["replacements"]
                    or preparation["converted_eps"]
                    or preparation["latin_modern_injected"]):
                raise CorpusError("stage-5 requires pristine unmodified source")
            if preparation["prepared_tree_sha256"] != item["filetree_sha256"]:
                raise CorpusError("prepared tree differs from pristine source tree")
            work = base / "work"
            shutil.copytree(base / "prepared", work)
            INVOCATIONS.clear()
            info = build(REFERENCE, item["main_tex"], work, timeout=timeout,
                         max_passes=max_passes, run_tools=True)
            if not info["converged"]:
                raise BuildError("auxiliary files did not converge",
                                 log=str(work / f"engine-pass-{info['passes']}.txt"))
            final_log = work / f"engine-pass-{info['passes']}.txt"
            log_text = final_log.read_text(errors="replace")
            bad = [x for x in log_text.splitlines()
                   if x.startswith("!") or "Fatal error occurred" in x]
            if bad:
                raise BuildError("TeX errors present: " + "\n".join(bad[:10]),
                                 log=str(final_log))
            if not any(x.startswith("Output written on") for x in log_text.splitlines()):
                raise BuildError("log has no Output written line", log=str(final_log))
            pdf = work / (Path(item["main_tex"]).stem + ".pdf")
            if not pdf.is_file() or not pdf.stat().st_size:
                raise BuildError("output PDF missing or empty", log=str(final_log))
            try:
                import fitz
                with fitz.open(pdf) as document:
                    pages = document.page_count
            except Exception as exc:
                raise ValueError(f"PDF could not be opened: {type(exc).__name__}: {exc}") from exc
            artifacts = save_pass_artifacts(base, info, work)
            external_summary = [
                {"tool": c["tool"], "argv": c["argv"], "pass": c["pass"],
                 "duration_seconds": c["timing"].get("duration_seconds"),
                 "log_sha256": c["log"]["sha256"]}
                for c in artifacts["external_commands"]]
            entry.update({
                "status": "reference_ready", "passes": info["passes"],
                "converged": info["converged"], "pages": pages,
                "pdf": str(pdf), "pdf_bytes": pdf.stat().st_size,
                "pdf_sha256": sha256_path(pdf),
                "auxiliary_final": {
                    name: {"bytes": len(data), "sha256": sha256_bytes(data),
                           "path": str(base / "aux" / f"pass-{info['passes']}" / name)}
                    for name, data in sorted(info["snapshots"][-1]["files"].items())},
                "auxiliary_sha256": info["auxiliary_sha256"],
                "passes_detail": artifacts["passes_detail"],
                "external_commands": artifacts["external_commands"],
                "external_outputs": artifacts["external_outputs"],
                "warnings": info.get("warnings", [])[:20],
                "warnings_count": len(info.get("warnings", [])),
                "reference_log": str(final_log),
                "reference_work": str(base),
                "reason": None, "error_excerpt": None})
            item["status"] = "reference_ready"
            item["reason"] = None
            item["error_excerpt"] = None
            item["reference"] = {
                "status": "reference_ready", "passes": info["passes"],
                "converged": info["converged"], "pages": pages,
                "pdf_bytes": pdf.stat().st_size, "pdf_sha256": sha256_path(pdf),
                "auxiliary_sha256": info["auxiliary_sha256"],
                "external_commands": external_summary,
                "warnings_count": len(info.get("warnings", [])),
                "reference_log": str(final_log), "reference_work": str(base)}
            item["reference_work"] = str(base)
            print(f"{ident}: READY {pages}p {info['passes']}pass "
                  f"{len(external_summary)}tool {sha256_path(pdf)[:12]}")
        except (BuildError, CorpusError, ValueError, OSError) as exc:
            message = str(exc)
            log_path = getattr(exc, "log", None)
            if log_path and Path(log_path).is_file():
                log_tail = Path(log_path).read_text(errors="replace")[-4000:]
                message = message + "\n--- log tail ---\n" + log_tail
            entry.update({"status": "reference_unavailable",
                          "reason": classify(message),
                          "error_first_line": first_failure(message),
                          "error_excerpt": message[-4000:],
                          "reference_work": str(base),
                          "error_log": str(log_path) if log_path else None,
                          "invocations": list(INVOCATIONS)})
            item["status"] = "reference_unavailable"
            item["reason"] = entry["reason"]
            item["error_excerpt"] = message[-1500:]
            item["reference_work"] = str(base)
            print(f"{ident}: UNAVAILABLE {entry['reason']}")
        results["cases"].append(entry)
        save_lock(lock)
        save_results(results)
    print(json.dumps(counts(lock), indent=1))


def verify() -> int:
    lock, results = load_lock(), load_json(RESULTS)
    cases = {c["id"]: c for c in results["cases"]}
    checked = 0
    for item in lock["items"]:
        ident = item["id"]
        if item.get("archive_sha256"):
            archive = Path(item["archive_path"])
            assert archive.is_file(), ident
            assert sha256_path(archive) == item["archive_sha256"], ident
            assert archive.stat().st_size == item["archive_bytes"], ident
        if item.get("filetree_sha256"):
            source = Path(item["source_path"])
            assert tree_digest(source) == item["filetree_sha256"], ident
            if item.get("main_tex"):
                assert sha256_path(source / item["main_tex"]) == item["main_sha256"], ident
        case = cases.get(ident)
        if case and case.get("status") == "reference_ready":
            assert case["pdf_sha256"] == item["reference"]["pdf_sha256"], ident
            assert sha256_path(Path(case["pdf"])) == case["pdf_sha256"], ident
            for pass_entry in case["passes_detail"]:
                for name, record in pass_entry["auxiliary"].items():
                    assert sha256_path(Path(record["path"])) == record["sha256"], (ident, name)
                log = pass_entry["engine_log"]
                assert sha256_path(Path(log["path"])) == log["sha256"], ident
            for pass_files in case["external_outputs"].values():
                for name, record in pass_files.items():
                    assert sha256_path(Path(record["path"])) == record["sha256"], (ident, name)
            for command in case["external_commands"]:
                assert sha256_path(Path(command["log"]["path"])) == command["log"]["sha256"], ident
            prepared = Path(case["reference_work"]) / "prepared"
            if prepared.is_dir():
                assert tree_digest(prepared) == case["preparation"]["prepared_tree_sha256"], ident
                if (case["preparation"]["variant"] == "unmodified"
                        and not case["preparation"]["compile_fixes"]
                        and not case["preparation"]["converted_eps"]):
                    assert tree_digest(prepared) == item["filetree_sha256"], ident
            checked += 1
        print(f"{ident}: archive/tree ok {case['status'] if case else 'no-result'}")
    print(f"verified {checked} ready cases and every pinned archive/source tree")
    return 0


def replay(ident: str | None, timeout: float) -> int:
    lock = load_lock()
    if ident is None:
        ready = [x for x in lock["items"] if x.get("status") == "reference_ready"]
        if not ready:
            print("no reference-ready case to replay")
            return 1
        item = min(ready, key=lambda x: (x["reference"]["pdf_bytes"],
                                         x["reference"]["passes"]))
        ident = item["id"]
    else:
        item = item_by_id(lock, ident)
    if item.get("status") != "reference_ready":
        raise SystemExit(f"{ident} is not reference-ready")
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    base = CACHE / f"replay-{stamp}" / ident
    base.mkdir(parents=True)
    case = {"id": ident, "suite": "stage5-arxiv", "source": Path(item["source_path"]),
            "main": item["main_tex"], "features": item.get("features", [])}
    preparation = prepare(case, base / "prepared", timeout=timeout, variant="unmodified")
    work = base / "work"
    shutil.copytree(base / "prepared", work)
    INVOCATIONS.clear()
    info = build(REFERENCE, item["main_tex"], work, timeout=timeout,
                 max_passes=4, run_tools=True)
    pdf = work / (Path(item["main_tex"]).stem + ".pdf")
    got_aux = info["auxiliary_sha256"]
    ref_case = next(c for c in load_json(RESULTS)["cases"] if c["id"] == ident)
    got_passes = [
        {"pass": s["pass"], "sha256": s["sha256"]} for s in info["snapshots"]]
    expected_passes = [
        {"pass": p["pass"], "sha256": {n: r["sha256"] for n, r in p["auxiliary"].items()}}
        for p in ref_case["passes_detail"]]
    got_external = {
        str(pass_no): {name: sha256_bytes(data) for name, data in files.items()}
        for pass_no, files in info["external_outputs"].items()}
    expected_external = {
        str(pass_no): {name: r["sha256"] for name, r in files.items()}
        for pass_no, files in ref_case["external_outputs"].items()}
    match = (info["passes"] == ref_case["passes"]
             and sha256_path(pdf) == ref_case["pdf_sha256"]
             and got_aux == ref_case["auxiliary_sha256"]
             and got_passes == expected_passes
             and got_external == expected_external
             and preparation["prepared_tree_sha256"] == item["filetree_sha256"])
    result = {"id": ident, "replayed_utc": utc(), "match": match,
              "passes": info["passes"], "pdf_sha256": sha256_path(pdf),
              "pdf_bytes": pdf.stat().st_size,
              "auxiliary_sha256": got_aux,
              "aux_snapshots": got_passes,
              "external_outputs": got_external,
              "preparation": preparation,
              "invocations": INVOCATIONS}
    (base / "replay.json").write_text(json.dumps(result, indent=1) + "\n")
    print(f"{ident}: replay {'identical' if match else 'MISMATCH'} "
          f"{info['passes']}pass {sha256_path(pdf)[:12]} -> {base}")
    return 0 if match else 1


def main() -> int:
    os.environ["TMPDIR"] = "/var/tmp"
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["init", "fetch", "metadata", "compile",
                                         "verify", "replay", "reclassify",
                                         "refine-failures", "show"])
    parser.add_argument("ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--max-passes", type=int, default=4)
    parser.add_argument("--delay", type=float, default=3)
    args = parser.parse_args()
    if args.mode == "init":
        init_lock()
    elif args.mode == "fetch":
        fetch(args.ids or list(SELECTION_IDS), args.delay)
    elif args.mode == "metadata":
        metadata(args.ids or list(SELECTION_IDS), args.delay)
    elif args.mode == "compile":
        compile_cases(args.ids or list(SELECTION_IDS), args.timeout, args.max_passes)
    elif args.mode == "verify":
        return verify()
    elif args.mode == "replay":
        return replay(args.ids[0] if args.ids else None, args.timeout)
    elif args.mode == "reclassify":
        reclassify()
    elif args.mode == "refine-failures":
        refine_failures()
    else:
        print(json.dumps(counts(load_lock()), indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
