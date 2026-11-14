#!/usr/bin/env python3
"""Paired fresh-process benchmark: ORDINARY-PROFILE BASELINE vs CANDIDATE.

Report-local helper for the 2026-11-14 loaded-checkpoint overhead measurement.
The baseline engine is reviewed source 00d5b74 (no loaded-format provenance
SHA/canonicalization and no raw-utility ledger); the candidate is reviewed
source de04df1 (adds both on every ordinary format load / utility execution).
Both load the same retained genuine schema-33 format and run the same ordinary
article inputs.  Every sample is a new process in a fresh directory with
identical inputs, pinned to CPU 3.  Warmups are discarded; timed order
alternates and every wall/CPU/RSS record (including discarded samples) is
retained.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "benchmark-2026-11-11"
FIX = OLD / "fixtures"
LOCAL_FIX = HERE
CACHE = Path(os.environ.get(
    "LOADED_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-loaded-2026-11-14")))
BENCH = CACHE / "bench"
TAG = os.environ.get("LOADED_TAG", "")
NAME = f"-{TAG}" if TAG else ""
RUNS = BENCH / f"runs{NAME}"
RAW = BENCH / "raw"
WORKTREE = Path(os.environ.get("LRS_WORKTREE", str(HERE.parents[2])))
BASELINE = Path(os.environ.get(
    "LRS_BASELINE",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "perf-loaded-baseline-2026-11-14-target/release/lrs-vm"))
CANDIDATE = Path(os.environ.get(
    "LRS_CANDIDATE",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "perf-loaded-candidate-2026-11-14-target/release/lrs-vm"))
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
ENGINES = {"baseline": BASELINE, "candidate": CANDIDATE}
CPU = int(os.environ.get("BENCH_CPU", "3"))
LOAD_LIMIT = 2.0
MAX_RETRIES = 2

# id, fixture or real case, assets, job, reps, warmups, timeout, expected pages
CASES = [
    ("startup", "startup.tex", [], "startup", 7, 2, 60, None),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", 7, 2, 180, None),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", 7, 2, 180, None),
    ("hello", "hello.tex", [], "hello", 7, 2, 60, 1),
    ("long", "long.tex", [], "long", 7, 2, 180, 55),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 7, 2, 120, 1),
    ("rawutil", "rawutil.tex", ["raw-data.txt"], "rawutil", 7, 2, 120, 1),
    ("arxiv-2611.14493", None, [], "main", 5, 2, 180, 10),
    ("arxiv-2401.02010", None, [], "main", 5, 2, 180, 27),
]

AUX_SUFFIXES = {".aux", ".out", ".toc", ".bbl", ".bcf", ".idx", ".ind",
                ".lof", ".lot", ".nav", ".snm", ".vrb", ".blg", ".ilg"}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tree_digest(paths: list[Path]) -> str:
    h = hashlib.sha256()
    files = []
    for p in paths:
        if p.is_dir():
            files.extend(sorted(x for x in p.rglob("*") if x.is_file()))
        elif p.is_file():
            files.append(p)
    for p in files:
        rel = str(p.relative_to(WORKTREE)) if p.is_relative_to(WORKTREE) else str(p)
        h.update(os.fsencode(rel))
        h.update(b"\0")
        h.update(sha256(p).encode())
        h.update(b"\n")
    return h.hexdigest()


def read_into_cache(paths: list[Path]) -> None:
    for p in paths:
        with p.open("rb") as f:
            while f.read(1 << 20):
                pass


def snapshot() -> dict:
    load = Path("/proc/loadavg").read_text().split()
    freq = {}
    for c in range(8):
        p = Path(f"/sys/devices/system/cpu/cpu{c}/cpufreq/scaling_cur_freq")
        if p.exists():
            freq[str(c)] = round(int(p.read_text()) / 1000)
    busy = []
    for ent in Path("/proc").iterdir():
        if not ent.name.isdigit():
            continue
        try:
            comm = (ent / "comm").read_text().strip()
        except OSError:
            continue
        if comm in {"cargo", "rustc", "cc1", "cc1plus", "ld", "lrs-vm", "pdftex"}:
            busy.append(comm)
    return {"loadavg": load[:3], "running": int(load[3].split("/")[0]),
            "freq_mhz": freq, "other_engines": busy}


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


def prepare(case: str, engine: str, phase: str, rep: int) -> Path:
    d = RUNS / phase / case / engine / f"r{rep:03d}"
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    if case.startswith("arxiv-"):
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
    return d


def run_sample(case: str, fixture: str | None, assets: list[str], job: str,
               engine: str, phase: str, rep: int, timeout: int,
               expected_pages: int | None) -> dict:
    d = prepare(case, engine, phase, rep)
    if fixture is not None:
        src_fix = LOCAL_FIX if (LOCAL_FIX / fixture).exists() else FIX
        shutil.copy2(src_fix / fixture, d / fixture)
        for asset in assets:
            src = src_fix / asset
            for f in (sorted(src.iterdir()) if src.is_dir() else [src]):
                shutil.copy2(f, d / f.name)
        source = fixture
    else:
        source = "main.tex"
    cmd = [str(ENGINES[engine]), "-interaction=batchmode", "-no-shell-escape",
           f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex", source]
    before = snapshot()
    out = (d / "stdout.txt").open("wb")
    err = (d / "stderr.txt").open("wb")
    devnull = open(os.devnull, "rb")

    class Timeout(Exception):
        pass

    def on_alarm(_sig, _frame):
        raise Timeout()

    old = signal.signal(signal.SIGALRM, on_alarm)
    signal.alarm(timeout)
    t0 = time.perf_counter_ns()
    p = subprocess.Popen(
        cmd, cwd=d, env=child_env(), stdin=devnull, stdout=out, stderr=err,
        preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    timed_out = False
    try:
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    except Timeout:
        timed_out = True
        p.kill()
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, old)
        out.close()
        err.close()
        devnull.close()
    wall_ns = time.perf_counter_ns() - t0
    after = snapshot()
    pdf = d / f"{job}.pdf"
    log = d / f"{job}.log"
    log_text = log.read_text(errors="replace") if log.exists() else ""
    aux = {}
    for q in sorted(d.iterdir()):
        if q.is_file() and q.suffix in AUX_SUFFIXES:
            aux[q.name] = {"bytes": q.stat().st_size, "sha256": sha256(q)}
    discard = None
    if before["other_engines"] or after["other_engines"]:
        discard = f"other_engines={before['other_engines'] + after['other_engines']}"
    elif float(before["loadavg"][0]) > LOAD_LIMIT or float(after["loadavg"][0]) > LOAD_LIMIT:
        discard = f"load1={before['loadavg'][0]}/{after['loadavg'][0]}"
    elif timed_out:
        discard = "timed_out"
    pages = None
    if pdf.exists():
        try:
            import fitz
            doc = fitz.open(pdf)
            pages = doc.page_count
            doc.close()
        except Exception:
            pages = None
    if discard is None and expected_pages is not None and pages != expected_pages:
        discard = f"pages={pages}!={expected_pages}"
    return {
        "case": case, "engine": engine, "phase": phase, "rep": rep,
        "order": rep % 2, "cmd": cmd, "cwd": str(d),
        "exit": p.returncode, "timed_out": timed_out,
        "wall_ns": wall_ns, "cpu_s": ru.ru_utime + ru.ru_stime,
        "user_s": ru.ru_utime, "sys_s": ru.ru_stime,
        "maxrss_kb": ru.ru_maxrss,
        "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
        "pdf_sha256": sha256(pdf) if pdf.exists() else None,
        "pages": pages,
        "log_bytes": log.stat().st_size if log.exists() else None,
        "log_error_lines": sum(1 for ln in log_text.splitlines()
                               if ln.startswith("!")),
        "count_marker": next((ln for ln in log_text.splitlines()
                              if "COUNT=" in ln or "RAWUTIL-CALLS=" in ln),
                             None),
        "aux": aux, "discard": discard,
        "load_before": before, "load_after": after,
    }


def summarize(samples: list[dict]) -> dict:
    out = {}
    for engine in ENGINES:
        s = [x for x in samples
             if x["engine"] == engine and not x["timed_out"] and not x["discard"]]
        walls = sorted(x["wall_ns"] / 1e6 for x in s)
        cpus = sorted(x["cpu_s"] * 1000 for x in s)
        rss = sorted(x["maxrss_kb"] for x in s)

        def stat(vals):
            if not vals:
                return None
            med = statistics.median(vals)
            return {"n": len(vals), "median": med,
                    "mean": statistics.fmean(vals), "min": vals[0],
                    "max": vals[-1],
                    "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
                    "mad": statistics.median([abs(v - med) for v in vals])}

        out[engine] = {
            "wall_ms": stat(walls), "cpu_ms": stat(cpus),
            "rss_kb": stat([float(x) for x in rss]),
            "errors": sum(x["log_error_lines"] for x in s),
            "nonzero_exit": sum(1 for x in s if x["exit"] != 0),
            "count_markers": sorted({x["count_marker"] for x in s
                                     if x["count_marker"]}),
            "pdf_sha256": sorted({x["pdf_sha256"] for x in s
                                  if x["pdf_sha256"]}),
            "pdf_bytes": sorted({x["pdf_bytes"] for x in s
                                 if x["pdf_bytes"] is not None}),
            "aux_sha256": sorted({tuple(sorted(
                (k, v["sha256"]) for k, v in x["aux"].items()))
                for x in s if x["aux"]}),
            "samples": len(s),
        }
    by_rep = {}
    for x in samples:
        if x["timed_out"] or x["discard"]:
            continue
        by_rep.setdefault(x["rep"], {})[x["engine"]] = x["wall_ns"] / 1e6
    ratios = [v["candidate"] / v["baseline"] for v in by_rep.values()
              if "baseline" in v and "candidate" in v]
    paired = None
    if ratios:
        paired = {"n": len(ratios), "median": statistics.median(ratios),
                  "min": min(ratios), "max": max(ratios)}
    return {
        "engines": out,
        "paired_candidate_over_baseline": paired,
        "ratio_of_medians": (out["candidate"]["wall_ms"]["median"]
                             / out["baseline"]["wall_ms"]["median"]),
    }


def main() -> int:
    only = set(sys.argv[1:])
    RUNS.mkdir(parents=True, exist_ok=True)
    RAW.mkdir(parents=True, exist_ok=True)
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity", file=sys.stderr)
        return 2
    inputs = [BASELINE, CANDIDATE, LRS_FMT]
    for (_, fixture, assets, _, _, _, _, _) in CASES:
        if fixture:
            src_fix = LOCAL_FIX if (LOCAL_FIX / fixture).exists() else FIX
            inputs.append(src_fix / fixture)
            for asset in assets:
                src = src_fix / asset
                inputs.extend(sorted(src.iterdir()) if src.is_dir() else [src])
    read_into_cache(inputs)
    meta = {
        "label": "paired ordinary-profile release BASELINE vs CANDIDATE, "
                 "fresh processes",
        "tag": TAG or "primary",
        "baseline_source": "00d5b7423c396c6623f5e735da1432867f080c7d",
        "candidate_source": "de04df1900bbb8c6b56c4c2a8f751b4f339d60a1",
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "HEAD"],
            text=True).strip(),
        "branch": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "--abbrev-ref", "HEAD"],
            text=True).strip(),
        "git_status_porcelain": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "status", "--porcelain"],
            text=True),
        "baseline_binary": str(BASELINE),
        "baseline_sha256": sha256(BASELINE),
        "baseline_bytes": BASELINE.stat().st_size,
        "candidate_binary": str(CANDIDATE),
        "candidate_sha256": sha256(CANDIDATE),
        "candidate_bytes": CANDIDATE.stat().st_size,
        "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
        "format_bytes": LRS_FMT.stat().st_size,
        "cpu_affinity": CPU,
        "environment": {"SOURCE_DATE_EPOCH": "946684800",
                        "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                        "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"},
        "real_cases": "warm converged pass-3 aux for both engines, one pass",
        "build_excluded": True,
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "kernel": os.uname().release,
        "disk_free_bytes": shutil.disk_usage(CACHE).free,
        "tree_digest_before": tree_digest([
            WORKTREE / "crates", WORKTREE / "scripts", FIX,
            LRS_FMT, BASELINE, CANDIDATE]),
    }
    data = {"meta": meta, "cases": {}, "discarded_samples": []}
    csv_path = RAW / f"samples-paired{NAME}.csv"
    csv = csv_path.open("w", encoding="utf-8")
    csv.write("case,engine,rep,order,phase,discard,wall_ms,cpu_ms,user_ms,"
              "sys_ms,rss_kb,pages,pdf_bytes,pdf_sha256,log_bytes,exit,"
              "log_errors,load1_before,load1_after\r\n")
    raw_path = RAW / f"raw-paired{NAME}.json"
    for (case, fixture, assets, job, reps, warmups, timeout,
         expected_pages) in CASES:
        if only and case not in only:
            continue
        entry = {"config": {"fixture": fixture, "assets": assets, "job": job,
                            "reps": reps, "warmups": warmups,
                            "timeout_s": timeout,
                            "expected_pages": expected_pages},
                 "samples": [], "summary": None}
        for engine in ENGINES:
            for w in range(warmups):
                r = run_sample(case, fixture, assets, job, engine, "warmup",
                               1000 + w, timeout, expected_pages)
                if r["exit"] != 0 or r["timed_out"] or r["discard"]:
                    print(f"WARMUP FAIL {case} {engine}: exit {r['exit']} "
                          f"discard={r['discard']}", file=sys.stderr)
                    return 1
        for rep in range(reps):
            order = ("baseline", "candidate") if rep % 2 == 0 else (
                "candidate", "baseline")
            for engine in order:
                r = run_sample(case, fixture, assets, job, engine, "sample",
                               rep, timeout, expected_pages)
                entry["samples"].append(r)
                if r["discard"]:
                    data["discarded_samples"].append(r)
                csv.write(
                    f"{case},{engine},{rep},{r['order']},sample,"
                    f"{r['discard'] or ''},{r['wall_ns']/1e6:.3f},"
                    f"{r['cpu_s']*1000:.3f},{r['user_s']*1000:.3f},"
                    f"{r['sys_s']*1000:.3f},{r['maxrss_kb']},{r['pages']},"
                    f"{r['pdf_bytes']},{r['pdf_sha256']},{r['log_bytes']},"
                    f"{r['exit']},{r['log_error_lines']},"
                    f"{r['load_before']['loadavg'][0]},"
                    f"{r['load_after']['loadavg'][0]}\r\n")
                csv.flush()
            entry["summary"] = summarize(entry["samples"])
            data["cases"][case] = entry
            tmp = raw_path.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=2))
            tmp.replace(raw_path)
            s = entry["summary"]
            b, c = s["engines"]["baseline"], s["engines"]["candidate"]
            print(f"{case} rep {rep+1}/{reps}: baseline "
                  f"{b['wall_ms']['median']:.3f} ms vs candidate "
                  f"{c['wall_ms']['median']:.3f} ms", flush=True)
        s = entry["summary"]
        b, c = s["engines"]["baseline"], s["engines"]["candidate"]
        print(f"DONE {case}: baseline {b['wall_ms']['median']:.3f}"
              f"±{b['wall_ms']['mad']:.3f} ms vs candidate "
              f"{c['wall_ms']['median']:.3f}±{c['wall_ms']['mad']:.3f} ms, "
              f"ratio {s['ratio_of_medians']:.3f} (paired "
              f"{s['paired_candidate_over_baseline']['median']:.3f})",
              flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    data["meta"]["tree_digest_after"] = tree_digest([
        WORKTREE / "crates", WORKTREE / "scripts", FIX,
        LRS_FMT, BASELINE, CANDIDATE])
    data["meta"]["tree_digest_stable"] = (
        data["meta"]["tree_digest_before"] == data["meta"]["tree_digest_after"])
    raw_path.write_text(json.dumps(data, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
