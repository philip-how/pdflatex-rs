#!/usr/bin/env python3
"""Matched fresh-process benchmark: current reviewed lrs-vm vs pinned pdfTeX.

Task-local helper for the 2026-11-15 reviewed-current measurement.  Every
sample is a new process in a fresh directory with identical inputs, pinned to
CPU 3; engine order alternates by timed repetition.  Two warmups per
engine/case and n=7 timed samples are retained individually.  Any invalid
sample (timeout, nonzero exit, TeX `!` line, missing/wrong-page PDF,
competing build/engine, load1>2) fails the campaign closed; there is no retry
and no discard-and-continue.  All completed and failing records stay in the
raw JSON and CSV.

This is not a clean-source full-build benchmark.  The two real rows receive
the same converged pass-3 auxiliary files from the immutable 108-case
readiness snapshot and are timed on one final pass.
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
ROOT = HERE.parents[3]
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CACHE = Path(os.environ.get(
    "REVIEWED_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-reviewed-current-2026-11-15")))
RUN_ID = os.environ.get("BENCH_RUN_ID",
                        time.strftime("%Y%m%dT%H%M%SZ", time.gmtime()))
BENCH = CACHE / "bench" / RUN_ID
RUNS = BENCH / "runs"
RAW = BENCH / "raw"
LRS = Path(os.environ.get(
    "LRS_VM",
    "/home/philip/.cache/latex-rs-perf-csname-assembly-2026-11-15/"
    "bin/lrs-vm-candidate"))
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
LOAD_LIMIT = 2.0
PINS = {
    "lrs_sha256":
        "31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96",
    "lrs_format_sha256":
        "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
    "pdftex_sha256":
        "1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b",
    "pdftex_format_sha256":
        "4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946",
}
# id, fixture, assets, job, timeout, expected pages, note
CASES = [
    ("startup", "startup.tex", [], "startup", 60, None,
     "process start + full format load through \\csname @@end, no page"),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", 180, None,
     "1,000,000 source-level \\csname lookups, no page"),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", 180, None,
     "1,000,000 source-level \\ifx comparisons, no page"),
    ("hello", "hello.tex", [], "hello", 60, 1, "one-page article"),
    ("long", "long.tex", [], "long", 180, 55,
     "55-page generated article; Knuth-Plass/hyphenation/PDF"),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 120, 1,
     "one-pass xcolor+graphicx+hyperref PNG/JPEG article"),
    ("arxiv-2611.14493", None, [], "main", 180, 10,
     "warm-aux one-pass, custom font/CMap, pinned pass-3 aux"),
    ("arxiv-2401.02010", None, [], "main", 180, 27,
     "warm-aux one-pass, middle/math, pinned pass-3 aux"),
]
AUX_SUFFIXES = (".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot",
                ".nav", ".out", ".snm", ".toc")
WATCH_COMMS = {"cargo", "rustc", "cc1", "cc1plus", "ld", "lrs-vm", "pdftex",
               "perf", "lrsprof"}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tree_digest(files: list[tuple[str, Path]]) -> str:
    h = hashlib.sha256()
    for rel, p in sorted(files):
        h.update(os.fsencode(rel))
        h.update(b"\0")
        h.update(sha256(p).encode())
        h.update(b"\n")
    return h.hexdigest()


def source_files() -> list[tuple[str, Path]]:
    out = []
    for base in ("crates", "scripts", "bench", "vendor", ".cargo"):
        root = ROOT / base
        if root.exists():
            for p in sorted(root.rglob("*")):
                if p.is_file():
                    out.append((str(p.relative_to(ROOT)), p))
    for name in ("Cargo.toml", "Cargo.lock"):
        out.append((name, ROOT / name))
    return out


def read_into_cache(paths: list[Path]) -> None:
    for p in paths:
        with p.open("rb") as f:
            while f.read(1 << 20):
                pass


def snapshot() -> dict:
    load = Path("/proc/loadavg").read_text().split()
    freq, governors = {}, {}
    for c in range(os.cpu_count() or 1):
        base = Path(f"/sys/devices/system/cpu/cpu{c}/cpufreq")
        p, g = base / "scaling_cur_freq", base / "scaling_governor"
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
        if comm in WATCH_COMMS:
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
    env.pop("LD_PRELOAD", None)
    env.pop("LRS_PROF_OUT", None)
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
        raise RuntimeError(f"refusing to overwrite retained run dir {d}")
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
        expected, actual = sha256(src), sha256(dst)
        if expected != actual:
            raise RuntimeError(f"input copy hash mismatch {case}: {rel}")
        out[rel] = {"bytes": dst.stat().st_size, "sha256": actual}
    return {
        "files": out,
        "tree_sha256": tree_digest([(rel, dst) for rel, dst, _ in inputs]),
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


def guard_reasons(timed_out: bool, exit_code: int, log_errors: list[str],
                  pdf_exists: bool, pages: int | None,
                  expected_pages: int | None, before: dict,
                  after: dict) -> list[str]:
    """Return every invalid-sample reason.  Empty means valid."""
    reasons = []
    if timed_out:
        reasons.append("timeout")
    if exit_code != 0:
        reasons.append(f"nonzero exit {exit_code}")
    if log_errors:
        reasons.append(f"TeX errors {len(log_errors)}")
    if expected_pages is not None:
        if not pdf_exists:
            reasons.append("missing PDF")
        elif pages != expected_pages:
            reasons.append(f"pages {pages} != {expected_pages}")
    if before["other_engines"] or after["other_engines"]:
        reasons.append("competing process "
                       f"{before['other_engines'] + after['other_engines']}")
    if (float(before["loadavg"][0]) > LOAD_LIMIT
            or float(after["loadavg"][0]) > LOAD_LIMIT):
        reasons.append(
            f"load1 {before['loadavg'][0]}/{after['loadavg'][0]}")
    return reasons


def run_sample(case: str, fixture: str | None, assets: list[str], job: str,
               engine: str, phase: str, rep: int, timeout: int,
               expected_pages: int | None) -> dict:
    d = prepare(case, engine, phase, rep)
    input_rec = copy_inputs(case, fixture, assets, d)
    source = fixture if fixture is not None else "main.tex"
    fmt = LRS_FMT if engine == "lrs" else PDFTEX_FMT
    exe = LRS if engine == "lrs" else PDFTEX
    cmd = [str(exe), "-interaction=batchmode", "-no-shell-escape",
           f"-fmt={fmt}", f"-jobname={job}", "-progname=pdflatex", source]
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
    pdf, log = d / f"{job}.pdf", d / f"{job}.log"
    log_text = log.read_text(errors="replace") if log.exists() else ""
    pages = None
    pdf_open_error = None
    if pdf.exists():
        try:
            doc = fitz.open(pdf)
            pages = doc.page_count
            doc.close()
        except Exception as error:  # noqa: BLE001 - retained as evidence
            pdf_open_error = repr(error)
    log_errors = [ln for ln in log_text.splitlines() if ln.startswith("!")]
    count_marker = next((ln for ln in log_text.splitlines() if "COUNT=" in ln),
                        None)
    rec = {
        "case": case, "engine": engine, "phase": phase, "rep": rep,
        "order": rep % 2, "cmd": cmd, "cwd": str(d),
        "exit": p.returncode, "timed_out": timed_out,
        "wall_ns": wall_ns, "cpu_s": ru.ru_utime + ru.ru_stime,
        "user_s": ru.ru_utime, "sys_s": ru.ru_stime,
        "maxrss_kb": ru.ru_maxrss,
        "pdf_bytes": pdf.stat().st_size if pdf.exists() else None,
        "pdf_sha256": sha256(pdf) if pdf.exists() else None,
        "pages": pages, "pdf_open_error": pdf_open_error,
        "log_bytes": log.stat().st_size if log.exists() else None,
        "log_errors": log_errors, "count_marker": count_marker,
        "warning_lines": sum(1 for ln in log_text.splitlines()
                             if "Warning" in ln),
        "aux_after": aux_state(d), "input": input_rec,
        "load_before": before, "load_after": after,
    }
    reasons = guard_reasons(timed_out, p.returncode, log_errors,
                            pdf.exists(), pages, expected_pages,
                            before, after)
    rec["invalid_reason"] = "; ".join(reasons) if reasons else None
    if rec["invalid_reason"]:
        (d / "INVALID.txt").write_text(rec["invalid_reason"] + "\n")
    return rec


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
        "all": vals,
    }


def summarize(timed: list[dict], expected_pages: int | None) -> dict:
    for s in timed:
        if s["invalid_reason"]:
            raise ValueError(f"invalid timed sample: {s['invalid_reason']}")
    out = {}
    for engine in ("lrs", "pdftex"):
        s = [x for x in timed if x["engine"] == engine]
        out[engine] = {
            "wall_ms": stat([x["wall_ns"] / 1e6 for x in s]),
            "cpu_ms": stat([x["cpu_s"] * 1000 for x in s]),
            "rss_kb": stat([float(x["maxrss_kb"]) for x in s]),
            "pdf_bytes": sorted({x["pdf_bytes"] for x in s
                                 if x["pdf_bytes"] is not None}),
            "pdf_sha256": sorted({x["pdf_sha256"] for x in s
                                  if x["pdf_sha256"] is not None}),
            "count_markers": sorted({x["count_marker"] for x in s
                                     if x["count_marker"]}),
            "samples": len(s),
            "pages": sorted({x["pages"] for x in s
                             if x["pages"] is not None}),
        }
        if expected_pages is not None and out[engine]["pages"] != [expected_pages]:
            raise ValueError(f"{engine} page set {out[engine]['pages']} != "
                             f"{expected_pages}")
    by_rep = {}
    for x in timed:
        by_rep.setdefault(x["rep"], {})[x["engine"]] = x
    pairs = []
    for rep, v in sorted(by_rep.items()):
        if "lrs" not in v or "pdftex" not in v:
            raise ValueError(f"incomplete pair at rep {rep}")
        lw, pw = v["lrs"]["wall_ns"] / 1e6, v["pdftex"]["wall_ns"] / 1e6
        pairs.append({
            "rep": rep, "lrs_ms": lw, "pdftex_ms": pw, "ratio": lw / pw,
            "lrs_cpu_ms": v["lrs"]["cpu_s"] * 1000,
            "pdftex_cpu_ms": v["pdftex"]["cpu_s"] * 1000,
            "lrs_rss_kb": v["lrs"]["maxrss_kb"],
            "pdftex_rss_kb": v["pdftex"]["maxrss_kb"],
        })
    ratios = [p["ratio"] for p in pairs]
    lw = out["lrs"]["wall_ms"]["median"]
    pw = out["pdftex"]["wall_ms"]["median"]
    return {
        "engines": out, "pairs": pairs,
        "paired_ratios": {
            "n": len(ratios), "median": statistics.median(ratios),
            "min": min(ratios), "max": max(ratios), "all": ratios,
        },
        "ratio_of_medians": lw / pw,
    }


def main() -> int:
    only = set(sys.argv[1:])
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity", file=sys.stderr)
        return 2
    RUNS.mkdir(parents=True, exist_ok=False)
    RAW.mkdir(parents=True)
    for name, path, want in [
        ("lrs", LRS, PINS["lrs_sha256"]),
        ("lrs_format", LRS_FMT, PINS["lrs_format_sha256"]),
        ("pdftex", PDFTEX.resolve(), PINS["pdftex_sha256"]),
        ("pdftex_format", PDFTEX_FMT, PINS["pdftex_format_sha256"]),
    ]:
        got = sha256(path)
        if got != want:
            print(f"PIN MISMATCH {name}: {got} != {want}", file=sys.stderr)
            return 2
    inputs = [LRS, LRS_FMT, PDFTEX, PDFTEX_FMT]
    for _, fixture, assets, _, _, _, _ in CASES:
        if fixture:
            inputs.append(FIX / fixture)
            for asset in assets:
                src = FIX / asset
                inputs.extend(sorted(src.iterdir())
                              if src.is_dir() else [src])
    for case in ("arxiv-2611.14493", "arxiv-2401.02010"):
        for sub in ("prepared", "aux/candidate/pass-3"):
            src = CORPUS / "cases" / case / sub
            inputs.extend(sorted(p for p in src.rglob("*") if p.is_file()))
    read_into_cache(inputs)
    src_before = source_files()
    meta = {
        "label": "reviewed current lrs-vm vs pinned pdfTeX, matched fresh processes",
        "run_id": RUN_ID,
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "base_sha": "55508c3721a03b61897aa26978fa94e77207d60e",
        "branch": subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "--abbrev-ref", "HEAD"],
            text=True).strip(),
        "git_head": subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"],
            text=True).strip(),
        "git_status_porcelain": subprocess.check_output(
            ["git", "-C", str(ROOT), "status", "--porcelain"],
            text=True),
        "lrs_binary": str(LRS), "lrs_sha256": sha256(LRS),
        "lrs_bytes": LRS.stat().st_size,
        "lrs_format": str(LRS_FMT), "lrs_format_sha256": sha256(LRS_FMT),
        "lrs_format_bytes": LRS_FMT.stat().st_size,
        "pdftex_binary": str(PDFTEX),
        "pdftex_resolved": str(PDFTEX.resolve()),
        "pdftex_sha256": sha256(PDFTEX.resolve()),
        "pdftex_bytes": PDFTEX.resolve().stat().st_size,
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
        "cpu_affinity": CPU,
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "cpus": os.cpu_count(), "kernel": os.uname().release,
        "mem_total_kb": int(Path("/proc/meminfo").read_text().split()[1]),
        "disk_free_bytes": shutil.disk_usage(CACHE).free,
        "interaction": "batchmode",
        "shell_escape": "-no-shell-escape on both engines",
        "environment": {"SOURCE_DATE_EPOCH": "946684800",
                        "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                        "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"},
        "cwd_policy": "fresh directory and identical inputs per sample",
        "cache_policy": "warm filesystem cache; explicit pre-read; no drop",
        "reps": REPS, "warmups": WARMUPS, "load_limit": LOAD_LIMIT,
        "invalid_policy": ("fail closed on timeout, nonzero exit, any ! log "
                           "line, missing/wrong-page PDF, competing process or "
                           "load1>2; warmups included; no retry or discard"),
        "corpus_snapshot": str(CORPUS),
        "corpus_inventory_sha256": json.loads(
            (CORPUS / "inventory-lock.json").read_text())["inventory_sha256"],
        "fixture_sha256": {
            str(p.relative_to(FIX)): sha256(p)
            for p in sorted(FIX.rglob("*")) if p.is_file()
        },
        "source_tree_sha256": tree_digest(src_before),
    }
    data = {"meta": meta, "cases": {}, "warmups": {}, "failures": []}
    csv_path = RAW / "samples.csv"
    csv = csv_path.open("w", encoding="utf-8")
    csv.write("case,engine,phase,rep,order,invalid,wall_ms,cpu_ms,user_ms,"
              "sys_ms,rss_kb,pages,pdf_bytes,pdf_sha256,log_bytes,exit,"
              "log_errors,load1_before,load1_after\r\n")

    def write_rec(r: dict) -> None:
        csv.write(
            f"{r['case']},{r['engine']},{r['phase']},{r['rep']},{r['order']},"
            f"{r['invalid_reason'] or ''},{r['wall_ns']/1e6:.3f},"
            f"{r['cpu_s']*1000:.3f},{r['user_s']*1000:.3f},"
            f"{r['sys_s']*1000:.3f},{r['maxrss_kb']},{r['pages']},"
            f"{r['pdf_bytes']},{r['pdf_sha256']},{r['log_bytes']},"
            f"{r['exit']},{len(r['log_errors'])},"
            f"{r['load_before']['loadavg'][0]},"
            f"{r['load_after']['loadavg'][0]}\r\n")
        csv.flush()

    def save() -> None:
        data["meta"]["saved_utc"] = time.strftime(
            "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        (RAW / "raw.json").write_text(json.dumps(data, indent=2))

    def fail(rec: dict, context: str) -> int:
        data["failures"].append({"context": context, "record": rec})
        write_rec(rec)
        save()
        print(f"FAIL CLOSED {context}: {rec['invalid_reason']}",
              file=sys.stderr, flush=True)
        return 1

    for (case, fixture, assets, job, timeout, pages, note) in CASES:
        if only and case not in only:
            continue
        entry = {"config": {"fixture": fixture, "assets": assets, "job": job,
                            "reps": REPS, "warmups": WARMUPS,
                            "timeout_s": timeout,
                            "expected_pages": pages, "note": note},
                 "warmups": [], "samples": [], "summary": None}
        for engine in ("lrs", "pdftex"):
            for w in range(WARMUPS):
                r = run_sample(case, fixture, assets, job, engine, "warmup",
                               1000 + w, timeout, pages)
                entry["warmups"].append(r)
                write_rec(r)
                if r["invalid_reason"]:
                    data["cases"][case] = entry
                    return fail(r, f"{case}/{engine}/warmup{w}")
        data["warmups"][case] = [x["cwd"] for x in entry["warmups"]]
        for rep in range(REPS):
            order = (("lrs", "pdftex") if rep % 2 == 0
                     else ("pdftex", "lrs"))
            for engine in order:
                r = run_sample(case, fixture, assets, job, engine, "sample",
                               rep, timeout, pages)
                entry["samples"].append(r)
                write_rec(r)
                if r["invalid_reason"]:
                    data["cases"][case] = entry
                    return fail(r, f"{case}/{engine}/rep{rep}")
            entry["summary"] = summarize(entry["samples"], pages)
            data["cases"][case] = entry
            save()
            s = entry["summary"]
            c, b = s["engines"]["lrs"], s["engines"]["pdftex"]
            print(f"{case} rep {rep+1}/{REPS}: lrs "
                  f"{c['wall_ms']['median']:.3f} ms vs pdftex "
                  f"{b['wall_ms']['median']:.3f} ms", flush=True)
        s = entry["summary"]
        c, b = s["engines"]["lrs"], s["engines"]["pdftex"]
        print(f"DONE {case}: lrs {c['wall_ms']['median']:.3f}"
              f"±{c['wall_ms']['mad']:.3f} ms ({c['wall_ms']['n']}), pdftex "
              f"{b['wall_ms']['median']:.3f}±{b['wall_ms']['mad']:.3f} ms "
              f"({b['wall_ms']['n']}), ratio {s['ratio_of_medians']:.3f} "
              f"(paired median {s['paired_ratios']['median']:.3f}), RSS "
              f"{c['rss_kb']['median']:.0f}/{b['rss_kb']['median']:.0f} kB",
              flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    data["meta"]["source_tree_sha256_after"] = tree_digest(source_files())
    data["meta"]["source_tree_stable"] = (
        data["meta"]["source_tree_sha256"]
        == data["meta"]["source_tree_sha256_after"])
    data["meta"]["pins_after"] = {
        "lrs": sha256(LRS), "lrs_format": sha256(LRS_FMT),
        "pdftex": sha256(PDFTEX.resolve()),
        "pdftex_format": sha256(PDFTEX_FMT),
    }
    data["meta"]["pins_stable"] = (
        data["meta"]["pins_after"]["lrs"] == PINS["lrs_sha256"]
        and data["meta"]["pins_after"]["lrs_format"]
        == PINS["lrs_format_sha256"]
        and data["meta"]["pins_after"]["pdftex"] == PINS["pdftex_sha256"]
        and data["meta"]["pins_after"]["pdftex_format"]
        == PINS["pdftex_format_sha256"])
    if not data["meta"]["source_tree_stable"]:
        data["failures"].append({"context": "source tree changed during timing"})
    if not data["meta"]["pins_stable"]:
        data["failures"].append({"context": "frozen pin changed during timing"})
    save()
    return 0 if not data["failures"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
