#!/usr/bin/env python3
"""Run the separate frame-pointer profile binary with the retained SIGPROF sampler.

Never used for timed numbers.  Fresh directory per repetition, same frozen
flags/format/inputs as the timed campaign.  Every run is checked for exit 0,
TeX errors and expected pages before its stack file is accepted.
"""
from __future__ import annotations

import importlib.util
import json
import os
import shutil
import subprocess
import sys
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
PROFILE = CACHE / "profile"
RUNS = PROFILE / "runs"
BIN = CACHE / "bin/lrs-vm-profile"
SO = CACHE / "bin/lrsprof.so"
LRS_FMT = bench.LRS_FMT
# case, fixture, assets, job, runs, timeout, expected pages
CASES = [
    ("startup", "startup.tex", [], "startup", 10, 60, None),
    ("long", "long.tex", [], "long", 6, 180, 55),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", 3, 180, None),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", 3, 180, None),
    ("arxiv-2611.14493", None, [], "main", 3, 180, 10),
    ("arxiv-2401.02010", None, [], "main", 3, 180, 27),
]


def sha256(path: Path) -> str:
    return bench.sha256(path)


def main() -> int:
    if RUNS.exists():
        print(f"refusing to overwrite profile runs {RUNS}", file=sys.stderr)
        return 2
    RUNS.mkdir(parents=True)
    meta = {
        "profile_binary": str(BIN), "profile_sha256": sha256(BIN),
        "profile_bytes": BIN.stat().st_size,
        "sampler": str(SO), "sampler_sha256": sha256(SO),
        "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
        "runs": {},
    }
    for case, fixture, assets, job, runs, timeout, pages in CASES:
        case_dir = RUNS / case
        case_dir.mkdir()
        git = case_dir / "inputs"
        git.mkdir()
        rec_inputs = bench.copy_inputs(case, fixture, assets, git)
        source = fixture if fixture is not None else "main.tex"
        records = []
        for i in range(runs):
            d = case_dir / f"r{i:02d}"
            for p in sorted(git.rglob("*")):
                if p.is_file():
                    dst = d / p.relative_to(git)
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(p, dst)
            out = d / "stacks.txt"
            env = bench.child_env()
            env["LD_PRELOAD"] = str(SO)
            env["LRS_PROF_OUT"] = str(out)
            cmd = [str(BIN), "-interaction=batchmode", "-no-shell-escape",
                   f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
                   source]
            p = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               preexec_fn=lambda: os.sched_setaffinity(0, {3}))
            log = d / f"{job}.log"
            text = log.read_text(errors="replace") if log.exists() else ""
            errors = [ln for ln in text.splitlines() if ln.startswith("!")]
            pdf = d / f"{job}.pdf"
            count = None
            if pdf.exists():
                try:
                    import fitz
                    doc = fitz.open(pdf)
                    count = doc.page_count
                    doc.close()
                except Exception:
                    count = -1
            stacks = out.read_text().splitlines() if out.exists() else []
            first = stacks[0] if stacks else ""
            samples = int(first.split("count ")[-1]) if "count " in first else 0
            rec = {"run": i, "cwd": str(d), "exit": p.returncode,
                   "log_errors": errors, "pages": count,
                   "stack_samples": samples, "stack_lines": len(stacks),
                   "pdf_sha256": sha256(pdf) if pdf.exists() else None}
            valid = (p.returncode == 0 and not errors
                     and (pages is None or count == pages) and samples > 0)
            rec["valid"] = valid
            records.append(rec)
            if not valid:
                meta["runs"][case] = records
                (PROFILE / "profile-runs.json").write_text(
                    json.dumps(meta, indent=2))
                print(f"FAIL INVALID PROFILE RUN {case}/r{i}: {rec}",
                      file=sys.stderr)
                return 1
            print(f"profile {case} r{i}: {samples} samples, exit 0, "
                  f"pages {count}", flush=True)
        meta["runs"][case] = records
        meta["inputs"] = meta.get("inputs", {})
        meta["inputs"][case] = rec_inputs
        (PROFILE / "profile-runs.json").write_text(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
