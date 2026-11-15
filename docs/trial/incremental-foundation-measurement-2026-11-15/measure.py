#!/usr/bin/env python3
"""Fixed-sample E1/E2 measurement for the incremental-foundation slice.

E1: frozen ordinary vs temporary diagnostic build on six fixed cases, three
measured fresh-process runs each, phase records out of band.
E2: destructive State/FormatState capture probe at two boundaries on four
cases; exits before PDF/aux commit.

No network, no external TeX tools, no corpus/reference mutation.  This script
is retained in the evidence bundle; run from any directory with the paths
below present.  See PREDECLARATION.md.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CORPUS = Path.home() / ".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13"
CACHE = Path.home() / ".cache/latex-rs-incremental-foundation-2026-11-15"
FROZEN = Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate"
DIAG = CACHE / "bin/lrs-vm-diag-3d658f8f"
FMT = Path.home() / ".cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
CPU = 3
REPS = 3
TIMEOUT = 300
AUX_SUFFIXES = (".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot",
                ".nav", ".out", ".snm", ".toc")

CASES = [
    {
        "id": "hello", "kind": "fixture", "source": "hello.tex",
        "job": "hello", "pages": 1, "assets": [],
        "note": "one-page article; fixed aux seed",
    },
    {
        "id": "gx", "kind": "fixture", "source": "gx-article.tex",
        "job": "gx-article", "pages": 1, "assets": ["gx-assets"],
        "note": "xcolor+graphicx+hyperref PNG/JPEG one page; fixed aux seed",
    },
    {
        "id": "arxiv-2611.14493", "kind": "corpus", "source": "main.tex",
        "job": "main", "pages": 10, "pass": "pass-3",
        "note": "acmart, custom font/CMap, retained pass-3 aux",
    },
    {
        "id": "arxiv-2401.02010", "kind": "corpus", "source": "main.tex",
        "job": "main", "pages": 27, "pass": "pass-3",
        "note": "math, retained pass-3 aux",
    },
    {
        "id": "arxiv-2611.14140", "kind": "corpus", "source": "Main.tex",
        "job": "Main", "pages": 52, "pass": "pass-4",
        "note": "microtype/math.CO, retained pass-4 aux",
    },
    {
        "id": "arxiv-2611.14514", "kind": "corpus", "source": "main.tex",
        "job": "main", "pages": 55, "pass": "pass-3",
        "warm": ["main.listing", "main.ptc"],
        "note": ("long NeurIPS paper; retained pass-3 aux plus retained "
                 "candidate-generated main.listing/main.ptc warm inputs"),
    },
]
BY_ID = {case["id"]: case for case in CASES}
E1_CONTROLS = {"hello", "arxiv-2401.02010"}
E2_CASES = ["hello", "gx", "arxiv-2611.14493", "arxiv-2611.14140"]
E2_BOUNDARIES = ["endpreamble", "first_shipout"]


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def digest(files: dict[str, Path]) -> str:
    h = hashlib.sha256()
    for rel, path in sorted(files.items()):
        h.update(os.fsencode(rel))
        h.update(b"\0")
        h.update(sha256(path).encode())
        h.update(b"\n")
    return h.hexdigest()


def child_env(extra: dict[str, str] | None = None) -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800",
        "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC",
        "LC_ALL": "C",
        "LANG": "C",
        "TMPDIR": "/var/tmp",
    })
    if extra:
        env.update(extra)
    return env


def prepare_dir(path: Path) -> None:
    if path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True)


def copy_tree(src: Path, dest: Path) -> dict[str, Path]:
    files: dict[str, Path] = {}
    for path in sorted(src.rglob("*")):
        if path.is_file():
            rel = path.relative_to(src)
            target = dest / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
            files[str(rel)] = target
    return files


def copy_fixture(case: dict, dest: Path) -> dict[str, Path]:
    files = {}
    src = FIX / case["source"]
    shutil.copy2(src, dest / case["source"])
    files[case["source"]] = dest / case["source"]
    for asset in case["assets"]:
        src_asset = FIX / asset
        if src_asset.is_dir():
            for path in sorted(src_asset.rglob("*")):
                if path.is_file():
                    target = dest / path.name
                    shutil.copy2(path, target)
                    files[path.name] = target
        else:
            target = dest / src_asset.name
            shutil.copy2(src_asset, target)
            files[src_asset.name] = target
    return files


def aux_files(directory: Path) -> dict[str, Path]:
    return {
        path.name: path
        for path in sorted(directory.iterdir())
        if path.is_file() and path.suffix in AUX_SUFFIXES
    }


def seed_files(case: dict) -> dict[str, Path]:
    seed = CACHE / "seed" / case["id"]
    files = aux_files(seed)
    for name in case.get("warm", []):
        path = seed / name
        if not path.exists():
            raise RuntimeError(f"missing warm seed {case['id']}/{name}")
        files[name] = path
    return files


def run_engine(engine: str, case: dict, dest: Path, tag: str,
               diag: bool = False, snapshot: str | None = None) -> dict:
    prepare_dir(dest)
    if case["kind"] == "fixture":
        inputs = copy_fixture(case, dest)
    else:
        inputs = copy_tree(CORPUS / "cases" / case["id"] / "prepared", dest)
    for name, path in seed_files(case).items():
        shutil.copy2(path, dest / name)
        inputs[name] = dest / name
    input_hashes = {
        rel: {"bytes": path.stat().st_size, "sha256": sha256(path)}
        for rel, path in inputs.items()
    }
    binary = FROZEN if engine == "frozen" else DIAG
    cmd = [str(binary), "-interaction=batchmode", "-no-shell-escape",
           f"-fmt={FMT}", f"-jobname={case['job']}", "-progname=pdflatex",
           case["source"]]
    extra = {}
    if diag:
        extra["LRS_DIAG_FILE"] = str(dest / "diag.tsv")
        if snapshot:
            extra["LRS_DIAG_SNAPSHOT"] = snapshot
    stdout = (dest / "stdout.txt").open("wb")
    stderr = (dest / "stderr.txt").open("wb")
    devnull = open(os.devnull, "rb")

    class Timeout(Exception):
        pass

    def alarm(_sig, _frame):
        raise Timeout()

    old = signal.signal(signal.SIGALRM, alarm)
    signal.alarm(TIMEOUT)
    start = time.perf_counter_ns()
    proc = subprocess.Popen(
        cmd, cwd=dest, env=child_env(extra), stdin=devnull,
        stdout=stdout, stderr=stderr,
        preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    timed_out = False
    try:
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
    except Timeout:
        timed_out = True
        proc.kill()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, old)
        stdout.close()
        stderr.close()
        devnull.close()
    wall_ns = time.perf_counter_ns() - start

    log_path = dest / f"{case['job']}.log"
    log_text = log_path.read_text(errors="replace") if log_path.exists() else ""
    log_errors = [line for line in log_text.splitlines()
                  if line.startswith("!")]
    output_match = re.search(r"Output written on .*?\((\d+) page", log_text)
    pages = int(output_match.group(1)) if output_match else None
    pdf = dest / f"{case['job']}.pdf"
    outs = aux_files(dest)
    after = {name: {"bytes": path.stat().st_size, "sha256": sha256(path)}
             for name, path in outs.items()}
    extra_after = {
        name: {"bytes": (dest / name).stat().st_size,
               "sha256": sha256(dest / name)}
        for name in case.get("warm", []) if (dest / name).exists()
    }
    result = {
        "case": case["id"], "engine": engine, "tag": tag,
        "snapshot": snapshot, "cmd": cmd, "cwd": str(dest),
        "exit": proc.returncode, "timed_out": timed_out,
        "wall_ns": wall_ns, "cpu_s": usage.ru_utime + usage.ru_stime,
        "user_s": usage.ru_utime, "sys_s": usage.ru_stime,
        "maxrss_kb": usage.ru_maxrss,
        "pdf": ({"bytes": pdf.stat().st_size, "sha256": sha256(pdf)}
                if pdf.exists() else None),
        "pages": pages, "aux_after": after, "extra_after": extra_after,
        "log_bytes": log_path.stat().st_size if log_path.exists() else None,
        "log_sha256": sha256(log_path) if log_path.exists() else None,
        "log_errors": log_errors,
        "input_sha256": digest(inputs), "inputs": input_hashes,
        "diag": str(dest / "diag.tsv") if (diag and (dest / "diag.tsv").exists()) else None,
    }
    if result["timed_out"] or result["exit"] != 0 or log_errors:
        result["fatal"] = True
    if not snapshot and pages != case["pages"]:
        result["fatal"] = True
    if snapshot and pdf.exists():
        result["fatal"] = True
    return result


def build_seed(case: dict) -> dict:
    seed = CACHE / "seed" / case["id"]
    prepare_dir(seed)
    first = CACHE / "seed-first" / case["id"]
    prepare_dir(first)
    # first pass with no aux, then a fixed-point pass with the resulting aux.
    first_result = run_seed(case, first)
    if first_result["exit"] != 0:
        raise RuntimeError(f"seed first pass failed for {case['id']}")
    for name, path in aux_files(first).items():
        shutil.copy2(path, seed / name)
    second = CACHE / "seed-second" / case["id"]
    prepare_dir(second)
    if case["kind"] == "fixture":
        copy_fixture(case, second)
    else:
        copy_tree(CORPUS / "cases" / case["id"] / "prepared", second)
    for name, path in aux_files(seed).items():
        shutil.copy2(path, second / name)
    second_result = run_seed(case, second)
    a = {k: sha256(v) for k, v in aux_files(seed).items()}
    b = {k: sha256(v) for k, v in aux_files(second).items()}
    if second_result["exit"] != 0 or a != b:
        raise RuntimeError(
            f"seed not a fixed point for {case['id']}: {a} != {b}")
    return {
        "case": case["id"], "accepted_aux": {
            name: {"bytes": (seed / name).stat().st_size,
                   "sha256": sha256(seed / name)}
            for name in sorted(a)},
        "first_exit": first_result["exit"],
        "second_exit": second_result["exit"],
    }


def run_seed(case: dict, dest: Path) -> dict:
    if case["kind"] == "fixture":
        copy_fixture(case, dest)
    else:
        copy_tree(CORPUS / "cases" / case["id"] / "prepared", dest)
    cmd = [str(FROZEN), "-interaction=batchmode", "-no-shell-escape",
           f"-fmt={FMT}", f"-jobname={case['job']}", "-progname=pdflatex",
           case["source"]]
    proc = subprocess.run(cmd, cwd=dest, env=child_env(),
                          stdin=subprocess.DEVNULL,
                          stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL,
                          preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    return {"exit": proc.returncode}


def seed_corpus(case: dict) -> dict:
    base = CORPUS / "cases" / case["id"]
    src = base / "aux" / "candidate" / case["pass"]
    seed = CACHE / "seed" / case["id"]
    prepare_dir(seed)
    for path in sorted(src.iterdir()):
        if path.is_file() and path.suffix in AUX_SUFFIXES:
            shutil.copy2(path, seed / path.name)
    for name in case.get("warm", []):
        path = base / "candidate" / name
        if not path.exists():
            raise RuntimeError(f"missing retained warm input {case['id']}/{name}")
        shutil.copy2(path, seed / name)
    return {
        "case": case["id"],
        "source": "retained candidate " + case["pass"],
        "accepted_aux": {
            path.name: {"bytes": path.stat().st_size, "sha256": sha256(path)}
            for path in sorted(seed.iterdir()) if path.is_file()},
    }


def ensure_seeds() -> dict:
    out = {}
    for case in CASES:
        if case["kind"] == "fixture":
            out[case["id"]] = build_seed(case)
        else:
            out[case["id"]] = seed_corpus(case)
    (CACHE / "raw").mkdir(parents=True, exist_ok=True)
    (CACHE / "raw" / "seeds.json").write_text(json.dumps(out, indent=1) + "\n")
    return out


def campaign(only: set[str]) -> None:
    (CACHE / "runs").mkdir(parents=True, exist_ok=True)
    samples = []
    for case in CASES:
        if only and case["id"] not in only:
            continue
        print(f"case {case['id']}: warmups", flush=True)
        run_engine("frozen", case, CACHE / "runs" / case["id"] / "frozen" / "warmup",
                   "warmup")
        run_engine("diag", case, CACHE / "runs" / case["id"] / "diag" / "warmup",
                   "warmup", diag=True)
        if case["id"] in E1_CONTROLS:
            run_engine("diag-off", case,
                       CACHE / "runs" / case["id"] / "diag-off" / "warmup",
                       "warmup")
        for rep in range(REPS):
            print(f"case {case['id']}: rep {rep}", flush=True)
            for engine, diag in (("frozen", False), ("diag", True),
                                 ("diag-off", False)):
                if engine == "diag-off" and case["id"] not in E1_CONTROLS:
                    continue
                result = run_engine(
                    engine, case,
                    CACHE / "runs" / case["id"] / engine / f"r{rep:02d}",
                    f"r{rep:02d}", diag=diag)
                result["rep"] = rep
                samples.append(result)
    out = CACHE / "raw" / "e1-samples.json"
    out.write_text(json.dumps(samples, indent=1) + "\n")
    print(f"wrote {out} ({len(samples)} samples)")


def e2(only_cases: set[str]) -> None:
    (CACHE / "runs-e2").mkdir(parents=True, exist_ok=True)
    samples = []
    for case_id in E2_CASES:
        if only_cases and case_id not in only_cases:
            continue
        case = BY_ID[case_id]
        for boundary in E2_BOUNDARIES:
            print(f"e2 {case_id} {boundary}", flush=True)
            # Warm the exact path once, not counted.
            run_engine("diag", case,
                       CACHE / "runs-e2" / case_id / boundary / "warmup",
                       "warmup", diag=True,
                       snapshot=("shipout" if boundary == "first_shipout"
                                 else boundary))
            for rep in range(REPS):
                result = run_engine(
                    "diag", case,
                    CACHE / "runs-e2" / case_id / boundary / f"r{rep:02d}",
                    f"r{rep:02d}", diag=True,
                    snapshot=("shipout" if boundary == "first_shipout"
                              else boundary))
                result["rep"] = rep
                result["boundary"] = boundary
                samples.append(result)
    out = CACHE / "raw" / "e2-samples.json"
    out.write_text(json.dumps(samples, indent=1) + "\n")
    print(f"wrote {out} ({len(samples)} samples)")


def main() -> int:
    CACHE.mkdir(parents=True, exist_ok=True)
    if not shutil.which("cargo"):
        pass
    seeds = ensure_seeds() if "--no-seed" not in sys.argv else {}
    print(json.dumps(seeds, indent=1))
    if "--no-seed" not in sys.argv:
        meta = {
            "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "frozen": {"path": str(FROZEN), "sha256": sha256(FROZEN)},
            "diag": {"path": str(DIAG), "sha256": sha256(DIAG)},
            "format": {"path": str(FMT), "bytes": FMT.stat().st_size,
                       "sha256": sha256(FMT)},
            "source_head": subprocess.check_output(
                ["git", "-C", str(ROOT), "rev-parse", "HEAD"],
                text=True).strip(),
            "status": subprocess.check_output(
                ["git", "-C", str(ROOT), "status", "--porcelain"],
                text=True),
            "cpu": CPU, "reps": REPS, "timeout_s": TIMEOUT,
            "environment": child_env(),
            "cases": CASES,
        }
        (CACHE / "raw" / "campaign-meta.json").write_text(
            json.dumps(meta, indent=1) + "\n")
    campaign({a for a in sys.argv[1:] if not a.startswith("--")})
    e2({a for a in sys.argv[1:] if not a.startswith("--")})
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
