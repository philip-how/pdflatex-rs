#!/usr/bin/env python3
"""Summarize the later-page checkpoint evidence.

Usage: analyze.py EVIDENCE_DIR [OUT]

EVIDENCE_DIR contains ``primary/`` (uninstrumented release) and ``taps/``
(instrumented, taps enabled).  Only medians from the uninstrumented primary run
are used for the branch totals; the taps run is phase attribution only.
"""
import statistics
import sys
from collections import defaultdict
from pathlib import Path

TAGS = [
    "02010-warmaux-page1",
    "02010-warmaux-page10",
    "02010-warmaux-page20",
    "02010-warmaux-page25",
    "hyperref-pass2-page1",
]


def parse_summary(root):
    out = {}
    for line in (root / "summary.tsv").read_text().splitlines():
        parts = line.split("\t")
        if len(parts) < 2:
            continue
        values = {}
        for item in parts[2:]:
            if "=" in item:
                key, value = item.split("=", 1)
                values[key] = value
        out[(parts[0], parts[1])] = values
    return out


def ms(values, key="median"):
    return int(values[key]) / 1e6


def parse_samples(root):
    rows = []
    for line in (root / "samples.tsv").read_text().splitlines():
        parts = line.split("\t")
        if len(parts) < 15:
            continue
        rows.append(
            {
                "tag": parts[0],
                "sample": int(parts[1]),
                "order": parts[2],
                "variant": parts[3],
                "admit_or_session": int(parts[4]),
                "instantiate_or_setup": int(parts[5]),
                "continue_or_run": int(parts[6]),
                "commit": int(parts[7]),
                "capture": int(parts[8]),
                "prefix_ok": parts[9],
                "durable": parts[10],
                "equal": parts[11],
                "terminal": parts[12],
                "marker": parts[13],
                "total": int(parts[14]),
            }
        )
    return rows


def parse_taps(root):
    taps = defaultdict(lambda: defaultdict(list))
    for line in (root / "taps.tsv").read_text().splitlines():
        parts = line.split("\t")
        if len(parts) < 5:
            continue
        tag, context, tap, ns = parts[0], parts[1], parts[3], int(parts[4])
        if context in ("sample0", "sample1"):
            continue
        if context.startswith("sample"):
            taps[tag][tap].append(ns / 1e6)
    return taps


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    evidence = Path(sys.argv[1])
    primary = evidence / "primary"
    taps_dir = evidence / "taps"
    summary = parse_summary(primary)
    taps = parse_taps(taps_dir)
    samples = parse_samples(primary)

    lines = []
    lines.append("Later-page checkpoint analysis (actual UTC 2026-11-16)")
    lines.append("Primary: uninstrumented release, CPU3, 2 warmups + n=7.")
    lines.append("")
    lines.append(
        "row\tcontinuation_ms\te2e_ms\tadmit_ms\tinstantiate_ms\tcommit_ms\t"
        "fixed_nopage_ms\tcontinuation_share_pct\tsaved_vs_page1_ms\t"
        "saved_vs_page1_pct"
    )
    base_cont = ms(summary[(TAGS[0], "branch-continuation")])
    for tag in TAGS:
        cont = ms(summary[(tag, "branch-continuation")])
        e2e = ms(summary[(tag, "branch-e2e")])
        admit = ms(summary[(tag, "branch-admission")])
        inst = ms(summary[(tag, "branch-instantiate")])
        commit = ms(summary[(tag, "branch-commit")])
        fixed = admit + inst + commit
        if tag.startswith("02010"):
            saved = f"{base_cont - cont:.3f}\t{(base_cont - cont) / base_cont * 100:.1f}"
        else:
            saved = "na\tna"
        lines.append(
            f"{tag}\t{cont:.3f}\t{e2e:.3f}\t{admit:.3f}\t{inst:.3f}\t"
            f"{commit:.3f}\t{fixed:.3f}\t{cont / e2e * 100:.1f}\t{saved}"
        )

    lines.append("")
    lines.append("row\tsource_prefix_bytes\tunread_before_edit_bytes\tledger_entries")
    for line in (primary / "source-cursor.tsv").read_text().splitlines():
        fields = dict(
            item.split("=", 1) for item in line.split("\t")[1:] if "=" in item
        )
        lines.append(
            f"{line.split(chr(9))[0]}\t{fields['prefix_len']}\t"
            f"{fields['edit_ahead_bytes']}\t{fields['ledger_entries']}"
        )

    lines.append("")
    lines.append(
        "row\tclean_persistent_median_ms\tclean_fresh_median_ms\t"
        "persistent_session_one_time_ms\tone_time_total_ms"
    )
    for tag in TAGS:
        persistent = summary[(tag, "clean-persistent-total")]
        fresh = summary[(tag, "clean-fresh-total")]
        one = summary[(tag, "one-time-setup-capture")]
        lines.append(
            f"{tag}\t{ms(persistent):.3f}\t{ms(fresh):.3f}\t"
            f"{int(persistent['session_one_time']) / 1e6:.3f}\t"
            f"{int(one.get('session', 0)) / 1e6 + int(one.get('setup', 0)) / 1e6 + int(one.get('boundary', 0)) / 1e6 + int(one.get('capture', 0)) / 1e6:.3f}"
        )

    lines.append("")
    lines.append("Taps (instrumented, taps enabled; attribution only, not primary e2e)")
    lines.append(
        "row\tvalidate_readset_ms\tresolver_ms\tlocal_ms\treplay_ms\t"
        "commit_guard_ms\tinstantiate_clone_ms\tcapture_clone_ms"
    )
    capture = {}
    for line in (taps_dir / "taps.tsv").read_text().splitlines():
        parts = line.split("\t")
        if len(parts) == 4 and parts[1] == "capture":
            capture.setdefault(parts[0], {})[parts[2]] = int(parts[3]) / 1e6
    for tag in TAGS:
        def med(name):
            values = taps[tag].get(name, [])
            return statistics.median(values) if values else 0.0

        validate = med("admit.validate_readset")
        resolver = med("validate.resolver")
        local = med("validate.local")
        lines.append(
            f"{tag}\t{validate:.3f}\t{resolver:.3f}\t{local:.3f}\t"
            f"{validate - resolver - local:.3f}\t{med('commit.guard'):.3f}\t"
            f"{med('instantiate.deep_clone'):.3f}\t"
            f"{capture.get(tag, {}).get('capture.deep_clone', 0.0):.3f}"
        )

    lines.append("")
    lines.append("Counts")
    exactness = (primary / "exactness-sample.tsv").read_text().splitlines()
    uncommitted = (primary / "uncommitted.tsv").read_text().splitlines()
    second = (primary / "second-edit.tsv").read_text().splitlines()
    guards = (primary / "guards.tsv").read_text().splitlines()
    negatives = (primary / "negatives.tsv").read_text().splitlines()
    lines.append(f"sample_variant_rows={len(samples)}")
    lines.append(f"exactness_rows={len(exactness)}")
    lines.append(
        f"artifacts_equal={sum('artifacts-equal' in line for line in exactness)}"
    )
    lines.append(
        f"terminal_equal={sum('terminal-equal' in line for line in exactness)}"
    )
    lines.append(f"uncommitted_rows={len(uncommitted)}")
    lines.append(
        f"uncommitted_unchanged={sum(line.split(chr(9))[1] == 'true' for line in uncommitted)}"
    )
    lines.append(f"second_edit_rows={len(second)}")
    lines.append(
        f"second_edit_ok={sum(all(line.split(chr(9))[i] == 'true' for i in (6, 7, 8)) for line in second)}"
    )
    taps_second = (taps_dir / "second-edit.tsv").read_text()
    lines.append(f"instrumented_second_edit_resume_once={taps_second.count('resume_count=1')}")
    lines.append(f"baseline_guard_rows={len(guards)}")
    lines.append(
        f"baseline_guard_ok={sum(line.endswith(chr(9) + 'ok') for line in guards)}"
    )
    lines.append(f"negative_control_rows={len(negatives)}")
    lines.append(
        f"negative_controls_durable_unchanged={sum('durable_unchanged=true' in line for line in negatives)}"
    )
    resume = (taps_dir / "exactness-sample.tsv").read_text()
    lines.append(f"instrumented_resume_count_once={resume.count('resume_count=1')}")

    text = "\n".join(lines) + "\n"
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(text)
    print(text)


if __name__ == "__main__":
    main()
