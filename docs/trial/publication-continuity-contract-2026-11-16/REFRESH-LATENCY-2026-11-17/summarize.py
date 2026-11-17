#!/usr/bin/env python3
"""Summarize the retained refresh-latency execution.

Reads only the retained run directory's raw rows, wall TSVs and setup facts.
Writes compact tables and summary.json next to this script's packet directory.
Phase sums are reported as phases; only wall_total_ns is contiguous wall time.
"""
import json
import statistics
import sys
from pathlib import Path

RUN = Path(sys.argv[1])
OUT = Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)


def parse(path):
    data = {}
    for part in Path(path).read_text().strip().split("\t"):
        if "=" in part:
            key, value = part.split("=", 1)
            try:
                data[key] = int(value)
            except ValueError:
                data[key] = value
    return data


def ms(value):
    return value / 1e6


rows = [json.loads(line) for line in (RUN / "raw.jsonl").read_text().splitlines()]
by = {(row.get("context"), row.get("pass")): row for row in rows}

early = {}
for context in "AB":
    wall = parse(RUN / context / "early-wall.tsv")
    early[context] = wall

late = {}
for context in "AB":
    late[context] = {index: parse(RUN / context / f"timing-e{index}.tsv") for index in range(1, 10)}

second = parse(RUN / "B" / "second-early-wall.tsv")

measured = [3, 4, 5, 6, 7, 8, 9]
phases = [
    "source_write_ns",
    "request_ns",
    "select_ns",
    "instantiate_ns",
    "continue_all_ns",
    "artifact_ns",
    "commit_ns",
]
early_phases = phases + ["stage_begin_ns", "stage_pre_ns", "stage10_ns", "stage20_ns", "stage25_ns", "promote_ns"]

stats = {}
for context in "AB":
    stats[context] = {
        key: {
            "median_ms": statistics.median(ms(late[context][i][key]) for i in measured),
            "min_ms": min(ms(late[context][i][key]) for i in measured),
            "max_ms": max(ms(late[context][i][key]) for i in measured),
        }
        for key in phases + ["wall_total_ns", "oracle_ordinary_total_ns"]
    }

pair_diff = {
    str(index): ms(late["A"][index]["wall_total_ns"] - late["B"][index]["wall_total_ns"])
    for index in range(1, 10)
}

early_overhead = ms(early["B"]["wall_total_ns"] - early["A"]["wall_total_ns"])
stage_total = ms(
    early["B"]["stage_begin_ns"]
    + early["B"]["stage_pre_ns"]
    + early["B"]["stage10_ns"]
    + early["B"]["stage20_ns"]
    + early["B"]["stage25_ns"]
)
promote = ms(early["B"]["promote_ns"])
late_saving_measured = sum(pair_diff[str(i)] for i in measured)
late_saving_all9 = sum(pair_diff[str(i)] for i in range(1, 10))
cumulative_a = ms(early["A"]["wall_total_ns"]) + sum(ms(late["A"][i]["wall_total_ns"]) for i in range(1, 10))
cumulative_b = ms(early["B"]["wall_total_ns"]) + sum(ms(late["B"][i]["wall_total_ns"]) for i in range(1, 10))

summary = {
    "run": str(RUN),
    "wall_definition": "source write -> request -> select(all admissions) -> instantiate -> continue/stage -> artifact+terminal getter -> commit -> promote",
    "measured_indices": measured,
    "early": {
        context: {key: ms(early[context][key]) for key in early_phases + ["wall_total_ns", "page1_offset_ns", "residual_ns"]}
        for context in "AB"
    },
    "refresh_early_overhead_ms": early_overhead,
    "refresh_early_stage_total_ms": stage_total,
    "refresh_early_promote_ms": promote,
    "late": stats,
    "late_pair_saving_ms": pair_diff,
    "late_saving_measured_sum_ms": late_saving_measured,
    "late_saving_all_nine_sum_ms": late_saving_all9,
    "cumulative_early_plus_all_nine_late_ms": {"A": cumulative_a, "B": cumulative_b},
    "net_after_early_and_nine_late_ms": cumulative_b - cumulative_a,
    "break_even_late_edits": early_overhead / pair_diff["1"] if pair_diff["1"] else None,
    "second_early": {key: ms(second[key]) for key in early_phases + ["wall_total_ns", "page1_offset_ns", "residual_ns"]},
    "ordinary_oracle_note": "same-process fresh ordinary Session; outside every wall; not pdfTeX/fresh CLI",
}
(OUT / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")

with (OUT / "timings.tsv").open("w") as handle:
    header = ["context", "edit", "class", "wall_total_ns"] + phases + ["accounted_ns", "residual_ns", "oracle_ordinary_total_ns"]
    handle.write("\t".join(header) + "\n")
    for context in "AB":
        for index in range(1, 10):
            wall = late[context][index]
            handle.write(
                "\t".join(
                    [context, str(index), "warmup" if index <= 2 else "measured"]
                    + [str(wall[key]) for key in ["wall_total_ns"] + phases + ["accounted_ns", "residual_ns", "oracle_ordinary_total_ns"]]
                )
                + "\n"
            )

with (OUT / "early.tsv").open("w") as handle:
    header = ["context"] + early_phases + ["wall_total_ns", "page1_offset_ns", "accounted_ns", "residual_ns", "oracle_total_ns"]
    handle.write("\t".join(header) + "\n")
    for context in "AB":
        wall = early[context]
        handle.write("\t".join([context] + [str(wall[key]) for key in early_phases + ["wall_total_ns", "page1_offset_ns", "accounted_ns", "residual_ns", "oracle_total_ns"]]) + "\n")

with (OUT / "pairs.tsv").open("w") as handle:
    handle.write("edit\tclass\tA_wall_ns\tB_wall_ns\tA_minus_B_ns\tA_continue_ns\tB_continue_ns\tA_commit_ns\tB_commit_ns\n")
    for index in range(1, 10):
        a = late["A"][index]
        b = late["B"][index]
        handle.write(
            "\t".join(
                [
                    str(index),
                    "warmup" if index <= 2 else "measured",
                    str(a["wall_total_ns"]),
                    str(b["wall_total_ns"]),
                    str(a["wall_total_ns"] - b["wall_total_ns"]),
                    str(a["continue_all_ns"]),
                    str(b["continue_all_ns"]),
                    str(a["commit_ns"]),
                    str(b["commit_ns"]),
                ]
            )
            + "\n"
        )

with (OUT / "setup.tsv").open("w") as handle:
    handle.write("context\tsession_new_ns\tstart_ns\trun_to_boundary_ns\toriginal_continue_ns\toriginal_commit_ns\toracle0_total_ns\n")
    for context in "AB":
        setup = parse(RUN / context / "setup.txt")
        handle.write(
            "\t".join(
                [context]
                + [str(setup[key]) for key in ["session_new_ns", "start_ns", "run_to_boundary_ns", "original_continue_ns", "original_commit_ns", "oracle0_total_ns"]]
            )
            + "\n"
        )

with (OUT / "captures.tsv").open("w") as handle:
    handle.write("context\tcapture\tboundary\tpages\tprefix_len\tnext_line\tprefix_sha\tcapture_head\tcapture_epoch\tcapture_generation\tworld_digest\tfingerprint\tcapture_ptr\tretention_id\n")
    for context in "AB":
        for name in ["preamble", "page10", "page20", "page25"]:
            capture = parse(RUN / context / f"capture-{name}.tsv")
            handle.write(
                "\t".join(
                    [context, name]
                    + [
                        str(capture[key])
                        for key in [
                            "boundary",
                            "pages",
                            "prefix_len",
                            "next_line",
                            "prefix_sha",
                            "capture_head",
                            "capture_epoch",
                            "capture_generation",
                            "world_digest",
                            "fingerprint",
                            "capture_ptr",
                            "retention_id",
                        ]
                    ]
                )
                + "\n"
            )

print(json.dumps(
    {
        "early_overhead_ms": early_overhead,
        "stage_total_ms": stage_total,
        "promote_ms": promote,
        "late_wall_median_ms": {c: stats[c]["wall_total_ns"]["median_ms"] for c in "AB"},
        "late_saving_median_ms": statistics.median(pair_diff.values()),
        "break_even_late_edits": summary["break_even_late_edits"],
        "net_after_all_nine_ms": summary["net_after_early_and_nine_late_ms"],
    },
    indent=2,
))
