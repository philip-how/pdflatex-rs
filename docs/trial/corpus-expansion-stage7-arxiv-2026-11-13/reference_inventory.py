#!/usr/bin/env python3
"""Report-local reference-only intake for the stage-7 arXiv corpus batch.

This driver is deliberately outside the harness.  It uses the existing public
``texbench.prepare.prepare`` and ``texbench.build.build`` APIs unchanged,
downloads official arXiv source archives sequentially, and compiles the
pristine main input with the pinned pdfLaTeX reference.  It never runs the
native engine, edits a source, installs a package, or changes the harness.

Raw archives, extracted trees, reference work trees, per-pass auxiliary bytes,
per-pass logs and PDFs live under the HOME cache, never in git.

Stage 7 selects exactly 30 new SOURCE-intake IDs before any download or
compile: the 10 metadata-only entries left unselected in stage 6's pinned
40-entry official catalogue, plus the first 20 new-distinct entries from a
new fixed official arXiv API query over ``cat:math.DG`` submitted
2024-01-01..2024-03-31 sorted by submitted date ascending.  Selection is
metadata-only and is not filtered by source availability, archive size or
compile outcome.  The intentional 10-entry overlap is with prior metadata
inventory only; prior SOURCE-attempt overlap is zero.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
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
STAGE5_LOCK = ROOT / "docs/trial/corpus-expansion-stage5-arxiv-2026-11-13/source-lock.json"
STAGE6_LOCK = ROOT / "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/source-lock.json"
STAGE6_INVENTORY = ROOT / "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/new-catalogue-metadata.json"
CLASS_LOCK = ROOT / "docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json"
ORIGINAL_LOCK = ROOT / "bench/texbench/corpus/sources.lock.json"
BASE_HEAD = "5b8d6b4ca1b30d4506222410cf4e9c63fe5732d7"
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13")
LOCK = HERE / "source-lock.json"
RESULTS = HERE / "reference-results.json"
INVENTORY = HERE / "new-catalogue-metadata.json"
UA = "texbench-stage7/0.1 (LaTeX compatibility research; reference-only)"
EXPECTED_REFERENCE_SHA = "1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b"
MAX_ARCHIVE = 20 * 1024 * 1024
MAX_BATCH_BYTES = 100 * 1024 * 1024
MAX_EXPANDED_BATCH = 2 * 1024 * 1024 * 1024
MAX_ITEMS = 30
REUSED_COUNT = 10
NEW_COUNT = 20

# Fixed official arXiv API query for part B.  The 20 selected entries are the
# first 20 new-distinct metadata entries in the pinned response, recorded
# before any source download or compilation.  The query/category/date and
# response are fixed; no outcome-based replacement is allowed.
INVENTORY_QUERY = {
    "search_query": "cat:math.DG AND submittedDate:[202401010000 TO 202403312359]",
    "start": "0",
    "max_results": "60",
    "sortBy": "submittedDate",
    "sortOrder": "ascending",
}
INVENTORY_URL = "http://export.arxiv.org/api/query?" + urllib.parse.urlencode(INVENTORY_QUERY)
SELECTION = []  # Filled from new-catalogue-metadata.json by load_inventory().
SELECTION_IDS: list[str] = []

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


def load_inventory() -> dict:
    if not INVENTORY.exists():
        raise SystemExit(f"missing new metadata inventory: {INVENTORY}; run inventory first")
    inventory = load_json(INVENTORY)
    selected = [e for e in inventory["entries"] if e.get("selected")]
    SELECTION.clear()
    SELECTION.extend((e["id"], e["primary_category"], e["rationale"]) for e in selected)
    SELECTION_IDS.clear()
    SELECTION_IDS.extend(e["id"] for e in selected)
    return inventory


def catalog() -> dict[str, dict]:
    return {x["id"]: x for x in load_inventory()["entries"] if x.get("selected")}


def selection_spec(ident: str) -> dict:
    entry = catalog().get(ident)
    if entry is None:
        raise SystemExit(f"not in this batch's selected inventory: {ident}")
    return {"id": ident, "category": entry["primary_category"],
            "rationale": entry["rationale"]}


def _arxiv_base(item: dict) -> str | None:
    revision = item.get("arxiv") or item.get("revision")
    if revision:
        return revision.rsplit("v", 1)[0]
    # The stage-1 lock predates the explicit arxiv field and uses
    # arxiv-<id> item IDs; the id itself is the version-stripped key.
    ident = item.get("id", "")
    return ident[len("arxiv-"):] if ident.startswith("arxiv-") else None


def _lock_arxiv_bases(path: Path) -> set[str]:
    data = load_json(path)
    found = set()
    for item in data.get("items", []):
        base = _arxiv_base(item)
        if base:
            found.add(base)
    return found


def exclusion_sets() -> dict:
    stage1 = load_json(STAGE1_LOCK)
    stage2 = load_json(STAGE2_LOCK)
    stage3 = load_json(STAGE3_LOCK)
    stage4 = load_json(STAGE4_LOCK)
    stage5 = load_json(STAGE5_LOCK)
    stage6 = load_json(STAGE6_LOCK)
    classlock = load_json(CLASS_LOCK)
    original = load_json(ORIGINAL_LOCK)
    catalogue = load_json(CANDIDATES)["items"]
    stage6_catalogue = load_json(STAGE6_INVENTORY)

    stage1_ids = sorted({x["id"] for x in stage1["items"]})
    stage2_ids = sorted({x["id"] for x in stage2["items"]})
    stage3_ids = sorted({x["id"] for x in stage3["items"]})
    stage4_ids = sorted({x["id"] for x in stage4["items"]})
    stage5_ids = sorted({x["id"] for x in stage5["items"]})
    stage6_ids = sorted({x["id"] for x in stage6["items"]})
    class_ids = sorted({x["id"] for x in classlock["items"]})
    catalogue_ids = sorted({x["id"] for x in catalogue if x.get("arxiv")})
    all_locked = sorted(set(stage1_ids) | set(stage2_ids) | set(stage3_ids) |
                        set(stage4_ids) | set(stage5_ids) | set(stage6_ids) |
                        set(class_ids) | set(catalogue_ids))

    # Source-attempt basis: every stage 1-6 source lock, the class-breadth
    # lock and the eight original papers.  This is the set against which
    # stage-7 SOURCE-attempt overlap must be zero.
    source_attempt_arxiv = sorted(
        _lock_arxiv_bases(STAGE1_LOCK) | _lock_arxiv_bases(STAGE2_LOCK) |
        _lock_arxiv_bases(STAGE3_LOCK) | _lock_arxiv_bases(STAGE4_LOCK) |
        _lock_arxiv_bases(STAGE5_LOCK) | _lock_arxiv_bases(STAGE6_LOCK) |
        _lock_arxiv_bases(CLASS_LOCK) |
        {x["arxiv"].rsplit("v", 1)[0] for x in original["papers"].values()})

    # Metadata-inventory basis: the exhausted original 100-entry catalogue
    # and stage 6's full 40-entry official catalogue, including the 10
    # metadata-only entries stage 6 left unselected.  Stage 7 intentionally
    # reuses those 10, so overlap with this basis is expected and is not
    # source-attempt overlap.
    original_catalogue_arxiv = sorted({
        x["arxiv"].rsplit("v", 1)[0] for x in catalogue if x.get("arxiv")})
    stage6_catalogue_arxiv = sorted({
        e["arxiv"].rsplit("v", 1)[0] for e in stage6_catalogue["entries"]})
    metadata_arxiv = sorted(set(original_catalogue_arxiv) |
                            set(stage6_catalogue_arxiv))
    all_inventory_arxiv = sorted(set(source_attempt_arxiv) | set(metadata_arxiv))

    return {
        "stage1_locked_ids": stage1_ids,
        "stage2_locked_ids": stage2_ids,
        "stage3_locked_ids": stage3_ids,
        "stage4_locked_ids": stage4_ids,
        "stage5_locked_ids": stage5_ids,
        "stage6_locked_ids": stage6_ids,
        "class_locked_ids": class_ids,
        "original_catalogue_metadata_ids": catalogue_ids,
        "stage6_catalogue_metadata_ids": [
            f"arxiv-{e['arxiv']}" for e in stage6_catalogue["entries"]],
        "stage6_unselected_metadata_ids": [
            e["id"] for e in stage6_catalogue["entries"] if not e.get("selected")],
        "all_prior_locked_ids": all_locked,
        "source_attempt_arxiv": source_attempt_arxiv,
        "metadata_inventory_arxiv": metadata_arxiv,
        "all_inventory_arxiv": all_inventory_arxiv,
        "original_eight_arxiv": sorted(
            {x["arxiv"].rsplit("v", 1)[0] for x in original["papers"].values()}),
        "original_eight_names": sorted(original["papers"]),
        "dedup_basis_files": {
            "stage1_sources_lock": "docs/trial/corpus-expansion-stage1-2026-11-13/sources.lock.json",
            "stage2_source_lock": "docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json",
            "stage3_source_lock": "docs/trial/corpus-expansion-stage3-arxiv-2026-11-13/source-lock.json",
            "stage4_source_lock": "docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/source-lock.json",
            "stage5_source_lock": "docs/trial/corpus-expansion-stage5-arxiv-2026-11-13/source-lock.json",
            "stage6_source_lock": "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/source-lock.json",
            "stage6_catalogue": "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/new-catalogue-metadata.json",
            "class_breadth_source_lock": "docs/trial/corpus-class-breadth-intake-2026-11-13/source-lock.json",
            "original_catalogue": "docs/trial/corpus-expansion-stage1-2026-11-13/candidates.json",
            "original_eight": "bench/texbench/corpus/sources.lock.json",
        },
    }


def _dedup_hashes(exclusions: dict) -> dict:
    def digest(values: list[str]) -> str:
        return sha256_bytes(("\n".join(sorted(values)) + "\n").encode())
    return {
        "source_attempt_arxiv_sha256": digest(exclusions["source_attempt_arxiv"]),
        "metadata_inventory_arxiv_sha256": digest(
            exclusions["metadata_inventory_arxiv"]),
        "all_inventory_arxiv_sha256": digest(exclusions["all_inventory_arxiv"]),
    }


def inventory() -> None:
    """Build the stage-7 30-entry metadata inventory and select it once."""
    if INVENTORY.exists():
        print(f"stage-7 metadata inventory already exists: {INVENTORY}")
        return
    exclusions = exclusion_sets()
    source_prior = set(exclusions["source_attempt_arxiv"])
    metadata_prior = set(exclusions["metadata_inventory_arxiv"])
    all_prior = set(exclusions["all_inventory_arxiv"])
    stage6_catalogue = load_json(STAGE6_INVENTORY)
    reused = [e for e in stage6_catalogue["entries"] if not e.get("selected")]
    if len(reused) != REUSED_COUNT:
        raise SystemExit(
            f"stage 6 catalogue has {len(reused)} unselected entries, "
            f"need exactly {REUSED_COUNT}")
    for entry in reused:
        base = entry["arxiv"].rsplit("v", 1)[0]
        if base in source_prior:
            raise SystemExit(
                f"stage-6 unselected metadata entry was already source-attempted: {base}")
        if base not in metadata_prior:
            raise SystemExit(
                f"stage-6 unselected entry is absent from the inherited metadata basis: {base}")

    # Part B: one fixed official API query, response pinned exactly once.
    response = get(INVENTORY_URL, 10 * 1024 * 1024)
    ns = {"a": "http://www.w3.org/2005/Atom",
          "x": "http://arxiv.org/schemas/atom"}
    root = ET.fromstring(response)
    updated = root.findtext("a:updated", default="", namespaces=ns)
    new_entries = []
    new_selected = 0
    response_ranks = 0
    for rank, element in enumerate(root.findall("a:entry", ns), start=1):
        response_ranks += 1
        raw_id = element.findtext("a:id", default="", namespaces=ns)
        match = re.search(r"/abs/(.+?)v([1-9]\d*)$", raw_id)
        if not match:
            raise SystemExit(f"unparsable arXiv API id: {raw_id!r}")
        base_id, version = match.group(1), int(match.group(2))
        revision = f"{base_id}v{version}"
        ident = f"arxiv-{base_id}"
        title = " ".join((element.findtext("a:title", default="", namespaces=ns)).split())
        abstract = " ".join((element.findtext("a:summary", default="", namespaces=ns)).split())
        primary = element.find("x:primary_category", ns)
        categories = [c.attrib.get("term", "") for c in element.findall("a:category", ns)]
        overlap_source = base_id in source_prior
        overlap_metadata = base_id in metadata_prior
        selected = (not overlap_source and not overlap_metadata
                    and new_selected < NEW_COUNT)
        if selected:
            new_selected += 1
        new_entries.append({
            "id": ident, "arxiv": base_id, "revision": revision,
            "title": title,
            "published": element.findtext("a:published", default="", namespaces=ns),
            "updated": element.findtext("a:updated", default="", namespaces=ns),
            "primary_category": primary.attrib.get("term", "") if primary is not None else "",
            "categories": categories,
            "comment": " ".join((element.findtext("x:comment", default="", namespaces=ns)).split()),
            "journal_ref": " ".join((element.findtext("x:journal_ref", default="", namespaces=ns)).split()),
            "doi": element.findtext("x:doi", default="", namespaces=ns),
            "abstract": abstract,
            "source_url": f"https://arxiv.org/src/{revision}",
            "metadata_url": f"https://arxiv.org/abs/{revision}",
            "api_rank": rank, "selected": selected,
            "selected_rank": None,
            "dedup_status": ("duplicate_prior_source_or_metadata"
                             if (overlap_source or overlap_metadata)
                             else "new_distinct"),
            "overlap_prior_source_attempt": overlap_source,
            "overlap_prior_metadata_inventory": overlap_metadata,
            "rationale": (
                f"fixed official arXiv API query rank {rank}; metadata-only "
                "selection; no source inspection or compile-outcome filter"),
        })
    if new_selected != NEW_COUNT:
        raise SystemExit(
            f"new query yielded only {new_selected} new-distinct IDs, "
            f"need {NEW_COUNT}")
    selected_bases = {e["arxiv"] for e in reused} | {
        e["arxiv"] for e in new_entries if e["selected"]}
    if len(selected_bases) != MAX_ITEMS:
        raise SystemExit("stage-7 selected arXiv IDs are not 30 unique documents")

    entries = []
    rank_counter = 0
    for entry in reused:
        rank_counter += 1
        copy = dict(entry)
        copy.update({
            "metadata_source": "stage6_catalogue_unselected_metadata",
            "reused_from_stage6_inventory": True,
            "reused_metadata_api_rank": entry.get("api_rank"),
            "selected": True,
            "selected_rank": rank_counter,
            "dedup_status": "intentional_prior_metadata_overlap_no_source_attempt",
            "overlap_prior_source_attempt": False,
            "overlap_prior_metadata_inventory": True,
            "rationale": (
                "one of the 10 untouched metadata-only entries left unselected "
                "in stage 6's pinned 40-entry official catalogue; no prior "
                "source download or compile"),
        })
        entries.append(copy)
    for entry in new_entries:
        if not entry["selected"]:
            continue
        rank_counter += 1
        copy = dict(entry)
        copy.update({
            "metadata_source": "new_official_api_math.DG_2024Q1",
            "reused_from_stage6_inventory": False,
            "selected_rank": rank_counter,
        })
        entries.append(copy)

    hashes = _dedup_hashes(exclusions)
    selected_arxiv = sorted(selected_bases)
    payload = {
        "schema_version": 1,
        "kind": "stage7_official_arxiv_metadata_inventory",
        "generated_utc": utc(),
        "new_query": INVENTORY_QUERY,
        "new_query_url": INVENTORY_URL,
        "new_api_updated": updated,
        "new_api_response_bytes": len(response),
        "new_api_response_sha256": sha256_bytes(response),
        "new_api_entry_count": response_ranks,
        "reused_metadata": {
            "source": "docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/new-catalogue-metadata.json",
            "source_sha256": sha256_path(STAGE6_INVENTORY),
            "catalogue_entry_count": len(stage6_catalogue["entries"]),
            "catalogue_selected_count": sum(
                1 for e in stage6_catalogue["entries"] if e.get("selected")),
            "unselected_metadata_only_count": len(reused),
            "reused_count": len(reused),
            "reused_revisions": [e["revision"] for e in reused],
        },
        "entry_count": len(entries),
        "selection_count": len(entries),
        "selection_is_before_download": True,
        "selection_is_before_compile": True,
        "selection_policy": (
            "Stage 7 selects exactly 30 new SOURCE-intake documents before any "
            "download or compile: (A) all 10 metadata-only entries marked "
            "selected=false in stage 6's pinned 40-entry official catalogue, and "
            "(B) the first 20 new-distinct entries in one fixed official arXiv "
            "API response for cat:math.DG submitted 2024-01-01..2024-03-31 "
            "sorted by submitted date ascending.  Selection is metadata-only; "
            "no source inspection, archive size, availability or compile outcome "
            "was used and no failure was replaced.  The 10 A entries intentionally "
            "overlap prior metadata inventory but not any prior SOURCE attempt; "
            "the 20 B entries overlap neither prior source attempts nor prior "
            "metadata inventory."),
        "dedup_basis": {
            "prior_source_attempt_arxiv_count": len(source_prior),
            "prior_metadata_inventory_arxiv_count": len(metadata_prior),
            "prior_all_inventory_arxiv_count": len(all_prior),
            "original_catalogue_metadata_ids_count": len(
                exclusions["original_catalogue_metadata_ids"]),
            "stage6_catalogue_metadata_ids_count": len(
                exclusions["stage6_catalogue_metadata_ids"]),
            "stage6_unselected_metadata_ids_count": len(
                exclusions["stage6_unselected_metadata_ids"]),
            "selected_count": len(entries),
            "selected_overlap_with_prior_source_attempts": 0,
            "selected_overlap_with_prior_metadata_inventory": len(
                selected_bases & metadata_prior),
            "selected_overlap_with_prior_all_inventory": len(
                selected_bases & all_prior),
            "new_part_b_overlap_with_prior_source_attempts": 0,
            "new_part_b_overlap_with_prior_metadata_inventory": 0,
            "selected_arxiv_sha256": sha256_bytes(
                ("\n".join(selected_arxiv) + "\n").encode()),
            **hashes,
            "original_eight_arxiv": exclusions["original_eight_arxiv"],
            "files": exclusions["dedup_basis_files"],
        },
        "entries": entries,
    }
    assert len(entries) == MAX_ITEMS
    assert not (selected_bases & source_prior)
    INVENTORY.write_text(json.dumps(payload, indent=1) + "\n")
    print(f"wrote {INVENTORY} with {len(entries)} selected metadata entries "
          f"({len(reused)} reused + {new_selected} new); zero prior source-attempt overlap")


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
        "limit_skipped": sum(1 for x in items if x.get("status") == "limit_skipped"),
        "not_run": sum(1 for x in items if x.get("status") == "not_run"),
        "source_is_pdf_only_not_tex": sum(
            1 for x in items if x.get("reason") == "source_is_pdf_only_not_tex"),
        "ambiguous_main_not_attempted": sum(
            1 for x in items if x.get("reason") == "main_input_not_unique"),
        "reference_compile_attempted": sum(
            1 for x in items
            if x.get("status") == "reference_ready"
            or (x.get("status") == "reference_unavailable"
                and x.get("reason") not in
                ("source_is_pdf_only_not_tex", "main_input_not_unique")
                and not str(x.get("reason") or "").startswith("source_unavailable"))),
        "reference_compile_not_attempted": sum(
            1 for x in items
            if x.get("reason") in
            ("source_is_pdf_only_not_tex", "main_input_not_unique")
            or str(x.get("reason") or "").startswith("source_unavailable")),
        "unavailable_reasons": {
            reason: sum(1 for x in items
                        if x.get("status") == "reference_unavailable"
                        and x.get("reason") == reason)
            for reason in sorted({x.get("reason") for x in items
                                  if x.get("status") == "reference_unavailable"})},
        "pinned_not_compiled": sum(
            1 for x in items if x.get("status") in ("pinned", "inventory_only")),
        "native_not_run": len(items),
        "archive_bytes_total": sum(x.get("archive_bytes") or 0 for x in items),
        "archive_bytes_max": max((x.get("archive_bytes") or 0 for x in items), default=0),
        "expanded_bytes_total": sum(x.get("expanded_bytes") or 0 for x in items),
        "max_archive_bytes": MAX_ARCHIVE,
        "batch_limit_bytes": MAX_BATCH_BYTES,
        "max_expanded_batch_bytes": MAX_EXPANDED_BATCH,
        "stage7_metadata_entries": load_inventory()["entry_count"] if INVENTORY.exists() else 0,
        "selected_reused_stage6_metadata": sum(
            1 for x in lock.get("selection", [])
            if x.get("reused_from_stage6_inventory")),
        "selected_new_metadata": sum(
            1 for x in lock.get("selection", [])
            if not x.get("reused_from_stage6_inventory")),
        "original_catalogue_metadata_remaining": 0,
        "new_catalogue_selected": len(lock.get("selection", [])),
        "existing_reference_ready_before_batch": 89,
        "new_ready_only": ready,
        "distinct_reference_ready_after_batch": ready + 89,
        "reference_ready_total_reaches_100": ready + 89 >= 100,
        "native_acceptance_claim": False,
        "hundred_document_engine_acceptance_claim": False,
        "milestone_parity_claim": False,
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
    inv = load_inventory()
    exclusions = exclusion_sets()
    cat = catalog()
    source_prior = set(exclusions["source_attempt_arxiv"])
    metadata_prior = set(exclusions["metadata_inventory_arxiv"])
    if len(SELECTION_IDS) != len(set(SELECTION_IDS)) or len(SELECTION_IDS) != MAX_ITEMS:
        raise SystemExit(f"selection must be exactly {MAX_ITEMS} unique items")
    selected_arxiv = {cat[x]["arxiv"].rsplit("v", 1)[0] for x in SELECTION_IDS}
    if selected_arxiv & source_prior:
        raise SystemExit("selection duplicates a previously source-attempted arXiv ID")
    if len(selected_arxiv & metadata_prior) != REUSED_COUNT:
        raise SystemExit(
            "expected exactly the 10 intentional prior-metadata overlaps; "
            "part B must not overlap prior metadata inventory")
    if any(x not in cat for x in SELECTION_IDS):
        raise SystemExit("selected ID is absent from the stage-7 metadata inventory")
    selected = []
    for ident in SELECTION_IDS:
        spec = selection_spec(ident)
        entry = cat[ident]
        selected.append({"id": ident, "arxiv": entry["arxiv"],
                         "revision": entry["revision"], "title": entry["title"],
                         "published": entry.get("published"),
                         "metadata_source": entry["metadata_source"],
                         "reused_from_stage6_inventory": entry[
                             "reused_from_stage6_inventory"],
                         "source_url": entry["source_url"],
                         "metadata_url": entry["metadata_url"],
                         "primary_category": spec["category"],
                         "rationale": spec["rationale"]})
    lock = {
        "schema_version": 1,
        "generated_utc": utc(),
        "selection_policy": inv["selection_policy"],
        "source_inventory": "docs/trial/corpus-expansion-stage7-arxiv-2026-11-13/new-catalogue-metadata.json",
        "source_inventory_sha256": sha256_path(INVENTORY),
        "inventory_query": inv["new_query"],
        "inventory_api_response_sha256": inv["new_api_response_sha256"],
        "inventory_api_response_bytes": inv["new_api_response_bytes"],
        "new_api_entry_count": inv["new_api_entry_count"],
        "reused_metadata": inv["reused_metadata"],
        "selection_is_before_compile": True,
        "selection_is_before_download": True,
        "original_catalogue_metadata_remaining": 0,
        "max_archive_bytes": MAX_ARCHIVE,
        "max_batch_archive_bytes": MAX_BATCH_BYTES,
        "batch_limit_bytes": MAX_BATCH_BYTES,
        "max_expanded_batch_bytes": MAX_EXPANDED_BATCH,
        "dedup_basis": inv["dedup_basis"],
        "exclusions": {
            "stage1_locked_ids": exclusions["stage1_locked_ids"],
            "stage2_locked_ids": exclusions["stage2_locked_ids"],
            "stage3_locked_ids": exclusions["stage3_locked_ids"],
            "stage4_locked_ids": exclusions["stage4_locked_ids"],
            "stage5_locked_ids": exclusions["stage5_locked_ids"],
            "stage6_locked_ids": exclusions["stage6_locked_ids"],
            "class_locked_ids": exclusions["class_locked_ids"],
            "original_catalogue_metadata_ids_count": len(
                exclusions["original_catalogue_metadata_ids"]),
            "stage6_catalogue_metadata_ids_count": len(
                exclusions["stage6_catalogue_metadata_ids"]),
            "stage6_unselected_metadata_ids": exclusions[
                "stage6_unselected_metadata_ids"],
            "all_prior_locked_ids_count": len(exclusions["all_prior_locked_ids"]),
            "source_attempt_arxiv_count": len(exclusions["source_attempt_arxiv"]),
            "metadata_inventory_arxiv_count": len(
                exclusions["metadata_inventory_arxiv"]),
            "all_inventory_arxiv_count": len(exclusions["all_inventory_arxiv"]),
            "original_eight_arxiv": exclusions["original_eight_arxiv"],
            "original_eight_names": exclusions["original_eight_names"],
            "dedup_basis_files": exclusions["dedup_basis_files"],
            "source_attempt_arxiv_sha256": inv["dedup_basis"][
                "source_attempt_arxiv_sha256"],
            "metadata_inventory_arxiv_sha256": inv["dedup_basis"][
                "metadata_inventory_arxiv_sha256"],
            "all_inventory_arxiv_sha256": inv["dedup_basis"][
                "all_inventory_arxiv_sha256"],
            "selected_new_ids": len(SELECTION_IDS),
            "selected_new_metadata_ids": sum(
                1 for x in selected if not x["reused_from_stage6_inventory"]),
            "reused_metadata_ids": sum(
                1 for x in selected if x["reused_from_stage6_inventory"]),
            "selected_overlap_with_prior_source_attempts": 0,
            "selected_overlap_with_prior_metadata_inventory": len(
                selected_arxiv & metadata_prior),
        },
        "selection": selected,
        "items": [],
    }
    save_lock(lock)
    print(f"initialized {LOCK} with {len(selected)} selected IDs "
          f"({REUSED_COUNT} reused metadata + {NEW_COUNT} new); "
          f"zero overlap with {len(source_prior)} prior source-attempt arXiv IDs, "
          f"{len(selected_arxiv & metadata_prior)} intentional prior-metadata overlaps")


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
                                      "reference_compile_error",
                                      "source_compile_error"):
            continue
        text = ((case.get("error_first_line") or "") + "\n"
                + (case.get("error_excerpt") or ""))
        refined = classify(text)
        case["reason"] = refined
        case["error_first_line"] = first_failure(text)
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


def archive_expanded_bytes(data: bytes) -> int:
    """Sum declared member sizes before extraction; safe for this intake."""
    try:
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:*") as archive:
            return sum(entry.size for entry in archive)
    except tarfile.ReadError:
        pass
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            return sum(info.file_size for info in archive.infolist())
    except zipfile.BadZipFile:
        pass
    if data.startswith(b"\x1f\x8b"):
        with gzip_open(data) as compressed:
            return len(compressed.read(MAX_EXPANDED_BATCH + 1))
    return len(data)


def gzip_open(data: bytes):
    import gzip
    return gzip.GzipFile(fileobj=io.BytesIO(data))


def source_owned_bbl(source: Path) -> list[dict]:
    found = []
    for path in sorted(source.rglob("*.bbl")):
        if path.is_file():
            data = path.read_bytes()
            found.append({"path": path.relative_to(source).as_posix(),
                          "bytes": len(data), "sha256": sha256_bytes(data)})
    return found


def _limit_skip_remaining(lock: dict, ids: list[str], start: int,
                          reason: str, detail: str) -> None:
    for ident in ids[start:]:
        item = None
        try:
            item = item_by_id(lock, ident)
        except SystemExit:
            pass
        if item is None:
            continue
        if item.get("archive_sha256"):
            continue
        item["status"] = "limit_skipped"
        item["reason"] = reason
        item["error_excerpt"] = detail
        item["native_status"] = "not_run"
    save_lock(lock)


def fetch(ids: list[str], delay: float) -> None:
    lock, cat = load_lock(), catalog()
    selected = {x["id"] for x in lock["selection"]}
    known = {x["id"] for x in lock["items"]}
    total_bytes = sum(x.get("archive_bytes") or 0 for x in lock["items"])
    total_expanded = sum(x.get("expanded_bytes") or 0 for x in lock["items"])
    for index, ident in enumerate(ids):
        if ident not in selected:
            raise SystemExit(f"refusing to fetch outside the pre-registered selection: {ident}")
        if ident not in cat:
            raise SystemExit(f"not in this batch's new metadata inventory: {ident}")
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
                "source_url": entry["source_url"], "metadata_url": entry["metadata_url"],
                "archive_path": str(archive),
                "source_path": str(source), "archive_bytes": None,
                "archive_sha256": None, "expanded_bytes": None,
                "filetree_sha256": None, "main_tex": None,
                "main_sha256": None, "declared_compiler": None, "texlive_version": None,
                "declared_toplevel": [], "readme_sha256": None, "class": None,
                "dependencies": [], "features": [], "status": "inventory_only",
                "reason": None, "error_excerpt": None, "native_status": "not_run",
                "pinned_utc": utc(), "reference": None, "reference_work": None,
                "preparation": None, "source_owned_bbl": []}
        try:
            data = get(entry["source_url"], MAX_ARCHIVE + 1,
                       too_large=ArchiveLimitExceeded)
        except urllib.error.HTTPError as exc:
            item["status"] = "reference_unavailable"
            item["reason"] = (f"source_unavailable_official_src_http_{exc.code}"
                              if exc.code == 404 else "source_fetch_http_error")
            item["error_excerpt"] = (
                f"official arXiv /src returned HTTP {exc.code} {exc.reason}; "
                "no archive bytes written and no reference compile attempted")
            print(f"{ident}: SOURCE UNAVAILABLE HTTP {exc.code}")
            if ident in known:
                item_by_id(lock, ident).update(item)
            else:
                lock["items"].append(item)
                known.add(ident)
            save_lock(lock)
            continue
        except urllib.error.URLError as exc:
            item["status"] = "reference_unavailable"
            item["reason"] = "source_fetch_network_error"
            item["error_excerpt"] = (
                f"official arXiv /src network error: {exc}; no archive bytes "
                "written and no reference compile attempted")
            print(f"{ident}: SOURCE FETCH NETWORK ERROR")
            if ident in known:
                item_by_id(lock, ident).update(item)
            else:
                lock["items"].append(item)
                known.add(ident)
            save_lock(lock)
            continue
        except ArchiveLimitExceeded as exc:
            detail = (f"intake limit: {exc}; per-archive limit is {MAX_ARCHIVE} bytes; "
                      "no archive bytes written and no reference compile attempted")
            item["status"] = "limit_skipped"
            item["reason"] = "archive_exceeds_per_archive_limit"
            item["error_excerpt"] = detail
            print(f"{ident}: LIMIT SKIPPED per-archive limit")
            if ident in known:
                item_by_id(lock, ident).update(item)
            else:
                lock["items"].append(item)
                known.add(ident)
            save_lock(lock)
            _limit_skip_remaining(lock, ids, index + 1, "archive_exceeds_per_archive_limit",
                                  "stopped after a preceding per-archive intake limit")
            break
        if total_bytes + len(data) > MAX_BATCH_BYTES:
            detail = (f"intake limit: archive would raise compressed batch total above "
                      f"{MAX_BATCH_BYTES} bytes; no archive bytes written and no "
                      "reference compile attempted")
            item["status"] = "limit_skipped"
            item["reason"] = "cumulative_archive_limit"
            item["error_excerpt"] = detail
            print(f"{ident}: LIMIT SKIPPED cumulative compressed limit")
            if ident in known:
                item_by_id(lock, ident).update(item)
            else:
                lock["items"].append(item)
                known.add(ident)
            save_lock(lock)
            _limit_skip_remaining(lock, ids, index + 1, "cumulative_archive_limit",
                                  "stopped after a preceding aggregate compressed limit")
            break
        expanded = archive_expanded_bytes(data)
        if total_expanded + expanded > MAX_EXPANDED_BATCH:
            detail = (f"intake limit: archive would raise extracted cache total above "
                      f"{MAX_EXPANDED_BATCH} bytes; no archive bytes written and no "
                      "reference compile attempted")
            item["status"] = "limit_skipped"
            item["reason"] = "cumulative_extracted_limit"
            item["error_excerpt"] = detail
            print(f"{ident}: LIMIT SKIPPED cumulative extracted limit")
            if ident in known:
                item_by_id(lock, ident).update(item)
            else:
                lock["items"].append(item)
                known.add(ident)
            save_lock(lock)
            _limit_skip_remaining(lock, ids, index + 1, "cumulative_extracted_limit",
                                  "stopped after a preceding aggregate extracted-cache limit")
            break
        try:
            archive.parent.mkdir(parents=True, exist_ok=True)
            archive.write_bytes(data)
            total_bytes += len(data)
            item["archive_bytes"] = len(data)
            item["archive_sha256"] = sha256_bytes(data)
            item["expanded_bytes"] = expanded
            total_expanded += expanded
            if source.exists():
                shutil.rmtree(source)
            extract_source(data, source)
            item["filetree_sha256"] = tree_digest(source)
            item["source_owned_bbl"] = source_owned_bbl(source)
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
    checks = [("source_compile_error", "undefined control sequence"),
              ("biber_not_installed", "no such file or directory: 'biber'"),
              ("biber_not_installed", "cannot start: biber"),
              ("minted_requires_shell_escape", "cannot highlight code"),
              ("minted_requires_shell_escape", "minted executable is unavailable"),
              ("missing_bib_database", "couldn't open database file"),
              ("missing_bibtex_style", "couldn't open style file"),
              ("missing_babel_french_language", "unknown option 'french'"),
              ("missing_babel_latin_language", "unknown option 'latin'"),
              ("missing_revtex4_2_class", "revtex4-2.cls"),
              ("bibliography_style_conflict", "not compatible with author-year citations"),
              ("source_compile_error", "paragraph ended before"),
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
    if re.search(r"file [`'](?:cp\d+|utf8|utf16|utf32|latin\d|ansinew)[^`']*\.def[`'] not found",
                 error, re.I):
        return "missing_input_encoding"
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
                      lambda x: "undefined control sequence" in x.lower(),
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
        present = {Path(relative).suffix for relative in snapshot["files"]}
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
        entry = {"id": ident, "suite": "stage7-arxiv", "timeout_seconds": timeout,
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
        if item.get("status") == "limit_skipped":
            entry.update({"status": "limit_skipped",
                          "reason": item.get("reason"),
                          "error_excerpt": item.get("error_excerpt")})
            results["cases"].append(entry)
            save_results(results)
            print(f"{ident}: LIMIT SKIPPED {entry['reason']}")
            continue
        if not item.get("archive_sha256"):
            unavailable = (item.get("status") == "reference_unavailable"
                           or str(item.get("reason") or "").startswith("source_unavailable"))
            entry.update({
                "status": ("reference_unavailable" if unavailable else "not_run"),
                "reason": item.get("reason") or "not_downloaded",
                "error_excerpt": item.get("error_excerpt"),
                "native_status": "not_run"})
            results["cases"].append(entry)
            save_results(results)
            print(f"{ident}: {'UNAVAILABLE' if unavailable else 'NOT RUN'} {entry['reason']}")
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
            case = {"id": ident, "suite": "stage7-arxiv",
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
                raise CorpusError("stage-7 requires pristine unmodified source")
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
                "archive_sha256": item.get("archive_sha256"),
                "archive_bytes": item.get("archive_bytes"),
                "expanded_bytes": item.get("expanded_bytes"),
                "filetree_sha256": item.get("filetree_sha256"),
                "main_sha256": item.get("main_sha256"),
                "source_owned_bbl": item.get("source_owned_bbl", []),
                "bbl_provenance": ("source_owned" if item.get("source_owned_bbl")
                                   else ("external_tool" if any(
                                       c["tool"] == "bibtex" for c in artifacts["external_commands"])
                                         else "none")),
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
    case = {"id": ident, "suite": "stage7-arxiv", "source": Path(item["source_path"]),
            "main": item["main_tex"], "features": item.get("features", [])}
    preparation = prepare(case, base / "prepared", timeout=timeout, variant="unmodified")
    work = base / "work"
    shutil.copytree(base / "prepared", work)
    INVOCATIONS.clear()
    info = build(REFERENCE, item["main_tex"], work, timeout=timeout,
                 max_passes=4, run_tools=True)
    pdf = work / (Path(item["main_tex"]).stem + ".pdf")
    ref_case = next(c for c in load_json(RESULTS)["cases"] if c["id"] == ident)

    got_aux = {
        str(snapshot["pass"]): {
            name: {"bytes": len(data), "sha256": sha256_bytes(data)}
            for name, data in sorted(snapshot["files"].items())}
        for snapshot in info["snapshots"]}
    got_presence = {
        str(snapshot["pass"]): {
            suffix: (suffix in {Path(name).suffix for name in snapshot["files"]})
            for suffix in sorted(AUX_SUFFIXES)}
        for snapshot in info["snapshots"]}
    expected_aux = {
        str(p["pass"]): {name: {"bytes": r["bytes"], "sha256": r["sha256"]}
                         for name, r in p["auxiliary"].items()}
        for p in ref_case["passes_detail"]}
    expected_presence = {
        str(p["pass"]): p["auxiliary_suffix_presence"]
        for p in ref_case["passes_detail"]}
    got_external = {
        str(pass_no): {name: {"bytes": len(data), "sha256": sha256_bytes(data)}
                       for name, data in sorted(files.items())}
        for pass_no, files in info["external_outputs"].items()}
    expected_external = {
        str(pass_no): {name: {"bytes": r["bytes"], "sha256": r["sha256"]}
                       for name, r in files.items()}
        for pass_no, files in ref_case["external_outputs"].items()}
    got_logs = {}
    for snapshot in info["snapshots"]:
        number = snapshot["pass"]
        log = work / f"engine-pass-{number}.txt"
        got_logs[str(number)] = {
            "bytes": log.stat().st_size,
            "sha256": sha256_path(log),
            "timing": timing_for(log.name)}
    tool_count = len(info["external_commands"])
    tool_schedule = [
        {"tool": c["tool"], "argv": c["argv"], "pass": c["pass"]}
        for c in info["external_commands"]]
    tool_schedule_match = tool_schedule == [
        {"tool": c["tool"], "argv": c["argv"], "pass": c["pass"]}
        for c in ref_case["external_commands"]]
    archive_match = (sha256_path(Path(item["archive_path"])) == item["archive_sha256"]
                     and Path(item["archive_path"]).stat().st_size == item["archive_bytes"])
    tree_match = tree_digest(Path(item["source_path"])) == item["filetree_sha256"]
    prepared_match = preparation["prepared_tree_sha256"] == item["filetree_sha256"]
    pdf_sha = sha256_path(pdf) if pdf.is_file() else None
    pdf_bytes = pdf.stat().st_size if pdf.is_file() else None
    match = (info["passes"] == ref_case["passes"]
             and pdf_sha == ref_case["pdf_sha256"]
             and pdf_bytes == ref_case["pdf_bytes"]
             and got_aux == expected_aux
             and got_presence == expected_presence
             and got_external == expected_external
             and tool_count == len(ref_case["external_commands"])
             and tool_schedule_match
             and archive_match and tree_match and prepared_match)
    result = {
        "id": ident, "replayed_utc": utc(), "match": match,
        "input": {
            "main_tex": item["main_tex"],
            "main_sha256": item["main_sha256"],
            "archive_path": item["archive_path"],
            "archive_bytes": item["archive_bytes"],
            "archive_sha256": item["archive_sha256"],
            "source_path": item["source_path"],
            "filetree_sha256": item["filetree_sha256"],
            "prepared_tree_sha256": preparation["prepared_tree_sha256"],
            "preparation_variant": preparation["variant"],
            "compile_fixes": preparation["compile_fixes"],
            "replacements": preparation["replacements"],
            "converted_eps": preparation["converted_eps"],
            "latin_modern_injected": preparation["latin_modern_injected"],
        },
        "passes": info["passes"],
        "converged": info["converged"],
        "pass_schedule_match": info["passes"] == ref_case["passes"],
        "pdf_sha256": pdf_sha, "pdf_bytes": pdf_bytes,
        "pdf_match": pdf_sha == ref_case["pdf_sha256"],
        "tool_count": tool_count,
        "tool_count_match": tool_count == len(ref_case["external_commands"]),
        "tool_schedule": tool_schedule,
        "tool_schedule_match": tool_schedule_match,
        "auxiliary_by_pass": got_aux,
        "auxiliary_suffix_presence_by_pass": got_presence,
        "auxiliary_match": got_aux == expected_aux,
        "auxiliary_presence_match": got_presence == expected_presence,
        "external_outputs": got_external,
        "external_outputs_match": got_external == expected_external,
        "engine_logs": got_logs,
        "archive_match": archive_match,
        "source_tree_match": tree_match,
        "prepared_tree_match": prepared_match,
        "preparation": preparation,
        "invocations": INVOCATIONS,
    }
    (base / "replay.json").write_text(json.dumps(result, indent=1) + "\n")
    print(f"{ident}: replay {'IDENTICAL' if match else 'MISMATCH'} "
          f"{info['passes']}pass {tool_count}tool {pdf_sha[:12] if pdf_sha else 'NO-PDF'} "
          f"-> {base}")
    return 0 if match else 1


def main() -> int:
    os.environ["TMPDIR"] = "/var/tmp"
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["inventory", "init", "fetch", "metadata",
                                         "compile", "verify", "replay", "reclassify",
                                         "refine-failures", "show"])
    parser.add_argument("ids", nargs="*")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--max-passes", type=int, default=4)
    parser.add_argument("--delay", type=float, default=3)
    args = parser.parse_args()
    if args.mode != "inventory":
        load_inventory()
    if args.mode == "inventory":
        inventory()
    elif args.mode == "init":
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
