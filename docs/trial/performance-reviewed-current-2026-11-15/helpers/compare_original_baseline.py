#!/usr/bin/env python3
"""Cheap cumulative illustration: retained 2026-11-14 baseline vs current.

Not part of the primary matrix and not a third campaign.  One matched `long`
and one matched real-paper pair set, n=3, same frozen flags/format/CPU,
alternating order.  The historical binary path is read-only and its hash is
verified before use.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location(
    "bench", HERE / "bench_reviewed_current.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

CACHE = Path(os.environ.get(
    "REVIEWED_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-reviewed-current-2026-11-15")))
OUT = CACHE / "baseline-illustration"
BASELINE = Path("/home/philip/.cache/latex-rs-build-tmp/"
                "perf-baseline-2026-11-14-target/release/lrs-vm")
BASELINE_SHA = ("8a47496b5b0885914018938ebdfba87caa69e505e5157e49318a"
                "1074401dff0c")
CURRENT = CACHE / "bin/lrs-vm-reviewed-current"
CASES = [
    ("long", "long.tex", [], "long", 180, 55),
    ("arxiv-2611.14493", None, [], "main", 180, 10),
]
REPS = 3


def run(engine: str, d: Path, job: str, source: str, timeout: int) -> dict:
    exe = BASELINE if engine == "baseline" else CURRENT
    cmd = [str(exe), "-interaction=batchmode", "-no-shell-escape",
           f"-fmt={bench.LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
           source]
    before = bench.snapshot()
    out = (d / "stdout.txt").open("wb")
    err = (d / "stderr.txt").open("wb")
    devnull = open(os.devnull, "rb")

    class Timeout(Exception):
        pass

    def alarm(_s, _f):
        raise Timeout()

    old = __import__("signal").signal(__import__("signal").SIGALRM, alarm)
    __import__("signal").alarm(timeout)
    t0 = time.perf_counter_ns()
    p = subprocess.Popen(cmd, cwd=d, env=bench.child_env(), stdin=devnull,
                         stdout=out, stderr=err,
                         preexec_fn=lambda: os.sched_setaffinity(0, {3}))
    timed_out = False
    try:
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    except Timeout:
        timed_out = True
        p.kill()
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    finally:
        __import__("signal").alarm(0)
        out.close()
        err.close()
        devnull.close()
    wall = time.perf_counter_ns() - t0
    after = bench.snapshot()
    log = d / f"{job}.log"
    text = log.read_text(errors="replace") if log.exists() else ""
    errors = [ln for ln in text.splitlines() if ln.startswith("!")]
    pdf = d / f"{job}.pdf"
    pages = None
    if pdf.exists():
        import fitz
        doc = fitz.open(pdf)
        pages = doc.page_count
        doc.close()
    reasons = bench.guard_reasons(timed_out, p.returncode, errors,
                                  pdf.exists(), pages,
                                  CASES_BY_ID[job][1], before, after)
    return {"engine": engine, "wall_ns": wall, "cpu_s": ru.ru_utime + ru.ru_stime,
            "maxrss_kb": ru.ru_maxrss, "exit": p.returncode, "pages": pages,
            "log_errors": errors, "invalid_reason": "; ".join(reasons) or None,
            "pdf_sha256": bench.sha256(pdf) if pdf.exists() else None,
            "cwd": str(d)}


CASES_BY_ID = {}


def main() -> int:
    if bench.sha256(BASELINE) != BASELINE_SHA:
        print("historical baseline hash mismatch", file=sys.stderr)
        return 2
    if OUT.exists():
        print(f"refusing to overwrite {OUT}", file=sys.stderr)
        return 2
    OUT.mkdir(parents=True)
    data = {"baseline": str(BASELINE), "baseline_sha256": BASELINE_SHA,
            "current": str(CURRENT), "current_sha256": bench.sha256(CURRENT),
            "reps": REPS, "cases": {}}
    for case, fixture, assets, job, timeout, pages in CASES:
        CASES_BY_ID[job] = (case, pages)
        entry = {"config": {"timeout": timeout, "pages": pages},
                 "warmups": [], "samples": []}
        for engine in ("baseline", "current"):
            d = OUT / case / "warmup" / engine
            d.mkdir(parents=True)
            bench.copy_inputs(case, fixture, assets, d)
            rec = run(engine, d, job,
                      fixture if fixture is not None else "main.tex", timeout)
            entry["warmups"].append(rec)
            if rec["invalid_reason"] or rec["pages"] != pages:
                data["cases"][case] = entry
                (OUT / "baseline-illustration.json").write_text(
                    json.dumps(data, indent=2))
                print(f"INVALID warmup {case}/{engine}: {rec['invalid_reason']}",
                      file=sys.stderr)
                return 1
        for rep in range(REPS):
            order = (("baseline", "current") if rep % 2 == 0
                     else ("current", "baseline"))
            for engine in order:
                d = OUT / case / f"r{rep}" / engine
                d.mkdir(parents=True)
                bench.copy_inputs(case, fixture, assets, d)
                rec = run(engine, d, job,
                          fixture if fixture is not None else "main.tex",
                          timeout)
                entry["samples"].append(rec)
                if rec["invalid_reason"] or rec["pages"] != pages:
                    data["cases"][case] = entry
                    (OUT / "baseline-illustration.json").write_text(
                        json.dumps(data, indent=2))
                    print(f"INVALID {case}/{engine}/r{rep}: "
                          f"{rec['invalid_reason']}", file=sys.stderr)
                    return 1
        pairs = []
        for rep in range(REPS):
            b = next(x for x in entry["samples"]
                     if x["engine"] == "baseline" and f"/r{rep}/" in x["cwd"])
            c = next(x for x in entry["samples"]
                     if x["engine"] == "current" and f"/r{rep}/" in x["cwd"])
            pairs.append({"rep": rep,
                          "baseline_ms": b["wall_ns"] / 1e6,
                          "current_ms": c["wall_ns"] / 1e6,
                          "current_over_baseline": c["wall_ns"] / b["wall_ns"],
                          "baseline_cpu_ms": b["cpu_s"] * 1000,
                          "current_cpu_ms": c["cpu_s"] * 1000})
        ratios = sorted(p["current_over_baseline"] for p in pairs)
        entry["pairs"] = pairs
        entry["median_ratio"] = ratios[len(ratios) // 2]
        data["cases"][case] = entry
        (OUT / "baseline-illustration.json").write_text(
            json.dumps(data, indent=2))
        print(f"{case}: current/baseline median "
              f"{entry['median_ratio']:.4f} pairs "
              f"{[round(x,4) for x in ratios]}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
