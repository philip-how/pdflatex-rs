#!/usr/bin/env python3
"""Analyze the fixed-sample E1/E2 records retained by measure.py.

Reads only the cache records named in REPORT.md; no engine execution.  All
phase times are milliseconds relative to process_start, derived from the
out-of-band diag.tsv cumulative timestamps.
"""
from __future__ import annotations

import csv
import json
import statistics
from pathlib import Path

CACHE = Path.home() / ".cache/latex-rs-incremental-foundation-2026-11-15"
OUT = Path(__file__).resolve().parent / "evidence"
RAW = OUT / "raw"


def median(values):
    return statistics.median(values) if values else None


def parse_diag(path: Path) -> dict:
    events = []
    for line in path.read_text().splitlines():
        parts = line.split("\t")
        event = parts[0]
        t = float(parts[1])
        fields = {}
        for item in parts[2:]:
            if "=" in item:
                key, value = item.split("=", 1)
                fields[key] = value
        events.append((event, t, fields))
    return events


def one(times: dict, name: str) -> float | None:
    value = times.get(name)
    if value is None:
        return None
    if isinstance(value, list):
        return value[-1]
    return value


def phase_record(sample: dict) -> dict:
    events = parse_diag(Path(sample["diag"]))
    times: dict[str, object] = {}
    for event, t, fields in events:
        if event in ("shipout_begin", "shipout_end", "input_open"):
            times.setdefault(event, []).append(t)
        else:
            times[event] = t
        if event == "preamble_end":
            times["preamble_line"] = fields.get("line")
            times["preamble_depth"] = fields.get("depth")
        if event == "snapshot_probe":
            times["probe"] = fields
    begins = times.get("shipout_begin", [])
    ends = times.get("shipout_end", [])
    run_begin = one(times, "run_begin")
    preamble = one(times, "preamble_end")
    final_pdf_begin = one(times, "final_pdf_begin")
    final_pdf_end = one(times, "final_pdf_end")
    process_end = one(times, "process_end")
    page_body = []
    for index, begin in enumerate(begins):
        previous = preamble if index == 0 else ends[index - 1]
        page_body.append(begin - previous)
    shipout = [end - begin for begin, end in zip(begins, ends)]
    last_end = ends[-1]
    format_begin = one(times, "format_load_begin")
    format_end = one(times, "format_load_end")
    out = {
        "case": sample["case"], "rep": sample["rep"],
        "wall_ms": sample["wall_ns"] / 1e6,
        "cpu_ms": sample["cpu_s"] * 1000,
        "maxrss_kb": sample["maxrss_kb"],
        "pages": len(ends),
        "startup_ms": run_begin,
        "format_ms": format_end - format_begin,
        "format_read_ms": one(times, "format_read_end") - format_begin,
        "format_decode_ms": one(times, "format_decode_end")
        - one(times, "format_read_end"),
        "format_restore_ms": one(times, "format_restore_end")
        - one(times, "format_decode_end"),
        "format_scrub_ms": one(times, "format_scrub_end")
        - one(times, "format_restore_end"),
        "format_scratch_ms": one(times, "format_scratch_end")
        - one(times, "format_scratch_begin"),
        "aux_eof_ms": one(times, "aux_eof"),
        "fixed_ms": format_end,
        "preamble_ms": preamble - run_begin,
        "doc_preamble_ms": preamble - format_end,
        "preamble_before_aux_ms": one(times, "aux_eof") - format_end,
        "preamble_tail_ms": preamble - one(times, "aux_eof"),
        "preamble_line": times.get("preamble_line"),
        "first_page_begin_ms": begins[0] - run_begin,
        "first_page_from_format_ms": begins[0] - format_end,
        "first_page_body_ms": page_body[0],
        "page_body_ms": page_body,
        "page_body_median_ms": median(page_body),
        "page_body_max_ms": max(page_body),
        "shipout_ms": shipout,
        "shipout_median_ms": median(shipout),
        "shipout_max_ms": max(shipout),
        "last_page_end_ms": last_end - run_begin,
        "last_page_from_format_ms": last_end - format_end,
        "doc_finish_ms": final_pdf_begin - last_end,
        "final_pdf_ms": final_pdf_end - final_pdf_begin,
        "run_to_pdf_ms": final_pdf_end - run_begin,
        "run_to_pdf_from_format_ms": final_pdf_end - format_end,
        "in_process_ms": process_end,
        "external_ms": sample["wall_ns"] / 1e6 - process_end,
        "pdf_font_ms": one(times, "pdf_font_end")
        - one(times, "pdf_font_begin"),
        "pdf_pages_ms": one(times, "pdf_pages_end")
        - one(times, "pdf_pages_begin"),
        "pdf_objects_ms": one(times, "pdf_objects_end")
        - one(times, "pdf_objects_begin"),
        "pdf_write_ms": one(times, "pdf_write_end")
        - one(times, "pdf_write_begin"),
        "pdf_sha256": sample["pdf"]["sha256"],
        "pdf_bytes": sample["pdf"]["bytes"],
        "log_sha256": sample["log_sha256"],
        "aux": sorted((k, v["sha256"]) for k, v in sample["aux_after"].items()),
        "extra": sorted((k, v["sha256"]) for k, v in sample["extra_after"].items()),
    }
    out["preamble_share_run"] = out["preamble_ms"] / out["run_to_pdf_ms"]
    out["preamble_share_typeset"] = (
        out["preamble_ms"] / (last_end - run_begin))
    out["doc_preamble_share"] = (
        out["doc_preamble_ms"] / out["run_to_pdf_from_format_ms"])
    out["doc_preamble_share_typeset"] = (
        out["doc_preamble_ms"] / (last_end - format_end))
    body_total = sum(page_body)
    out["body_total_ms"] = body_total
    out["body_share_run"] = body_total / out["run_to_pdf_from_format_ms"]
    out["finish_share_run"] = (
        out["doc_finish_ms"] + out["final_pdf_ms"]
    ) / out["run_to_pdf_from_format_ms"]
    out["startup_format_share_wall"] = out["fixed_ms"] / out["wall_ms"]
    return out


def main() -> None:
    RAW.mkdir(parents=True, exist_ok=True)
    e1 = json.loads((CACHE / "raw" / "e1-samples.json").read_text())
    e2 = json.loads((CACHE / "raw" / "e2-samples.json").read_text())
    seeds = json.loads((CACHE / "raw" / "seeds.json").read_text())
    meta = json.loads((CACHE / "raw" / "campaign-meta.json").read_text())

    by_case = {}
    for sample in e1:
        if sample["engine"] != "diag":
            continue
        record = phase_record(sample)
        by_case.setdefault(sample["case"], []).append(record)

    summary = {"meta": meta, "seeds": seeds, "cases": {}}
    with (RAW / "per-page.csv").open("w", newline="") as fh:
        writer = csv.writer(fh)
        writer.writerow(["case", "rep", "page", "body_ms", "shipout_ms",
                         "cumulative_from_format_end_ms",
                         "cumulative_from_process_start_ms"])
        for case, records in by_case.items():
            for record in records:
                elapsed = record["doc_preamble_ms"]
                for page, (body, shipout) in enumerate(
                        zip(record["page_body_ms"], record["shipout_ms"])):
                    begin = elapsed + body
                    writer.writerow([
                        case, record["rep"], page + 1,
                        f"{body:.3f}", f"{shipout:.3f}", f"{begin:.3f}",
                        f"{record['fixed_ms'] + begin:.3f}",
                    ])
                    elapsed = begin + shipout
    fields = [
        "startup_ms", "fixed_ms", "format_ms", "format_read_ms",
        "format_decode_ms", "format_restore_ms", "format_scrub_ms",
        "format_scratch_ms", "preamble_ms", "doc_preamble_ms",
        "preamble_before_aux_ms", "preamble_tail_ms", "first_page_begin_ms",
        "first_page_from_format_ms", "first_page_body_ms",
        "page_body_median_ms", "page_body_max_ms", "shipout_median_ms",
        "shipout_max_ms", "last_page_end_ms", "last_page_from_format_ms",
        "doc_finish_ms",
        "final_pdf_ms", "run_to_pdf_ms", "run_to_pdf_from_format_ms",
        "in_process_ms", "external_ms", "preamble_share_run",
        "preamble_share_typeset", "doc_preamble_share",
        "doc_preamble_share_typeset", "body_share_run", "finish_share_run",
        "startup_format_share_wall", "pdf_font_ms", "pdf_pages_ms",
        "pdf_objects_ms", "pdf_write_ms", "wall_ms", "cpu_ms", "maxrss_kb",
    ]
    for case, records in sorted(by_case.items()):
        entry = {"reps": records, "median": {}}
        for field in fields:
            values = [r[field] for r in records]
            entry["median"][field] = median(values)
            entry["median"][field + "_min"] = min(values)
            entry["median"][field + "_max"] = max(values)
        entry["median"]["pages"] = records[0]["pages"]
        entry["median"]["pdf_sha256"] = records[0]["pdf_sha256"]
        entry["median"]["pdf_bytes"] = records[0]["pdf_bytes"]
        entry["median"]["aux"] = records[0]["aux"]
        entry["median"]["extra"] = records[0]["extra"]
        entry["median"]["log_sha256"] = records[0]["log_sha256"]
        summary["cases"][case] = entry

    # Engine wall/cpu and observer overhead.
    comparisons = {}
    for case in sorted({s["case"] for s in e1}):
        rows = [s for s in e1 if s["case"] == case]
        group = {}
        for engine in ("frozen", "diag", "diag-off"):
            selected = [s for s in rows if s["engine"] == engine]
            if selected:
                group[engine] = {
                    "n": len(selected),
                    "wall_ms": median([s["wall_ns"] / 1e6 for s in selected]),
                    "cpu_ms": median([s["cpu_s"] * 1000 for s in selected]),
                    "rss_kb": median([s["maxrss_kb"] for s in selected]),
                    "pdf_sha256": sorted({s["pdf"]["sha256"] for s in selected}),
                    "aux_sha": len({
                        tuple(sorted((k, v["sha256"])
                                     for k, v in s["aux_after"].items()))
                        for s in selected}),
                    "log_sha": len({s["log_sha256"] for s in selected}),
                    "new_errors": sum(len(s["log_errors"]) for s in selected),
                }
        if "diag" in group and "diag-off" in group:
            group["diag_minus_diag_off_ms"] = (
                group["diag"]["wall_ms"] - group["diag-off"]["wall_ms"])
            group["diag_minus_diag_off_pct"] = (
                100.0 * group["diag_minus_diag_off_ms"]
                / group["diag-off"]["wall_ms"])
        if "diag" in group and "frozen" in group:
            group["diag_minus_frozen_ms"] = (
                group["diag"]["wall_ms"] - group["frozen"]["wall_ms"])
        comparisons[case] = group
    summary["e1_engine_comparisons"] = comparisons

    # E2 probes.
    e2_rows = []
    for sample in e2:
        events = parse_diag(Path(sample["diag"]))
        probe = None
        for event, _t, fields in events:
            if event == "snapshot_probe":
                probe = fields
        if probe is None:
            raise RuntimeError(f"no snapshot_probe in {sample['diag']}")
        row = {"case": sample["case"], "boundary": sample["boundary"],
               "rep": sample["rep"], "exit": sample["exit"],
               "pdf": sample["pdf"], "wall_ms": sample["wall_ns"] / 1e6,
               "maxrss_kb": sample["maxrss_kb"], **probe}
        for key in ("capture_ms", "encode_ms", "decode_ms", "restore_ms"):
            row[key] = float(row[key])
        for key in ("bytes", "rss_before_kb", "hwm_before_kb", "rss_after_kb",
                    "hwm_after_kb", "cs_slots", "cs_entries", "meanings",
                    "save_stack", "node_slots", "node_used", "fonts",
                    "file_count", "file_bytes", "input_levels", "obj_slots",
                    "obj_runtime_bodies_bytes", "obj_dest_names_bytes",
                    "obj_write_log", "pdf_pages", "pdf_fonts"):
            row[key] = int(row[key])
        row["path_ms"] = (row["capture_ms"] + row["encode_ms"]
                          + row["decode_ms"] + row["restore_ms"])
        row["mib"] = row["bytes"] / (1024 * 1024)
        row["state_mib"] = None
        e2_rows.append(row)
    e2_summary = {}
    for case in sorted({r["case"] for r in e2_rows}):
        for boundary in sorted({r["boundary"] for r in e2_rows
                                if r["case"] == case}):
            selected = [r for r in e2_rows
                        if r["case"] == case and r["boundary"] == boundary]
            med = {}
            for field in ("capture_ms", "encode_ms", "decode_ms",
                          "restore_ms", "path_ms", "bytes", "mib",
                          "rss_before_kb", "hwm_before_kb", "rss_after_kb",
                          "hwm_after_kb", "cs_slots", "cs_entries",
                          "meanings", "save_stack", "node_slots",
                          "node_used", "fonts", "file_count", "file_bytes",
                          "input_levels", "obj_slots",
                          "obj_runtime_bodies_bytes", "obj_dest_names_bytes",
                          "obj_write_log", "pdf_pages", "pdf_fonts",
                          "wall_ms"):
                med[field] = median([r[field] for r in selected])
            med["sha256_unique"] = len({r["sha256"] for r in selected})
            med["n"] = len(selected)
            e2_summary.setdefault(case, {})[boundary] = med
    summary["e2"] = {"rows": e2_rows, "summary": e2_summary}

    (RAW / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    print(json.dumps(summary["e1_engine_comparisons"], indent=1))
    print(json.dumps(e2_summary, indent=1))


if __name__ == "__main__":
    main()
