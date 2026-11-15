#!/usr/bin/env python3
"""Synthetic fail-closed guard checks for bench_reviewed_current.py.

No timing sample is produced.  Covers timeout, nonzero exit, TeX `!` line,
missing PDF, wrong page count, competing process, load1>2, and confirms the
summary rejects any invalid record.  Also checks equal-sample retention and
per-index pairing.
"""
from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    "bench", HERE / "bench_reviewed_current.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

OK = {"loadavg": ["0.20", "0.30", "0.40"], "other_engines": []}
BAD_LOAD = {"loadavg": ["2.50", "0.30", "0.40"], "other_engines": []}
BAD_PROC = {"loadavg": ["0.20", "0.30", "0.40"], "other_engines": ["cargo"]}
CASES = [
    ("valid", dict(timed_out=False, exit_code=0, log_errors=[],
                   pdf_exists=True, pages=1, expected_pages=1,
                   before=OK, after=OK), False),
    ("timeout", dict(timed_out=True, exit_code=0, log_errors=[],
                     pdf_exists=True, pages=1, expected_pages=1,
                     before=OK, after=OK), True),
    ("nonzero exit", dict(timed_out=False, exit_code=1, log_errors=[],
                          pdf_exists=True, pages=1, expected_pages=1,
                          before=OK, after=OK), True),
    ("tex error", dict(timed_out=False, exit_code=0, log_errors=["! Undefined"],
                       pdf_exists=True, pages=1, expected_pages=1,
                       before=OK, after=OK), True),
    ("missing PDF", dict(timed_out=False, exit_code=0, log_errors=[],
                         pdf_exists=False, pages=None, expected_pages=1,
                         before=OK, after=OK), True),
    ("wrong pages", dict(timed_out=False, exit_code=0, log_errors=[],
                         pdf_exists=True, pages=2, expected_pages=1,
                         before=OK, after=OK), True),
    ("competing proc", dict(timed_out=False, exit_code=0, log_errors=[],
                            pdf_exists=True, pages=1, expected_pages=1,
                            before=BAD_PROC, after=OK), True),
    ("load", dict(timed_out=False, exit_code=0, log_errors=[],
                  pdf_exists=True, pages=1, expected_pages=1,
                  before=BAD_LOAD, after=OK), True),
]
failures = []
for name, kwargs, want_invalid in CASES:
    reasons = bench.guard_reasons(**kwargs)
    if bool(reasons) != want_invalid:
        failures.append(f"{name}: {reasons}")
    print(f"{name}: {'INVALID' if reasons else 'valid'} {reasons}")

# Summary must reject an invalid record rather than silently filter it.
invalid_rec = {
    "engine": "lrs", "wall_ns": 1e6, "cpu_s": 0.001, "maxrss_kb": 1,
    "pdf_bytes": 1, "pdf_sha256": "x", "count_marker": None, "samples": 1,
    "exit": 1, "pages": 1, "log_errors": ["!"], "invalid_reason": "bad",
}
try:
    bench.summarize([invalid_rec], 1)
    failures.append("summarize accepted an invalid record")
except ValueError as error:
    print(f"summarize rejects invalid: {error}")

# Equal samples retained, paired by rep index.
def rec(engine, rep, wall_ns):
    return {"engine": engine, "rep": rep, "wall_ns": wall_ns, "cpu_s": wall_ns / 1e9,
            "maxrss_kb": 1, "pdf_bytes": 1, "pdf_sha256": "x",
            "count_marker": None, "exit": 0, "pages": 1, "log_errors": [],
            "invalid_reason": None}

timed = [rec("lrs", 0, 2_000_000), rec("pdftex", 0, 1_000_000),
         rec("lrs", 1, 2_000_000), rec("pdftex", 1, 1_000_000)]
summary = bench.summarize(timed, 1)
if summary["paired_ratios"]["all"] != [2.0, 2.0]:
    failures.append("equal pairing lost")
if summary["engines"]["lrs"]["wall_ms"]["n"] != 2:
    failures.append("equal samples deduplicated")
print("pairing:", summary["paired_ratios"])

if failures:
    print("SELFTEST FAIL:", failures)
    sys.exit(1)
print("SELFTEST PASS")
