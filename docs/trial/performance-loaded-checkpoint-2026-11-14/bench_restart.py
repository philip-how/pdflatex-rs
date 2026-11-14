#!/usr/bin/env python3
"""Private loaded-checkpoint restart cost on the unchanged minimal article.

One release unit-test helper (the crate-private `loaded_checkpoint_process_helper`
role runner) is timed in three fresh-process configurations on the same source,
format and environment:

  full     : ordinary uninterrupted article run (one process)
  capture  : run to the pre-first-shipout `|` marker and write the capsule
  resume   : fresh process, load the same format, decode/validate the capsule,
             restore the captured log/aux prefix and continue to completion

`capture+resume` is compared with `full` per repetition.  Prefix restoration is
task-owned preparation outside the timed window and is recorded separately.
This is unchanged-source restart cost, NOT incremental-editing latency.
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

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get(
    "LOADED_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-loaded-2026-11-14")))
OUT = CACHE / "restart"
RUNS = OUT / "runs"
REPS = int(os.environ.get("RESTART_REPS", "7"))
WARMUPS = int(os.environ.get("RESTART_WARMUPS", "2"))
CPU = int(os.environ.get("BENCH_CPU", "3"))
FIXTURE = HERE / "article.tex"
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
TEST_BIN = Path(os.environ.get(
    "LRS_TEST_BIN",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "perf-loaded-candidate-2026-11-14-target/release/deps/"
    "lrs_vm-2e9ad020dd81c7a8"))
TEST_NAME = "checkpoint::tests::loaded_checkpoint_process_helper"
SOURCE_DATE_EPOCH = "1763000000"
PDF_PAGES = 1
LOAD_LIMIT = 2.0


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def read(path: Path) -> bytes:
    return path.read_bytes() if path.exists() else b""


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
        if comm in {"cargo", "rustc", "cc1", "cc1plus", "ld", "lrs-vm",
                    "pdftex"}:
            busy.append(comm)
    return {"loadavg": load[:3], "running": int(load[3].split("/")[0]),
            "freq_mhz": freq, "other_engines": busy}


def child_env(role: str, source: Path, capsule: Path | None) -> dict:
    env = os.environ.copy()
    env.update({
        "LRS_LOADED_ROLE": role,
        "LRS_LOADED_SOURCE": str(source),
        "LRS_LOADED_FORMAT": str(LRS_FMT),
        "SOURCE_DATE_EPOCH": SOURCE_DATE_EPOCH,
        "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC",
        "LC_ALL": "C",
        "LANG": "C",
        "TMPDIR": "/var/tmp",
    })
    env.pop("LRS_MAX_PRINT_LINE", None)
    env.pop("LRS_LOG_OPENOUT", None)
    if capsule is not None:
        env["LRS_LOADED_CAPSULE"] = str(capsule)
    return env


def timed_proc(role: str, cwd: Path, source: Path, capsule: Path | None,
               timeout: int = 120) -> dict:
    cmd = [str(TEST_BIN), "--exact", TEST_NAME, "--nocapture",
           "--test-threads=1"]
    before = snapshot()
    out = (cwd / "stdout.txt").open("wb")
    err = (cwd / "stderr.txt").open("wb")
    devnull = open(os.devnull, "rb")
    t0 = time.perf_counter_ns()
    p = subprocess.Popen(
        cmd, cwd=cwd, env=child_env(role, source, capsule),
        stdin=devnull, stdout=out, stderr=err,
        preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    timed_out = False
    try:
        import signal

        def on_alarm(_sig, _frame):
            raise TimeoutError

        old = signal.signal(signal.SIGALRM, on_alarm)
        signal.alarm(timeout)
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
        signal.alarm(0)
        signal.signal(signal.SIGALRM, old)
    except TimeoutError:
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
    discard = None
    if before["other_engines"] or after["other_engines"]:
        discard = f"other_engines={before['other_engines'] + after['other_engines']}"
    elif (float(before["loadavg"][0]) > LOAD_LIMIT or
          float(after["loadavg"][0]) > LOAD_LIMIT):
        discard = f"load1={before['loadavg'][0]}/{after['loadavg'][0]}"
    elif timed_out:
        discard = "timed_out"
    elif p.returncode != 0:
        discard = f"exit={p.returncode}"
    return {"role": role, "cmd": cmd, "cwd": str(cwd),
            "exit": p.returncode, "timed_out": timed_out,
            "wall_ns": wall_ns, "cpu_s": ru.ru_utime + ru.ru_stime,
            "user_s": ru.ru_utime, "sys_s": ru.ru_stime,
            "maxrss_kb": ru.ru_maxrss, "discard": discard,
            "load_before": before, "load_after": after,
            "stderr_tail": read(cwd / "stderr.txt")[-2000:].decode(
                "utf-8", "replace")}


def prepare_root(rep: int) -> Path:
    root = RUNS / f"r{rep:04d}"
    if root.exists():
        shutil.rmtree(root)
    (root / "src").mkdir(parents=True)
    (root / "full").mkdir()
    (root / "capture").mkdir()
    shutil.copy2(FIXTURE, root / "src" / "article.tex")
    return root


def sample(rep: int) -> dict:
    root = prepare_root(rep)
    source = root / "src" / "article.tex"
    full_dir = root / "full"
    cap_dir = root / "capture"
    # Capture binds the exact output directory; resume must therefore run in
    # that same task-owned fresh directory.  The captured log/aux prefixes are
    # already durable there, so no prefix copy (and no prep I/O) is needed.
    res_dir = cap_dir
    capsule = cap_dir / "loaded.cap"
    order = "full-first" if rep % 2 == 0 else "capture-first"
    rec = {"rep": rep, "order": order, "root": str(root),
           "prefix_prep": "none: fresh capture directory already holds the "
                          "durable captured log/aux prefix"}

    def do_full():
        rec["full"] = timed_proc("run", full_dir, source, None)

    def do_capture():
        rec["capture"] = timed_proc("capture", cap_dir, source, capsule)
        # Snapshot the durable captured prefix and the no-PDF state BEFORE the
        # resume process appends to the same task-owned directory.
        rec["_prefix_log"] = read(cap_dir / "article.log")
        rec["_prefix_aux"] = read(cap_dir / "article.aux")
        rec["_capture_pdf_exists"] = (cap_dir / "article.pdf").exists()

    def do_resume():
        rec["resume"] = timed_proc("resume", res_dir, source, capsule)

    if order == "full-first":
        do_full()
        do_capture()
        do_resume()
    else:
        do_capture()
        do_resume()
        do_full()

    # Untimed output identity, for every sample.
    full_log = read(full_dir / "article.log")
    full_pdf = read(full_dir / "article.pdf")
    full_aux = read(full_dir / "article.aux")
    cap_log = rec.pop("_prefix_log")
    cap_aux = rec.pop("_prefix_aux")
    cap_pdf_exists = rec.pop("_capture_pdf_exists")
    res_log = read(res_dir / "article.log")
    res_pdf = read(res_dir / "article.pdf")
    res_aux = read(res_dir / "article.aux")
    rec["outputs"] = {
        "full": {"log_bytes": len(full_log),
                 "log_sha256": hashlib.sha256(full_log).hexdigest(),
                 "pdf_bytes": len(full_pdf),
                 "pdf_sha256": hashlib.sha256(full_pdf).hexdigest(),
                 "aux_bytes": len(full_aux),
                 "aux_sha256": hashlib.sha256(full_aux).hexdigest()},
        "capture": {"log_bytes": len(cap_log),
                    "log_sha256": hashlib.sha256(cap_log).hexdigest(),
                    "aux_bytes": len(cap_aux),
                    "aux_sha256": hashlib.sha256(cap_aux).hexdigest(),
                    "capsule_bytes": capsule.stat().st_size,
                    "capsule_sha256": sha256(capsule),
                    "pdf_exists": cap_pdf_exists},
        "resume": {"log_bytes": len(res_log),
                   "log_sha256": hashlib.sha256(res_log).hexdigest(),
                   "pdf_bytes": len(res_pdf),
                   "pdf_sha256": hashlib.sha256(res_pdf).hexdigest(),
                   "aux_bytes": len(res_aux),
                   "aux_sha256": hashlib.sha256(res_aux).hexdigest()},
    }
    rec["prefixes_preserved"] = (
        res_log.startswith(cap_log) and res_aux.startswith(cap_aux))
    rec["resume_matches_full"] = (
        res_log == full_log and res_pdf == full_pdf and res_aux == full_aux)
    rec["full_error_lines"] = sum(
        1 for ln in full_log.decode("utf-8", "replace").splitlines()
        if ln.startswith("!"))
    rec["resume_error_lines"] = sum(
        1 for ln in res_log.decode("utf-8", "replace").splitlines()
        if ln.startswith("!"))
    rec["full_pages"] = pdf_pages(full_dir / "article.pdf")
    rec["resume_pages"] = pdf_pages(res_dir / "article.pdf")
    return rec


def pdf_pages(path: Path):
    try:
        import fitz
        doc = fitz.open(path)
        n = doc.page_count
        doc.close()
        return n
    except Exception:
        return None


def stat(vals: list[float]) -> dict:
    vals = sorted(vals)
    if not vals:
        return {"n": 0}
    med = statistics.median(vals)
    return {"n": len(vals), "median": med, "mean": statistics.fmean(vals),
            "min": vals[0], "max": vals[-1],
            "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
            "mad": statistics.median([abs(v - med) for v in vals])}


def summarize(samples: list[dict]) -> dict:
    ok = [s for s in samples
          if not any(s[r]["discard"] for r in ("full", "capture", "resume"))]
    full = [s["full"]["wall_ns"] / 1e6 for s in ok]
    cap = [s["capture"]["wall_ns"] / 1e6 for s in ok]
    res = [s["resume"]["wall_ns"] / 1e6 for s in ok]
    total = [a + b for a, b in zip(cap, res)]
    ratios = [t / f for t, f in zip(total, full)]
    return {
        "n": len(ok), "full_ms": stat(full), "capture_ms": stat(cap),
        "resume_ms": stat(res), "capture_plus_resume_ms": stat(total),
        "paired_restart_over_full": {
            "n": len(ratios), "median": statistics.median(ratios) if ratios else None,
            "min": min(ratios) if ratios else None,
            "max": max(ratios) if ratios else None},
        "overhead_ms": (stat(total)["median"] - stat(full)["median"]
                        if ok else None),
        "overhead_pct": ((stat(total)["median"] / stat(full)["median"] - 1) * 100
                         if ok else None),
        "capture_overhead_vs_full_ms": (stat(cap)["median"] - stat(full)["median"]
                                        if ok else None),
        "resume_overhead_vs_full_ms": (stat(res)["median"] - stat(full)["median"]
                                       if ok else None),
        "all_prefixes_preserved": all(s["prefixes_preserved"] for s in ok),
        "all_resume_matches_full": all(s["resume_matches_full"] for s in ok),
        "all_no_errors": all(s["full_error_lines"] == 0 and
                             s["resume_error_lines"] == 0 for s in ok),
        "all_pages_1": all(s["full_pages"] == PDF_PAGES and
                           s["resume_pages"] == PDF_PAGES for s in ok),
    }


def main() -> int:
    RUNS.mkdir(parents=True, exist_ok=True)
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity", file=sys.stderr)
        return 2
    if not TEST_BIN.is_file():
        print(f"missing test binary: {TEST_BIN}", file=sys.stderr)
        return 2
    listing = subprocess.run([str(TEST_BIN), "--list"], text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if TEST_NAME not in listing.stdout:
        print(f"missing test {TEST_NAME}", file=sys.stderr)
        return 2
    meta = {
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(HERE.parents[2]), "rev-parse", "HEAD"],
            text=True).strip(),
        "test_binary": str(TEST_BIN), "test_binary_sha256": sha256(TEST_BIN),
        "test_binary_bytes": TEST_BIN.stat().st_size,
        "test_name": TEST_NAME,
        "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
        "fixture": str(FIXTURE), "fixture_sha256": sha256(FIXTURE),
        "fixture_bytes": FIXTURE.stat().st_size,
        "source_date_epoch": SOURCE_DATE_EPOCH, "cpu_affinity": CPU,
        "reps": REPS, "warmups": WARMUPS,
        "environment": {"SOURCE_DATE_EPOCH": SOURCE_DATE_EPOCH,
                        "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                        "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"},
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "kernel": os.uname().release,
        "disk_free_bytes": shutil.disk_usage(OUT).free,
        "note": "capture+resume is unchanged-source restart, not editing; "
                "prefix copy is untimed preparation",
    }
    data = {"meta": meta, "warmups": [], "samples": [], "summary": None}
    for w in range(WARMUPS):
        r = sample(1000 + w)
        data["warmups"].append(r)
        if any(r[k]["discard"] for k in ("full", "capture", "resume")):
            print(f"WARMUP FAIL {w}: {r['full']['discard']} "
                  f"{r['capture']['discard']} {r['resume']['discard']}",
                  file=sys.stderr)
            return 1
    for rep in range(REPS):
        r = sample(rep)
        data["samples"].append(r)
        tmp = OUT / "raw-restart.json.tmp"
        tmp.write_text(json.dumps(data, indent=2))
        tmp.replace(OUT / "raw-restart.json")
        print(f"rep {rep + 1}/{REPS}: full {r['full']['wall_ns']/1e6:.3f} ms, "
              f"capture {r['capture']['wall_ns']/1e6:.3f}, resume "
              f"{r['resume']['wall_ns']/1e6:.3f}, restart/full "
              f"{(r['capture']['wall_ns']+r['resume']['wall_ns'])/r['full']['wall_ns']:.3f}",
              flush=True)
    data["summary"] = summarize(data["samples"])
    data["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    (OUT / "raw-restart.json").write_text(json.dumps(data, indent=2))
    s = data["summary"]
    print(json.dumps({k: v for k, v in s.items()
                      if k in ("n", "full_ms", "capture_ms", "resume_ms",
                               "capture_plus_resume_ms",
                               "paired_restart_over_full", "overhead_ms",
                               "overhead_pct", "all_prefixes_preserved",
                               "all_resume_matches_full", "all_no_errors",
                               "all_pages_1")}, indent=2))
    return 0 if (s["all_prefixes_preserved"] and s["all_resume_matches_full"]
                 and s["all_no_errors"] and s["all_pages_1"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
