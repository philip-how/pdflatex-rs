#!/usr/bin/env python3
"""Bounded warm-aux one-pass benchmark for two locked real corpus cases.

This is NOT a clean-source full build: both engines receive the SAME
already-converged pass-3 auxiliary files from the immutable 108-case
readiness snapshot, and are timed on one final pass in fresh copies.  The
locked pass schedule and gate evidence stay in
docs/trial/CORPUS-CURRENT-108-READINESS-2026-11-13.md.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

import fitz

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get(
    "BASELINE_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-baseline-2026-11-14")))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
RUNS = CACHE / "runs-real"
RAW = CACHE / "raw"
WORKTREE = Path(os.environ.get(
    "LRS_WORKTREE", "/home/philip/.t3/worktrees/latex-rs/t3-381111f5"))
TARGET = Path(os.environ.get(
    "LRS_TARGET",
    "/home/philip/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target"))
LRS = Path(os.environ.get("LRS_VM", str(TARGET / "release/lrs-vm")))
LRS_FMT = Path(os.environ.get("LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
PDF_VERIFY = WORKTREE / "scripts/pdf-verify.py"
CPU = 3
REPS = 7
WARMUPS = 2
TIMEOUT = 180
CASES = [
    ("arxiv-2611.14493", 10),
    ("arxiv-2401.02010", 27),
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tree_digest(root: Path) -> str:
    h = hashlib.sha256()
    for p in sorted(x for x in root.rglob("*") if x.is_file()):
        h.update(os.fsencode(str(p.relative_to(root))))
        h.update(b"\0")
        h.update(sha256(p).encode())
        h.update(b"\n")
    return h.hexdigest()


def child_env() -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800",
        "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC",
        "LC_ALL": "C",
        "LANG": "C",
        "TMPDIR": "/var/tmp",
    })
    return env


def snapshot() -> dict:
    load = Path("/proc/loadavg").read_text().split()
    busy = []
    for ent in Path("/proc").iterdir():
        if not ent.name.isdigit():
            continue
        try:
            comm = (ent / "comm").read_text().strip()
        except OSError:
            continue
        if comm in {"cargo", "rustc", "cc1", "ld", "lrs-vm", "pdftex"}:
            busy.append(comm)
    freq = {}
    p = Path("/sys/devices/system/cpu/cpu3/cpufreq/scaling_cur_freq")
    if p.exists():
        freq["cpu3_mhz"] = round(int(p.read_text()) / 1000)
    return {"loadavg": load[:3], "running": int(load[3].split("/")[0]),
            "freq": freq, "other_engines": busy}


def prepare(case: str, engine: str, phase: str, rep: int, main: str) -> Path:
    d = RUNS / phase / case / engine / f"r{rep:03d}"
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
    aux_files = {}
    for f in sorted(aux.iterdir()):
        if f.is_file():
            shutil.copy2(f, d / f.name)
            aux_files[f.name] = {"bytes": f.stat().st_size, "sha256": sha256(f)}
    return d, aux_files


def run_sample(case: str, expected_pages: int, engine: str, phase: str,
               rep: int) -> dict:
    d, aux_input = prepare(case, engine, phase, rep, "main.tex")
    if engine == "lrs":
        cmd = [str(LRS), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={LRS_FMT}", "-jobname=main", "-progname=pdflatex",
               "main.tex"]
    else:
        cmd = [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={PDFTEX_FMT}", "-jobname=main", "-progname=pdflatex",
               "main.tex"]
    before = snapshot()
    out = (d / "stdout.txt").open("wb")
    err = (d / "stderr.txt").open("wb")
    devnull = open(os.devnull, "rb")
    t0 = time.perf_counter_ns()
    p = subprocess.Popen(cmd, cwd=d, env=child_env(), stdin=devnull,
                         stdout=out, stderr=err,
                         preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    timed_out = False
    try:
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    except BaseException:
        timed_out = True
        p.kill()
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    finally:
        out.close()
        err.close()
        devnull.close()
    wall_ns = time.perf_counter_ns() - t0
    after = snapshot()
    log = d / "main.log"
    log_text = log.read_text(errors="replace") if log.exists() else ""
    pdf = d / "main.pdf"
    aux_after = {}
    for name in aux_input:
        q = d / name
        aux_after[name] = {
            "exists": q.exists(),
            "bytes": q.stat().st_size if q.exists() else None,
            "sha256": sha256(q) if q.exists() else None,
        }
    return {
        "case": case, "engine": engine, "phase": phase, "rep": rep,
        "order": rep % 2, "cmd": cmd, "cwd": str(d),
        "exit": p.returncode, "timed_out": timed_out,
        "wall_ns": wall_ns, "cpu_s": ru.ru_utime + ru.ru_stime,
        "user_s": ru.ru_utime, "sys_s": ru.ru_stime,
        "maxrss_kb": ru.ru_maxrss,
        "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
        "pdf_sha256": sha256(pdf) if pdf.exists() else None,
        "log_bytes": log.stat().st_size if log.exists() else None,
        "log_error_lines": sum(1 for ln in log_text.splitlines()
                               if ln.startswith("!")),
        "warning_lines": sum(1 for ln in log_text.splitlines()
                             if "Warning" in ln),
        "aux_input": aux_input, "aux_after": aux_after,
        "load_before": before, "load_after": after,
    }


def summarize(samples: list[dict]) -> dict:
    out = {}
    for engine in ("lrs", "pdftex"):
        s = [x for x in samples if x["engine"] == engine
             and not x["timed_out"]]
        walls = sorted(x["wall_ns"] / 1e6 for x in s)
        cpus = sorted(x["cpu_s"] * 1000 for x in s)
        rss = sorted(x["maxrss_kb"] for x in s)

        def stat(vals):
            med = statistics.median(vals)
            return {"n": len(vals), "median": med,
                    "mean": statistics.fmean(vals), "min": vals[0],
                    "max": vals[-1],
                    "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
                    "mad": statistics.median([abs(v - med) for v in vals])}

        out[engine] = {"wall_ms": stat(walls), "cpu_ms": stat(cpus),
                       "rss_kb": stat([float(x) for x in rss]),
                       "errors": sum(x["log_error_lines"] for x in s),
                       "nonzero_exit": sum(1 for x in s if x["exit"] != 0),
                       "pdf_bytes": sorted({x["pdf_bytes"] for x in s})}
    by_rep = {}
    for x in samples:
        if not x["timed_out"]:
            by_rep.setdefault(x["rep"], {})[x["engine"]] = x["wall_ns"] / 1e6
    ratios = [v["lrs"] / v["pdftex"] for v in by_rep.values()
              if "lrs" in v and "pdftex" in v]
    return {"engines": out,
            "paired_ratios": {"n": len(ratios),
                              "median": statistics.median(ratios),
                              "min": min(ratios), "max": max(ratios)},
            "ratio_of_medians": (out["lrs"]["wall_ms"]["median"]
                                 / out["pdftex"]["wall_ms"]["median"])}


def font_inventory(doc: fitz.Document) -> tuple[set, dict]:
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
                           str(oracle)], text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    a, b = fitz.open(ours), fitz.open(oracle)
    text_equal = all(a[i].get_text() == b[i].get_text()
                     for i in range(min(a.page_count, b.page_count)))
    fa, ca = font_inventory(a)
    fb, cb = font_inventory(b)
    return {
        "ours": str(ours), "oracle": str(oracle),
        "ours_pages": a.page_count, "oracle_pages": b.page_count,
        "ours_bytes": ours.stat().st_size, "oracle_bytes": oracle.stat().st_size,
        "gate_exit": gate.returncode,
        "gate_stdout": gate.stdout.strip(), "gate_stderr": gate.stderr.strip(),
        "text_equal": text_equal, "fonts_equal": fa == fb,
        "tounicode_equal": ca == cb,
    }


def main() -> int:
    RUNS.mkdir(parents=True, exist_ok=True)
    RAW.mkdir(parents=True, exist_ok=True)
    data = {
        "meta": {
            "label": "warm-aux one-pass (NOT a clean-source full build)",
            "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "corpus_snapshot": str(CORPUS),
            "corpus_inventory_sha256": json.loads(
                (CORPUS / "inventory-lock.json").read_text())["inventory_sha256"],
            "source_sha": subprocess.check_output(
                ["git", "-C", str(WORKTREE), "rev-parse", "HEAD"],
                text=True).strip(),
            "lrs_binary": str(LRS), "lrs_binary_sha256": sha256(LRS),
            "lrs_format": str(LRS_FMT), "lrs_format_sha256": sha256(LRS_FMT),
            "pdftex_binary": str(PDFTEX),
            "pdftex_binary_sha256": sha256(PDFTEX.resolve()),
            "pdftex_format": str(PDFTEX_FMT),
            "pdftex_format_sha256": sha256(PDFTEX_FMT),
            "reps": REPS, "warmups": WARMUPS, "cpu_affinity": CPU,
            "environment": {"SOURCE_DATE_EPOCH": "946684800",
                            "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                            "LC_ALL": "C", "TMPDIR": "/var/tmp"},
            "aux_policy": ("same converged pass-3 aux from "
                           "cases/<case>/aux/candidate; byte-identical "
                           "candidate/reference aux"),
        },
        "cases": {},
    }
    csv = (RAW / "samples-real-cases.csv").open("w", encoding="utf-8")
    csv.write("case,engine,rep,order,phase,wall_ms,cpu_ms,rss_kb,pdf_bytes,"
              "exit,log_errors,warnings,load1_before,load1_after\r\n")
    for case, expected_pages in CASES:
        case_json = json.loads(
            (CORPUS / "cases" / case / "case.json").read_text())
        entry = {
            "expected_pages": expected_pages,
            "locked_status": case_json["status"],
            "locked_passes": case_json["passes_locked"],
            "prepared_tree_sha256": case_json["prepared_tree_sha256"],
            "source_tree_sha256": case_json["source_tree_sha256"],
            "reference_pdf": case_json["reference_pdf"],
            "reference_sha256": case_json["reference_sha256"],
            "candidate_pdf": case_json["candidate_pdf"],
            "candidate_sha256": case_json["candidate_sha256"],
            "samples": [],
            "summary": None,
        }
        for engine in ("lrs", "pdftex"):
            for w in range(WARMUPS):
                r = run_sample(case, expected_pages, engine, "warmup", 1000 + w)
                if r["exit"] != 0 or r["timed_out"]:
                    print(f"WARMUP FAIL {case} {engine}", file=sys.stderr)
                    return 1
        for rep in range(REPS):
            order = ("lrs", "pdftex") if rep % 2 == 0 else ("pdftex", "lrs")
            for engine in order:
                r = run_sample(case, expected_pages, engine, "sample", rep)
                entry["samples"].append(r)
                csv.write(f"{case},{engine},{rep},{r['order']},sample,"
                          f"{r['wall_ns']/1e6:.3f},{r['cpu_s']*1000:.3f},"
                          f"{r['maxrss_kb']},{r['pdf_bytes']},{r['exit']},"
                          f"{r['log_error_lines']},{r['warning_lines']},"
                          f"{r['load_before']['loadavg'][0]},"
                          f"{r['load_after']['loadavg'][0]}\r\n")
                csv.flush()
            entry["summary"] = summarize(entry["samples"])
            tmp = (RAW / "raw-real-cases.json").with_suffix(".tmp")
            data["cases"][case] = entry
            tmp.write_text(json.dumps(data, indent=2))
            tmp.replace(RAW / "raw-real-cases.json")
        s = entry["summary"]
        print(f"DONE {case}: lrs {s['engines']['lrs']['wall_ms']['median']:.3f}"
              f"±{s['engines']['lrs']['wall_ms']['mad']:.3f} ms vs pdftex "
              f"{s['engines']['pdftex']['wall_ms']['median']:.3f}"
              f"±{s['engines']['pdftex']['wall_ms']['mad']:.3f} ms, ratio "
              f"{s['ratio_of_medians']:.3f} (paired "
              f"{s['paired_ratios']['median']:.3f})", flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    (RAW / "raw-real-cases.json").write_text(json.dumps(data, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
