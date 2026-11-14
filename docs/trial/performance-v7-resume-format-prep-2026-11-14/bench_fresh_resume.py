#!/usr/bin/env python3
"""Measure the private V7 fresh-resume format path against the retained
uninstrumented baseline helper and a clean edited rebuild.

Both executables are the same release libtest helper target name and are
driven by the same Python/Popen/wait4 wrapper, taskset CPU 3, frozen
environment, fixed-directory captured prefixes restored outside every timed
resume, 2 warmups and 7 alternating fresh-process samples per fixture.  No
sample is discarded or calibrated.  Every timed output must equal the clean
edited rebuild of the *same* final build byte for byte.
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
FIXTURES = HERE.parent / "performance-v7-suffix-edit-2026-11-14"
CACHE = Path(os.environ.get(
    "V7_FRESH_CACHE",
    str(Path.home() / ".cache/latex-rs-v7-fresh-format-2026-11-14")))
FINAL = Path(os.environ.get(
    "LRS_FINAL_BIN",
    "/var/tmp/v7-resume-format-release/release/deps/lrs_vm-2e9ad020dd81c7a8"))
BASELINE = Path(os.environ.get(
    "LRS_BASELINE_BIN",
    "/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8"))
FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
TEST_NAME = "checkpoint::tests::loaded_checkpoint_process_helper"
SOURCE_DATE_EPOCH = "1763000000"
CPU = 3
REPS = 7
WARMUPS = 2
FIXTURE_NAMES = [("tiny", "article-tiny"), ("prefix-1m", "article-prefix-1m")]
BASELINE_ROLE = "resume-edit-loaded"
FRESH_ROLE = "resume-edit-loaded-fresh"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read(path: Path) -> bytes:
    return path.read_bytes() if path.exists() else b""


def read_text(path: Path) -> str:
    return read(path).decode("utf-8", "replace")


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
        if comm in {"cargo", "rustc", "cc1", "cc1plus", "ld", "pdftex"}:
            busy.append(comm)
        elif comm.startswith("lrs_vm"):
            busy.append(comm)
    return {"loadavg": load[:3], "other_engines": busy}


def child_env(role: str, source: Path, capsule: Path | None) -> dict:
    env = os.environ.copy()
    env.update({
        "LRS_LOADED_ROLE": role,
        "LRS_LOADED_SOURCE": str(source),
        "LRS_LOADED_FORMAT": str(FMT),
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


def timed_proc(binary: Path, role: str, cwd: Path, source: Path,
               capsule: Path | None) -> dict:
    cmd = [str(binary), "--exact", TEST_NAME, "--nocapture",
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
    _, status, ru = os.wait4(p.pid, 0)
    wall_ns = time.perf_counter_ns() - t0
    p.returncode = os.waitstatus_to_exitcode(status)
    out.close()
    err.close()
    devnull.close()
    after = snapshot()
    return {
        "binary": str(binary), "role": role, "cwd": str(cwd),
        "exit": p.returncode, "wall_ns": wall_ns,
        "cpu_s": ru.ru_utime + ru.ru_stime, "user_s": ru.ru_utime,
        "sys_s": ru.ru_stime, "maxrss_kb": ru.ru_maxrss,
        "load_before": before, "load_after": after,
        "stdout_tail": read_text(cwd / "stdout.txt")[-1000:],
        "stderr_tail": read_text(cwd / "stderr.txt")[-1000:],
    }


def outputs(dir_path: Path) -> dict:
    return {
        "log": read(dir_path / "article.log"),
        "pdf": read(dir_path / "article.pdf"),
        "aux": read(dir_path / "article.aux"),
    }


def hash_outputs(files: dict) -> dict:
    return {name: {"len": len(data), "sha256": sha256(data)}
            for name, data in files.items()}


def restore_capture(cap: Path, prefix_log: bytes, prefix_aux: bytes) -> None:
    for name in ("article.pdf",):
        p = cap / name
        if p.exists():
            p.unlink()
    (cap / "article.log").write_bytes(prefix_log)
    (cap / "article.aux").write_bytes(prefix_aux)


def check_exact(label: str, got: dict, want: dict, record: dict) -> None:
    for name in ("log", "pdf", "aux"):
        if got[name] != want[name]:
            record["mismatch"] = {
                "label": label, "file": name,
                "got_len": len(got[name]), "want_len": len(want[name]),
                "got_sha256": sha256(got[name]),
                "want_sha256": sha256(want[name]),
            }
            raise AssertionError(f"{label}: {name} differs from clean build")


def run_case(name: str, fixture_stem: str) -> dict:
    root = CACHE / "fixtures" / name
    if root.exists():
        shutil.rmtree(root)
    cap = root / "cap"
    clean = root / "clean"
    fulltimed = root / "fulltimed"
    capturetimed = root / "capturetimed"
    for d in (cap, clean, fulltimed, capturetimed):
        d.mkdir(parents=True)
    source = CACHE / "work" / "article.tex"
    source.parent.mkdir(parents=True, exist_ok=True)
    original = (FIXTURES / f"{fixture_stem}-original.tex").read_bytes()
    edited = (FIXTURES / f"{fixture_stem}-edited.tex").read_bytes()
    source.write_bytes(original)

    capture_records = []
    for rep in range(3):
        # Each capture needs a fresh output directory because the V7 capsule
        # binds it.  Recreate one fixed directory outside timing.
        if capturetimed.exists():
            shutil.rmtree(capturetimed)
        capturetimed.mkdir()
        capsule = capturetimed / "capture.cap"
        record = timed_proc(FINAL, "capture-edit-loaded", capturetimed, source,
                            capsule)
        record["rep"] = rep
        record["capsule_len"] = capsule.stat().st_size
        capture_records.append(record)
        assert record["exit"] == 0, record
        assert (capturetimed / "article.log").exists()
        assert (capturetimed / "article.aux").exists()
        assert not (capturetimed / "article.pdf").exists()

    capsule = cap / "loaded-edit.cap"
    cap_record = timed_proc(FINAL, "capture-edit-loaded", cap, source, capsule)
    assert cap_record["exit"] == 0, cap_record
    captured = outputs(cap)
    assert captured["pdf"] == b"", "capture wrote a PDF"
    (cap / "prefix.log").write_bytes(captured["log"])
    (cap / "prefix.aux").write_bytes(captured["aux"])
    capsule_bytes = capsule.read_bytes()

    source.write_bytes(edited)
    clean_record = timed_proc(FINAL, "run", clean, source, None)
    assert clean_record["exit"] == 0, clean_record
    expected = outputs(clean)

    # Full edited compile from the same final build, timed for context only.
    full_samples = []
    for rep in range(REPS):
        for filename in ("article.log", "article.pdf", "article.aux"):
            p = fulltimed / filename
            if p.exists():
                p.unlink()
        record = timed_proc(FINAL, "run", fulltimed, source, None)
        record["rep"] = rep
        check_exact(f"full run {name}/{rep}", outputs(fulltimed), expected,
                    record)
        full_samples.append(record)

    # Warmups.  Prefix restoration and output removal are outside timing.
    warmups = []
    for rep in range(WARMUPS):
        for binary, role, tag in ((BASELINE, BASELINE_ROLE, "baseline"),
                                   (FINAL, FRESH_ROLE, "fresh")):
            restore_capture(cap, captured["log"], captured["aux"])
            record = timed_proc(binary, role, cap, source, capsule)
            record.update({"rep": rep, "route": tag})
            check_exact(f"warmup {name}/{tag}/{rep}", outputs(cap), expected,
                        record)
            assert record["exit"] == 0, record
            warmups.append(record)

    samples = []
    for rep in range(REPS):
        order = ((BASELINE, BASELINE_ROLE, "baseline"),
                 (FINAL, FRESH_ROLE, "fresh"))
        if rep % 2:
            order = tuple(reversed(order))
        for binary, role, tag in order:
            restore_capture(cap, captured["log"], captured["aux"])
            record = timed_proc(binary, role, cap, source, capsule)
            record.update({"rep": rep, "route": tag})
            check_exact(f"resume {name}/{tag}/{rep}", outputs(cap), expected,
                        record)
            assert record["exit"] == 0, record
            samples.append(record)
        # Every restored run must leave exactly the clean outputs.
        assert outputs(cap) == expected

    by_route = {}
    for tag in ("baseline", "fresh"):
        by_route[tag] = [s for s in samples if s["route"] == tag]
    medians = {tag: statistics.median(s["wall_ns"] for s in rows)
               for tag, rows in by_route.items()}
    paired = []
    for rep in range(REPS):
        a = next(s for s in samples
                 if s["route"] == "baseline" and s["rep"] == rep)
        b = next(s for s in samples if s["route"] == "fresh" and s["rep"] == rep)
        paired.append({
            "rep": rep,
            "baseline_ns": a["wall_ns"], "fresh_ns": b["wall_ns"],
            "ratio": b["wall_ns"] / a["wall_ns"],
            "diff_ms": (b["wall_ns"] - a["wall_ns"]) / 1e6,
        })
    full_median = statistics.median(s["wall_ns"] for s in full_samples)
    return {
        "fixture": name,
        "source_original_sha256": sha256(original),
        "source_edited_sha256": sha256(edited),
        "capsule": {"len": len(capsule_bytes),
                     "sha256": sha256(capsule_bytes)},
        "captured": hash_outputs(captured),
        "clean": hash_outputs(expected),
        "capture_samples": capture_records,
        "clean_full_sample": clean_record,
        "full_samples": full_samples,
        "warmups": warmups,
        "resume_samples": samples,
        "paired": paired,
        "summary": {
            "baseline_median_ns": medians["baseline"],
            "fresh_median_ns": medians["fresh"],
            "fresh_over_baseline": medians["fresh"] / medians["baseline"],
            "paired_median_ratio": statistics.median(p["ratio"]
                                                      for p in paired),
            "full_edited_median_ns": full_median,
            "fresh_over_full": medians["fresh"] / full_median,
        },
    }


def main() -> int:
    for path, expected in (
        (FINAL, "d92e8fa5621489928f97c78c9643d715d96f0137804b763918eaf00331c1e813"),
        (BASELINE, "99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395"),
        (FMT, "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"),
    ):
        got = sha256(path.read_bytes())
        assert got == expected, (path, got, expected)
    assert not any(
        (ent / "comm").read_text().strip() in
        {"cargo", "rustc", "cc1", "cc1plus", "ld", "pdftex"}
        for ent in Path("/proc").iterdir() if ent.name.isdigit()
        if (ent / "comm").exists())
    results = {
        "engine": "private V7 fresh-resume format preparation",
        "final_binary": str(FINAL),
        "baseline_binary": str(BASELINE),
        "format": str(FMT),
        "cpu_affinity": CPU,
        "warmups": WARMUPS,
        "reps": REPS,
        "source_date_epoch": SOURCE_DATE_EPOCH,
        "fixtures": [],
    }
    for name, stem in FIXTURE_NAMES:
        results["fixtures"].append(run_case(name, stem))
    out = HERE / "raw-performance.json"
    out.write_text(json.dumps(results, indent=2))
    for case in results["fixtures"]:
        print(case["fixture"], case["summary"], "capsule_len",
              case["capsule"]["len"])
        for p in case["paired"]:
            print("  rep", p["rep"], "baseline_ms",
                  round(p["baseline_ns"] / 1e6, 3), "fresh_ms",
                  round(p["fresh_ns"] / 1e6, 3), "ratio",
                  round(p["ratio"], 6), "diff_ms", round(p["diff_ms"], 3))
    return 0


if __name__ == "__main__":
    sys.exit(main())
