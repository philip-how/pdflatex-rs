#!/usr/bin/env python3
"""Compact tables and descriptive statistics for the sustained refresh run.

Raw TSV/JSONL retain nanoseconds.  Printed/report tables use milliseconds and
state the warmup scope.  Cycles are sequential generations, not independent
repeats.
"""
import json
import pathlib
import statistics
import sys

RUN = pathlib.Path(sys.argv[1])
PKT = pathlib.Path(sys.argv[2])
rows = [json.loads(line) for line in (RUN / "raw.jsonl").read_text().splitlines() if line]
passes = [r for r in rows if r.get("phase") in ("early", "late")]
PHASES = [
    "source_write_ns", "request_ns", "select_ns", "instantiate_ns", "continue_all_ns",
    "stage_begin_ns", "stage_pre_ns", "stage10_ns", "stage20_ns", "stage25_ns",
    "artifact_ns", "diag_ns", "commit_ns", "promote_ns", "page1_offset_ns", "wall_total_ns",
    "accounted_ns", "residual_ns", "oracle_total_ns",
]


def tsv_for(row):
    path = RUN / row["context"] / f"timing-c{row['cycle']}-{row['phase']}.tsv"
    out = {}
    for field in path.read_text().strip().split("\t"):
        if "=" in field:
            k, v = field.split("=", 1)
            out[k] = int(v) if v.lstrip("-").isdigit() else v
    if "oracle_ordinary_total_ns" in out:
        out["oracle_total_ns"] = out["oracle_ordinary_total_ns"]
    return out


timings = []
for row in passes:
    t = tsv_for(row)
    timings.append({"context": row["context"], "cycle": row["cycle"], "phase": row["phase"],
                    "class": row["kind"], **{p: t[p] for p in PHASES}})

with open(PKT / "timings.tsv", "w") as f:
    f.write("context\tcycle\tphase\tclass\t" + "\t".join(PHASES) + "\n")
    for t in timings:
        f.write("\t".join(str(t[k]) for k in ("context", "cycle", "phase", "class") + tuple(PHASES)) + "\n")

# Per-cycle pairs.
def get(ctx, cycle, phase):
    return next(t for t in timings if t["context"] == ctx and t["cycle"] == cycle and t["phase"] == phase)

pairs = []
for cycle in range(1, 10):
    ae, be = get("A", cycle, "early"), get("B", cycle, "early")
    al, bl = get("A", cycle, "late"), get("B", cycle, "late")
    pairs.append({
        "cycle": cycle, "class": "warmup" if cycle <= 2 else "measured",
        "early_a_ns": ae["wall_total_ns"], "early_b_ns": be["wall_total_ns"],
        "early_delta_ns": be["wall_total_ns"] - ae["wall_total_ns"],
        "late_a_ns": al["wall_total_ns"], "late_b_ns": bl["wall_total_ns"],
        "late_delta_ns": bl["wall_total_ns"] - al["wall_total_ns"],
        "total_a_ns": ae["wall_total_ns"] + al["wall_total_ns"],
        "total_b_ns": be["wall_total_ns"] + bl["wall_total_ns"],
        "total_delta_ns": (be["wall_total_ns"] + bl["wall_total_ns"]) - (ae["wall_total_ns"] + al["wall_total_ns"]),
    })
with open(PKT / "pairs.tsv", "w") as f:
    keys = list(pairs[0])
    f.write("\t".join(keys) + "\n")
    for p in pairs:
        f.write("\t".join(str(p[k]) for k in keys) + "\n")


def med(values):
    return statistics.median(values)


def ms(ns):
    return ns / 1_000_000.0


summary = {"run": str(RUN), "raw_units": "ns", "cycles_are": "sequential different generations, not independent repeats"}
for ctx in ("A", "B"):
    summary[ctx] = {}
    for phase in ("early", "late"):
        for cls, cycles in (("measured", range(3, 10)), ("all9", range(1, 10))):
            vals = [get(ctx, c, phase)["wall_total_ns"] for c in cycles]
            summary[ctx][f"{phase}_{cls}"] = {
                "n": len(vals),
                "median_ms": ms(med(vals)),
                "min_ms": ms(min(vals)),
                "max_ms": ms(max(vals)),
                "sum_ms": ms(sum(vals)),
                "values_ms": [ms(v) for v in vals],
            }
        for key in ("source_write_ns", "request_ns", "select_ns", "instantiate_ns", "continue_all_ns", "stage_begin_ns", "stage_pre_ns", "stage10_ns", "stage20_ns", "stage25_ns", "artifact_ns", "diag_ns", "commit_ns", "promote_ns", "page1_offset_ns", "residual_ns"):
            vals = [get(ctx, c, phase)[key] for c in range(3, 10)]
            summary[ctx][f"{phase}_measured_{key}"] = {"median_ms": ms(med(vals)), "min_ms": ms(min(vals)), "max_ms": ms(max(vals))}

summary["pairs"] = {
    "measured7": {
        "late_delta_median_ms": ms(med([p["late_delta_ns"] for p in pairs if p["class"] == "measured"])),
        "early_delta_median_ms": ms(med([p["early_delta_ns"] for p in pairs if p["class"] == "measured"])),
        "total_delta_median_ms": ms(med([p["total_delta_ns"] for p in pairs if p["class"] == "measured"])),
        "late_delta_sum_ms": ms(sum(p["late_delta_ns"] for p in pairs if p["class"] == "measured")),
        "total_delta_sum_ms": ms(sum(p["total_delta_ns"] for p in pairs if p["class"] == "measured")),
    },
    "all9_warmup_inclusive": {
        "late_delta_median_ms": ms(med([p["late_delta_ns"] for p in pairs])),
        "early_delta_median_ms": ms(med([p["early_delta_ns"] for p in pairs])),
        "total_delta_median_ms": ms(med([p["total_delta_ns"] for p in pairs])),
        "late_delta_sum_ms": ms(sum(p["late_delta_ns"] for p in pairs)),
        "total_delta_sum_ms": ms(sum(p["total_delta_ns"] for p in pairs)),
    },
}
summary["pairs_detail"] = pairs

# Capture growth: B early stage/promote and B late fixed phases.
growth = {}
for key in ("stage_begin_ns", "stage_pre_ns", "stage10_ns", "stage20_ns", "stage25_ns", "promote_ns", "select_ns", "instantiate_ns", "commit_ns", "continue_all_ns"):
    vals = [get("B", c, "early")[key] for c in range(1, 10)]
    growth[f"B_early_{key}"] = {"c1_ms": ms(vals[0]), "c9_ms": ms(vals[-1]), "measured_median_ms": ms(med(vals[2:])), "values_ms": [ms(v) for v in vals]}
for key in ("select_ns", "instantiate_ns", "commit_ns", "continue_all_ns"):
    vals = [get("B", c, "late")[key] for c in range(1, 10)]
    growth[f"B_late_{key}"] = {"c1_ms": ms(vals[0]), "c9_ms": ms(vals[-1]), "measured_median_ms": ms(med(vals[2:])), "values_ms": [ms(v) for v in vals]}
for key in ("select_ns", "instantiate_ns", "commit_ns", "continue_all_ns"):
    vals = [get("A", c, "late")[key] for c in range(1, 10)]
    growth[f"A_late_{key}"] = {"c1_ms": ms(vals[0]), "c9_ms": ms(vals[-1]), "measured_median_ms": ms(med(vals[2:])), "values_ms": [ms(v) for v in vals]}
summary["growth"] = growth

# Diagnostics per pass.
diag_keys = ["ledger_entries", "ledger_hashed_bytes", "late_resources", "late_lookups", "late_scalars", "late_hashed_bytes", "late_cap_remaining_bytes", "token_list_len", "live_nodes", "object_slots", "fonts"]
summary["diagnostics"] = {k: sorted({r[k] for r in passes}) for k in diag_keys}
summary["selected_witness_shape"] = sorted({r["witness_shape"] for r in passes})

# P0/setup facts.
setup = []
for ctx in ("A", "B"):
    line = (RUN / ctx / "setup.txt").read_text()
    vals = {}
    for field in line.strip().split("\t"):
        if "=" in field:
            k, v = field.split("=", 1)
            vals[k] = v
    setup.append({"context": ctx, **vals})
summary["setup"] = setup

with open(PKT / "summary.json", "w") as f:
    json.dump(summary, f, indent=2)
print(json.dumps(summary, indent=2))
