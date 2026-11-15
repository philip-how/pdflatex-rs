#!/usr/bin/env python3
"""Matched fresh-process benchmark: frozen 013df9 baseline vs flush_node_list
clone-removal candidate.  Fail-closed: timeout, nonzero exit, any TeX `!` line,
missing/wrong-page PDF, competing build/engine, or load1>2 fails the campaign;
there is no retry or discard-and-continue.  Two warmups per engine/case are
retained as records; n=7 timed pairs per engine, alternating order.  Every
record, duplicate and outlier stays in the raw JSON/CSV.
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
FIX = HERE.parent / "benchmark-2026-11-11/fixtures"
CACHE = Path(os.environ.get(
    "FLUSH_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15")))
TAG = os.environ.get("FLUSH_TAG", "primary")
BENCH = CACHE / "bench" / TAG
RUNS = BENCH / "runs"
RAW = BENCH / "raw"
BASELINE = Path(os.environ.get(
    "LRS_BASELINE",
    str(Path.home() / ".cache/latex-rs-perf-assignment-scan-2026-11-15/"
        "bin/lrs-vm-candidate")))
CANDIDATE = Path(os.environ.get(
    "LRS_CANDIDATE",
    str(Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15/"
        "bin/lrs-vm-candidate")))
ENGINES = {"baseline": BASELINE, "candidate": CANDIDATE}
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
CPU = int(os.environ.get("BENCH_CPU", "3"))
REPS = int(os.environ.get("BENCH_REPS", "7"))
WARMUPS = int(os.environ.get("BENCH_WARMUPS", "2"))
LOAD_LIMIT = 2.0
PINS = {
    "baseline_sha256":
        "013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a",
    "candidate_sha256":
        "04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a",
    "format_sha256":
        "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
}
CASES = [
    ("startup", "startup.tex", [], "startup", 60, None),
    ("macro-csname", "macro-csname.tex", [], "macro-csname", 180, None),
    ("macro-ifx", "macro-ifx.tex", [], "macro-ifx", 180, None),
    ("hello", "hello.tex", [], "hello", 60, 1),
    ("long", "long.tex", [], "long", 180, 55),
    ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 120, 1),
    ("arxiv-2611.14493", None, [], "main", 180, 10),
    ("arxiv-2401.02010", None, [], "main", 180, 27),
]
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
    return {"loadavg": load[:3], "running": int(load[3].split("/")[0]),
            "freq_mhz": freq, "governors": governors,
            "other_engines": sorted(busy),
            "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}


def child_env() -> dict:
    env = os.environ.copy()
    env.pop("LD_PRELOAD", None)
    env.pop("LRS_PROF_OUT", None)
    env.update({
        "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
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
    return {"files": out,
            "tree_sha256": tree_digest([(rel, dst) for rel, dst, _ in inputs])}


def guard_reasons(timed_out: bool, exit_code: int, log_errors: list[str],
                  pdf_exists: bool, pages: int | None,
                  expected_pages: int | None, before: dict,
                  after: dict) -> list[str]:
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
        reasons.append(f"load1 {before['loadavg'][0]}/{after['loadavg'][0]}")
    return reasons


def run_sample(case: str, fixture: str | None, assets: list[str], job: str,
               engine: str, phase: str, rep: int, timeout: int,
               expected_pages: int | None) -> dict:
    d = prepare(case, engine, phase, rep)
    input_rec = copy_inputs(case, fixture, assets, d)
    source = fixture if fixture is not None else "main.tex"
    cmd = [str(ENGINES[engine]), "-interaction=batchmode",
           "-no-shell-escape", f"-fmt={LRS_FMT}", f"-jobname={job}",
           "-progname=pdflatex", source]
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
        "aux_after": {}, "input": input_rec,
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
    return {"n": len(vals), "median": med, "mean": statistics.fmean(vals),
            "min": vals[0], "max": vals[-1],
            "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
            "mad": statistics.median([abs(v - med) for v in vals]),
            "all": vals}


def summarize(timed: list[dict]) -> dict:
    for s in timed:
        if s["invalid_reason"]:
            raise ValueError(f"invalid timed sample: {s['invalid_reason']}")
    out = {}
    for engine in ENGINES:
        s = [x for x in timed if x["engine"] == engine]
        out[engine] = {
            "wall_ms": stat([x["wall_ns"] / 1e6 for x in s]),
            "cpu_ms": stat([x["cpu_s"] * 1000 for x in s]),
            "rss_kb": stat([float(x["maxrss_kb"]) for x in s]),
            "pdf_bytes": sorted({x["pdf_bytes"] for x in s
                                 if x["pdf_bytes"] is not None}),
            "pdf_sha256": sorted({x["pdf_sha256"] for x in s
                                  if x["pdf_sha256"] is not None}),
            "pages": sorted({x["pages"] for x in s
                             if x["pages"] is not None}),
            "log_errors": sorted({tuple(x["log_errors"]) for x in s}),
            "count_markers": sorted({x["count_marker"] for x in s
                                     if x["count_marker"]}),
            "samples": len(s),
        }
    by_rep = {}
    for x in timed:
        by_rep.setdefault(x["rep"], {})[x["engine"]] = x["wall_ns"] / 1e6
    ratios = [v["candidate"] / v["baseline"] for v in by_rep.values()
              if "baseline" in v and "candidate" in v]
    out["paired"] = stat(ratios)
    out["ratio_of_medians"] = (
        out["candidate"]["wall_ms"]["median"]
        / out["baseline"]["wall_ms"]["median"])
    out["rss_ratio"] = (
        out["candidate"]["rss_kb"]["median"]
        / out["baseline"]["rss_kb"]["median"])
    return out


def main() -> int:
    only = set(sys.argv[1:])
    RUNS.mkdir(parents=True, exist_ok=True)
    RAW.mkdir(parents=True, exist_ok=True)
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity", file=sys.stderr)
        return 2
    for label, path in (("baseline", BASELINE), ("candidate", CANDIDATE),
                        ("format", LRS_FMT)):
        expected = PINS["baseline_sha256" if label == "baseline" else
                        "candidate_sha256" if label == "candidate" else
                        "format_sha256"]
        actual = sha256(path)
        if actual != expected:
            print(f"pin mismatch {label}: {actual} != {expected}",
                  file=sys.stderr)
            return 2
    inputs = [BASELINE, CANDIDATE, LRS_FMT]
    for (_, fixture, assets, _, _, _) in CASES:
        if fixture:
            inputs.append(FIX / fixture)
            for asset in assets:
                src = FIX / asset
                inputs.extend(sorted(src.iterdir()) if src.is_dir() else [src])
    read_into_cache(inputs)
    meta = {
        "label": "frozen 013df9 baseline vs flush_node_list clone-removal candidate",
        "tag": TAG,
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip(),
        "branch": subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "--abbrev-ref", "HEAD"],
            text=True).strip(),
        "git_status_porcelain": subprocess.check_output(
            ["git", "-C", str(ROOT), "status", "--porcelain"],
            text=True),
        "baseline_binary": str(BASELINE),
        "baseline_sha256": sha256(BASELINE),
        "candidate_binary": str(CANDIDATE),
        "candidate_sha256": sha256(CANDIDATE),
        "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
        "cpu_affinity": CPU, "reps": REPS, "warmups": WARMUPS,
        "environment": {"SOURCE_DATE_EPOCH": "946684800",
                        "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                        "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"},
        "invalid_policy": ("fail closed on timeout, nonzero exit, any ! log "
                           "line, missing/wrong-page PDF, competing process, "
                           "load1>2; no retry or discard"),
        "real_cases": "warm converged pass-3 aux for both engines, one pass",
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "kernel": os.uname().release,
        "disk_free_bytes": shutil.disk_usage(CACHE).free,
        "tree_digest_before": tree_digest(source_files()),
    }
    data = {"meta": meta, "cases": {}, "warmups": [], "failures": []}
    csv_path = RAW / "samples.csv"
    csv = csv_path.open("w", encoding="utf-8")
    csv.write("case,engine,phase,rep,order,invalid,wall_ms,cpu_ms,user_ms,"
              "sys_ms,rss_kb,pages,pdf_bytes,pdf_sha256,log_bytes,exit,"
              "log_errors,load1_before,load1_after\r\n")

    def write_record(r: dict) -> None:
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

    def fail(r: dict, context: str) -> int:
        data["failures"].append({"context": context, "record": r})
        csv.close()
        (RAW / "raw.json").write_text(json.dumps(data, indent=2))
        print(f"CAMPAIGN FAIL {context}: {r['invalid_reason']}",
              file=sys.stderr)
        return 1

    for (case, fixture, assets, job, timeout, expected_pages) in CASES:
        if only and case not in only:
            continue
        entry = {"config": {"fixture": fixture, "assets": assets, "job": job,
                            "timeout_s": timeout,
                            "expected_pages": expected_pages},
                 "samples": [], "summary": None}
        for engine in ENGINES:
            for w in range(WARMUPS):
                r = run_sample(case, fixture, assets, job, engine, "warmup",
                               1000 + w, timeout, expected_pages)
                data["warmups"].append(r)
                write_record(r)
                if r["invalid_reason"]:
                    return fail(r, f"{case}/{engine}/warmup{w}")
        for rep in range(REPS):
            order = (("baseline", "candidate") if rep % 2 == 0
                     else ("candidate", "baseline"))
            for engine in order:
                r = run_sample(case, fixture, assets, job, engine, "sample",
                               rep, timeout, expected_pages)
                entry["samples"].append(r)
                write_record(r)
                if r["invalid_reason"]:
                    return fail(r, f"{case}/{engine}/rep{rep}")
            entry["summary"] = summarize(entry["samples"])
            data["cases"][case] = entry
            tmp = RAW / "raw.json.tmp"
            tmp.write_text(json.dumps(data, indent=2))
            tmp.replace(RAW / "raw.json")
            s = entry["summary"]
            print(f"{case} rep {rep+1}/{REPS}: baseline "
                  f"{s['baseline']['wall_ms']['median']:.3f} ms vs candidate "
                  f"{s['candidate']['wall_ms']['median']:.3f} ms", flush=True)
        s = entry["summary"]
        print(f"DONE {case}: ratio_of_medians "
              f"{s['ratio_of_medians']:.4f} paired "
              f"{s['paired']['median']:.4f} RSS {s['rss_ratio']:.4f}",
              flush=True)
    csv.close()
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    data["meta"]["tree_digest_after"] = tree_digest(source_files())
    data["meta"]["tree_digest_stable"] = (
        data["meta"]["tree_digest_before"]
        == data["meta"]["tree_digest_after"])
    (RAW / "raw.json").write_text(json.dumps(data, indent=2))
    if not data["meta"]["tree_digest_stable"]:
        data["failures"].append({"context": "source tree changed during timing"})
        return 1
    return 0 if not data["failures"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
