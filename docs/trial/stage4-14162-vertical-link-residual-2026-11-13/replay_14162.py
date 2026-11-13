#!/usr/bin/env python3
"""Focused source-only replay of arxiv-2611.14162 (stage-4 pilot).

Pinned retained schema-33 format, current fixed engine source, pristine pinned
source tree, exactly the two locked reference passes, no external tools, no
seeded final auxiliary files or PDF, every-pass auxiliary bytes retained, and
the public strict comparer (gate + normalized target + links + positions).

This is a report-local diagnostic driver, not a harness change.
"""
from __future__ import annotations

import hashlib
import json
import shutil
import sys
import time
from pathlib import Path

ROOT = Path("/home/philip/.t3/worktrees/latex-rs/t3-c82afa97")
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.build import build, _aux_files
from texbench.compare import compare_pdfs
from texbench.corpus import tree_digest
from texbench.prepare import prepare

HERE = Path(__file__).resolve().parent
# Raw candidate/aux/compare bytes stay outside git; only the report and the
# pinned result summary are committed.
OUT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/stage4-14162-recheck-2026-11-13/"
    "report-evidence"
)
SRC = Path(
    "/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13/"
    "sources/arxiv-2611.14162"
)
REFPDF = Path(
    "/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13/"
    "reference-work/arxiv-2611.14162/work/PB-2q-2_arX1v.pdf"
)
BINARY = ROOT / "target/debug/lrs-vm"
FORMAT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/"
    "pdflatex.lfmt"
)
MAIN = "PB-2q-2_arX1v.tex"
ENGINE = [
    str(BINARY),
    f"-fmt={FORMAT}",
    "-no-shell-escape",
    "-interaction=nonstopmode",
    "{main}",
]
AUX_SUFFIXES = [
    ".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot",
    ".nav", ".out", ".snm", ".toc",
]
EXPECT_SOURCE_SHA = "9160811241d885b915d6f19c60d20b290aeec6c84246f78c988e42e2cbe01d5f"
EXPECT_REF_SHA = "d50f5e476ea5efb9aef3411915c1eda1b1444546c31a90051dc4a0e6e6105f36"
EXPECT_FORMAT_SHA = "c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96"
EXPECT_BINARY_SHA = "252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18"


def sha(path: Path) -> str:
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def utc() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def dump(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=1) + "\n")


def presence(names: list[str]) -> dict[str, bool]:
    suffixes = {Path(name).suffix for name in names}
    return {suffix: suffix in suffixes for suffix in AUX_SUFFIXES}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    binary_before = sha(BINARY)
    format_before = sha(FORMAT)
    ref_before = sha(REFPDF)
    source_before = tree_digest(SRC)
    assert binary_before == EXPECT_BINARY_SHA, binary_before
    assert format_before == EXPECT_FORMAT_SHA, format_before
    assert ref_before == EXPECT_REF_SHA, ref_before
    assert source_before == EXPECT_SOURCE_SHA, source_before

    work = OUT / "work"
    if work.exists():
        shutil.rmtree(work)
    prep = prepare({"id": "arxiv-2611.14162", "source": str(SRC)}, work,
                   timeout=120, variant="unmodified")
    prepared_sha = tree_digest(work)
    assert prepared_sha == EXPECT_SOURCE_SHA, prepared_sha

    started = utc()
    result = build(ENGINE, MAIN, work, timeout=120, passes=2, run_tools=False,
                   external={}, max_passes=4)
    finished = utc()

    aux_root = OUT / "aux" / "candidate"
    aux_evidence = []
    for snap in result["snapshots"]:
        pass_dir = aux_root / f"pass-{snap['pass']}"
        pass_dir.mkdir(parents=True, exist_ok=True)
        files = {}
        for name, data in sorted(snap["files"].items()):
            target = pass_dir / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            files[name] = {
                "bytes": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
            }
        aux_evidence.append({
            "pass": snap["pass"],
            "files": files,
            "presence": presence(list(files)),
        })

    candidate = work / "PB-2q-2_arX1v.pdf"
    compare_dir = OUT / "compare"
    if compare_dir.exists():
        shutil.rmtree(compare_dir)
    comparison = compare_pdfs(REFPDF, candidate, compare_dir)

    reference = json.loads(Path(
        "/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-native-pilot-2026-11-13/"
        "cases/arxiv-2611.14162/case.json"
    ).read_text())
    reference_aux = {
        record["pass"]: {
            "sha256": record["sha256"],
            "presence": record["presence"],
        }
        for record in reference["candidate_aux_snapshots"]
    }
    aux_check = []
    for record in aux_evidence:
        ref = reference_aux[record["pass"]]
        aux_check.append({
            "pass": record["pass"],
            "hash_equal": record["files"] and {
                name: value["sha256"] for name, value in record["files"].items()
            } == ref["sha256"],
            "presence_equal": record["presence"] == ref["presence"],
        })

    source_after = tree_digest(SRC)
    results = {
        "id": "arxiv-2611.14162",
        "started_utc": started,
        "finished_utc": finished,
        "main": MAIN,
        "passes": 2,
        "external_tools": [],
        "source_sha256_before": source_before,
        "source_sha256_after": source_after,
        "source_unchanged": source_before == source_after,
        "prepared_tree_sha256": prepared_sha,
        "preparation": prep,
        "binary": str(BINARY),
        "binary_sha256_before": binary_before,
        "binary_sha256_after": sha(BINARY),
        "binary_bytes": BINARY.stat().st_size,
        "format": str(FORMAT),
        "format_sha256_before": format_before,
        "format_sha256_after": sha(FORMAT),
        "format_bytes": FORMAT.stat().st_size,
        "engine_argv": ENGINE,
        "environment": {
            "SOURCE_DATE_EPOCH": "946684800",
            "FORCE_SOURCE_DATE": "1",
            "TZ": "UTC",
            "LC_ALL": "C",
            "TMPDIR": "/var/tmp",
        },
        "reference_pdf": str(REFPDF),
        "reference_sha256_before": ref_before,
        "reference_sha256_after": sha(REFPDF),
        "reference_pages": comparison["reference_pages"],
        "candidate_pdf": str(candidate),
        "candidate_sha256": sha(candidate),
        "candidate_bytes": candidate.stat().st_size,
        "candidate_pages": comparison["candidate_pages"],
        "gate_passed": comparison["gate_passed"],
        "target_passed": comparison["target_passed"],
        "near_passed": comparison["near_passed"],
        "issues": comparison["issues"],
        "pages_with_differences": [
            {"page": page["page"], "counts": page["counts"]}
            for page in comparison["pages"] if page.get("counts")
        ],
        "target_differences": [
            page for page in comparison["target_pages"] if not page.get("identical")
        ],
        "aux_snapshots": aux_evidence,
        "aux_reference_check": aux_check,
        "aux_all_exact": all(
            entry["hash_equal"] and entry["presence_equal"] for entry in aux_check
        ),
        "warnings": result["warnings"],
    }
    dump(OUT / "results.json", results)
    dump(OUT / "compare-summary.json", comparison)

    print(json.dumps({
        "gate": results["gate_passed"],
        "target": results["target_passed"],
        "near": results["near_passed"],
        "candidate_sha256": results["candidate_sha256"],
        "candidate_bytes": results["candidate_bytes"],
        "pages": results["candidate_pages"],
        "aux_all_exact": results["aux_all_exact"],
        "source_unchanged": results["source_unchanged"],
        "reference_unchanged": results["reference_sha256_before"] == results["reference_sha256_after"],
        "pages_with_differences": results["pages_with_differences"],
    }, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
