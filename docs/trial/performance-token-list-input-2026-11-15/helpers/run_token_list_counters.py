#!/usr/bin/env python3
"""Run the temporary token-list get_next counters once per case (untimed)."""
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
    "bench", HERE / "bench_token_list.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

CACHE = Path(os.environ.get(
    "TOKEN_LIST_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-token-list-input-2026-11-15")))
OUT = CACHE / "diagnostic/token-list-counters"
BIN = CACHE / "bin/lrs-vm-token-list-counter"
CASES = [
    ("startup", "startup.tex", [], "startup", 60, None),
    ("long", "long.tex", [], "long", 180, 55),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", 180, None),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", 180, None),
    ("hello", "hello.tex", [], "hello", 60, 1),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 120, 1),
    ("arxiv-2611.14493", None, [], "main", 180, 10),
    ("arxiv-2401.02010", None, [], "main", 180, 27),
]


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    meta = {"binary": str(BIN), "sha256": bench.sha256(BIN), "runs": {}}
    for case, fixture, assets, job, timeout, pages in CASES:
        d = OUT / case
        d.mkdir()
        bench.copy_inputs(case, fixture, assets, d)
        source = fixture if fixture is not None else "main.tex"
        env = bench.child_env()
        env["LRS_TOKEN_LIST_COUNTERS"] = "1"
        cmd = [str(BIN), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={bench.FMT}", f"-jobname={job}",
               "-progname=pdflatex", source]
        p = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE,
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
        counts = {}
        for line in err.splitlines():
            if line.startswith("TC "):
                _, name, value = line.split()
                counts[name] = int(value)
        rec = {"case": case, "exit": p.returncode, "log_errors": errors,
               "pages": count, "counts": counts,
               "pdf_sha256": bench.sha256(pdf) if pdf.exists() else None}
        rec["valid"] = (p.returncode == 0 and not errors
                        and (pages is None or count == pages))
        meta["runs"][case] = rec
        print(f"{case}: valid={rec['valid']} counts={counts}", flush=True)
        if not rec["valid"]:
            (OUT / "token-list-counters.json").write_text(
                json.dumps(meta, indent=2))
            return 1
    (OUT / "token-list-counters.json").write_text(json.dumps(meta, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
