#!/usr/bin/env python3
"""Bounded paired fresh-process baseline: current lrs-vm vs pinned pdfTeX.

Adapted from docs/trial/benchmark-2026-11-11/bench.py.  The old fixtures,
assets, raw data and report are not modified; this helper only reads the old
fixtures and writes new raw output under a HOME cache.

Every timed sample is a new process in a fresh working directory containing
identical inputs.  Engines alternate order each repetition and run pinned to
one CPU.  Wall time is measured from spawn to wait4 with subprocess rusage for
CPU/RSS.  Warmups are discarded.  A sample is retried (and the discarded
record kept) only if another engine/build process is visible or load1 is high.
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
CACHE = Path(os.environ.get(
    "BASELINE_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-baseline-2026-11-14")))
RUNS = CACHE / "runs"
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
CPU = int(os.environ.get("BENCH_CPU", "3"))
SEED = 20261114
MAX_RETRIES = 2
LOAD_LIMIT = 2.0

CASES = [
    # id, fixture, assets, jobname, reps, warmups, timeout, note
    ("startup", "startup.tex", [], "startup", 15, 3, 60,
     "process start + full format load; ends through \\csname @@end\\endcsname, no page"),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", 9, 2, 180,
     "1,000,000 source-level \\csname lookups"),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", 9, 2, 180,
     "1,000,000 source-level \\ifx comparisons"),
    ("hello", "hello.tex", [], "hello", 10, 3, 60,
     "one-page article, 144dpi raster gate"),
    ("long", "long.tex", [], "long", 7, 2, 180,
     "55-page generated article, Knuth-Plass/hyphenation/PDF"),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 9, 2, 120,
     "one-pass xcolor+graphicx+hyperref PNG/JPEG article"),
]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tree_digest(paths: list[Path]) -> str:
    """Hash relative path + file hash for a fixed set of files/directories."""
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
    """Explicitly warm the page cache for every input/format/binary."""
    for p in paths:
        with p.open("rb") as f:
            while f.read(1 << 20):
                pass


def snapshot() -> dict:
    load = Path("/proc/loadavg").read_text().split()
    freq = {}
    governors = {}
    for c in range(8):
        base = Path(f"/sys/devices/system/cpu/cpu{c}/cpufreq")
        p = base / "scaling_cur_freq"
        g = base / "scaling_governor"
        if p.exists():
            freq[c] = int(p.read_text())
        if g.exists():
            governors[c] = g.read_text().strip()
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
    return {
        "loadavg": load[:3],
        "running": int(load[3].split("/")[0]),
        "freq_mhz": {str(k): round(v / 1000) for k, v in freq.items()},
        "governors": governors,
        "other_engines": busy,
    }


def prepare(case: str, engine: str, phase: str, rep: int) -> Path:
    d = RUNS / phase / case / engine / f"r{rep:03d}"
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    return d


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


def run_sample(case: str, fixture: str, assets: list[str], job: str,
               engine: str, phase: str, rep: int, timeout: int) -> dict:
    d = prepare(case, engine, phase, rep)
    shutil.copy2(FIX / fixture, d / fixture)
    for asset in assets:
        src = FIX / asset
        if src.is_dir():
            for f in src.iterdir():
                shutil.copy2(f, d / f.name)
        else:
            shutil.copy2(src, d / src.name)
    if engine == "lrs":
        cmd = [str(LRS), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
               fixture]
    else:
        cmd = [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={PDFTEX_FMT}", f"-jobname={job}", "-progname=pdflatex",
               fixture]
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
        preexec_fn=lambda: os.sched_setaffinity(0, {CPU}),
    )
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
    discard = None
    if before["other_engines"] or after["other_engines"]:
        discard = f"other_engines={before['other_engines'] + after['other_engines']}"
    elif float(before["loadavg"][0]) > LOAD_LIMIT or float(after["loadavg"][0]) > LOAD_LIMIT:
        discard = f"load1={before['loadavg'][0]}/{after['loadavg'][0]}"
    elif timed_out:
        discard = "timed_out"
    return {
        "case": case,
        "engine": engine,
        "phase": phase,
        "rep": rep,
        "order": rep % 2,
        "cmd": cmd,
        "env": {k: child_env()[k] for k in
                ("SOURCE_DATE_EPOCH", "FORCE_SOURCE_DATE", "TZ", "LC_ALL",
                 "TMPDIR")},
        "cwd": str(d),
        "exit": p.returncode,
        "timed_out": timed_out,
        "wall_ns": wall_ns,
        "cpu_s": ru.ru_utime + ru.ru_stime,
        "user_s": ru.ru_utime,
        "sys_s": ru.ru_stime,
        "maxrss_kb": ru.ru_maxrss,
        "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
        "log_bytes": log.stat().st_size if log.exists() else None,
        "log_error_lines": sum(1 for ln in log_text.splitlines() if ln.startswith("!")),
        "count_marker": next((ln for ln in log_text.splitlines()
                              if "COUNT=" in ln), None),
        "discard": discard,
        "load_before": before,
        "load_after": after,
    }


def collect(case: str, fixture: str, assets: list[str], job: str,
            engine: str, phase: str, rep: int, timeout: int,
            discarded: list[dict]) -> dict:
    for attempt in range(MAX_RETRIES + 1):
        r = run_sample(case, fixture, assets, job, engine, phase, rep, timeout)
        if r["discard"] is None:
            if attempt:
                r["retry_attempt"] = attempt
            return r
        r["retry_attempt"] = attempt
        discarded.append(r)
        if attempt == MAX_RETRIES:
            return r
    raise AssertionError("unreachable")


def summarize(samples: list[dict]) -> dict:
    out = {}
    for engine in ("lrs", "pdftex"):
        s = [x for x in samples
             if x["engine"] == engine and not x["timed_out"] and not x["discard"]]
        walls = sorted(x["wall_ns"] / 1e6 for x in s)
        cpus = sorted(x["cpu_s"] * 1000 for x in s)
        rss = sorted(x["maxrss_kb"] for x in s)
        pdfs = sorted(x["pdf_bytes"] for x in s if x["pdf_bytes"] is not None)

        def stat(vals):
            if not vals:
                return None
            med = statistics.median(vals)
            return {
                "n": len(vals),
                "median": med,
                "mean": statistics.fmean(vals),
                "min": vals[0],
                "max": vals[-1],
                "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
                "mad": statistics.median([abs(v - med) for v in vals]),
            }

        out[engine] = {
            "wall_ms": stat(walls),
            "cpu_ms": stat(cpus),
            "rss_kb": stat([float(x) for x in rss]),
            "pdf_bytes": stat([float(x) for x in pdfs]),
            "errors": sum(x["log_error_lines"] for x in s),
            "nonzero_exit": sum(1 for x in s if x["exit"] != 0),
            "count_markers": sorted({x["count_marker"] for x in s if x["count_marker"]}),
            "samples": len(s),
        }
    paired = {}
    by_rep = {}
    for x in samples:
        if x["timed_out"] or x["discard"]:
            continue
        by_rep.setdefault(x["rep"], {})[x["engine"]] = x["wall_ns"] / 1e6
    ratios = [v["lrs"] / v["pdftex"] for v in by_rep.values()
              if "lrs" in v and "pdftex" in v]
    if ratios:
        paired = {
            "n": len(ratios),
            "median": statistics.median(ratios),
            "min": min(ratios),
            "max": max(ratios),
        }
    lw = out["lrs"]["wall_ms"]["median"]
    pw = out["pdftex"]["wall_ms"]["median"]
    return {"engines": out, "paired_ratios": paired,
            "ratio_of_medians": lw / pw if pw else None}


def main() -> int:
    only = set(sys.argv[1:])
    RUNS.mkdir(parents=True, exist_ok=True)
    RAW.mkdir(parents=True, exist_ok=True)
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity {sorted(os.sched_getaffinity(0))}",
              file=sys.stderr)
        return 2
    all_inputs = [LRS, LRS_FMT, PDFTEX, PDFTEX_FMT]
    for _, fixture, assets, _, _, _, _, _ in CASES:
        all_inputs.append(FIX / fixture)
        for asset in assets:
            src = FIX / asset
            all_inputs.extend(sorted(src.iterdir()) if src.is_dir() else [src])
    read_into_cache(all_inputs)

    meta = {
        "tag": "baseline",
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "HEAD"], text=True).strip(),
        "branch": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "--abbrev-ref", "HEAD"],
            text=True).strip(),
        "git_status_porcelain": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "status", "--porcelain"], text=True),
        "lrs_binary": str(LRS),
        "lrs_binary_sha256": sha256(LRS),
        "lrs_binary_bytes": LRS.stat().st_size,
        "lrs_format": str(LRS_FMT),
        "lrs_format_sha256": sha256(LRS_FMT),
        "lrs_format_bytes": LRS_FMT.stat().st_size,
        "pdftex_binary": str(PDFTEX),
        "pdftex_resolved": str(PDFTEX.resolve()),
        "pdftex_binary_sha256": sha256(PDFTEX.resolve()),
        "pdftex_version": subprocess.check_output(
            [str(PDFTEX), "--version"], text=True).splitlines()[0],
        "pdftex_format": str(PDFTEX_FMT),
        "pdftex_format_sha256": sha256(PDFTEX_FMT),
        "pdftex_format_bytes": PDFTEX_FMT.stat().st_size,
        "rustc": subprocess.check_output(
            [str(Path.home() / ".cargo/bin/rustc"), "--version"], text=True).strip(),
        "cargo": subprocess.check_output(
            [str(Path.home() / ".cargo/bin/cargo"), "--version"], text=True).strip(),
        "profile": "release: opt-level=3, thin LTO, codegen-units=1, panic=abort, strip",
        "build_command": (
            "CARGO_TARGET_DIR=/home/philip/.cache/latex-rs-build-tmp/"
            "perf-baseline-2026-11-14-target TMPDIR=/var/tmp "
            "SOURCE_DATE_EPOCH=946684800 cargo build --release -p lrs-vm -j 1"),
        "build_log": str(CACHE / "logs/build.log"),
        "cargo_target_dir": str(TARGET),
        "cpu_affinity": CPU,
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "cpus": os.cpu_count(),
        "kernel": os.uname().release,
        "machine": subprocess.check_output(["lscpu"], text=True),
        "mem_total_kb": int(Path("/proc/meminfo").read_text().split()[1]),
        "swap_total_kb": next(int(ln.split()[1]) for ln in
                              Path("/proc/meminfo").read_text().splitlines()
                              if ln.startswith("SwapTotal")),
        "disk_free_bytes": shutil.disk_usage(CACHE).free,
        "interaction": "batchmode",
        "shell_escape": "-no-shell-escape on both engines",
        "environment": {
            "SOURCE_DATE_EPOCH": "946684800",
            "FORCE_SOURCE_DATE": "1",
            "TZ": "UTC",
            "LC_ALL": "C",
            "LANG": "C",
            "TMPDIR": "/var/tmp",
        },
        "cwd_policy": "fresh directory and identical fixtures per sample",
        "cache_policy": "warm filesystem cache; inputs explicitly pre-read; no cache dropping",
        "seed": SEED,
        "fixture_sha256": {
            str(p.relative_to(OLD)): sha256(p)
            for p in sorted(FIX.rglob("*")) if p.is_file()
        },
        "tree_digest_before": tree_digest([
            WORKTREE / "crates", WORKTREE / "scripts", FIX,
            LRS_FMT, LRS, PDFTEX, PDFTEX_FMT,
        ]),
    }
    data = {"meta": meta, "cases": {}, "discarded_samples": []}
    csv_path = RAW / "samples-baseline.csv"
    csv = csv_path.open("w", encoding="utf-8")
    csv.write("case,engine,rep,order,phase,discard,wall_ms,cpu_ms,user_ms,"
              "sys_ms,rss_kb,pdf_bytes,log_bytes,exit,log_errors,"
              "load1_before,load1_after\r\n")
    raw_path = RAW / "raw-baseline.json"
    for (case, fixture, assets, job, reps, warmups, timeout, note) in CASES:
        if only and case not in only:
            continue
        entry = {"config": {"fixture": fixture, "assets": assets, "job": job,
                            "reps": reps, "warmups": warmups,
                            "timeout_s": timeout, "note": note},
                 "samples": [], "summary": None}
        for engine in ("lrs", "pdftex"):
            for w in range(warmups):
                r = collect(case, fixture, assets, job, engine, "warmup",
                            1000 + w, timeout, data["discarded_samples"])
                if r["exit"] != 0 or r["timed_out"] or r["discard"]:
                    print(f"WARMUP FAIL {case} {engine}: exit {r['exit']} "
                          f"discard={r['discard']}", file=sys.stderr)
                    return 1
        for rep in range(reps):
            order = ("lrs", "pdftex") if rep % 2 == 0 else ("pdftex", "lrs")
            for engine in order:
                r = collect(case, fixture, assets, job, engine, "sample",
                            rep, timeout, data["discarded_samples"])
                entry["samples"].append(r)
                csv.write(f"{case},{engine},{rep},{r['order']},sample,"
                          f"{r['discard'] or ''},{r['wall_ns']/1e6:.3f},"
                          f"{r['cpu_s']*1000:.3f},{r['user_s']*1000:.3f},"
                          f"{r['sys_s']*1000:.3f},{r['maxrss_kb']},"
                          f"{r['pdf_bytes']},{r['log_bytes']},{r['exit']},"
                          f"{r['log_error_lines']},"
                          f"{r['load_before']['loadavg'][0]},"
                          f"{r['load_after']['loadavg'][0]}\r\n")
                csv.flush()
            entry["summary"] = summarize(entry["samples"])
            data["cases"][case] = entry
            tmp = raw_path.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=2))
            tmp.replace(raw_path)
            s = entry["summary"]
            print(f"{case} rep {rep+1}/{reps}: lrs "
                  f"{s['engines']['lrs']['wall_ms']['median']:.3f} ms vs pdftex "
                  f"{s['engines']['pdftex']['wall_ms']['median']:.3f} ms, "
                  f"ratio {s['ratio_of_medians']:.2f}", flush=True)
        s = entry["summary"]
        l, p = s["engines"]["lrs"], s["engines"]["pdftex"]
        print(f"DONE {case}: lrs {l['wall_ms']['median']:.3f}±{l['wall_ms']['mad']:.3f} ms "
              f"({l['wall_ms']['n']}), pdftex {p['wall_ms']['median']:.3f}±"
              f"{p['wall_ms']['mad']:.3f} ms, ratio "
              f"{s['ratio_of_medians']:.3f} (paired median "
              f"{s['paired_ratios']['median']:.3f}), RSS "
              f"{l['rss_kb']['median']:.0f}/{p['rss_kb']['median']:.0f} kB",
              flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    data["meta"]["tree_digest_after"] = tree_digest([
        WORKTREE / "crates", WORKTREE / "scripts", FIX,
        LRS_FMT, LRS, PDFTEX, PDFTEX_FMT,
    ])
    data["meta"]["tree_digest_stable"] = (
        data["meta"]["tree_digest_before"] == data["meta"]["tree_digest_after"])
    raw_path.write_text(json.dumps(data, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
