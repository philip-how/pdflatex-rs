#!/usr/bin/env python3
"""Regenerate the attribution summary for the lookup-validation experiment.

Usage: analyze.py EVIDENCE_DIR OUTPUT_FILE

Reads the retained taps/plain TSV files only; it does not rerun any engine.
"""
import statistics
import sys
from collections import Counter
from pathlib import Path

ROWS = {
    "hyperref-page1": "hyperref AfterFirstShipout",
    "02010-page25": "02010 AfterShippedPages(25)",
}
# Reviewed prior campaign branch e2e references; used only to express the
# measured ceilings as a fraction of the already-measured path.
REFERENCE_E2E_MS = {"hyperref-page1": 31.078, "02010-page25": 70.459}


def read(path):
    return [line.rstrip("\n").split("\t") for line in path.read_text().splitlines() if line]


def admission_ms(root, tag):
    return int(read(root / tag / "admission.tsv")[0][1]) / 1e6


def pass_ms(root, tag):
    line = read(root / tag / "passes.tsv")[0]
    return [int(value) / 1e6 for value in line[3].split(",")]


def sites(root, tag):
    out = {}
    for row in read(root / tag / "sites.tsv"):
        if row[0] != "validate":
            continue
        out[row[1]] = (int(row[2]) / 5, int(row[3]) / 1e6 / 5)  # calls/pass, ms/pass
    return out


def lookup_rows(root, tag):
    out = []
    for row in read(root / tag / "lookups.tsv"):
        index, nanos, count, request, fmt, origin, target, absence = row
        out.append(
            {
                "index": int(index),
                "nanos": int(nanos),
                "count": int(count),
                "request": request,
                "format": fmt,
                "origin": origin,
                "target": target,
                "absence": absence == "true",
            }
        )
    return out


def duplicate_groups(rows):
    groups = {}
    for row in rows:
        key = (row["request"], row["format"], row["origin"], row["target"], row["absence"])
        groups.setdefault(key, []).append(row)
    return groups


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    root = Path(sys.argv[1])
    out_path = Path(sys.argv[2])
    taps = [root / "taps1", root / "taps2", root / "taps3"]
    plain = [root / "plain1", root / "plain2", root / "plain3"]

    lines = []
    lines.append("lookup-validation attribution (release, CPU3, fixed clock/SDE)")
    lines.append("taps runs: taps1 (primary), taps2, taps3; plain runs: plain1..3")
    lines.append("medians are over runs; validate medians are over 5 passes per run")
    lines.append("")

    for tag, label in ROWS.items():
        tap_admit = [admission_ms(run, tag) for run in taps]
        plain_admit = [admission_ms(run, tag) for run in plain]
        tap_passes = [value for run in taps for value in pass_ms(run, tag)]
        plain_passes = [value for run in plain for value in pass_ms(run, tag)]
        lines.append(f"== {tag} ({label})")
        lines.append(
            "admission_ms taps={} median={:.3f} | plain={} median={:.3f}".format(
                [round(v, 3) for v in tap_admit],
                statistics.median(tap_admit),
                [round(v, 3) for v in plain_admit],
                statistics.median(plain_admit),
            )
        )
        lines.append(
            "validate_ms taps={} median={:.3f} | plain={} median={:.3f}".format(
                [round(v, 3) for v in tap_passes],
                statistics.median(tap_passes),
                [round(v, 3) for v in plain_passes],
                statistics.median(plain_passes),
            )
        )
        tap_sites = [sites(run, tag) for run in taps]
        site_names = list(tap_sites[0].keys())
        lines.append("site (calls/pass, ms/pass, median over 3 tap runs):")
        for site in site_names:
            calls = statistics.median(run[site][0] for run in tap_sites)
            millis = statistics.median(run[site][1] for run in tap_sites)
            spread = [round(run[site][1], 3) for run in tap_sites]
            lines.append(f"  {site:<26} {calls:8.1f} {millis:8.3f}  runs={spread}")

        rows = lookup_rows(taps[0], tag)
        groups = duplicate_groups(rows)
        duplicates = sum(len(v) - 1 for v in groups.values())
        gross_dup_ms = (
            sum(row["nanos"] for group in groups.values() for row in group[1:]) / 1e6
        )
        all_lookup_ms = sum(row["nanos"] for row in rows) / 1e6
        dup_nonlocal = sum(
            1 for group in groups.values() for row in group[1:] if row["origin"] != "local"
        )
        dup_present = sum(
            1 for group in groups.values() for row in group[1:] if not row["absence"]
        )
        mean_local = statistics.median(
            run["lookup_local_stat"][1] / max(run["lookup_local_stat"][0], 1e-9)
            for run in tap_sites
        )
        mean_kpse = statistics.median(
            run["lookup_kpse_find"][1] / max(run["lookup_kpse_find"][0], 1e-9)
            for run in tap_sites
        )
        mean_found = statistics.median(
            run["lookup_found_stat"][1] / max(run["lookup_found_stat"][0], 1e-9)
            for run in tap_sites
        )
        strict_ms = (
            duplicates * mean_local + dup_nonlocal * mean_kpse + dup_present * mean_found
        )
        canonical_ms = dup_present * statistics.median(
            run["lookup_canonicalize"][1] / max(run["lookup_canonicalize"][0], 1e-9)
            for run in tap_sites
        )
        lines.append(
            "lookups={} unique_exact={} duplicate_events={} ({:.1f}%) "
            "total_ms/pass={:.3f} gross_duplicate_ms/pass={:.3f}".format(
                len(rows),
                len(groups),
                duplicates,
                100.0 * duplicates / len(rows),
                all_lookup_ms,
                gross_dup_ms,
            )
        )
        lines.append(
            "duplicate composition: nonlocal={} present={}; strict removable "
            "(local-stat+kpse+found-stat, canonical retained)={:.3f} ms/pass; "
            "retained duplicate canonicalize≈{:.3f} ms/pass".format(
                dup_nonlocal, dup_present, strict_ms, canonical_ms
            )
        )
        ref = REFERENCE_E2E_MS[tag]
        lines.append(
            "ceiling vs prior e2e {:.3f} ms: gross x2={:.3f} ms ({:.2f}%), "
            "strict x2={:.3f} ms ({:.2f}%)".format(
                ref,
                gross_dup_ms * 2,
                100.0 * gross_dup_ms * 2 / ref,
                strict_ms * 2,
                100.0 * strict_ms * 2 / ref,
            )
        )
        origin_counts = Counter((row["origin"], row["absence"]) for row in rows)
        lines.append(
            "lookup shape by origin/absence: "
            + ", ".join(f"{key}={value}" for key, value in sorted(origin_counts.items()))
        )
        lines.append("")

    out_path.write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
