#!/usr/bin/env python3
"""Compare Loom with a local pdflatex installation on generated papers.

Measures:
  * cold full compile (one pdflatex run vs one lrs run)
  * warm/edited compile latency (edit one word in the middle of the source)

Usage: python3 legacy/bench/compare.py [sections...]
"""
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BENCH = Path(__file__).resolve().parent
ROOT = BENCH.parent.parent  # Shared Cargo workspace target directory.
LRS = ROOT / "target/release/lrs"
PDFLATEX = Path.home() / ".TinyTeX/bin/x86_64-linux/pdflatex"
WORK = Path(tempfile.mkdtemp(prefix="loom-bench-"))


def run(cmd, cwd):
    t = time.perf_counter()
    subprocess.run(
        cmd,
        cwd=cwd,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    return (time.perf_counter() - t) * 1000.0


def edit_source(path: Path) -> None:
    text = path.read_text()
    mid = len(text) // 2
    # Find a safe word in the middle.
    m = re.search(r"\b(cache|layout|engine|paragraph)\b", text[mid:])
    if not m:
        return
    start = mid + m.start()
    end = mid + m.end()
    word = text[start:end]
    new = word + "s" if not word.endswith("s") else word[:-1]
    path.write_text(text[:start] + new + text[end:])


def bench_pdflatex(path):
    # Prepare aux once, then measure warm edits.
    cold = run([PDFLATEX, "-interaction=nonstopmode", path.name], path.parent)
    times = []
    for _ in range(5):
        edit_source(path)
        times.append(run([PDFLATEX, "-interaction=nonstopmode", path.name], path.parent))
    return {
        "cold_ms": cold,
        "warm_median_ms": statistics.median(times),
        "warm_min_ms": min(times),
        "warm_p95_ms": sorted(times)[-1],
    }


def bench_lrs(path, edits=15):
    cold = run([LRS, "build", path.name, "-o", path.with_suffix(".lrs.pdf").name], path.parent)
    p = subprocess.run(
        [LRS, "bench", path.name, "--edits", str(edits)],
        cwd=path.parent,
        capture_output=True,
        text=True,
        check=False,
    )
    out = p.stdout
    med = re.search(r"incremental: median ([\d.]+) ms", out)
    p95 = re.search(r"p95 ([\d.]+) ms", out)
    return {
        "cold_ms": cold,
        "incremental_median_ms": float(med.group(1)) if med else None,
        "incremental_p95_ms": float(p95.group(1)) if p95 else None,
    }


def main():
    sizes = [int(x) for x in sys.argv[1:]] or [8, 24, 60]
    results = []
    for sections in sizes:
        name = f"paper-{sections}"
        d = WORK / name
        d.mkdir()
        src = d / f"{name}.tex"
        with src.open("w") as f:
            subprocess.run(
                [sys.executable, str(BENCH / "gen_doc.py"), str(sections), "8"],
                stdout=f,
                check=True,
            )
        # pdflatex first (modifies source while measuring).
        p = bench_pdflatex(src)
        # Restore a clean source for Loom (the edits above are semantically
        # irrelevant, but keep the inputs identical for the cold run).
        with src.open("w") as f:
            subprocess.run(
                [sys.executable, str(BENCH / "gen_doc.py"), str(sections), "8"],
                stdout=f,
                check=True,
            )
        l = bench_lrs(src)
        pages = 0
        info = subprocess.run(
            ["pdfinfo", str(d / f"{name}.lrs.pdf")],
            capture_output=True,
            text=True,
        )
        m = re.search(r"Pages:\s+(\d+)", info.stdout)
        if m:
            pages = int(m.group(1))
        row = {
            "sections": sections,
            "pages": pages,
            "lrs_cold_ms": round(l["cold_ms"], 2),
            "pdflatex_cold_ms": round(p["cold_ms"], 2),
            "pdflatex_warm_ms": round(p["warm_median_ms"], 2),
            "lrs_incremental_ms": round(l["incremental_median_ms"], 2),
            "lrs_incremental_p95_ms": round(l["incremental_p95_ms"], 2),
            "speedup": round(p["warm_median_ms"] / l["incremental_median_ms"], 1),
        }
        results.append(row)
        print(json.dumps(row), flush=True)
    (BENCH / "results.json").write_text(json.dumps(results, indent=2) + "\n")
    shutil.rmtree(WORK, ignore_errors=True)


if __name__ == "__main__":
    main()
