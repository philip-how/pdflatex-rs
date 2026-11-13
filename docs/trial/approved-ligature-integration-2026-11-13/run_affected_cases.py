#!/usr/bin/env python3
"""Run the four affected stage-2 cases against the merged debug engine.

This is a thin wrapper around the committed stage-2 pilot driver
`docs/trial/corpus-stage2-native-pilot-2026-11-13/run_native_pilot.py`.  It
reuses that driver's pristine-source preparation, locked pass schedule,
retained external-tool bytes, every-pass auxiliary hashes, source/reference
integrity checks and the unchanged public strict comparer.  Only the engine
binary, selected cases and output cache are substituted.

The stage-2 driver's CLI aggregates all twelve cases; this wrapper aggregates
only the four selected cases so unselected cases are not reported as missing.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PILOT_PATH = ROOT / "docs/trial/corpus-stage2-native-pilot-2026-11-13/run_native_pilot.py"
BINARY = Path("/home/philip/.t3/worktrees/latex-rs/t3-6444a827/target/debug/lrs-vm")
BINARY_SHA256 = "371d268a85ccea54941a0a41ae55010142e56c6d2a6aa4940cceb44da868c665"
IDS = ["arxiv-2611.14043", "arxiv-2611.14480", "arxiv-2611.14333", "arxiv-2611.14515"]

spec = importlib.util.spec_from_file_location("stage2_native_pilot", PILOT_PATH)
pilot = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(pilot)

parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--timeout", type=float, default=120)
args = parser.parse_args()

actual = hashlib.sha256(BINARY.read_bytes()).hexdigest()
if actual != BINARY_SHA256:
    raise SystemExit(f"merged debug binary hash mismatch: {actual}")

os.environ.setdefault("TMPDIR", "/var/tmp")
pilot.BINARY = BINARY
pilot.BINARY_SHA256 = actual
pilot.ENGINE = [str(BINARY), f"-fmt={pilot.FORMAT}", "-interaction=nonstopmode", "{main}"]

output = args.output.resolve()
output.mkdir(parents=True, exist_ok=True)
cases_by_id = {case["id"]: case for case in pilot.load_cases()}
if not set(IDS) <= set(cases_by_id):
    raise SystemExit("selected case set changed in the stage-2 lock")
cases = [cases_by_id[ident] for ident in IDS]

pilot.write_json(output / "engine.json", pilot.verify_engine())
for case in cases:
    pilot.run_case(case, output, args.timeout)
report = pilot.aggregate(output, cases)
print(pilot.json.dumps(report["counts"], indent=1), flush=True)
