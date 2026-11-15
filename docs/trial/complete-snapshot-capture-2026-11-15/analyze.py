#!/usr/bin/env python3
"""Reproduce the summary tables from the retained raw TSVs."""
import csv
import collections
import statistics
import sys


def rows(path):
    with open(path, newline="") as f:
        return [
            r
            for r in csv.DictReader(f, delimiter="\t")
            if r.get("case") and r.get("boundary")
        ]


def timing(evidence):
    groups = collections.defaultdict(list)
    for r in rows(f"{evidence}/timing.tsv"):
        groups[(r["case"], r["boundary"])].append(r)
    print("case\tboundary\tcapture_ms\tinstantiate_ms\tcapture+instantiate_ms\tmin_c+i\tmax_c+i\tcontinuation_ms")
    for (case, boundary), group in groups.items():
        cap = statistics.median(float(r["capture_ms"]) for r in group)
        ins = statistics.median(float(r["instantiate_ms"]) for r in group)
        ci = [float(r["capture_ms"]) + float(r["instantiate_ms"]) for r in group]
        cont = statistics.median(float(r["continuation_ms"]) for r in group)
        print(
            f"{case}\t{boundary}\t{cap:.3f}\t{ins:.3f}\t{statistics.median(ci):.3f}"
            f"\t{min(ci):.3f}\t{max(ci):.3f}\t{cont:.3f}"
        )


def memory(evidence):
    data = [
        r
        for r in rows(f"{evidence}/memory.tsv")
        if r.get("run", "").isdigit() and r.get("snapshots", "").isdigit()
    ]
    print()
    print("case\tboundary\trss_1_kb\trss_8_kb\tmarginal_kb_per_extra\tfirst_clone_ms\tsustained_clone_ms")
    for case in sorted({r["case"] for r in data}):
        for boundary in sorted({r["boundary"] for r in data if r["case"] == case}):
            rss1, rss8, first, sustained = [], [], [], []
            for run in sorted({r["run"] for r in data if r["case"] == case and r["boundary"] == boundary}):
                sub = [
                    r
                    for r in data
                    if r["case"] == case and r["boundary"] == boundary and r["run"] == run
                ]
                rss1.append(int(next(r["rss_kb"] for r in sub if r["phase"] == "retained-total" and r["snapshots"] == "1")))
                rss8.append(int(next(r["rss_kb"] for r in sub if r["phase"] == "retained-total" and r["snapshots"] == "8")))
                first.append(float(next(r["ms"] for r in sub if r["phase"] == "extra-snapshot" and r["snapshots"] == "1")))
                sustained.extend(float(r["ms"]) for r in sub if r["phase"] == "extra-snapshot" and int(r["snapshots"]) >= 2)
            m1, m8 = statistics.median(rss1), statistics.median(rss8)
            print(
                f"{case}\t{boundary}\t{m1}\t{m8}\t{(m8 - m1) / 7:.0f}"
                f"\t{statistics.median(first):.3f}\t{statistics.median(sustained):.3f}"
            )


def owners(evidence):
    data = [
        r
        for r in rows(f"{evidence}/owner-costs.tsv")
        if r.get("group") and r.get("phase") == "measured"
    ]
    print()
    print("case\towner\tmedian_ms\tmin_ms\tmax_ms")
    for case in sorted({r["case"] for r in data}):
        groups = collections.defaultdict(list)
        for r in data:
            if r["case"] == case:
                groups[r["group"]].append(float(r["ms"]))
        for group, values in sorted(groups.items(), key=lambda kv: -statistics.median(kv[1])):
            print(
                f"{case}\t{group}\t{statistics.median(values):.3f}"
                f"\t{min(values):.3f}\t{max(values):.3f}"
            )


if __name__ == "__main__":
    evidence = sys.argv[1] if len(sys.argv) > 1 else "evidence"
    timing(evidence)

    memory(evidence)
    owners(evidence)
