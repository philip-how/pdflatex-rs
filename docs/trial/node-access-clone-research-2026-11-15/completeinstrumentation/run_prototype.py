#!/usr/bin/env python3
"""Untimed prototype correctness discriminator: flush clone removal vs
counter build of unmodified source.  Not a benchmark and not a settle run."""
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path

import fitz

ROOT = Path("/home/philip/.t3/worktrees/latex-rs/t3-0fb3a12e-ecf33b8ab47e7bea")
CACHE = Path.home() / ".cache/latex-rs-node-access-clone-2026-11-15"
BIN = CACHE / "bin/lrs-vm-flush-prototype"
FMT = Path.home() / ".cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CORPUS = Path.home() / ".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13"
CASES = [("long", "long.tex", 55), ("arxiv-2611.14493", None, 10), ("arxiv-2401.02010", None, 27)]


def sha256(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    recs = []
    for case, fixture, pages in CASES:
        d = CACHE / "prototype-runs" / case
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        if fixture:
            shutil.copy2(FIX / fixture, d / fixture)
        else:
            src = CORPUS / "cases" / case / "prepared"
            for f in sorted(src.rglob("*")):
                if f.is_file():
                    dst = d / f.relative_to(src)
                    dst.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(f, dst)
            for f in sorted((CORPUS / "cases" / case / "aux" / "candidate" / "pass-3").iterdir()):
                if f.is_file():
                    shutil.copy2(f, d / f.name)
        source = fixture if fixture else "main.tex"
        job = "long" if case == "long" else "main"
        cmd = [str(BIN), "-interaction=batchmode", "-no-shell-escape", f"-fmt={FMT}",
               f"-jobname={job}", "-progname=pdflatex", source]
        env = os.environ.copy()
        env.pop("LD_PRELOAD", None)
        env.update({"SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
                    "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"})
        p = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180)
        log = (d / f"{job}.log").read_text(errors="replace")
        assert p.returncode == 0, (case, p.returncode, p.stderr[-500:])
        assert not [x for x in log.splitlines() if x.startswith("!")], case
        np = fitz.open(d / f"{job}.pdf").page_count
        assert np == pages, (case, np)
        base = CACHE / "runs" / case
        pdf_equal = sha256(d / f"{job}.pdf") == sha256(base / f"{job}.pdf")
        aux_equal = all((d / n).read_bytes() == (base / n).read_bytes()
                        for n in ["main.aux"] if (d / n).exists() and (base / n).exists())
        rec = {"case": case, "exit": 0, "pages": np, "pdf_sha256": sha256(d / f"{job}.pdf"),
               "pdf_equal_unmodified_source_counter_build": pdf_equal,
               "aux_equal": aux_equal,
               "log_sha256": sha256(d / f"{job}.log")}
        assert pdf_equal, (case, "PDF differs")
        recs.append(rec)
        print(case, "pdf_equal", pdf_equal, "aux_equal", aux_equal, "pages", np)
    (CACHE / "prototype-records.json").write_text(json.dumps(recs, indent=2) + "\n")
    print("PROTOTYPE_PDF_IDENTITY_PASS")


if __name__ == "__main__":
    main()
