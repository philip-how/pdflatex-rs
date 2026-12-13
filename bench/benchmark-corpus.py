#!/usr/bin/env python3
"""Time alternating native PGO/pdfTeX jobs with identical reference auxiliary inputs."""

import argparse
import csv
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

import fitz

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "bench/texbench"))

from texbench.build import AUX_SUFFIXES, REFERENCE, BuildError, build, command, environment
from texbench.corpus import digest, extract_source
from texbench.runner import load_cases, run

ENGINES = ("native", "pdftex")
OPTIONS = ["-no-shell-escape", "-interaction=nonstopmode"]


def compatibility_cases(cache):
    report = (ROOT / "docs/ARXIV-COMPATIBILITY.md").read_text()
    inputs = re.findall(r'https://arxiv.org/abs/(\S+?)\) \| [^|]+ \| `([^`]+)`', report)
    pins = dict(re.findall(r'https://arxiv.org/src/(\S+?)\) \| `([0-9a-f]{64})`', report))
    if not inputs or {paper for paper, _ in inputs} != set(pins):
        raise ValueError("Compatibility inputs and source pins differ")
    return [
        {"id": paper, "main": main, "suite": "compatibility",
         "archive": cache / "downloads" / f"{paper}.source", "sha256": pins[paper]}
        for paper, main in inputs
    ]


def compatibility_gate(case, cache, base, templates, timeout):
    source = base / "prepared"
    archive = case["archive"].read_bytes()
    if digest(archive) != case["sha256"]:
        raise ValueError(f"Source archive differs from pin: {case['archive']}")
    extract_source(archive, source)
    if case["id"] == "2502.00534v1":
        font = cache / "runs/2502.00534v1/reference/dsrom12.600pk"
        font_bytes = font.read_bytes()
        if digest(font_bytes) != "ecb7cf68292b59eee29122fcbbc71261fa65ca158a101705d1b967acb6caa5fc":
            raise ValueError(f"Bitmap font differs from pin: {font}")
        (source / font.name).write_bytes(font_bytes)
    pdf = Path(case["main"]).with_suffix(".pdf").name
    gate = {}
    job = base / "work"
    for label in ("pdftex", "native"):
        shutil.copytree(source, job)
        try:
            build(templates[label], case["main"], job, passes=2, run_tools=False, timeout=timeout)
            gate[label] = "compiled"
        except BuildError as exc:
            gate[label] = str(exc)
        finally:
            job.rename(base / label)
    if any(gate[label] != "compiled" for label in ENGINES):
        gate["status"] = "compile error"
        return gate
    with (base / "pdf-verify.log").open("wb") as log:
        result = subprocess.run(
            [sys.executable, ROOT / "scripts/pdf-verify.py", base / "native" / pdf,
             base / "pdftex" / pdf], stdout=log, stderr=subprocess.STDOUT, timeout=timeout,
        )
    gate["status"] = {0: "pass", 1: "fail"}.get(result.returncode, "gate error")
    return gate


def seed_job(prepared, reference, seed, pdf):
    shutil.copytree(prepared, seed)
    (seed / pdf).unlink(missing_ok=True)
    for file in reference.rglob("*"):
        if file.is_file() and file.suffix in AUX_SUFFIXES:
            target = seed / file.relative_to(reference)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(file, target)


def time_job(template, main, seed, job, log, env, timeout):
    shutil.copytree(seed, job)
    argv = command(template, main, job)
    try:
        # A pipe wakes on EOF. With a file descriptor, Python's timeout wait
        # can poll for process exit in steps of up to 50 ms.
        start = perf_counter_ns()
        result = subprocess.run(
            argv, cwd=job, env=env, stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout,
        )
        elapsed = (perf_counter_ns() - start) / 1_000_000
        log.write_bytes(result.stdout)
        pdf = job / Path(main).with_suffix(".pdf").name
        if result.returncode or not pdf.is_file() or not pdf.stat().st_size:
            raise BuildError(f"{argv[0]} exited {result.returncode} or yielded no PDF; see {log}")
        with fitz.open(pdf) as document:
            pages = document.page_count
        if not pages:
            raise BuildError(f"{argv[0]} yielded an empty PDF; see {log}")
        return elapsed, pages
    finally:
        shutil.rmtree(job)


def sweep_case(case, base, reference, templates, samples, args):
    pdf = Path(case["main"]).with_suffix(".pdf").name
    seed = base / "seed"
    seed_job(base / "prepared", reference, seed, pdf)
    env = environment()
    job = base / "work"
    measured = {label: [] for label in ENGINES}
    page_counts = {label: set() for label in ENGINES}
    for pair in range(-args.warmups, args.pairs):
        order = ENGINES if pair % 2 == 0 else ENGINES[::-1]
        times = {}
        for label in order:
            times[label], pages = time_job(
                templates[label], case["main"], seed, job, base / f"timing-{label}.log",
                env, args.timeout,
            )
            page_counts[label].add(pages)
        if pair >= 0:
            for label in ENGINES:
                measured[label].append(times[label])
            samples.writerow([case["id"], pair + 1, "/".join(order), *[times[x] for x in ENGINES]])
    native, pdftex = [median(measured[label]) for label in ENGINES]
    return {
        "native_ms": native, "pdftex_ms": pdftex, "ratio": native / pdftex,
        "paired_median_ratio": median(a / b for a, b in zip(*measured.values())),
        "pages": {label: sorted(counts) for label, counts in page_counts.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, required=True, help="Native PGO executable")
    parser.add_argument("--format", type=Path, required=True, help="Matching native LaTeX format")
    parser.add_argument("--tex-bin", type=Path, required=True, help="TinyTeX bin directory")
    parser.add_argument("--compat-cache", type=Path, required=True,
                        help="Compatibility evidence root with downloads, texmf-overlay and bitmap font")
    parser.add_argument("--output", type=Path, required=True, help="New directory for sweep evidence")
    parser.add_argument("--case", action="append", help="Run only this case ID (repeatable)")
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--warmups", type=int, default=2)
    parser.add_argument("--timeout", type=float, default=120)
    args = parser.parse_args()
    if args.pairs < 1 or args.warmups < 0 or args.timeout <= 0:
        parser.error("Require positive pairs and timeout and nonnegative warmups")

    tex_bin = args.tex_bin.resolve()
    cache = args.compat_cache.resolve()
    reference = tex_bin / "pdflatex"  # Keep the symlink name to select the LaTeX format.
    candidate = args.candidate.resolve()
    fmt = args.format.resolve()
    for path in (candidate, reference, fmt):
        if not path.is_file():
            parser.error(f"Missing file: {path}")
    version = subprocess.check_output([reference, "--version"], text=True).splitlines()[0]
    if "-1.40.29 " not in version:
        parser.error(f"Expected pdfTeX 1.40.29, found {version}")
    os.environ.update(
        PATH=f"{tex_bin}{os.pathsep}{os.environ['PATH']}",
        PDFLATEX_RS_TINYTEX_BIN=str(tex_bin), TEXMFHOME=str(cache / "texmf-overlay"),
        PKFONTS=".:",
    )
    templates = {
        "native": [str(candidate), f"-fmt={fmt}", "-progname=pdflatex", *OPTIONS, "{main}"],
        "pdftex": [str(reference), *OPTIONS, "-halt-on-error", "{main}"],
    }
    texbench = load_cases("all", ROOT / "bench/texbench/.cache", None)
    compatibility = compatibility_cases(cache)
    if args.case:
        selected = set(args.case)
        unknown = selected - {case["id"] for case in (*texbench, *compatibility)}
        if unknown:
            parser.error(f"Unknown case IDs: {', '.join(sorted(unknown))}")
        texbench = [case for case in texbench if case["id"] in selected]
        compatibility = [case for case in compatibility if case["id"] in selected]

    output = args.output.resolve()
    output.mkdir(parents=True)
    report = {
        "reference": version, "candidate_sha256": digest(candidate.read_bytes()),
        "format_sha256": digest(fmt.read_bytes()), "commands": templates,
        "affinity": sorted(os.sched_getaffinity(0)), "pairs": args.pairs, "warmups": args.warmups,
        "complete": False, "cases": [],
    }
    report_file = output / "sweep.json"
    report_file.write_text(json.dumps(report, indent=2) + "\n")

    texbench_report = {}
    if texbench:
        results = run(
            texbench, templates["native"], output / "texbench", candidate="vm-pgo",
            reference=[str(reference), *REFERENCE[1:]], timeout=args.timeout,
        )
        texbench_report = {case["id"]: case for case in results["cases"]}

    with (output / "pairs.csv").open("w", newline="", buffering=1) as pair_file:
        samples = csv.writer(pair_file)
        samples.writerow(["case", "pair", "order", "native_ms", "pdftex_ms"])
        for case in (*texbench, *compatibility):
            label, suite = case["id"], case["suite"]
            row = {"id": label, "suite": suite, "main": case["main"]}
            try:
                if suite == "compatibility":
                    base = output / suite / label
                    row["gate_details"] = compatibility_gate(case, cache, base, templates, args.timeout)
                    row["gate"] = row["gate_details"]["status"]
                    aux = base / "pdftex"
                else:
                    base = output / "texbench" / label
                    result = texbench_report[label]
                    row["gate"] = {"passed": "pass", "different": "fail"}.get(
                        result["status"], result["status"],
                    )
                    row["variant"] = result["variant"]
                    aux = base / "reference"
                # An unresolved-reference or convergence error in the gate can
                # still leave a usable reference auxiliary state to benchmark.
                if not (base / "prepared" / case["main"]).is_file():
                    raise BuildError(f"No prepared input for {label}")
                row.update(sweep_case(case, base, aux, templates, samples, args))
            except (BuildError, OSError, ValueError, subprocess.TimeoutExpired) as exc:
                row["timing_error"] = str(exc)
            report["cases"].append(row)
            report_file.write_text(json.dumps(report, indent=2) + "\n")
            if "ratio" in row:
                print(f"{label}: {row['native_ms']:.3f} / {row['pdftex_ms']:.3f} ms; "
                      f"{row['ratio']:.3f}x; gate {row['gate']}", flush=True)
            else:
                print(f"{label}: {row['timing_error']}", flush=True)
    report["complete"] = True
    report_file.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
