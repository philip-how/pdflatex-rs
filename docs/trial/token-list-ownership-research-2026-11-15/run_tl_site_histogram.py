#!/usr/bin/env python3
"""Run the temporary TokenList constructor call-site histogram (untimed).

Only the two real papers from the frozen 108-case readiness snapshot are run.
The instrumented binary is diagnostic and must never be timed.  Every run is
validated for exit status, TeX `!` lines and expected page count.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BENCH_PATH = (
    ROOT / "docs/trial/performance-reviewed-current-2026-11-15/helpers"
    / "bench_reviewed_current.py")
spec = importlib.util.spec_from_file_location("bench", BENCH_PATH)
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

CACHE = Path(os.environ.get(
    "TL_OWNERSHIP_CACHE",
    str(Path.home() / ".cache/latex-rs-token-list-ownership-2026-11-15")))
OUT = CACHE / "diagnostic/tl-site-histogram"
BIN = Path(os.environ.get("TL_SITE_BIN", str(CACHE / "bin/lrs-vm-tl-site-counter")))
CASES = [
    ("arxiv-2611.14493", None, [], "main", 180, 10),
    ("arxiv-2401.02010", None, [], "main", 180, 27),
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    meta = {"binary": str(BIN), "sha256": sha256(BIN), "runs": {}}
    for case, fixture, assets, job, timeout, pages in CASES:
        d = OUT / case
        d.mkdir()
        bench.copy_inputs(case, fixture, assets, d)
        source = fixture if fixture is not None else "main.tex"
        env = bench.child_env()
        env["LRS_TL_SITE_COUNTERS"] = "1"
        cmd = [str(BIN), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={bench.LRS_FMT}", f"-jobname={job}",
               "-progname=pdflatex", source]
        p = subprocess.run(
            cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout,
            preexec_fn=lambda: os.sched_setaffinity(0, {3}))
        err = p.stderr.decode(errors="replace")
        (d / "stderr.txt").write_text(err)
        log = d / f"{job}.log"
        text = log.read_text(errors="replace") if log.exists() else ""
        errors = [ln for ln in text.splitlines() if ln.startswith("!")]
        count = None
        pdf = d / f"{job}.pdf"
        if pdf.exists():
            import fitz
            doc = fitz.open(pdf)
            count = doc.page_count
            doc.close()
        lines = [ln for ln in err.splitlines() if ln.startswith("TLSITE ")]
        (d / "tl-site-lines.txt").write_text("\n".join(lines) + "\n")
        rec = {"case": case, "exit": p.returncode, "log_errors": errors,
               "pages": count, "site_lines": len(lines),
               "pdf_sha256": sha256(pdf) if pdf.exists() else None}
        rec["valid"] = (p.returncode == 0 and not errors
                        and (pages is None or count == pages))
        meta["runs"][case] = rec
        print(f"{case}: valid={rec['valid']} sites={len(lines)} "
              f"pages={count}", flush=True)
        if not rec["valid"]:
            (OUT / "tl-site-histogram.json").write_text(
                json.dumps(meta, indent=2))
            return 1
    (OUT / "tl-site-histogram.json").write_text(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
