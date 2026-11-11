#!/usr/bin/env python3
"""Paired fresh-process benchmark: lrs-vm vs pinned pdfTeX 1.40.29.

Every sample is a new process in a fresh working directory containing identical
inputs.  Engines alternate order each repetition and run pinned to one CPU.
Wall time is measured from spawn to wait4 with subprocess rusage for CPU/RSS.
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

ROOT = Path(os.environ.get("BENCH_ROOT", str(Path(__file__).resolve().parent)))
TAG = os.environ.get("BENCH_TAG", "")
RUNS = ROOT / "runs"
RAW = ROOT / "raw"
FIX = ROOT / "fixtures"
WORKTREE = Path(os.environ.get(
    "LRS_WORKTREE", "/home/philip/.t3/worktrees/latex-rs/t3-346ada0e"))
LRS = Path(os.environ.get("LRS_VM", str(WORKTREE / "target/release/lrs-vm")))
LRS_FMT = Path(os.environ.get("LRS_FMT",
                              "/tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt"))
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
CPU = 3
SEED = 20261111

CASES = [
    # id, fixture, assets, jobname, reps, warmups, timeout, note
    ("startup", "startup.tex", [], "startup", 15, 3, 60,
     "process start + format load; ends through \\csname @@end\\endcsname, no page"),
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


def snapshot() -> dict:
    load = Path("/proc/loadavg").read_text().split()
    freq = {}
    for c in range(8):
        p = Path(f"/sys/devices/system/cpu/cpu{c}/cpufreq/scaling_cur_freq")
        if p.exists():
            freq[c] = int(p.read_text())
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
        "other_engines": busy,
    }


def prepare(case: str, rep: int, engine: str) -> Path:
    base = RUNS if not TAG else RUNS / f"replication-{TAG}"
    d = base / case / engine / f"r{rep:02d}"
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    return d


def run_sample(case: str, fixture: str, assets: list[str], job: str,
               engine: str, rep: int, timeout: int) -> dict:
    d = prepare(case, rep, engine)
    shutil.copy2(FIX / fixture, d / fixture)
    for asset in assets:
        src = FIX / asset
        if src.is_dir():
            for f in src.iterdir():
                shutil.copy2(f, d / f.name)
        else:
            shutil.copy2(src, d / src.name)
    if engine == "lrs":
        cmd = [str(LRS), "-interaction=batchmode", f"-fmt={LRS_FMT}",
               f"-jobname={job}", "-progname=pdflatex", fixture]
    else:
        cmd = [str(PDFTEX), "-interaction=batchmode", f"-fmt={PDFTEX_FMT}",
               f"-jobname={job}", "-progname=pdflatex", fixture]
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
        cmd, cwd=d, stdin=devnull, stdout=out, stderr=err,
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
    return {
        "case": case,
        "engine": engine,
        "rep": rep,
        "order": rep % 2,
        "cmd": cmd,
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
        "load_before": before,
        "load_after": after,
    }


def summarize(samples: list[dict]) -> dict:
    out = {}
    for engine in ("lrs", "pdftex"):
        s = [x for x in samples if x["engine"] == engine and not x["timed_out"]]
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
        if x["timed_out"]:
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
    tag = os.environ.get("BENCH_TAG", "")
    RAW.mkdir(parents=True, exist_ok=True)
    meta = {
        "tag": tag or "run1",
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "HEAD"], text=True).strip(),
        "branch": subprocess.check_output(
            ["git", "-C", str(WORKTREE), "rev-parse", "--abbrev-ref", "HEAD"],
            text=True).strip(),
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
        "build_command": "cargo build --release -p lrs-vm -j 1",
        "build_log": str(ROOT / "logs/build.log"),
        "cpu_affinity": CPU,
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "cpus": os.cpu_count(),
        "kernel": os.uname().release,
        "machine": subprocess.check_output(["lscpu"], text=True),
        "mem_total_kb": int(Path("/proc/meminfo").read_text().split()[1]),
        "swap_total_kb": next(int(ln.split()[1]) for ln in
                              Path("/proc/meminfo").read_text().splitlines()
                              if ln.startswith("SwapTotal")),
        "interaction": "batchmode",
        "shell_escape": "not enabled",
        "cwd_policy": "fresh directory and identical fixtures per sample",
        "cache_policy": "warm filesystem cache; no cache dropping",
        "seed": SEED,
    }
    data = {"meta": meta, "cases": {}}
    csv_path = RAW / (f"samples-{tag}.csv" if tag else "samples.csv")
    csv = csv_path.open("w", encoding="utf-8")
    csv.write("case,engine,rep,order,wall_ms,cpu_ms,user_ms,sys_ms,rss_kb,"
              "pdf_bytes,log_bytes,exit,log_errors,load1\r\n")
    raw_path = RAW / (f"raw-{tag}.json" if tag else "raw.json")
    for (case, fixture, assets, job, reps, warmups, timeout, note) in CASES:
        if only and case not in only:
            continue
        entry = {"config": {"fixture": fixture, "assets": assets, "job": job,
                            "reps": reps, "warmups": warmups,
                            "timeout_s": timeout, "note": note},
                 "samples": [], "summary": None}
        for engine in ("lrs", "pdftex"):
            for w in range(warmups):
                r = run_sample(case, fixture, assets, job, engine, 1000 + w, timeout)
                if r["exit"] != 0 or r["timed_out"]:
                    print(f"WARMUP FAIL {case} {engine}: exit {r['exit']}", file=sys.stderr)
                    return 1
        for rep in range(reps):
            order = ("lrs", "pdftex") if rep % 2 == 0 else ("pdftex", "lrs")
            for engine in order:
                r = run_sample(case, fixture, assets, job, engine, rep, timeout)
                entry["samples"].append(r)
                csv.write(f"{case},{engine},{rep},{r['order']},"
                          f"{r['wall_ns']/1e6:.3f},{r['cpu_s']*1000:.3f},"
                          f"{r['user_s']*1000:.3f},{r['sys_s']*1000:.3f},"
                          f"{r['maxrss_kb']},{r['pdf_bytes']},{r['log_bytes']},"
                          f"{r['exit']},{r['log_error_lines']},"
                          f"{r['load_before']['loadavg'][0]}\r\n")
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
              f"{l['rss_kb']['median']:.0f}/{p['rss_kb']['median']:.0f} kB", flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    raw_path.write_text(json.dumps(data, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
