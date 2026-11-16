#!/usr/bin/env python3
"""Analyse the predeclared line-digest keep gates from raw sample TSVs.

Input columns:
variant row sample admit_ns instantiate_ns continue_ns commit_ns e2e_ns
artifacts_equal terminal_equal durable_match uncommitted_unchanged
artifact_digest terminal_digest oracle_artifact_digest oracle_terminal_digest
rss_kb pages

Warmups are samples 0 and 1; the primary/replica decision uses samples 2..8.
"""

import statistics
import sys
from collections import defaultdict

MEASURED = set(range(2, 9))
ROWS = ["hyperref", "page25", "plain"]
ALIASES = {
    "hyperref-pass2": "hyperref",
    "02010-warmaux": "page25",
}
PHASES = ["admit_ns", "instantiate_ns", "continue_ns", "commit_ns", "e2e_ns"]


def read(path):
    rows = defaultdict(dict)
    with open(path) as handle:
        for line in handle:
            parts = line.rstrip("\n").split("\t")
            if len(parts) < 18:
                continue
            variant, row, sample = parts[0], ALIASES.get(parts[1], parts[1]), int(parts[2])
            values = {
                "admit_ns": int(parts[3]),
                "instantiate_ns": int(parts[4]),
                "continue_ns": int(parts[5]),
                "commit_ns": int(parts[6]),
                "e2e_ns": int(parts[7]),
                "artifacts_equal": parts[8],
                "terminal_equal": parts[9],
                "durable_match": parts[10],
                "uncommitted_unchanged": parts[11],
                "artifact_digest": parts[12],
                "terminal_digest": parts[13],
                "oracle_artifact_digest": parts[14],
                "oracle_terminal_digest": parts[15],
                "rss_kb": int(parts[16]),
                "pages": int(parts[17]),
            }
            rows[(row, sample)][variant] = values
    duplicate = None
    for (row, sample), pair in rows.items():
        seen = set()
        for variant in pair:
            if variant in seen:
                duplicate = f"{row}/{sample}/{variant}"
            seen.add(variant)
    if duplicate:
        raise SystemExit(f"duplicate sample key: {duplicate}")
    return rows


def med(values):
    return statistics.median(values)


def fmt_ms(ns):
    return f"{ns / 1e6:.3f}"


def main():
    path = sys.argv[1]
    tag = sys.argv[2] if len(sys.argv) > 2 else "primary"
    rows = read(path)
    out = []
    decisions = []
    out.append(f"tag\t{tag}\tsamples\t{path}")
    exact_fail = []
    for row in ROWS:
        base = []
        cand = []
        for sample in sorted(MEASURED):
            pair = rows.get((row, sample), {})
            if "baseline" not in pair or "candidate" not in pair:
                exact_fail.append(f"{row}/{sample}: missing pair")
                continue
            b = pair["baseline"]
            c = pair["candidate"]
            for variant, value in [("baseline", b), ("candidate", c)]:
                for field in [
                    "artifacts_equal",
                    "terminal_equal",
                    "durable_match",
                    "uncommitted_unchanged",
                ]:
                    if value[field] != "true":
                        exact_fail.append(f"{row}/{sample}/{variant}: {field}")
                if value["artifact_digest"] != value["oracle_artifact_digest"]:
                    exact_fail.append(f"{row}/{sample}/{variant}: artifact digest")
                if value["terminal_digest"] != value["oracle_terminal_digest"]:
                    exact_fail.append(f"{row}/{sample}/{variant}: terminal digest")
            base.append(b)
            cand.append(c)
        if not base:
            decisions.append(f"{row}\tmissing")
            continue
        out.append(f"{row}\tn_pairs\t{len(base)}")
        for phase in PHASES:
            bmed = med([value[phase] for value in base])
            cmed = med([value[phase] for value in cand])
            gain = (bmed - cmed) / bmed * 100.0
            out.append(
                f"{row}\t{phase}\tbaseline_median_ms\t{fmt_ms(bmed)}\t"
                f"candidate_median_ms\t{fmt_ms(cmed)}\tchange_pct\t{gain:.3f}"
            )
        pair_ratios = [
            c["e2e_ns"] / b["e2e_ns"] for b, c in zip(base, cand)
        ]
        pair_deltas = [
            (b["e2e_ns"] - c["e2e_ns"]) / 1e6 for b, c in zip(base, cand)
        ]
        out.append(
            f"{row}\tpaired_e2e_ratio_median\t{med(pair_ratios):.4f}\t"
            f"paired_abs_delta_ms_median\t{med(pair_deltas):.3f}\t"
            f"pair_wins\t{sum(1 for r in pair_ratios if r < 1.0)}/{len(pair_ratios)}"
        )
        bmed = med([value["e2e_ns"] for value in base])
        cmed = med([value["e2e_ns"] for value in cand])
        gain = (bmed - cmed) / bmed * 100.0
        abs_delta = (bmed - cmed) / 1e6
        if row == "hyperref":
            ok = gain >= 5.0
            decisions.append(f"{row}\tgain_pct\t{gain:.3f}\tthreshold\t>=5.000\t{'PASS' if ok else 'FAIL'}")
        elif row == "page25":
            ok = abs_delta >= 2.0
            decisions.append(f"{row}\tabs_delta_ms\t{abs_delta:.3f}\tthreshold\t>=2.000\t{'PASS' if ok else 'FAIL'}")
        else:
            ok = -gain <= 1.5
            decisions.append(f"{row}\tregression_pct\t{-gain:.3f}\tthreshold\t<=1.500\t{'PASS' if ok else 'FAIL'}")
        out.append(
            f"{row}\toutliers_ms\tbaseline\t{','.join(fmt_ms(v['e2e_ns']) for v in base)}\t"
            f"candidate\t{','.join(fmt_ms(v['e2e_ns']) for v in cand)}"
        )
    out.extend(decisions)
    if exact_fail:
        out.append("exactness\tFAIL\t" + "; ".join(exact_fail))
    else:
        out.append("exactness\tPASS\tall artifacts/terminal/durable/uncommitted pairs")
    all_pass = not exact_fail and all("PASS" in line for line in decisions)
    out.append(f"decision\t{tag}\t{'PASS' if all_pass else 'STOP'}")
    print("\n".join(out))


if __name__ == "__main__":
    main()
