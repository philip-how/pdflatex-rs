#!/usr/bin/env python3
"""Representative ordinary-CLI regression against the frozen reviewed binary.

This is not a new pdfTeX campaign: the frozen binary is the reviewed ordinary
baseline whose outputs were already pinned against pdfTeX 1.40.29.  Here the
current ordinary CLI must reproduce its PDF, log and full auxiliary-suffix
union byte for byte on representative fixtures and real papers.
"""
import hashlib
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FROZEN = Path("/home/philip/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate")
CURRENT = Path(os.environ.get("LRS_SESSION_RELEASE_BIN", "/var/tmp/hyperref-canonical-role-2026-11-15/target/release/lrs-vm"))
FORMAT = Path("/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt")
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CORPUS = Path.home() / ".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13/cases"
SEED = Path.home() / ".cache/latex-rs-incremental-foundation-2026-11-15/seed"
OUT = Path(os.environ.get("LRS_SESSION_GATES_OUT", "/var/tmp/lrs-ordinary-gates-2026-11-16"))
AUX = (".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot", ".nav", ".out", ".snm", ".toc")

CASES = [
    ("hello", "fixture", "hello.tex", "hello", [], None, []),
    ("gx", "fixture", "gx-article.tex", "gx-article", ["gx-assets"], None, []),
    ("long55", "fixture", "long.tex", "long", [], None, []),
    ("real-14493", "corpus", "main.tex", "main", [], "arxiv-2611.14493", []),
    ("real-02010", "corpus", "main.tex", "main", [], "arxiv-2401.02010", []),
]

ENV = {
    "SOURCE_DATE_EPOCH": "946684800",
    "FORCE_SOURCE_DATE": "1",
    "TZ": "UTC",
    "LC_ALL": "C",
    "LANG": "C",
    "TMPDIR": "/var/tmp",
}


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def prepare(case, dest):
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    name, kind, source, job, assets, corpus_id, warm = case
    if kind == "fixture":
        shutil.copy2(FIX / source, dest / source)
        for asset in assets:
            path = FIX / asset
            if path.is_dir():
                for f in sorted(path.iterdir()):
                    if f.is_file():
                        shutil.copy2(f, dest / f.name)
    else:
        shutil.copytree(CORPUS / corpus_id / "prepared", dest, dirs_exist_ok=True)
    if corpus_id:
        seed_dir = SEED / corpus_id
        for f in sorted(seed_dir.iterdir()):
            if f.is_file() and f.suffix in AUX:
                shutil.copy2(f, dest / f.name)


def copy_inputs(case, src, dest):
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)


def run(binary, case, cwd, tag):
    name, kind, source, job, assets, corpus_id, warm = case
    cmd = [str(binary), "-interaction=batchmode", "-no-shell-escape",
           f"-fmt={FORMAT}", f"-jobname={job}", "-progname=pdflatex", source]
    env = os.environ.copy()
    env.update(ENV)
    proc = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.DEVNULL,
                          stderr=subprocess.PIPE)
    return proc


def artifacts(directory, job):
    files = {}
    for f in sorted(directory.iterdir()):
        if not f.is_file():
            continue
        if f.suffix in AUX or f.name in (f"{job}.log", f"{job}.pdf"):
            files[f.name] = sha(f)
    return files


def digest(files, job, skip_pdf_log=False):
    h = hashlib.sha256()
    for name, value in sorted(files.items()):
        if skip_pdf_log and name in (f"{job}.log", f"{job}.pdf"):
            continue
        h.update(name.encode())
        h.update(b"\0")
        h.update(value.encode())
        h.update(b"\n")
    return h.hexdigest()


def main():
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    lines = ["case\tpass\tengine\tstatus\tpdf_sha\tlog_sha\taux_sha"]
    failures = []
    for case in CASES:
        name, kind, source, job, assets, corpus_id, warm = case
        for engine, binary in (("frozen", FROZEN), ("current", CURRENT)):
            base = OUT / name / "pass1" / engine
            prepare(case, base)
            proc = run(binary, case, base, "pass1")
            files = artifacts(base, job)
            lines.append(
                f"{name}\t1\t{engine}\t{proc.returncode}\t{files.get(job + '.pdf','-')}\t"
                f"{files.get(job + '.log','-')}\t{digest(files, job, True)}"
            )
        native = artifacts(OUT / name / "pass1" / "frozen", job)
        current = artifacts(OUT / name / "pass1" / "current", job)
        if native != current:
            failures.append(f"{name} pass1 differs")
        if name == "gx":
            for engine in ("frozen", "current"):
                base = OUT / name / "pass2" / engine
                copy_inputs(case, OUT / name / "pass1" / engine, base)
                proc = run(
                    [b for e, b in (("frozen", FROZEN), ("current", CURRENT)) if e == engine][0],
                    case, base, "pass2",
                )
                files = artifacts(base, job)
                lines.append(
                    f"{name}\t2\t{engine}\t{proc.returncode}\t{files.get(job + '.pdf','-')}\t"
                    f"{files.get(job + '.log','-')}\t{digest(files, job, True)}"
                )
            native = artifacts(OUT / name / "pass2" / "frozen", job)
            current = artifacts(OUT / name / "pass2" / "current", job)
            if native != current:
                failures.append(f"{name} pass2 differs")
    (OUT / "summary.tsv").write_text("\n".join(lines) + "\n")
    if failures:
        print("\n".join(failures))
        return 1
    print("all representative ordinary gates exact")
    return 0


if __name__ == "__main__":
    sys.exit(main())
