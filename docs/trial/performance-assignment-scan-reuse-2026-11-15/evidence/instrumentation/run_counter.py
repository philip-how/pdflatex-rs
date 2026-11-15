#!/usr/bin/env python3
"""Run one untimed assignment-scan counter binary on the two real papers.

The two expected cases are arXiv:2611.14493 (10 pages) and 2401.02010
(27 pages).  Inputs are the prepared corpus sources plus the supplied
converged pass-3 auxiliaries.  Outputs are kept under
$CACHE/counters/{base,candidate}/ and also printed.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

CACHE = Path(os.environ.get(
    "SCANASSIGN_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-assignment-scan-2026-11-15")))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
FMT = Path(os.environ.get(
    "LRS_FMT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "etex-middle-delimiters-2026-11-13/pdflatex.lfmt")))
BINS = {
    "base": CACHE / "bin/lrs-vm-counter-base",
    "candidate": CACHE / "bin/lrs-vm-counter-candidate",
}
CASES = [("arxiv-2611.14493", 10), ("arxiv-2401.02010", 27)]


def child_env() -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
    })
    return env


def main() -> int:
    variant = sys.argv[1]
    if variant not in BINS:
        print("usage: run_counter.py base|candidate", file=sys.stderr)
        return 2
    for case, pages in CASES:
        d = CACHE / "counters" / "runs" / variant / case
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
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
        cmd = [str(BINS[variant]), "-interaction=batchmode",
               "-no-shell-escape", f"-fmt={FMT}", "-jobname=main",
               "-progname=pdflatex", "main.tex"]
        p = subprocess.run(
            cmd, cwd=d, env=child_env(), stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            preexec_fn=lambda: os.sched_setaffinity(0, {3}))
        log = d / "main.log"
        log_text = log.read_text(errors="replace") if log.exists() else ""
        pdf = d / "main.pdf"
        import fitz
        page_count = None
        if pdf.exists():
            doc = fitz.open(pdf)
            page_count = doc.page_count
            doc.close()
        line = next((ln for ln in p.stderr.decode("utf-8", "replace").splitlines()
                     if ln.startswith("SCANASSIGN ")), None)
        errors = [ln for ln in log_text.splitlines() if ln.startswith("!")]
        out = CACHE / "counters" / variant / f"{case}.txt"
        out.parent.mkdir(parents=True, exist_ok=True)
        text = (f"case={case} variant={variant} exit={p.returncode} "
                f"pages={page_count}/{pages} log_errors={len(errors)}\n"
                f"{line}\n")
        out.write_text(text)
        print(text, end="")
        if line is None or p.returncode != 0 or errors or page_count != pages:
            print(f"FAIL {case}: exit={p.returncode} pages={page_count}/{pages} "
                  f"errors={errors[:3]}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
