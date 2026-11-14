#!/usr/bin/env python3
"""Measured V7 loaded-LaTeX suffix-edit reuse versus clean edited rebuild.

One release libtest executable and one process wrapper are used for all roles:

  run                    ordinary untracked full compile of the edited article
  capture-edit-loaded    tracked V7 capture at the pre-first-shipout marker
  resume-edit-loaded     fresh tracked V7 process: format load, capsule
                         decode/validate/restore, appended suffix execution

The measured prefix is genuine executed macro work (a TeX loop count) before
the capture marker.  The suffix edit is a real LaTeX text/label/line change
after the marker and leaves every consumed/buffered prefix byte unchanged.

This is one machine, warm-cache, paired, fresh-process measurement.  It is not
a general incremental-editing, package, or editor-latency claim.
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
    "V7_SUFFIX_CACHE",
    str(Path.home() / ".cache/latex-rs-v7-suffix-2026-11-14")))
RAW = CACHE / "raw"
ACCEPT = CACHE / "accept"
RUNS = CACHE / "runs"
SOURCE = CACHE / "work" / "article.tex"
TEST_BIN = Path(os.environ.get(
    "LRS_TEST_BIN",
    "/var/tmp/v7-suffix-measure-target/release/deps/"
    "lrs_vm-2e9ad020dd81c7a8"))
TEST_NAME = "checkpoint::tests::loaded_checkpoint_process_helper"
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
SOURCE_DATE_EPOCH = "1763000000"
CPU = int(os.environ.get("BENCH_CPU", "3"))
REPS = int(os.environ.get("V7_REPS", "7"))
WARMUPS = int(os.environ.get("V7_WARMUPS", "2"))
LOAD_LIMIT = 2.0
PAGES = 1
FIXTURES = [("tiny", 0), ("prefix-100k", 100_000), ("prefix-1m", 1_000_000)]
ROLES = ("full", "capture", "resume")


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


def read_text(path: Path) -> str:
    return read(path).decode("utf-8", "replace")


def count_bytes(data: bytes, needle: bytes) -> int:
    return data.count(needle)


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
            "stdout_tail": read_text(cwd / "stdout.txt")[-2000:],
            "stderr_tail": read_text(cwd / "stderr.txt")[-2000:]}


def pdf_pages(path: Path) -> int | None:
    try:
        import fitz
        doc = fitz.open(path)
        n = doc.page_count
        doc.close()
        return n
    except Exception:
        return None


def source_prefix_bytes(text: str) -> bytes:
    """Raw bytes through and including the buffered marker physical line."""
    marker = "\n|\n"
    index = text.find(marker)
    if index < 0:
        raise AssertionError("fixture has no marker line")
    return text[:index + len(marker)].encode("ascii")


def warning_line_fragment(log: bytes) -> str:
    text = log.decode("utf-8", "replace")
    start = text.find("Overfull \\hbox")
    if start < 0:
        start = text.find("Underfull \\hbox")
    assert start >= 0, "fixture produced no box warning"
    line = text[start:].split("\n", 1)[0]
    return line.split("in paragraph at lines ", 1)[-1]


def write_json(path: Path, data: dict) -> None:
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(data, indent=2))
    tmp.replace(path)


def fixture_path(name: str, tag: str) -> Path:
    return HERE / f"article-{name}-{tag}.tex"


def prepare_root(base: Path, name: str) -> Path:
    root = base / name
    if root.exists():
        shutil.rmtree(root)
    (root / "full").mkdir(parents=True)
    (root / "cap").mkdir()
    return root


def write_source(name: str, tag: str) -> None:
    """Prepare the fixed source path outside every timed process."""
    SOURCE.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(fixture_path(name, tag), SOURCE)


def outputs(dir_path: Path) -> dict:
    log = read(dir_path / "article.log")
    pdf = read(dir_path / "article.pdf")
    aux = read(dir_path / "article.aux")
    return {
        "log_bytes": len(log), "log_sha256": sha256_bytes(log),
        "pdf_bytes": len(pdf), "pdf_sha256": sha256_bytes(pdf),
        "aux_bytes": len(aux), "aux_sha256": sha256_bytes(aux),
        "pdf_exists": (dir_path / "article.pdf").exists(),
        "aux_exists": (dir_path / "article.aux").exists(),
        "error_lines": sum(1 for ln in log.decode("utf-8", "replace")
                           .splitlines() if ln.startswith("!")),
        "pages": pdf_pages(dir_path / "article.pdf") if pdf else None,
        "log_text": log.decode("utf-8", "replace"),
    }


def assert_fixture_logs(log: bytes, name: str, count: int,
                        tag: str) -> None:
    text = log.decode("utf-8", "replace")
    assert count_bytes(log, b"PREFIX-MARKER-ONCE") == 1, f"{name}: marker replay"
    assert count_bytes(log, b"REPLAYED-EVERYJOB") == 0, f"{name}: everyjob replay"
    assert count_bytes(log, b"This is lrs-vm") == 1, f"{name}: startup replay"
    assert f"PREFIX-COUNT={count}" in text, f"{name}: prefix count missing"
    if tag == "edited":
        assert "AFTER-CHECKPOINT-EDITED: SAVED-MACRO/42/1" in text, \
            f"{name}: saved macro/register/page missing"
    else:
        assert "AFTER-CHECKPOINT: SAVED-MACRO/42/1" in text, \
            f"{name}: original saved state missing"
    assert not any(ln.startswith("!") for ln in text.splitlines()), \
        f"{name}: error line present"


def run_acceptance(name: str, count: int) -> dict:
    root = prepare_root(ACCEPT, name)
    src = SOURCE
    original_dir = root / "original-full"
    edited_dir = root / "edited-full"
    cap_dir = root / "capture"
    original_dir.mkdir(); edited_dir.mkdir(); cap_dir.mkdir()
    capsule = cap_dir / "loaded-edit.cap"

    original_text = fixture_path(name, "original").read_text(encoding="ascii")
    edited_text = fixture_path(name, "edited").read_text(encoding="ascii")
    original_prefix = source_prefix_bytes(original_text)
    edited_prefix = source_prefix_bytes(edited_text)
    assert original_prefix == edited_prefix, f"{name}: prefix changed by fixture edit"
    assert original_text != edited_text

    write_source(name, "original")
    original = timed_proc("run", original_dir, src, None)
    assert original["exit"] == 0, original
    original_out = outputs(original_dir)
    assert_fixture_logs(read(original_dir / "article.log"), name, count, "original")

    write_source(name, "original")
    capture = timed_proc("capture-edit-loaded", cap_dir, src, capsule)
    assert capture["exit"] == 0, capture
    assert "checkpoint-test: captured" in capture["stderr_tail"], capture
    prefix_log = read(cap_dir / "article.log")
    prefix_aux = read(cap_dir / "article.aux")
    assert not (cap_dir / "article.pdf").exists(), f"{name}: capture produced PDF"
    assert original_out["log_text"].encode().startswith(prefix_log), \
        f"{name}: captured log is not an original prefix"

    write_source(name, "edited")
    edited = timed_proc("run", edited_dir, src, None)
    assert edited["exit"] == 0, edited
    edited_out = outputs(edited_dir)
    assert_fixture_logs(read(edited_dir / "article.log"), name, count, "edited")

    assert not any(p.name.lower().startswith(("original", "backup"))
                   for p in cap_dir.iterdir()), f"{name}: source backup in resume dir"
    resume = timed_proc("resume-edit-loaded", cap_dir, src, capsule)
    assert resume["exit"] == 0, resume
    assert "RESUME-LOADED-EDIT-OK" in resume["stdout_tail"], resume
    resumed_out = outputs(cap_dir)
    assert_fixture_logs(read(cap_dir / "article.log"), name, count, "edited")

    assert resumed_out["log_sha256"] == edited_out["log_sha256"], f"{name}: log"
    assert resumed_out["pdf_sha256"] == edited_out["pdf_sha256"], f"{name}: pdf"
    assert resumed_out["aux_sha256"] == edited_out["aux_sha256"], f"{name}: aux"
    assert read(cap_dir / "article.log").startswith(prefix_log)
    assert read(cap_dir / "article.aux").startswith(prefix_aux)
    assert resumed_out["error_lines"] == 0 and edited_out["error_lines"] == 0
    assert resumed_out["pages"] == PAGES and edited_out["pages"] == PAGES
    assert original_out["log_sha256"] != edited_out["log_sha256"]
    assert original_out["pdf_sha256"] != edited_out["pdf_sha256"]
    assert original_out["aux_sha256"] != edited_out["aux_sha256"]
    assert warning_line_fragment(read(edited_dir / "article.log")) != \
        warning_line_fragment(read(original_dir / "article.log")), \
        f"{name}: edited line numbers did not shift"
    assert warning_line_fragment(read(cap_dir / "article.log")) == \
        warning_line_fragment(read(edited_dir / "article.log")), \
        f"{name}: resumed warning line numbers differ"

    keep = HERE / "accept" / name
    keep.mkdir(parents=True, exist_ok=True)
    for tag, dir_path in (("original", original_dir), ("edited", edited_dir),
                          ("resume", cap_dir)):
        shutil.copyfile(dir_path / "article.log", keep / f"{tag}.log")
        shutil.copyfile(dir_path / "article.aux", keep / f"{tag}.aux")
    shutil.copyfile(cap_dir / "article.log", keep / "captured-prefix.log")
    shutil.copyfile(cap_dir / "article.aux", keep / "captured-prefix.aux")

    return {
        "fixture": name, "count": count,
        "prefix_bytes": len(original_prefix),
        "prefix_sha256": sha256_bytes(original_prefix),
        "capsule_bytes": capsule.stat().st_size,
        "capsule_sha256": sha256(capsule),
        "captured_log_prefix_bytes": len(prefix_log),
        "captured_log_prefix_sha256": sha256_bytes(prefix_log),
        "captured_aux_prefix_bytes": len(prefix_aux),
        "captured_aux_prefix_sha256": sha256_bytes(prefix_aux),
        "original": {k: v for k, v in original_out.items() if k != "log_text"},
        "edited": {k: v for k, v in edited_out.items() if k != "log_text"},
        "resume": {k: v for k, v in resumed_out.items() if k != "log_text"},
        "resumed_equals_edited": True,
        "original_differs": True,
        "warning_original": warning_line_fragment(
            read(original_dir / "article.log")),
        "warning_edited": warning_line_fragment(
            read(edited_dir / "article.log")),
    }


def run_sample(name: str, count: int, rep: int, accepted: dict,
               kind: str) -> dict:
    root = prepare_root(RUNS, f"{name}/{kind}-{rep:04d}")
    src = SOURCE
    full_dir = root / "full"
    cap_dir = root / "cap"
    capsule = cap_dir / "loaded-edit.cap"
    order = "full-first" if rep % 2 == 0 else "capture-first"
    rec = {"fixture": name, "count": count, "kind": kind, "rep": rep,
           "order": order, "root": str(root),
           "prefix_prep": "none: fresh capture directory holds durable "
                          "captured log/aux prefix; source edit outside timing"}

    def do_full() -> None:
        write_source(name, "edited")
        rec["full"] = timed_proc("run", full_dir, src, None)

    def do_capture() -> None:
        write_source(name, "original")
        rec["capture"] = timed_proc(
            "capture-edit-loaded", cap_dir, src, capsule)
        rec["_prefix_log"] = read(cap_dir / "article.log")
        rec["_prefix_aux"] = read(cap_dir / "article.aux")
        rec["_capture_pdf_exists"] = (cap_dir / "article.pdf").exists()
        write_source(name, "edited")

    def do_resume() -> None:
        rec["resume"] = timed_proc(
            "resume-edit-loaded", cap_dir, src, capsule)

    if order == "full-first":
        do_full(); do_capture(); do_resume()
    else:
        do_capture(); do_resume(); do_full()

    prefix_log = rec.pop("_prefix_log")
    prefix_aux = rec.pop("_prefix_aux")
    capture_pdf = rec.pop("_capture_pdf_exists")
    full_out = outputs(full_dir)
    resumed_out = outputs(cap_dir)
    rec["outputs"] = {
        "full": {k: v for k, v in full_out.items() if k != "log_text"},
        "capture": {"log_bytes": len(prefix_log),
                    "log_sha256": sha256_bytes(prefix_log),
                    "aux_bytes": len(prefix_aux),
                    "aux_sha256": sha256_bytes(prefix_aux),
                    "capsule_bytes": capsule.stat().st_size,
                    "capsule_sha256": sha256(capsule),
                    "pdf_exists": capture_pdf},
        "resume": {k: v for k, v in resumed_out.items() if k != "log_text"},
    }
    assert capture_pdf is False, f"{name} r{rep}: capture produced PDF"
    assert rec["capture"]["exit"] == 0, f"{name} r{rep}: capture exit"
    assert "checkpoint-test: captured" in rec["capture"]["stderr_tail"]
    assert rec["resume"]["exit"] == 0, f"{name} r{rep}: resume exit"
    assert "RESUME-LOADED-EDIT-OK" in rec["resume"]["stdout_tail"]
    assert rec["full"]["exit"] == 0, f"{name} r{rep}: full exit"
    assert read(cap_dir / "article.log").startswith(prefix_log)
    assert read(cap_dir / "article.aux").startswith(prefix_aux)
    assert resumed_out["log_sha256"] == full_out["log_sha256"], \
        f"{name} r{rep}: resumed log differs from clean edited full"
    assert resumed_out["pdf_sha256"] == full_out["pdf_sha256"], \
        f"{name} r{rep}: resumed PDF differs from clean edited full"
    assert resumed_out["aux_sha256"] == full_out["aux_sha256"], \
        f"{name} r{rep}: resumed aux differs from clean edited full"
    assert resumed_out["log_sha256"] == accepted["edited"]["log_sha256"], \
        f"{name} r{rep}: resumed log differs from accepted artifact"
    assert resumed_out["pdf_sha256"] == accepted["edited"]["pdf_sha256"], \
        f"{name} r{rep}: resumed PDF differs from accepted artifact"
    assert resumed_out["aux_sha256"] == accepted["edited"]["aux_sha256"], \
        f"{name} r{rep}: resumed aux differs from accepted artifact"
    assert full_out["log_sha256"] == accepted["edited"]["log_sha256"], \
        f"{name} r{rep}: full log differs from accepted artifact"
    assert full_out["pdf_sha256"] == accepted["edited"]["pdf_sha256"], \
        f"{name} r{rep}: full PDF differs from accepted artifact"
    assert full_out["aux_sha256"] == accepted["edited"]["aux_sha256"], \
        f"{name} r{rep}: full aux differs from accepted artifact"
    assert_fixture_logs(read(cap_dir / "article.log"), name, count, "edited")
    assert_fixture_logs(read(full_dir / "article.log"), name, count, "edited")
    assert resumed_out["error_lines"] == 0 and full_out["error_lines"] == 0
    assert resumed_out["pages"] == PAGES and full_out["pages"] == PAGES
    keep = RAW / "prefixes" / f"{name}" / f"{kind}-{rep:04d}"
    keep.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(cap_dir / "article.log", keep / "captured-prefix.log")
    shutil.copyfile(cap_dir / "article.aux", keep / "captured-prefix.aux")
    shutil.copyfile(cap_dir / "loaded-edit.cap", keep / "loaded-edit.cap")
    rec["prefixes_preserved"] = True
    rec["resume_matches_full"] = True
    rec["accepted_hashes_match"] = True
    return rec


def stat(vals: list[float]) -> dict:
    if not vals:
        return {"n": 0}
    med = statistics.median(vals)
    return {"n": len(vals), "median": med, "mean": statistics.fmean(vals),
            "min": min(vals), "max": max(vals),
            "stdev": statistics.stdev(vals) if len(vals) > 1 else 0.0,
            "mad": statistics.median([abs(v - med) for v in vals])}


def summarize(samples: list[dict]) -> dict:
    ok = [s for s in samples
          if not any(s[r]["discard"] for r in ROLES)]
    F = [s["full"]["wall_ns"] / 1e6 for s in ok]
    C = [s["capture"]["wall_ns"] / 1e6 for s in ok]
    R = [s["resume"]["wall_ns"] / 1e6 for s in ok]
    P = [c + r for c, r in zip(C, R)]
    pair_ratio = [p / f for p, f in zip(P, F)]
    resume_ratio = [r / f for r, f in zip(R, F)]
    capture_ratio = [c / f for c, f in zip(C, F)]
    med_f, med_c, med_r = (stat(F)["median"], stat(C)["median"],
                           stat(R)["median"])
    med_p = stat(P)["median"]
    break_even = (med_c / (med_f - med_r)) if med_f > med_r else None
    k_table = {}
    for k in (1, 2, 3, 5, 10, 25, 100):
        total = med_c + k * med_r
        k_table[str(k)] = {
            "total_ms": total,
            "full_ms": k * med_f,
            "ratio_total_over_full": total / (k * med_f),
            "speedup_full_over_total": (k * med_f) / total,
        }
    return {
        "n": len(ok),
        "discarded": [s["rep"] for s in samples if s not in ok],
        "full_ms": stat(F), "capture_ms": stat(C), "resume_ms": stat(R),
        "capture_plus_resume_ms": stat(P),
        "ratio_of_medians_pair_over_full": med_p / med_f,
        "median_paired_ratio": statistics.median(pair_ratio),
        "paired_ratio_min": min(pair_ratio), "paired_ratio_max": max(pair_ratio),
        "ratio_of_medians_resume_over_full": med_r / med_f,
        "median_paired_resume_ratio": statistics.median(resume_ratio),
        "ratio_of_medians_capture_over_full": med_c / med_f,
        "median_paired_capture_ratio": statistics.median(capture_ratio),
        "overhead_pair_ms": med_p - med_f,
        "overhead_pair_pct": (med_p / med_f - 1) * 100,
        "resume_saves_ms": med_f - med_r,
        "break_even_edits": break_even,
        "derived_amortization": k_table,
        "all_prefixes_preserved": all(s["prefixes_preserved"] for s in ok),
        "all_resume_matches_full": all(s["resume_matches_full"] for s in ok),
        "all_accepted_hashes_match": all(s["accepted_hashes_match"] for s in ok),
        "all_no_errors": all(s["outputs"]["full"]["error_lines"] == 0 and
                             s["outputs"]["resume"]["error_lines"] == 0
                             for s in ok),
        "all_pages_1": all(s["outputs"]["full"]["pages"] == PAGES and
                           s["outputs"]["resume"]["pages"] == PAGES
                           for s in ok),
        "raw_pair_ratio_list": pair_ratio,
        "raw_resume_ratio_list": resume_ratio,
        "raw_capture_ratio_list": capture_ratio,
    }


def main() -> int:
    if not TEST_BIN.is_file():
        print(f"missing test binary: {TEST_BIN}", file=sys.stderr)
        return 2
    if not os.sched_getaffinity(0) & {CPU}:
        print(f"CPU {CPU} not in affinity", file=sys.stderr)
        return 2
    listing = subprocess.run([str(TEST_BIN), "--list"], text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if TEST_NAME not in listing.stdout:
        print(f"missing test {TEST_NAME}", file=sys.stderr)
        return 2
    for d in (RAW, ACCEPT, RUNS, HERE / "accept"):
        d.mkdir(parents=True, exist_ok=True)

    meta = {
        "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source_sha": subprocess.check_output(
            ["git", "-C", str(HERE.parents[2]), "rev-parse", "HEAD"],
            text=True).strip(),
        "test_binary": str(TEST_BIN),
        "test_binary_sha256": sha256(TEST_BIN),
        "test_binary_bytes": TEST_BIN.stat().st_size,
        "test_name": TEST_NAME,
        "format": str(LRS_FMT), "format_sha256": sha256(LRS_FMT),
        "format_bytes": LRS_FMT.stat().st_size,
        "fixtures": [{"name": n, "count": c,
                      "original_sha256": sha256(fixture_path(n, "original")),
                      "edited_sha256": sha256(fixture_path(n, "edited"))}
                     for n, c in FIXTURES],
        "source_date_epoch": SOURCE_DATE_EPOCH, "cpu_affinity": CPU,
        "reps": REPS, "warmups": WARMUPS,
        "environment": {"SOURCE_DATE_EPOCH": SOURCE_DATE_EPOCH,
                        "FORCE_SOURCE_DATE": "1", "TZ": "UTC",
                        "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp"},
        "cpu_model": "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
        "kernel": os.uname().release,
        "disk_free_bytes": shutil.disk_usage(CACHE).free,
        "note": "caption+resume includes fresh OS process, format load, "
                "capsule decode/validate/restore and output; full is ordinary "
                "untracked native.  Synthetic prefix loops are not general "
                "package/editor performance evidence.",
    }

    acceptance = {"meta": meta, "fixtures": {}, "started_utc":
                  meta["started_utc"]}
    for name, count in FIXTURES:
        print(f"acceptance: {name} ...", flush=True)
        acceptance["fixtures"][name] = run_acceptance(name, count)
        write_json(HERE / "raw-acceptance.json", acceptance)
        a = acceptance["fixtures"][name]
        print(f"  accepted: capsule {a['capsule_bytes']} B, prefix "
              f"{a['prefix_bytes']} B, log prefix "
              f"{a['captured_log_prefix_bytes']} B", flush=True)

    timed = {"meta": meta, "warmups": [], "samples": {},
             "summary": {}, "started_utc": meta["started_utc"]}
    for name, count in FIXTURES:
        timed["samples"][name] = []
        accepted = acceptance["fixtures"][name]
        for w in range(WARMUPS):
            print(f"warmup {w}: {name} ...", flush=True)
            r = run_sample(name, count, 1000 + w, accepted, "warmup")
            timed["warmups"].append(r)
            write_json(HERE / "raw-timed.json", timed)
        for rep in range(REPS):
            r = run_sample(name, count, rep, accepted, "timed")
            timed["samples"][name].append(r)
            timed["summary"][name] = summarize(timed["samples"][name])
            write_json(HERE / "raw-timed.json", timed)
            s = timed["summary"][name]
            print(f"{name} rep {rep + 1}/{REPS}: full "
                  f"{r['full']['wall_ns']/1e6:.3f} ms, capture "
                  f"{r['capture']['wall_ns']/1e6:.3f}, resume "
                  f"{r['resume']['wall_ns']/1e6:.3f}, pair/full "
                  f"{(r['capture']['wall_ns']+r['resume']['wall_ns'])/r['full']['wall_ns']:.3f}, "
                  f"resume/full {r['resume']['wall_ns']/r['full']['wall_ns']:.3f}",
                  flush=True)

    timed["meta"]["finished_utc"] = time.strftime(
        "%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    write_json(HERE / "raw-timed.json", timed)
    summary = {name: timed["summary"][name] for name, _ in FIXTURES}
    keep = {name: {k: v for k, v in summary[name].items()
                   if k not in ("raw_pair_ratio_list", "raw_resume_ratio_list",
                                "raw_capture_ratio_list")}
            for name in summary}
    print(json.dumps(keep, indent=2))
    ok = all(s["all_prefixes_preserved"] and s["all_resume_matches_full"] and
             s["all_accepted_hashes_match"] and s["all_no_errors"] and
             s["all_pages_1"] for s in summary.values())
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
