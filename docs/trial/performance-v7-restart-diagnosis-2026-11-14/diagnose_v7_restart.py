#!/usr/bin/env python3
"""Bounded V7 fresh-process restart phase diagnosis.

One diagnostic release build (scratch cfg(test) stamps, see
diagnostic-source.patch) and the retained uninstrumented release build are
driven through the same libtest helper and process wrapper.  Only the
uninstrumented binary participates in the wall comparison; the diagnostic
binary supplies phase attribution and phase overhead is reported separately.

Each fixture is captured once into one fixed directory (the V7 capsule binds
the absolute output directory, so every resume must run there).  Before every
timed resume the captured log/aux prefix is restored and any PDF removed
outside the timed process.  The source is the edited file; no old-source
backup exists.  Every sample must reproduce the clean edited log/PDF/aux bytes.

CPU 3, warm cache, frozen SOURCE_DATE_EPOCH/FORCE_SOURCE_DATE/TZ/LC_ALL/LANG/
TMPDIR.  Two warmups then seven alternating diagnostic/uninstrumented resumes.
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
REPO = Path(os.environ.get(
    "V7_RESTART_REPO",
    "/home/philip/.t3/worktrees/latex-rs/t3-87ad77db-22a5fe039ffdffad"))
EVID = REPO / "docs/trial/performance-v7-suffix-edit-2026-11-14"
OUT = Path(os.environ.get(
    "V7_RESTART_OUT", str(HERE / "raw-diagnostic.json")))
CACHE = Path(os.environ.get(
    "V7_RESTART_CACHE",
    "/home/philip/.cache/latex-rs-v7-restart-2026-11-14"))
DIAG_BIN = Path(os.environ.get(
    "V7_DIAG_BIN",
    "/var/tmp/v7-restart-diag-target/release/deps/lrs_vm-2e9ad020dd81c7a8"))
BASE_BIN = Path(os.environ.get(
    "V7_BASE_BIN",
    "/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8"))
FORMAT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt")
TEST_NAME = "checkpoint::tests::loaded_checkpoint_process_helper"
SOURCE_DATE_EPOCH = "1763000000"
CPU = 3
REPS = 7
WARMUPS = 2
FIXTURES = [("tiny", 0), ("prefix-1m", 1_000_000)]
EXPECTED = {
    "diagnostic": "6744d90561403d45b5e630c57377261a9287f9431fd4844072ed8e4d3835b745",
    "baseline": "99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395",
    "format": "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
}

def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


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
        if comm in {"cargo", "rustc", "cc1", "cc1plus", "ld", "pdftex"}:
            busy.append(comm)
        elif comm.startswith("lrs_vm"):
            busy.append(comm)
    return {"loadavg": load[:3],
            "running": int(load[3].split("/")[0]),
            "freq_mhz": freq, "other_engines": busy}


def child_env(role: str | None, source: Path, capsule: Path | None,
              phases: bool) -> dict:
    env = os.environ.copy()
    env.update({
        "LRS_LOADED_SOURCE": str(source),
        "LRS_LOADED_FORMAT": str(FORMAT),
        "SOURCE_DATE_EPOCH": SOURCE_DATE_EPOCH,
        "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC",
        "LC_ALL": "C",
        "LANG": "C",
        "TMPDIR": "/var/tmp",
    })
    env.pop("LRS_MAX_PRINT_LINE", None)
    env.pop("LRS_LOG_OPENOUT", None)
    if role is None:
        env.pop("LRS_LOADED_ROLE", None)
    else:
        env["LRS_LOADED_ROLE"] = role
    if phases:
        env["LRS_DIAG_PHASES"] = "1"
    else:
        env.pop("LRS_DIAG_PHASES", None)
    if capsule is not None:
        env["LRS_LOADED_CAPSULE"] = str(capsule)
    return env


def run_proc(binary: Path, role: str | None, cwd: Path, source: Path,
             capsule: Path | None, phases: bool, tag: str,
             timeout: int = 120) -> dict:
    cmd = [str(binary), "--exact", TEST_NAME, "--nocapture",
           "--test-threads=1"]
    before = snapshot()
    out_path = cwd / f"{tag}.stdout.txt"
    err_path = cwd / f"{tag}.stderr.txt"
    out = out_path.open("wb")
    err = err_path.open("wb")
    devnull = open(os.devnull, "rb")
    t0 = time.perf_counter_ns()
    p = subprocess.Popen(
        cmd, cwd=cwd, env=child_env(role, source, capsule, phases),
        stdin=devnull, stdout=out, stderr=err,
        preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    timed_out = False
    ru = None

    def on_alarm(_sig, _frame):
        raise TimeoutError

    import signal
    old = signal.signal(signal.SIGALRM, on_alarm)
    signal.alarm(timeout)
    try:
        # Blocking waitpid; Popen.wait(timeout) polls with sleeps and would
        # inflate every wall sample by up to its final sleep interval.
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    except TimeoutError:
        timed_out = True
        p.kill()
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, old)
    wall_ns = time.perf_counter_ns() - t0
    out.close()
    err.close()
    devnull.close()
    after = snapshot()
    stderr = read(err_path).decode("utf-8", "replace")
    stdout = read(out_path).decode("utf-8", "replace")
    phases_out = {}
    process_span = None
    for line in stderr.splitlines():
        if line.startswith("LRS-DIAG-PHASE\t"):
            _, name, start, inc, exc = line.split("\t")
            phases_out.setdefault(name, []).append(
                {"start_ns": int(start),
                 "inclusive_ns": int(inc),
                 "exclusive_ns": int(exc)})
        elif line.startswith("LRS-DIAG-PROCESS\t"):
            process_span = int(line.split("\t")[1])
    return {
        "binary": str(binary), "sha256": sha256(binary), "role": role,
        "tag": tag, "cwd": str(cwd), "exit": p.returncode,
        "timed_out": timed_out, "wall_ns": wall_ns,
        "cpu_s": (ru.ru_utime + ru.ru_stime) if ru else None,
        "maxrss_kb": ru.ru_maxrss if ru else None,
        "stdout": stdout, "stderr": stderr,
        "phases": phases_out, "process_span_ns": process_span,
        "load_before": before, "load_after": after,
    }


def outputs(directory: Path) -> dict:
    log = read(directory / "article.log")
    pdf = read(directory / "article.pdf")
    aux = read(directory / "article.aux")
    return {
        "log_sha256": sha256_bytes(log), "log_bytes": len(log),
        "pdf_sha256": sha256_bytes(pdf), "pdf_bytes": len(pdf),
        "aux_sha256": sha256_bytes(aux), "aux_bytes": len(aux),
        "pdf_exists": (directory / "article.pdf").exists(),
        "error_lines": sum(1 for ln in log.decode("utf-8", "replace")
                           .splitlines() if ln.startswith("!")),
    }


def check_outputs(out: dict, edited: dict, label: str) -> None:
    for kind in ("log", "pdf", "aux"):
        assert out[f"{kind}_sha256"] == edited[f"{kind}_sha256"], \
            f"{label}: {kind} differs from clean edited"
    assert out["error_lines"] == 0, f"{label}: error line"
    assert out["pdf_exists"], f"{label}: no PDF"


def median(values: list[float]) -> float:
    return statistics.median(values)


def main() -> int:
    if not DIAG_BIN.is_file() or not BASE_BIN.is_file() or not FORMAT.is_file():
        print("missing binary or format", file=sys.stderr)
        return 2
    assert sha256(DIAG_BIN) == EXPECTED["diagnostic"], "diagnostic binary changed"
    assert sha256(BASE_BIN) == EXPECTED["baseline"], "baseline binary changed"
    assert sha256(FORMAT) == EXPECTED["format"], "retained format changed"
    if CACHE.exists():
        shutil.rmtree(CACHE)
    (CACHE / "work").mkdir(parents=True)
    source = CACHE / "work" / "article.tex"
    raw = {"meta": {
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "diagnostic_binary": str(DIAG_BIN),
        "diagnostic_binary_sha256": sha256(DIAG_BIN),
        "baseline_binary": str(BASE_BIN),
        "baseline_binary_sha256": sha256(BASE_BIN),
        "format": str(FORMAT), "format_sha256": sha256(FORMAT),
        "format_bytes": FORMAT.stat().st_size,
        "cpu_affinity": CPU, "reps": REPS, "warmups": WARMUPS,
        "note": "phase stamps are cfg(test) and absent from the baseline "
                "binary; wall is compared only between the two binaries "
                "under the same fixed-directory wrapper",
    }, "fixtures": {}}

    for name, count in FIXTURES:
        root = CACHE / "work" / name
        orig_dir = root / "orig"
        edit_dir = root / "edited"
        resume_dir = root / "resume"
        for d in (orig_dir, edit_dir, resume_dir):
            d.mkdir(parents=True)
        original = EVID / f"article-{name}-original.tex"
        edited_src = EVID / f"article-{name}-edited.tex"
        shutil.copyfile(original, source)
        rec = {"count": count,
               "original_source_sha256": sha256(original),
               "edited_source_sha256": sha256(edited_src)}
        # Ordinary original run (untracked, uninstrumented).
        shutil.copyfile(original, source)
        rec["original"] = run_proc(
            BASE_BIN, "run", orig_dir, source, None, False, "original")
        assert rec["original"]["exit"] == 0
        rec["original_outputs"] = outputs(orig_dir)

        # Uninstrumented capture and instrumented capture into the same fixed
        # resume directory, each from a clean log/aux state.
        def clean_resume_dir() -> None:
            for p in resume_dir.iterdir():
                if p.is_file():
                    p.unlink()

        clean_resume_dir()
        shutil.copyfile(original, source)
        base_cap = run_proc(
            BASE_BIN, "capture-edit-loaded", resume_dir, source,
            resume_dir / "loaded-edit.cap", False, "capture-baseline")
        assert base_cap["exit"] == 0, base_cap["stderr"][-2000:]
        base_capsule = read(resume_dir / "loaded-edit.cap")
        base_prefix_log = read(resume_dir / "article.log")
        base_prefix_aux = read(resume_dir / "article.aux")
        clean_resume_dir()
        shutil.copyfile(original, source)
        diag_cap = run_proc(
            DIAG_BIN, "capture-edit-loaded", resume_dir, source,
            resume_dir / "loaded-edit.cap", True, "capture-diagnostic")
        assert diag_cap["exit"] == 0, diag_cap["stderr"][-2000:]
        diag_capsule = read(resume_dir / "loaded-edit.cap")
        assert base_capsule == diag_capsule, "diagnostic changed capsule bytes"
        prefix_log = read(resume_dir / "article.log")
        prefix_aux = read(resume_dir / "article.aux")
        assert prefix_log == base_prefix_log and prefix_aux == base_prefix_aux
        (root / "captured-prefix.log").write_bytes(prefix_log)
        (root / "captured-prefix.aux").write_bytes(prefix_aux)

        # Clean edited full build (uninstrumented).
        shutil.copyfile(edited_src, source)
        rec["edited"] = run_proc(
            BASE_BIN, "run", edit_dir, source, None, False, "edited")
        assert rec["edited"]["exit"] == 0
        edited_out = outputs(edit_dir)
        rec["edited_outputs"] = edited_out

        def reset_resume() -> None:
            for p in list(resume_dir.iterdir()):
                if p.name.startswith("article."):
                    p.unlink()
            (resume_dir / "article.log").write_bytes(prefix_log)
            (resume_dir / "article.aux").write_bytes(prefix_aux)

        # One untimed diagnostic acceptance resume, then reset.
        reset_resume()
        shutil.copyfile(edited_src, source)
        accept = run_proc(
            DIAG_BIN, "resume-edit-loaded", resume_dir, source,
            resume_dir / "loaded-edit.cap", True, "acceptance")
        assert accept["exit"] == 0, accept["stderr"][-2000:]
        check_outputs(outputs(resume_dir), edited_out, f"{name} acceptance")
        assert b"RESUME-LOADED-EDIT-OK" in accept["stdout"].encode()
        rec["acceptance_phases"] = accept["phases"]
        rec["acceptance_process_span_ns"] = accept["process_span_ns"]

        resume_samples = {"diagnostic": [], "baseline": []}
        reset_resume()
        shutil.copyfile(edited_src, source)
        for w in range(WARMUPS):
            run_proc(DIAG_BIN, "resume-edit-loaded", resume_dir, source,
                     resume_dir / "loaded-edit.cap", True, f"warmup-{w}")
            reset_resume()
        for rep in range(REPS):
            order = ("diagnostic", "baseline") if rep % 2 == 0 \
                else ("baseline", "diagnostic")
            for kind in order:
                binary = DIAG_BIN if kind == "diagnostic" else BASE_BIN
                phases = kind == "diagnostic"
                tag = f"{kind}-{rep:04d}"
                r = run_proc(binary, "resume-edit-loaded", resume_dir,
                             source, resume_dir / "loaded-edit.cap",
                             phases, tag)
                assert r["exit"] == 0, r["stderr"][-2000:]
                out = outputs(resume_dir)
                check_outputs(out, edited_out, f"{name} {tag}")
                r["outputs"] = out
                if kind == "diagnostic":
                    assert r["phases"], f"{name} {tag}: no phases"
                resume_samples[kind].append(r)
                reset_resume()
        rec["capture_baseline"] = {
            "wall_ns": base_cap["wall_ns"], "exit": base_cap["exit"]}
        rec["capture_diagnostic"] = {
            "wall_ns": diag_cap["wall_ns"], "exit": diag_cap["exit"],
            "process_span_ns": diag_cap["process_span_ns"],
            "phases": diag_cap["phases"]}
        rec["capsule_bytes"] = len(diag_capsule)
        rec["capsule_sha256"] = sha256_bytes(diag_capsule)
        rec["prefix_log_bytes"] = len(prefix_log)
        rec["prefix_log_sha256"] = sha256_bytes(prefix_log)
        rec["prefix_aux_bytes"] = len(prefix_aux)
        rec["prefix_aux_sha256"] = sha256_bytes(prefix_aux)
        rec["resume_samples"] = resume_samples
        rec["resume_wall_ns"] = {
            kind: [s["wall_ns"] for s in samples]
            for kind, samples in resume_samples.items()}
        rec["resume_wall_median_ms"] = {
            kind: median(rec["resume_wall_ns"][kind]) / 1e6
            for kind in rec["resume_wall_ns"]}
        rec["outputs_equal_edited_every_sample"] = True
        raw["fixtures"][name] = rec
        print(name, "capture", rec["capture_baseline"]["wall_ns"] / 1e6,
              rec["capture_diagnostic"]["wall_ns"] / 1e6,
              "resume medians",
              rec["resume_wall_median_ms"], file=sys.stderr)

    # Same Python/Popen wrapper with no helper role: the test body returns
    # immediately, so this is exec + libtest + Popen/fork/teardown residual.
    noop_dir = CACHE / "noop"
    noop_dir.mkdir()
    noop = {"diagnostic": [], "baseline": []}
    for kind, binary in (("diagnostic", DIAG_BIN), ("baseline", BASE_BIN)):
        for rep in range(REPS):
            r = run_proc(binary, None, noop_dir, source, None, False,
                         f"noop-{kind}-{rep:04d}")
            assert r["exit"] == 0, r["stderr"][-1000:]
            noop[kind].append(r["wall_ns"])
    raw["noop"] = {
        "note": "no LRS_LOADED_ROLE: helper body returns immediately; measures "
                "process exec/libtest/Popen residual, not engine work",
        "wall_ns": noop,
        "median_ms": {k: median(v) / 1e6 for k, v in noop.items()},
    }
    raw["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    # Keep bounded raw data: all wall samples, all phase records, stdout and
    # stderr text; large per-sample files stay in the external cache.
    OUT.write_text(json.dumps(raw, indent=1, sort_keys=True) + "\n")
    print("wrote", OUT)
    return 0


if __name__ == "__main__":
    sys.exit(main())
