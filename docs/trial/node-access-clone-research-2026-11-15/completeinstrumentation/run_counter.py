#!/usr/bin/env python3
"""Untimed node-count diagnostic runner (research only, not a benchmark)."""
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path

import fitz

ROOT = Path("/home/philip/.t3/worktrees/latex-rs/t3-0fb3a12e-ecf33b8ab47e7bea")
CACHE = Path.home() / ".cache/latex-rs-node-access-clone-2026-11-15"
BIN = CACHE / "bin/lrs-vm-nodecount"
FMT = Path.home() / ".cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CORPUS = Path.home() / ".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13"
CASES = [
    ("long", "long.tex", 55),
    ("arxiv-2611.14493", None, 10),
    ("arxiv-2401.02010", None, 27),
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def prepare(case, fixture):
    d = CACHE / "runs" / case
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


def main():
    records = []
    for case, fixture, pages in CASES:
        d, files = prepare(case, fixture)
        source = fixture if fixture is not None else "main.tex"
        job = "long" if case == "long" else "main"
        cmd = [str(BIN), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={FMT}", f"-jobname={job}", "-progname=pdflatex", source]
        env = os.environ.copy()
        env.pop("LD_PRELOAD", None)
        env.update({"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                    "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
                    "LRS_NODECOUNT": "1"})
        stdout = (d / "stdout.txt").open("wb")
        stderr = (d / "stderr.txt").open("wb")
        p = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
                           stdout=stdout, stderr=stderr, timeout=180)
        stdout.close(); stderr.close()
        log = (d / f"{job}.log").read_text(errors="replace")
        errors = [line for line in log.splitlines() if line.startswith("!")]
        pdf = d / f"{job}.pdf"
        npages = fitz.open(pdf).page_count if pdf.exists() else None
        counter = [line for line in (d / "stderr.txt").read_text().splitlines()
                   if line.startswith("NODECOUNT")]
        rec = {"case": case, "exit": p.returncode, "tex_errors": errors,
               "pdf_pages": npages, "expected_pages": pages,
               "files": {f: sha256(d / f) for f in files},
               "counter": counter}
        if p.returncode != 0 or errors or npages != pages or not counter:
            raise SystemExit(f"FAILED {case}: {rec}")
        records.append(rec)
        print(f"{case}: exit0 pages={npages} files={len(files)}")
        for line in counter:
            print("  " + line)
    (CACHE / "counter-records.json").write_text(json.dumps(records, indent=2) + "\n")
    print("ALL_COUNTER_RUNS_PASS")


if __name__ == "__main__":
    main()
