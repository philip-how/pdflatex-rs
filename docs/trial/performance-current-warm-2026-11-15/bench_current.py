#!/usr/bin/env python3
"""Matched fresh-process warm-cache benchmark: current lrs-vm vs pinned pdfTeX.

Predeclared 2026-11-15 matrix: six reused fixed fixtures plus the two pinned
warm-aux one-pass real cases.  Every sample is a new process in a fresh
directory with identical inputs, one pinned CPU, alternating engine order,
two discarded warmups, then n=7 timed samples per engine.  All attempts,
discard reasons, interference snapshots and per-index ratios are retained.

This is not a clean-source full-build benchmark.  The real cases receive the
same converged pass-3 auxiliary files from the immutable 108-case readiness
snapshot and are timed on one final pass.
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

import fitz

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CACHE = Path(os.environ.get(
    "CURRENT_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-current-warm-2026-11-15")))
RUNS = CACHE / "runs"
RAW = CACHE / "raw"
LRS = Path(os.environ.get(
    "LRS_VM",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "perf-current-warm-2026-11-15-target/release/lrs-vm"))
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
CPU = int(os.environ.get("BENCH_CPU", "3"))
REPS = int(os.environ.get("BENCH_REPS", "7"))
WARMUPS = int(os.environ.get("BENCH_WARMUPS", "2"))
SEED = 20261115
MAX_RETRIES = 2
LOAD_LIMIT = 2.0

# id, fixture, assets, job, reps, warmups, timeout, expected pages, note
CASES = [
    ("startup", "startup.tex", [], "startup", REPS, WARMUPS, 60, None,
     "fresh process + full format load; ends through \\csname @@end, no page"),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", REPS, WARMUPS,
     180, None, "1,000,000 source-level \\csname lookups; no page"),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", REPS, WARMUPS, 180, None,
     "1,000,000 source-level \\ifx comparisons; no page"),
    ("hello", "hello.tex", [], "hello", REPS, WARMUPS, 60, 1,
     "one-page article; complete PDF gate"),
    ("long", "long.tex", [], "long", REPS, WARMUPS, 180, 55,
     "55-page generated article; Knuth-Plass/hyphenation/PDF"),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", REPS, WARMUPS, 120,
     1, "one-pass xcolor+graphicx+hyperref PNG/JPEG article"),
    ("arxiv-2611.14493", None, [], "main", REPS, WARMUPS, 180, 10,
     "warm-aux one-pass, custom font/CMap, pinned pass-3 aux"),
    ("arxiv-2401.02010", None, [], "main", REPS, WARMUPS, 180, 27,
     "warm-aux one-pass, middle/math, pinned pass-3 aux"),
]

AUX_SUFFIXES = (".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot",
                ".nav", ".out", ".snm", ".toc")
OTHER_ENGINES = {"cargo", "rustc", "cc1", "cc1plus", "ld", "lrs-vm", "pdftex",
                 "perf", "lrsprof"}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def digest_entries(files: list[tuple[str, Path]]) -> str:
    h = hashlib.sha256()
    for rel, p in sorted(files):
        h.update(os.fsencode(rel))
        h.update(b"\0")
        h.update(sha256(p).encode())
        h.update(b"\n")
    return h.hexdigest()


def tree_files(root: Path, base: Path | None = None) -> list[tuple[str, Path]]:
    base = base or root
    return [(str(p.relative_to(base)), p)
            for p in sorted(root.rglob("*")) if p.is_file()]


def tree_digest(files: list[tuple[str, Path]]) -> str:
    return digest_entries(files)


def read_into_cache(paths: list[Path]) -> None:
    for p in paths:
        with p.open("rb") as f:
            while f.read(1 << 20):
                pass


def snapshot() -> dict:
    load = Path("/proc/loadavg").read_text().split()
    freq = {}
    governors = {}
    for c in range(os.cpu_count() or 1):
        base = Path(f"/sys/devices/system/cpu/cpu{c}/cpufreq")
        p = base / "scaling_cur_freq"
        g = base / "scaling_governor"
        if p.exists():
            freq[str(c)] = round(int(p.read_text()) / 1000)
        if g.exists():
            governors[str(c)] = g.read_text().strip()
    busy = []
    for ent in Path("/proc").iterdir():
        if not ent.name.isdigit():
            continue
        try:
            comm = (ent / "comm").read_text().strip()
        except OSError:
            continue
        if comm in OTHER_ENGINES:
            busy.append(comm)
    return {
        "loadavg": load[:3],
        "running": int(load[3].split("/")[0]),
        "freq_mhz": freq,
        "governors": governors,
        "other_engines": sorted(busy),
        "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }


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
    return d


def copy_inputs(case: str, fixture: str | None, assets: list[str],
                d: Path) -> dict:
    inputs = []
    if fixture is not None:
        shutil.copy2(FIX / fixture, d / fixture)
        inputs.append((fixture, d / fixture, FIX / fixture))
        for asset in assets:
            src = FIX / asset
            for f in (sorted(src.iterdir()) if src.is_dir() else [src]):
                shutil.copy2(f, d / f.name)
                inputs.append((f.name, d / f.name, f))
    else:
        src = CORPUS / "cases" / case / "prepared"
        for f in sorted(src.rglob("*")):
            if f.is_file():
                dst = d / f.relative_to(src)
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(f, dst)
                inputs.append((str(f.relative_to(src)), dst, f))
        aux = CORPUS / "cases" / case / "aux" / "candidate" / "pass-3"
        for f in sorted(aux.iterdir()):
            if f.is_file():
                shutil.copy2(f, d / f.name)
                inputs.append((f.name, d / f.name, f))
    out = {}
    for rel, dst, src in inputs:
        expected = sha256(src)
        actual = sha256(dst)
        if expected != actual:
            raise RuntimeError(f"input copy hash mismatch {case}: {rel}")
        out[rel] = {"bytes": dst.stat().st_size, "sha256": actual}
    return {
        "files": out,
        "tree_sha256": digest_entries([(rel, dst)
                                       for rel, dst, _ in inputs]),
    }


def aux_state(d: Path) -> dict:
    out = {}
    for suffix in AUX_SUFFIXES:
        found = sorted(p for p in d.iterdir()
                       if p.is_file() and p.suffix == suffix)
        out[suffix] = [
            {"name": p.name, "bytes": p.stat().st_size, "sha256": sha256(p)}
            for p in found
        ]
    return out


def run_sample(case: str, fixture: str | None, assets: list[str], job: str,
               engine: str, phase: str, rep: int, timeout: int,
               expected_pages: int | None) -> dict:
    d = prepare(case, engine, phase, rep)
    input_rec = copy_inputs(case, fixture, assets, d)
    source = fixture if fixture is not None else "main.tex"
    if engine == "lrs":
        cmd = [str(LRS), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
               source]
    else:
        cmd = [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
               f"-fmt={PDFTEX_FMT}", f"-jobname={job}", "-progname=pdflatex",
               source]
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
    pages = None
    if pdf.exists():
        try:
            doc = fitz.open(pdf)
            pages = doc.page_count
            doc.close()
        except Exception:
            pages = None
    log_errors = [ln for ln in log_text.splitlines() if ln.startswith("!")]
    count_marker = next((ln for ln in log_text.splitlines() if "COUNT=" in ln),
                        None)
    aux_after = aux_state(d)
    aux_input_keys = sorted(k for k, v in aux_after.items() if v)
    discards = []
    if before["other_engines"] or after["other_engines"]:
        discards.append(
            f"other_engines={before['other_engines'] + after['other_engines']}")
    if (float(before["loadavg"][0]) > LOAD_LIMIT
            or float(after["loadavg"][0]) > LOAD_LIMIT):
        discards.append(
            f"load1={before['loadavg'][0]}/{after['loadavg'][0]}")
    if timed_out:
        discards.append("timed_out")
    if p.returncode != 0:
        discards.append(f"exit={p.returncode}")
    if log_errors:
        discards.append(f"tex_errors={len(log_errors)}")
    if expected_pages is not None and not pdf.exists():
        discards.append("no_pdf")
    if expected_pages is not None and pages != expected_pages:
        discards.append(f"pages={pages}!={expected_pages}")
    fatal = any(x.startswith(("exit=", "tex_errors=", "no_pdf", "pages="))
                for x in discards)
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
        "log_errors": log_errors,
        "count_marker": count_marker,
        "warning_lines": sum(1 for ln in log_text.splitlines()
                             if "Warning" in ln),
        "aux_after": aux_after, "aux_input_keys": aux_input_keys,
        "discard": ";".join(discards) if discards else None,
        "fatal": fatal, "input": input_rec,
        "load_before": before, "load_after": after,
    }


def collect(case: str, fixture: str | None, assets: list[str], job: str,
            engine: str, phase: str, rep: int, timeout: int,
            expected_pages: int | None, attempts: list[dict]) -> dict:
    for attempt in range(MAX_RETRIES + 1):
        r = run_sample(case, fixture, assets, job, engine, phase, rep,
                       timeout, expected_pages)
        r["retry_attempt"] = attempt
        attempts.append(r)
        if r["fatal"]:
            print(f"FATAL {case} {engine} rep {rep}: {r['discard']}",
                  file=sys.stderr, flush=True)
            return r
        if r["discard"] is None:
            return r
        print(f"RETRY {case} {engine} rep {rep} attempt {attempt}: "
              f"{r['discard']}", file=sys.stderr, flush=True)
    return r


def stat(vals: list[float]) -> dict | None:
    if not vals:
        return None
    vals = sorted(vals)
    med = statistics.median(vals)
    return {
        "n": len(vals), "median": med, "mean": statistics.fmean(vals),
        "min": vals[0], "max": vals[-1],
        "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
        "mad": statistics.median([abs(v - med) for v in vals]),
    }


def summarize(samples: list[dict]) -> dict:
    out = {}
    for engine in ("lrs", "pdftex"):
        s = [x for x in samples
             if x["engine"] == engine and not x["timed_out"]
             and not x["discard"]]
        out[engine] = {
            "wall_ms": stat([x["wall_ns"] / 1e6 for x in s]),
            "cpu_ms": stat([x["cpu_s"] * 1000 for x in s]),
            "rss_kb": stat([float(x["maxrss_kb"]) for x in s]),
            "pdf_bytes": sorted({x["pdf_bytes"] for x in s
                                 if x["pdf_bytes"] is not None}),
            "pdf_sha256": sorted({x["pdf_sha256"] for x in s
                                  if x["pdf_sha256"] is not None}),
            "errors": sum(len(x["log_errors"]) for x in s),
            "nonzero_exit": sum(1 for x in s if x["exit"] != 0),
            "count_markers": sorted({x["count_marker"] for x in s
                                     if x["count_marker"]}),
            "samples": len(s),
        }
    by_rep = {}
    for x in samples:
        if x["timed_out"] or x["discard"]:
            continue
        by_rep.setdefault(x["rep"], {})[x["engine"]] = x
    pairs = []
    for rep, v in sorted(by_rep.items()):
        if "lrs" in v and "pdftex" in v:
            lw = v["lrs"]["wall_ns"] / 1e6
            pw = v["pdftex"]["wall_ns"] / 1e6
            pairs.append({
                "rep": rep, "lrs_ms": lw, "pdftex_ms": pw,
                "ratio": lw / pw,
                "lrs_cpu_ms": v["lrs"]["cpu_s"] * 1000,
                "pdftex_cpu_ms": v["pdftex"]["cpu_s"] * 1000,
                "lrs_rss_kb": v["lrs"]["maxrss_kb"],
                "pdftex_rss_kb": v["pdftex"]["maxrss_kb"],
            })
    ratios = [p["ratio"] for p in pairs]
    lw = out["lrs"]["wall_ms"]["median"] if out["lrs"]["wall_ms"] else None
    pw = out["pdftex"]["wall_ms"]["median"] if out["pdftex"]["wall_ms"] else None
    return {
        "engines": out,
        "pairs": pairs,
        "paired_ratios": {
            "n": len(ratios),
            "median": statistics.median(ratios) if ratios else None,
            "min": min(ratios) if ratios else None,
            "max": max(ratios) if ratios else None,
            "all": ratios,
        },
        "ratio_of_medians": (lw / pw) if lw and pw else None,
    }


def main() -> int:
    only = set(sys.argv[1:])
    RUNS.mkdir(parents=True, exist_ok=True)
    RAW.mkdir(parents=True, exist_ok=True)
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity {sorted(os.sched_getaffinity(0))}",
              file=sys.stderr)
        return 2
    inputs = [LRS, LRS_FMT, PDFTEX, PDFTEX_FMT]
    for _, fixture, assets, _, _, _, _, _, _ in CASES:
        if fixture:
            inputs.append(FIX / fixture)
            for asset in assets:
                src = FIX / asset
                inputs.extend(sorted(src.iterdir()) if src.is_dir() else [src])
    for case in ("arxiv-2611.14493", "arxiv-2401.02010"):
        for sub in ("prepared", "aux/candidate/pass-3"):
            src = CORPUS / "cases" / case / sub
            inputs.extend(sorted(p for p in src.rglob("*") if p.is_file()))
    read_into_cache(inputs)

    source_files = tree_files(ROOT / "crates") + tree_files(ROOT / "scripts")
    for name in ("Cargo.toml", "Cargo.lock"):
        source_files.append((name, ROOT / name))
    source_files.extend(tree_files(ROOT / "vendor", ROOT))
    meta = {
        "label": "current engine vs pinned pdfTeX, matched fresh processes",
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip(),
        "branch": subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "--abbrev-ref", "HEAD"],
            text=True).strip(),
        "git_status_porcelain": subprocess.check_output(
            ["git", "-C", str(ROOT), "status", "--porcelain"],
            text=True),
        "lrs_binary": str(LRS), "lrs_binary_sha256": sha256(LRS),
        "lrs_binary_bytes": LRS.stat().st_size,
        "lrs_format": str(LRS_FMT), "lrs_format_sha256": sha256(LRS_FMT),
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
            [str(Path.home() / ".cargo/bin/rustc"), "--version"],
            text=True).strip(),
        "cargo": subprocess.check_output(
            [str(Path.home() / ".cargo/bin/cargo"), "--version"],
            text=True).strip(),
        "profile": "release: opt-level=3, thin LTO, codegen-units=1, panic=abort, strip",
        "cpu_affinity": CPU,
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "cpus": os.cpu_count(),
        "kernel": os.uname().release,
        "mem_total_kb": int(Path("/proc/meminfo").read_text().split()[1]),
        "disk_free_bytes": shutil.disk_usage(CACHE).free,
        "interaction": "batchmode",
        "shell_escape": "-no-shell-escape on both engines",
        "environment": {
            "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
            "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
        },
        "cwd_policy": "fresh directory and identical inputs per sample",
        "cache_policy": "warm filesystem cache; explicit pre-read; no cache drop",
        "seed": SEED, "reps": REPS, "warmups": WARMUPS,
        "max_retries": MAX_RETRIES, "load_limit": LOAD_LIMIT,
        "discard_policy": (
            "retain every attempt; discard only other engines/builds, load1>2.0, "
            "timeout, nonzero exit, any '!' log line, missing PDF or wrong page "
            "count; fatal correctness failures abort instead of being hidden"),
        "corpus_snapshot": str(CORPUS),
        "corpus_inventory_sha256": json.loads(
            (CORPUS / "inventory-lock.json").read_text())["inventory_sha256"],
        "fixture_sha256": {
            str(p.relative_to(FIX)): sha256(p)
            for p in sorted(FIX.rglob("*")) if p.is_file()
        },
        "source_tree_sha256": tree_digest(source_files),
    }
    data = {
        "meta": meta,
        "cases": {},
        "attempts": [],
        "discarded_samples": [],
    }
    csv_path = RAW / "samples-current.csv"
    csv = csv_path.open("w", encoding="utf-8")
    csv.write("case,engine,rep,order,phase,attempt,discard,wall_ms,cpu_ms,"
              "user_ms,sys_ms,rss_kb,pages,pdf_bytes,pdf_sha256,log_bytes,"
              "exit,log_errors,load1_before,load1_after\r\n")
    raw_path = RAW / "raw-current.json"
    for (case, fixture, assets, job, reps, warmups, timeout, pages,
         note) in CASES:
        if only and case not in only:
            continue
        entry = {"config": {"fixture": fixture, "assets": assets,
                            "job": job, "reps": reps, "warmups": warmups,
                            "timeout_s": timeout, "expected_pages": pages,
                            "note": note},
                 "attempts": [], "samples": [], "summary": None}
        for engine in ("lrs", "pdftex"):
            for w in range(warmups):
                r = collect(case, fixture, assets, job, engine, "warmup",
                            1000 + w, timeout, pages, entry["attempts"])
                if r["fatal"]:
                    data["attempts"].extend(entry["attempts"])
                    raw_path.write_text(json.dumps(data, indent=2))
                    return 1
                if r["discard"]:
                    print(f"WARMUP DISCARD {case} {engine}: {r['discard']}",
                          file=sys.stderr, flush=True)
                    data["attempts"].extend(entry["attempts"])
                    raw_path.write_text(json.dumps(data, indent=2))
                    return 1
        for rep in range(reps):
            order = ("lrs", "pdftex") if rep % 2 == 0 else ("pdftex", "lrs")
            for engine in order:
                r = collect(case, fixture, assets, job, engine, "sample",
                            rep, timeout, pages, entry["attempts"])
                if r["fatal"]:
                    data["attempts"].extend(entry["attempts"])
                    raw_path.write_text(json.dumps(data, indent=2))
                    return 1
                entry["samples"].append(r)
                if r["discard"]:
                    data["discarded_samples"].append(r)
                csv.write(
                    f"{case},{engine},{rep},{r['order']},sample,"
                    f"{r['retry_attempt']},{r['discard'] or ''},"
                    f"{r['wall_ns']/1e6:.3f},{r['cpu_s']*1000:.3f},"
                    f"{r['user_s']*1000:.3f},{r['sys_s']*1000:.3f},"
                    f"{r['maxrss_kb']},{r['pages']},{r['pdf_bytes']},"
                    f"{r['pdf_sha256']},{r['log_bytes']},{r['exit']},"
                    f"{len(r['log_errors'])},"
                    f"{r['load_before']['loadavg'][0]},"
                    f"{r['load_after']['loadavg'][0]}\r\n")
                csv.flush()
            entry["summary"] = summarize(entry["samples"])
            data["cases"][case] = entry
            data["attempts"].extend(entry["attempts"])
            entry["attempts"] = []  # kept once in data["attempts"]
            tmp = raw_path.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=2))
            tmp.replace(raw_path)
            s = entry["summary"]
            b, c = s["engines"]["pdftex"], s["engines"]["lrs"]
            print(f"{case} rep {rep+1}/{reps}: lrs "
                  f"{c['wall_ms']['median'] if c['wall_ms'] else float('nan'):.3f}"
                  f" ms vs pdftex "
                  f"{b['wall_ms']['median'] if b['wall_ms'] else float('nan'):.3f}"
                  f" ms", flush=True)
        s = entry["summary"]
        b, c = s["engines"]["pdftex"], s["engines"]["lrs"]
        print(f"DONE {case}: lrs {c['wall_ms']['median']:.3f}"
              f"±{c['wall_ms']['mad']:.3f} ms ({c['wall_ms']['n']}), pdftex "
              f"{b['wall_ms']['median']:.3f}±{b['wall_ms']['mad']:.3f} ms "
              f"({b['wall_ms']['n']}), ratio "
              f"{s['ratio_of_medians']:.3f} (paired median "
              f"{s['paired_ratios']['median']:.3f}), RSS "
              f"{c['rss_kb']['median']:.0f}/{b['rss_kb']['median']:.0f} kB",
              flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    data["meta"]["source_tree_sha256_after"] = tree_digest(source_files)
    data["meta"]["source_tree_stable"] = (
        data["meta"]["source_tree_sha256"]
        == data["meta"]["source_tree_sha256_after"])
    raw_path.write_text(json.dumps(data, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
