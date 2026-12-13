#!/usr/bin/env python3
"""Compare the native release, dist, and PGO builds on two held-out documents."""

import argparse
import csv
from itertools import combinations
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns


def run(binary, fmt, source, work, env):
    # Recreate the same job directory outside the timed region for every process.
    work.mkdir()
    try:
        shutil.copyfile(source, work / source.name)
        argv = [str(binary), f"-fmt={fmt}", "-progname=pdflatex", "-no-shell-escape",
                "-interaction=nonstopmode", source.name]
        start = perf_counter_ns()
        result = subprocess.run(argv, cwd=work, env=env, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
        elapsed = perf_counter_ns() - start
        if result.returncode or not (work / source.with_suffix(".pdf").name).is_file():
            sys.stderr.buffer.write(result.stdout)
            raise SystemExit(f"{binary} failed to compile {source}")
        return elapsed / 1_000_000
    finally:
        shutil.rmtree(work)


def main():
    root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--format", required=True, type=Path)
    parser.add_argument("--paper", required=True, type=Path, help="Standalone arXiv 2401.02010 TeX source")
    parser.add_argument("--article", required=True, type=Path, help="Standalone one-page article source")
    parser.add_argument("--pairs", type=int, default=30, help="Measured pairs per comparison (default: 30)")
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("the number of measured pairs must be positive")

    target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
    binaries = {build: target / build / "pdflatex-rs" for build in ("release", "dist", "pgo")}
    fmt = args.format.resolve()
    sources = {"paper": args.paper.resolve(), "article": args.article.resolve()}
    for path in (*binaries.values(), fmt, *sources.values()):
        if not path.is_file():
            parser.error(f"file missing: {path}")

    env = dict(os.environ, SOURCE_DATE_EPOCH="1794748800", FORCE_SOURCE_DATE="1", TZ="UTC", LC_ALL="C")
    writer = csv.writer(sys.stdout)
    writer.writerow(["case", "baseline", "candidate", "pair", "order", "baseline_ms", "candidate_ms"])
    with TemporaryDirectory(prefix="pdflatex-rs-benchmark-") as scratch:
        work = Path(scratch) / "job"
        comparisons = list(combinations(binaries, 2))
        for case, source in sources.items():
            samples = {comparison: [] for comparison in comparisons}
            for pair in range(-4, args.pairs):
                # Rotate comparisons across rounds to spread changes in machine load.
                offset = pair % len(comparisons)
                for baseline, candidate in comparisons[offset:] + comparisons[:offset]:
                    order = (candidate, baseline) if pair % 2 else (baseline, candidate)
                    times = {label: run(binaries[label], fmt, source, work, env) for label in order}
                    if pair < 0:
                        continue
                    a, b = times[baseline], times[candidate]
                    samples[baseline, candidate].append((a, b))
                    writer.writerow([case, baseline, candidate, pair + 1, "/".join(order), a, b])
            for (baseline, candidate), measured in samples.items():
                a, b = [median(column) for column in zip(*measured)]
                paired_change = 100 * (median(b / a for a, b in measured) - 1)
                print(f"{case} {candidate} vs {baseline}, n={args.pairs}: "
                      f"{b:.3f} vs {a:.3f} ms, {paired_change:+.2f}% paired",
                      file=sys.stderr)


if __name__ == "__main__":
    main()
