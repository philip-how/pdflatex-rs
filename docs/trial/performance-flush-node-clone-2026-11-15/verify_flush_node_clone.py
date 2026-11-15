#!/usr/bin/env python3
"""Untimed correctness checks for the flush_node_list candidate.

Fresh directories, one pass, outside all timed samples:
  * hello/long/gx and both real papers: candidate PDF bytes equal the frozen
    baseline and (for real papers) the retained candidate; fresh pinned-pdfTeX
    strict gate; text/fonts/CMap equal; all 11 auxiliary suffixes by key union;
  * genuine two-pass gx; feature-status probe equal to pinned pdfTeX.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import fitz

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIX = HERE.parent / "benchmark-2026-11-11/fixtures"
CACHE = Path(os.environ.get(
    "FLUSH_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15")))
OUT = CACHE / "verification"
RUNS = OUT / "runs"
BASELINE = Path(os.environ.get(
    "LRS_BASELINE",
    str(Path.home() / ".cache/latex-rs-perf-assignment-scan-2026-11-15/"
        "bin/lrs-vm-candidate")))
CANDIDATE = Path(os.environ.get(
    "LRS_CANDIDATE",
    str(Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15/"
        "bin/lrs-vm-candidate")))
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
PDF_VERIFY = ROOT / "scripts/pdf-verify.py"
CPU = 3
AUX_SUFFIXES = {".aux", ".out", ".toc", ".bbl", ".bcf", ".idx", ".ind",
                ".lof", ".lot", ".nav", ".snm"}
ENGINES = {"baseline": BASELINE, "candidate": CANDIDATE, "pdftex": PDFTEX}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def child_env() -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
    })
    return env


def cmd_for(engine: str, job: str, fixture: str) -> list[str]:
    if engine == "pdftex":
        return [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
                f"-fmt={PDFTEX_FMT}", f"-jobname={job}", "-progname=pdflatex",
                fixture]
    return [str(ENGINES[engine]), "-interaction=batchmode", "-no-shell-escape",
            f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
            fixture]


def run(engine: str, tag: str, job: str, fixture: str) -> dict:
    d = RUNS / tag / engine
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    if tag.startswith("arxiv-"):
        src = CORPUS / "cases" / tag / "prepared"
        for f in sorted(src.rglob("*")):
            if f.is_file():
                dst = d / f.relative_to(src)
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(f, dst)
        aux_dir = CORPUS / "cases" / tag / "aux" / "candidate" / "pass-3"
        for f in sorted(aux_dir.iterdir()):
            if f.is_file():
                shutil.copy2(f, d / f.name)
    elif tag == "status":
        shutil.copy2(HERE.parent / "performance-baseline-2026-11-14" /
                     "status-probe.tex", d / fixture)
    else:
        shutil.copy2(FIX / fixture, d / fixture)
        if tag == "gx":
            for f in sorted((FIX / "gx-assets").iterdir()):
                shutil.copy2(f, d / f.name)
    before = sorted(p.name for p in d.iterdir())
    p = subprocess.run(cmd_for(engine, job, fixture), cwd=d, env=child_env(),
                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                       stderr=subprocess.PIPE,
                       preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    log = d / f"{job}.log"
    log_text = log.read_text(errors="replace") if log.exists() else ""
    pdf = d / f"{job}.pdf"
    aux = {}
    for q in sorted(d.iterdir()):
        if q.suffix in AUX_SUFFIXES:
            aux[q.name] = {"bytes": q.stat().st_size, "sha256": sha256(q),
                           "input": q.name in before}
    return {"dir": str(d), "cmd": cmd_for(engine, job, fixture),
            "exit": p.returncode,
            "stderr": p.stderr.decode("utf-8", "replace")[-2000:],
            "pdf": str(pdf) if pdf.exists() else None,
            "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
            "pdf_sha256": sha256(pdf) if pdf.exists() else None,
            "log_errors": [ln for ln in log_text.splitlines()
                           if ln.startswith("!")],
            "status_lines": [ln for ln in log_text.splitlines()
                             if "STATUS-" in ln],
            "aux": aux}


def run_twice(engine: str, job: str, fixture: str) -> dict:
    d = RUNS / "gx-two-pass" / engine
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    shutil.copy2(FIX / fixture, d / fixture)
    for f in sorted((FIX / "gx-assets").iterdir()):
        shutil.copy2(f, d / f.name)
    hashes, exits = [], []
    for _ in range(2):
        p = subprocess.run(cmd_for(engine, job, fixture), cwd=d,
                           env=child_env(), stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                           preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
        exits.append(p.returncode)
        pdf = d / f"{job}.pdf"
        hashes.append(sha256(pdf) if pdf.exists() else None)
    log = d / f"{job}.log"
    log_text = log.read_text(errors="replace") if log.exists() else ""
    pdf = d / f"{job}.pdf"
    aux = {}
    for q in sorted(d.iterdir()):
        if q.suffix in AUX_SUFFIXES:
            aux[q.name] = {"bytes": q.stat().st_size, "sha256": sha256(q)}
    return {"dir": str(d), "exits": exits, "pass_pdf_sha256": hashes,
            "pdf": str(pdf) if pdf.exists() else None,
            "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
            "pdf_sha256": sha256(pdf) if pdf.exists() else None,
            "log_errors": [ln for ln in log_text.splitlines()
                           if ln.startswith("!")],
            "aux": aux}


def font_inventory(doc):
    fonts, tounicode = set(), {}
    for page in doc:
        for f in page.get_fonts(full=True):
            xref, ext, ftype, basefont, _name, encoding = f[:6]
            base = basefont.split("+")[-1]
            fonts.add((base, ext, ftype, encoding))
            kind, value = doc.xref_get_key(xref, "ToUnicode")
            tounicode[base] = (doc.xref_stream(int(value.split()[0])).decode(
                "latin1") if kind == "xref" else None)
    return fonts, tounicode


def compare_pdf(ours: Path, oracle: Path) -> dict:
    gate = subprocess.run([sys.executable, str(PDF_VERIFY), str(ours),
                           str(oracle)], text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE)
    a, b = fitz.open(ours), fitz.open(oracle)
    text_equal = (a.page_count == b.page_count and
                  all(a[i].get_text() == b[i].get_text()
                      for i in range(a.page_count)))
    fa, ca = font_inventory(a)
    fb, cb = font_inventory(b)
    return {"ours": str(ours), "oracle": str(oracle),
            "ours_pages": a.page_count, "oracle_pages": b.page_count,
            "ours_bytes": ours.stat().st_size,
            "oracle_bytes": oracle.stat().st_size,
            "ours_sha256": sha256(ours), "oracle_sha256": sha256(oracle),
            "gate_exit": gate.returncode,
            "gate_stdout": gate.stdout.strip(),
            "gate_stderr": gate.stderr.strip(),
            "text_equal": text_equal, "fonts_equal": fa == fb,
            "tounicode_equal": ca == cb}


def aux_equal(a: dict, b: dict) -> bool:
    return (set(a) == set(b) and
            all(a[k]["sha256"] == b[k]["sha256"] for k in a))


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    report = {"started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
              "source_sha": subprocess.check_output(
                  ["git", "-C", str(ROOT), "rev-parse", "HEAD"],
                  text=True).strip(),
              "baseline": str(BASELINE), "baseline_sha256": sha256(BASELINE),
              "candidate": str(CANDIDATE),
              "candidate_sha256": sha256(CANDIDATE),
              "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
              "pdftex": str(PDFTEX), "pdftex_sha256": sha256(PDFTEX),
              "pdftex_format_sha256": sha256(PDFTEX_FMT),
              "aux_suffixes": sorted(AUX_SUFFIXES),
              "cases": {}, "pass": True}

    fixed = [("hello", "hello.tex", "hello"), ("long", "long.tex", "long"),
             ("gx", "gx-article.tex", "gx-article")]
    for tag, fixture, job in fixed:
        rec = {"runs": {}}
        for engine in ("baseline", "candidate", "pdftex"):
            rec["runs"][engine] = run(engine, tag, job, fixture)
        b, c, o = (rec["runs"]["baseline"], rec["runs"]["candidate"],
                   rec["runs"]["pdftex"])
        rec["candidate_bytes_equal_baseline"] = (
            c["pdf_sha256"] == b["pdf_sha256"] and c["pdf_sha256"] is not None)
        rec["candidate_aux_equal_baseline"] = aux_equal(c["aux"], b["aux"])
        rec["candidate_aux_equal_oracle"] = aux_equal(c["aux"], o["aux"])
        rec["candidate_vs_oracle"] = (
            compare_pdf(Path(c["pdf"]), Path(o["pdf"]))
            if c["pdf"] and o["pdf"] else None)
        rec["errors"] = c["log_errors"] + o["log_errors"]
        cv = rec["candidate_vs_oracle"]
        rec["pass"] = bool(
            c["exit"] == 0 and o["exit"] == 0 and not rec["errors"] and
            rec["candidate_bytes_equal_baseline"] and
            rec["candidate_aux_equal_baseline"] and
            rec["candidate_aux_equal_oracle"] and cv and
            cv["gate_exit"] == 0 and cv["text_equal"] and
            cv["fonts_equal"] and cv["tounicode_equal"])
        report["cases"][tag] = rec
        report["pass"] = report["pass"] and rec["pass"]
        print(f"{tag}: bytes_eq_baseline={rec['candidate_bytes_equal_baseline']}"
              f" aux_eq={rec['candidate_aux_equal_baseline']}"
              f" gate={cv['gate_exit'] if cv else 'n/a'}"
              f" fonts={cv['fonts_equal'] if cv else 'n/a'}"
              f" cmap={cv['tounicode_equal'] if cv else 'n/a'}"
              f" pages={cv['ours_pages'] if cv else 'n/a'}", flush=True)

    for tag, expected_pages in (("arxiv-2611.14493", 10),
                                ("arxiv-2401.02010", 27)):
        case_json = json.loads(
            (CORPUS / "cases" / tag / "case.json").read_text())
        rec = {"expected_pages": expected_pages,
               "retained_candidate_sha256": case_json["candidate_sha256"],
               "retained_reference_sha256": case_json["reference_sha256"],
               "runs": {}}
        for engine in ("baseline", "candidate", "pdftex"):
            rec["runs"][engine] = run(engine, tag, "main", "main.tex")
        b, c, o = (rec["runs"]["baseline"], rec["runs"]["candidate"],
                   rec["runs"]["pdftex"])
        ref_pdf = Path(case_json["reference_pdf"])
        rec["candidate_bytes_equal_baseline"] = (
            c["pdf_sha256"] == b["pdf_sha256"] and c["pdf_sha256"] is not None)
        rec["candidate_bytes_equal_retained"] = (
            c["pdf_sha256"] == case_json["candidate_sha256"])
        rec["candidate_aux_equal_baseline"] = aux_equal(c["aux"], b["aux"])
        rec["candidate_aux_equal_oracle"] = aux_equal(c["aux"], o["aux"])
        rec["candidate_vs_oracle"] = (
            compare_pdf(Path(c["pdf"]), Path(o["pdf"]))
            if c["pdf"] and o["pdf"] else None)
        rec["candidate_vs_reference"] = (
            compare_pdf(Path(c["pdf"]), ref_pdf) if c["pdf"] else None)
        input_aux = CORPUS / "cases" / tag / "aux" / "candidate" / "pass-3"
        expected_aux = {p.name: {"sha256": sha256(p)}
                        for p in input_aux.iterdir()
                        if p.is_file() and p.suffix in AUX_SUFFIXES}
        rec["aux_unchanged"] = (
            set(expected_aux).issubset(c["aux"]) and
            all(c["aux"][k]["sha256"] == v["sha256"]
                for k, v in expected_aux.items()))
        rec["errors"] = c["log_errors"] + o["log_errors"]
        cv = rec["candidate_vs_oracle"]
        rv = rec["candidate_vs_reference"]
        rec["pass"] = bool(
            c["exit"] == 0 and o["exit"] == 0 and not rec["errors"] and
            c["pdf"] and o["pdf"] and
            rec["candidate_bytes_equal_baseline"] and
            rec["candidate_bytes_equal_retained"] and
            rec["candidate_aux_equal_baseline"] and
            rec["candidate_aux_equal_oracle"] and rec["aux_unchanged"] and
            cv and cv["gate_exit"] == 0 and cv["text_equal"] and
            cv["fonts_equal"] and cv["tounicode_equal"] and
            rv and rv["gate_exit"] == 0)
        report["cases"][tag] = rec
        report["pass"] = report["pass"] and rec["pass"]
        print(f"{tag}: bytes_eq_baseline={rec['candidate_bytes_equal_baseline']}"
              f" retained={rec['candidate_bytes_equal_retained']}"
              f" aux_eq={rec['candidate_aux_equal_baseline']}"
              f" gate={cv['gate_exit'] if cv else 'n/a'}"
              f" ref_gate={rv['gate_exit'] if rv else 'n/a'}"
              f" fonts={cv['fonts_equal'] if cv else 'n/a'}"
              f" pages={cv['ours_pages'] if cv else 'n/a'}", flush=True)

    rec = {"runs": {}}
    for engine in ("baseline", "candidate", "pdftex"):
        rec["runs"][engine] = run_twice(engine, "gx-article", "gx-article.tex")
    b, c, o = (rec["runs"]["baseline"], rec["runs"]["candidate"],
               rec["runs"]["pdftex"])
    rec["candidate_pass2_bytes_equal_baseline"] = (
        c["pdf_sha256"] == b["pdf_sha256"] and c["pdf_sha256"] is not None)
    rec["two_pass_aux_equal_baseline"] = aux_equal(c["aux"], b["aux"])
    cv = compare_pdf(Path(c["pdf"]), Path(o["pdf"])) if c["pdf"] else None
    rec["candidate_vs_oracle"] = cv
    rec["pass"] = bool(
        c["exits"] == [0, 0] and b["exits"] == [0, 0] and
        o["exits"] == [0, 0] and not c["log_errors"] and not o["log_errors"] and
        rec["candidate_pass2_bytes_equal_baseline"] and
        rec["two_pass_aux_equal_baseline"] and
        c["pass_pdf_sha256"][0] != c["pass_pdf_sha256"][1] and
        cv and cv["gate_exit"] == 0 and cv["text_equal"] and
        cv["fonts_equal"] and cv["tounicode_equal"])
    report["cases"]["gx-two-pass"] = rec
    report["pass"] = report["pass"] and rec["pass"]
    print(f"gx-two-pass: bytes_eq_baseline="
          f"{rec['candidate_pass2_bytes_equal_baseline']}"
          f" aux_eq={rec['two_pass_aux_equal_baseline']}"
          f" gate={cv['gate_exit'] if cv else 'n/a'}", flush=True)

    rec = {"runs": {}}
    for engine in ("candidate", "pdftex"):
        rec["runs"][engine] = run(engine, "status", "status-probe",
                                  "status-probe.tex")
    expected = ["STATUS-END=", "STATUS-MIDDLE=", "STATUS-FONTATTR=",
                "STATUS-NOBUILTIN=", "STATUS-LSFONT=", "STATUS-TAGCODE=",
                "STATUS-LS-NAME=", "STATUS-LS-TAG-BASE=", "STATUS-LS-TAG-LS=",
                "STATUS-ATTR-DONE", "STATUS-BOX-DONE"]
    probe_text = " ".join(rec["runs"]["candidate"]["status_lines"])
    rec["status_equal"] = (
        rec["runs"]["candidate"]["status_lines"] ==
        rec["runs"]["pdftex"]["status_lines"] and
        all(key in probe_text for key in expected))
    rec["pass"] = bool(rec["status_equal"] and
                       rec["runs"]["candidate"]["exit"] == 0 and
                       rec["runs"]["pdftex"]["exit"] == 0)
    report["status_probe"] = rec
    report["pass"] = report["pass"] and rec["pass"]
    print(f"status-probe: equal={rec['status_equal']} "
          f"lines={len(rec['runs']['candidate']['status_lines'])}", flush=True)

    report["finished_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    (OUT / "verification-flush-node-clone.json").write_text(
        json.dumps(report, indent=2))
    print("PASS" if report["pass"] else "FAIL")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
