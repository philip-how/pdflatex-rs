#!/usr/bin/env python3
"""Untimed allocation counters for the macro-argument ownership candidate.

Builds nothing.  Runs the separately instrumented counter binary once per
workload in a fresh directory with the frozen flags/environment, and retains
the full stderr (PERFCOUNTER lines), log and page check.  Never used for a
timed number.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "benchmark-2026-11-11"
FIX = OLD / "fixtures"
CACHE = Path(os.environ.get(
    "MACROARG_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-macro-argument-2026-11-15")))
BINARY = Path(os.environ.get(
    "MACROARG_COUNTER",
    str(CACHE / "bin/lrs-vm-counter-9255e7be")))
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
WORKTREE = Path(os.environ.get("LRS_WORKTREE", str(HERE.parents[2])))
RUNS = CACHE / "counters" / "runs"
CPU = 3

CASES = [
    ("startup", "startup.tex", [], "startup", None),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", None),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", None),
    ("hello", "hello.tex", [], "hello", 1),
    ("long", "long.tex", [], "long", 55),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 1),
    ("arxiv-2611.14493", None, [], "main", 10),
    ("arxiv-2401.02010", None, [], "main", 27),
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def prepare(case: str, fixture: str | None, assets: list[str]) -> Path:
    d = RUNS / case
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    if fixture is None:
        src = CORPUS / "cases" / case / "prepared"
        for f in sorted(src.rglob("*")):
            if f.is_file():
                dst = d / f.relative_to(src)
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(f, dst)
        aux = CORPUS / "cases" / case / "aux" / "candidate" / "pass-3"
        for f in sorted(aux.iterdir()):
            if f.is_file():
                shutil.copy2(f, d / f.name)
        return d
    shutil.copy2(FIX / fixture, d / fixture)
    for asset in assets:
        src = FIX / asset
        for f in (sorted(src.iterdir()) if src.is_dir() else [src]):
            shutil.copy2(f, d / f.name)
    return d


def main() -> int:
    RUNS.mkdir(parents=True, exist_ok=True)
    out = CACHE / "counters"
    meta = {
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "HEAD"],
            text=True).strip(),
        "source_diff_sha256": sha256(CACHE / "logs/counter-instrumentation.diff"),
        "counter_binary": str(BINARY),
        "counter_binary_sha256": sha256(BINARY),
        "counter_binary_bytes": BINARY.stat().st_size,
        "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
        "cpu_affinity": CPU,
        "environment": {"SOURCE_DATE_EPOCH": "946684800",
                        "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                        "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"},
        "cases": {},
    }
    env = os.environ.copy()
    env.update(meta["environment"])
    for case, fixture, assets, job, expected_pages in CASES:
        d = prepare(case, fixture, assets)
        source = fixture if fixture is not None else "main.tex"
        cmd = [str(BINARY), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
               source]
        t0 = time.perf_counter_ns()
        p = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                           preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
        wall_ms = (time.perf_counter_ns() - t0) / 1e6
        stderr = p.stderr.decode("utf-8", "replace")
        (out / f"{case}.counters.txt").write_text(stderr)
        counters = {}
        for line in stderr.splitlines():
            if line.startswith("PERFCOUNTER "):
                key, value = line[len("PERFCOUNTER "):].split("=", 1)
                counters[key] = int(value)
        log = d / f"{job}.log"
        log_text = log.read_text(errors="replace") if log.exists() else ""
        pdf = d / f"{job}.pdf"
        pages = None
        if pdf.exists():
            import fitz
            doc = fitz.open(pdf)
            pages = doc.page_count
            doc.close()
        rec = {
            "exit": p.returncode,
            "wall_ms_untimed": wall_ms,
            "counters": counters,
            "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
            "pdf_sha256": sha256(pdf) if pdf.exists() else None,
            "pages": pages,
            "log_errors": [ln for ln in log_text.splitlines()
                           if ln.startswith("!")],
        }
        meta["cases"][case] = rec
        print(f"{case}: exit={rec['exit']} pages={pages} "
              f"allocs={counters.get('ALLOC_CALLS')} "
              f"bytes={counters.get('ALLOC_BYTES')} "
              f"arg_lists={counters.get('ARG_LISTS')} "
              f"arg_allocs={counters.get('ARG_ALLOCS')} "
              f"arg_bytes={counters.get('ARG_BYTES')}", flush=True)
        if p.returncode != 0 or rec["log_errors"] or (
                expected_pages is not None and pages != expected_pages):
            print(f"FAIL {case}", flush=True)
            (out / "counters.json").write_text(json.dumps(meta, indent=2))
            return 1
    meta["finished_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    (out / "counters.json").write_text(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
