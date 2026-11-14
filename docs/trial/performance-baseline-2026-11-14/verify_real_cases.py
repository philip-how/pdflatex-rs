#!/usr/bin/env python3
"""Verify the two warm-aux real-case outputs against locked evidence.

Uses the last complete timed pair.  Checks the public strict gate against the
retained current candidate PDF and the locked pdfTeX reference PDF, plus
text/fonts/CMap and post-pass auxiliary convergence.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import fitz

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get(
    "BASELINE_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-baseline-2026-11-14")))
RAW = CACHE / "raw/raw-real-cases.json"
OUT = CACHE / "verification"
PDF_VERIFY = Path(os.environ.get(
    "LRS_WORKTREE",
    "/home/philip/.t3/worktrees/latex-rs/t3-381111f5")) / "scripts/pdf-verify.py"


def font_inventory(doc: fitz.Document) -> tuple[set, dict]:
    fonts, tounicode = set(), {}
    for page in doc:
        for f in page.get_fonts(full=True):
            xref, ext, ftype, basefont, _name, encoding = f[:6]
            base = basefont.split("+")[-1]
            fonts.add((base, ext, ftype, encoding))
            kind, value = doc.xref_get_key(xref, "ToUnicode")
            tounicode[base] = (doc.xref_stream(int(value.split()[0])).decode(
                "latin1") if kind == "xref" else None)
    return fonts, tounicode


def compare(ours: Path, oracle: Path) -> dict:
    gate = subprocess.run([sys.executable, str(PDF_VERIFY), str(ours),
                           str(oracle)], text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    a, b = fitz.open(ours), fitz.open(oracle)
    n = min(a.page_count, b.page_count)
    text_equal = all(a[i].get_text() == b[i].get_text() for i in range(n))
    fa, ca = font_inventory(a)
    fb, cb = font_inventory(b)
    return {
        "ours_pages": a.page_count, "oracle_pages": b.page_count,
        "ours_bytes": ours.stat().st_size, "oracle_bytes": oracle.stat().st_size,
        "gate_exit": gate.returncode, "gate_stdout": gate.stdout.strip(),
        "gate_stderr": gate.stderr.strip(),
        "text_equal": text_equal, "fonts_equal": fa == fb,
        "tounicode_equal": ca == cb,
    }


def main() -> int:
    data = json.loads(RAW.read_text())
    report = {"raw": str(RAW), "meta": data["meta"], "cases": {}}
    ok = True
    for case, entry in data["cases"].items():
        by_rep = {}
        for s in entry["samples"]:
            if not s["timed_out"]:
                by_rep.setdefault(s["rep"], {})[s["engine"]] = s
        common = [r for r, v in sorted(by_rep.items())
                  if "lrs" in v and "pdftex" in v]
        rep = common[-1]
        lrs = by_rep[rep]["lrs"]
        pdf = by_rep[rep]["pdftex"]
        lrs_dir = Path(lrs["cwd"])
        pdf_dir = Path(pdf["cwd"])
        rec = {
            "rep": rep,
            "lrs_exit": lrs["exit"], "pdftex_exit": pdf["exit"],
            "lrs_errors": lrs["log_error_lines"],
            "pdftex_errors": pdf["log_error_lines"],
            "lrs_warnings": lrs["warning_lines"],
            "pdftex_warnings": pdf["warning_lines"],
            "pages_expected": entry["expected_pages"],
            "lrs_pages": lrs["pdf_sha256"] and fitz.open(
                lrs_dir / "main.pdf").page_count,
            "pdftex_pages": fitz.open(pdf_dir / "main.pdf").page_count,
            "vs_retained_candidate": compare(
                lrs_dir / "main.pdf", Path(entry["candidate_pdf"])),
            "vs_locked_reference": compare(
                lrs_dir / "main.pdf", Path(entry["reference_pdf"])),
            "lrs_vs_pdftex": compare(
                lrs_dir / "main.pdf", pdf_dir / "main.pdf"),
            "aux_converged_lrs": all(
                v["exists"] and v["sha256"] == lrs["aux_input"][k]["sha256"]
                for k, v in lrs["aux_after"].items()),
            "aux_converged_pdftex": all(
                v["exists"] and v["sha256"] == pdf["aux_input"][k]["sha256"]
                for k, v in pdf["aux_after"].items()),
        }
        rec["pass"] = (
            rec["lrs_exit"] == 0 and rec["pdftex_exit"] == 0
            and rec["lrs_errors"] == 0 and rec["pdftex_errors"] == 0
            and rec["lrs_pages"] == rec["pages_expected"]
            and rec["pdftex_pages"] == rec["pages_expected"]
            and rec["vs_retained_candidate"]["gate_exit"] == 0
            and rec["vs_locked_reference"]["gate_exit"] == 0
            and rec["lrs_vs_pdftex"]["gate_exit"] == 0
            and rec["vs_retained_candidate"]["text_equal"]
            and rec["vs_retained_candidate"]["fonts_equal"]
            and rec["vs_retained_candidate"]["tounicode_equal"]
            and rec["vs_locked_reference"]["fonts_equal"]
            and rec["vs_locked_reference"]["tounicode_equal"]
            and rec["aux_converged_lrs"] and rec["aux_converged_pdftex"])
        ok = ok and rec["pass"]
        report["cases"][case] = rec
        print(f"{case}: pages={rec['lrs_pages']}/{rec['pdftex_pages']} "
              f"candidate_gate={rec['vs_retained_candidate']['gate_exit']} "
              f"reference_gate={rec['vs_locked_reference']['gate_exit']} "
              f"fonts={rec['vs_locked_reference']['fonts_equal']} "
              f"cmap={rec['vs_locked_reference']['tounicode_equal']} "
              f"aux={rec['aux_converged_lrs']}/{rec['aux_converged_pdftex']} "
              f"pass={rec['pass']}", flush=True)
    report["all_pass"] = ok
    (OUT / "verification-real-cases.json").write_text(json.dumps(report, indent=2))
    print("ALL_PASS" if ok else "FAIL", flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
