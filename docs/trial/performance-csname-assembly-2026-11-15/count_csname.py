#!/usr/bin/env python3
"""Untimed `do_cs_name` site counters for base and candidate counter binaries.

The counter binaries are diagnostic builds of `444fe5d3` with the retained
`evidence/instrumentation/{base,candidate}.patch` plus `csnamecount.rs`.
They are never used for timed numbers.  Each input is run once per variant in
the same prepared directory; stderr is retained and the two counter lines are
extracted into `summary.json`.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get(
    "CSNAME_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-csname-assembly-2026-11-15")))
FIX = HERE.parent / "benchmark-2026-11-11" / "fixtures"
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
ENGINES = {
    "base": CACHE / "bin/lrs-vm-counter-base",
    "candidate": CACHE / "bin/lrs-vm-counter-candidate",
}
OUT = CACHE / "counters"
CASES = [
    ("macro-csname", None, "macro-csname.tex", "macro-csname"),
    ("arxiv-2611.14493", "arxiv-2611.14493", "main.tex", "main"),
    ("arxiv-2401.02010", "arxiv-2401.02010", "main.tex", "main"),
]


def child_env() -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
    })
    return env


def prepare(case: str, corpus_case: str | None) -> Path:
    d = OUT / f"input-{case}"
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    if corpus_case is None:
        shutil.copy2(FIX / "macro-csname.tex", d / "macro-csname.tex")
        return d
    src = CORPUS / "cases" / corpus_case / "prepared"
    for f in sorted(src.rglob("*")):
        if f.is_file():
            dst = d / f.relative_to(src)
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(f, dst)
    aux = CORPUS / "cases" / corpus_case / "aux" / "candidate" / "pass-3"
    for f in sorted(aux.iterdir()):
        if f.is_file():
            shutil.copy2(f, d / f.name)
    return d


def main() -> int:
    summary = {"cases": {}}
    for case, corpus_case, source, job in CASES:
        d = prepare(case, corpus_case)
        entry = {"input": str(d), "source": source, "variants": {}}
        for variant, binary in ENGINES.items():
            if not binary.is_file():
                print(f"missing counter binary: {binary}", file=sys.stderr)
                return 2
            outdir = OUT / variant
            outdir.mkdir(parents=True, exist_ok=True)
            stderr_path = outdir / f"{case}.stderr"
            with stderr_path.open("wb") as err:
                p = subprocess.run(
                    [str(binary), "-interaction=batchmode", "-no-shell-escape",
                     f"-fmt={FMT}", f"-jobname={job}", "-progname=pdflatex",
                     source],
                    cwd=d, env=child_env(), stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL, stderr=err)
            text = stderr_path.read_text(errors="replace")
            lines = [ln for ln in text.splitlines()
                     if ln.startswith("CSNAMECOUNT ")
                     or ln.startswith("ALLOCGLOBAL ")]
            if p.returncode != 0 or len(lines) != 2:
                print(f"counter run failed for {case}/{variant}: exit "
                      f"{p.returncode}, markers {len(lines)}", file=sys.stderr)
                return 1
            entry["variants"][variant] = {
                "exit": p.returncode,
                "stderr": str(stderr_path),
                "markers": lines,
            }
            print(f"{case} {variant}: {lines[0]}")
            print(f"{case} {variant}: {lines[1]}")
        summary["cases"][case] = entry
    (OUT / "summary.json").write_text(json.dumps(summary, indent=2))
    print(f"wrote {OUT / 'summary.json'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
