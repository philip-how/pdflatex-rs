#!/usr/bin/env python3
"""Untimed counter runner for the flush_node_list experiment.

Runs the two complete instrumented diagnostic builds on the three research
cases and writes a JSON record per engine/case.  Never timed.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import fitz

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CACHE = Path(os.environ.get(
    "FLUSH_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15")))
BIN = {
    "base": CACHE / "bin/lrs-vm-counter-base",
    "candidate": CACHE / "bin/lrs-vm-counter-candidate",
}
FMT = Path.home() / ".cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CORPUS = Path.home() / ".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13"
CASES = [
    ("long", "long.tex", "long", 55),
    ("arxiv-2611.14493", None, "main", 10),
    ("arxiv-2401.02010", None, "main", 27),
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def prepare(engine: str, case: str, fixture: str | None) -> tuple[Path, list[str]]:
    d = CACHE / "counters" / engine / case
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    files = []
    if fixture is not None:
        shutil.copy2(FIX / fixture, d / fixture)
        files.append(fixture)
    else:
        src = CORPUS / "cases" / case / "prepared"
        for f in sorted(src.rglob("*")):
            if f.is_file():
                dst = d / f.relative_to(src)
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(f, dst)
                files.append(str(f.relative_to(src)))
        aux = CORPUS / "cases" / case / "aux" / "candidate" / "pass-3"
        for f in sorted(aux.iterdir()):
            if f.is_file():
                shutil.copy2(f, d / f.name)
                files.append(f.name)
    return d, files


def main() -> int:
    records = []
    for case, fixture, job, pages in CASES:
        for engine in BIN:
            d, files = prepare(engine, case, fixture)
            source = fixture if fixture is not None else "main.tex"
            cmd = [str(BIN[engine]), "-interaction=batchmode", "-no-shell-escape",
                   f"-fmt={FMT}", f"-jobname={job}", "-progname=pdflatex", source]
            env = os.environ.copy()
            env.pop("LD_PRELOAD", None)
            env.update({"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
                        "LRS_FLUSHCOUNT": "1"})
            stdout = (d / "stdout.txt").open("wb")
            stderr = (d / "stderr.txt").open("wb")
            p = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
                               stdout=stdout, stderr=stderr, timeout=240)
            stdout.close()
            stderr.close()
            log = (d / f"{job}.log")
            log_text = log.read_text(errors="replace") if log.exists() else ""
            errors = [ln for ln in log_text.splitlines() if ln.startswith("!")]
            pdf = d / f"{job}.pdf"
            npages = fitz.open(pdf).page_count if pdf.exists() else None
            counter = [ln for ln in (d / "stderr.txt").read_text().splitlines()
                       if ln.startswith("FLUSHCOUNT")]
            produced = {}
            for f in sorted(d.iterdir()):
                if f.is_file() and f.name not in ("stdout.txt", "stderr.txt"):
                    produced[f.name] = {"bytes": f.stat().st_size, "sha256": sha256(f)}
            rec = {"engine": engine, "case": case, "exit": p.returncode,
                   "tex_errors": errors, "pdf_pages": npages, "expected_pages": pages,
                   "input_files": {f: sha256(d / f) for f in files},
                   "produced": produced, "counter": counter, "cmd": cmd}
            if p.returncode != 0 or errors or npages != pages or not counter:
                (d / "INVALID.txt").write_text(json.dumps(rec, indent=2) + "\n")
                print(f"FAILED {case}/{engine}: exit={p.returncode} "
                      f"errors={len(errors)} pages={npages} counter={len(counter)}",
                      file=sys.stderr)
                return 1
            records.append(rec)
            print(f"{case}/{engine}: exit0 pages={npages} counter-lines={len(counter)}")
    (CACHE / "counters" / "records.json").write_text(json.dumps(records, indent=2) + "\n")
    print("ALL_COUNTER_RUNS_PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
