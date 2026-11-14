#!/usr/bin/env python3
"""Correctness gate for the 2026-11-14 performance baseline.

Reads the raw JSON produced by bench_baseline.py and checks, outside the timed
samples:
  * exit status and zero TeX error lines for every workload;
  * identical macro COUNT markers;
  * the repository's public strict PDF gate (`scripts/pdf-verify.py`: page
    count, MediaBox, normalized streams, 144 dpi rasters on every page);
  * text, font inventories and decoded ToUnicode/CMaps;
  * byte equality of .aux/.out/.toc where produced;
  * a two-pass graphicx/xcolor/hyperref aux/out/PDF check;
  * a genuine-format feature-status probe (meaning/middle/fontattr/
    letterspacefont/tagcode) with byte-identical STATUS lines.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import fitz

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "benchmark-2026-11-11"
FIX = OLD / "fixtures"
CACHE = Path(os.environ.get(
    "BASELINE_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-baseline-2026-11-14")))
RAW = CACHE / "raw/raw-baseline.json"
OUT = CACHE / "verification"
RUNS = CACHE / "runs"
WORKTREE = Path(os.environ.get(
    "LRS_WORKTREE", "/home/philip/.t3/worktrees/latex-rs/t3-381111f5"))
TARGET = Path(os.environ.get(
    "LRS_TARGET",
    "/home/philip/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target"))
LRS = Path(os.environ.get("LRS_VM", str(TARGET / "release/lrs-vm")))
LRS_FMT = Path(os.environ.get("LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
PDF_VERIFY = WORKTREE / "scripts/pdf-verify.py"
CPU = 3


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def child_env() -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800",
        "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC",
        "LC_ALL": "C",
        "LANG": "C",
        "TMPDIR": "/var/tmp",
    })
    return env


def cmd_for(engine: str, cwd: Path, job: str, fixture: str) -> list[str]:
    if engine == "lrs":
        return [str(LRS), "-interaction=batchmode", "-no-shell-escape",
                f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
                fixture]
    return [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
            f"-fmt={PDFTEX_FMT}", f"-jobname={job}", "-progname=pdflatex",
            fixture]


def run(engine: str, cwd: Path, job: str, fixture: str) -> dict:
    t0 = time.perf_counter_ns()
    p = subprocess.run(cmd_for(engine, cwd, job, fixture), cwd=cwd,
                       env=child_env(), stdin=subprocess.DEVNULL,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                       preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    logs = sorted(cwd.glob("*.log"))
    log_text = logs[0].read_text(errors="replace") if logs else ""
    return {
        "dir": str(cwd),
        "cmd": cmd_for(engine, cwd, job, fixture),
        "exit": p.returncode,
        "wall_ms": (time.perf_counter_ns() - t0) / 1e6,
        "log": str(logs[0]) if logs else None,
        "log_bytes": logs[0].stat().st_size if logs else None,
        "log_error_lines": [ln for ln in log_text.splitlines()
                            if ln.startswith("!")],
        "count_marker": next((ln for ln in log_text.splitlines()
                              if "COUNT=" in ln), None),
        "status_lines": [ln for ln in log_text.splitlines()
                         if "STATUS-" in ln],
    }


def norm_stream(stream: bytes) -> str:
    return " ".join(stream.decode("latin1").split())


def font_inventory(doc: fitz.Document) -> tuple[set, dict]:
    fonts = set()
    tounicode = {}
    for page in doc:
        for f in page.get_fonts(full=True):
            xref, ext, ftype, basefont, _name, encoding = f[:6]
            base = basefont.split("+")[-1]
            fonts.add((base, ext, ftype, encoding))
            kind, value = doc.xref_get_key(xref, "ToUnicode")
            if kind == "xref":
                tounicode[base] = doc.xref_stream(
                    int(value.split()[0])).decode("latin1")
            else:
                tounicode[base] = None
    return fonts, tounicode


def compare_pdf(ours_path: Path, oracle_path: Path) -> dict:
    gate = subprocess.run([sys.executable, str(PDF_VERIFY), str(ours_path),
                           str(oracle_path)], text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    ours = fitz.open(ours_path)
    oracle = fitz.open(oracle_path)
    text_equal = True
    first_text_diff = None
    for i in range(min(ours.page_count, oracle.page_count)):
        if ours[i].get_text() != oracle[i].get_text():
            text_equal = False
            first_text_diff = i
            break
    fonts_a, tcu_a = font_inventory(ours)
    fonts_b, tcu_b = font_inventory(oracle)
    return {
        "ours": str(ours_path),
        "oracle": str(oracle_path),
        "ours_bytes": ours_path.stat().st_size,
        "oracle_bytes": oracle_path.stat().st_size,
        "ours_sha256": sha256(ours_path),
        "oracle_sha256": sha256(oracle_path),
        "pages_ours": ours.page_count,
        "pages_oracle": oracle.page_count,
        "gate_exit": gate.returncode,
        "gate_stdout": gate.stdout.strip(),
        "gate_stderr": gate.stderr.strip(),
        "text_equal": text_equal,
        "text_first_diff_page": first_text_diff,
        "fonts_equal": fonts_a == fonts_b,
        "tounicode_equal": tcu_a == tcu_b,
        "ours_fonts": sorted([list(x) for x in fonts_a]),
        "oracle_fonts": sorted([list(x) for x in fonts_b]),
    }


def aux_compare(a_dir: Path, b_dir: Path, stem: str) -> dict:
    out = {}
    for ext in ("aux", "out", "toc", "lof", "lot"):
        a = a_dir / f"{stem}.{ext}"
        b = b_dir / f"{stem}.{ext}"
        out[ext] = {
            "present": [a.exists(), b.exists()],
            "equal": (a.exists() == b.exists()
                      and (not a.exists() or a.read_bytes() == b.read_bytes())),
        }
        if a.exists():
            out[ext]["sha256"] = sha256(a)
    return out


def main() -> int:
    data = json.loads(RAW.read_text())
    OUT.mkdir(parents=True, exist_ok=True)
    report = {
        "raw": str(RAW),
        "meta": data["meta"],
        "cases": {},
        "gx_two_pass": None,
        "status_probe": None,
        "hashes_after": {},
    }
    all_cases_ok = True
    for case, entry in data["cases"].items():
        cfg = entry["config"]
        job = cfg["job"]
        by_rep = {}
        for s in entry["samples"]:
            if s["discard"] or s["timed_out"]:
                continue
            by_rep.setdefault(s["rep"], {})[s["engine"]] = s
        common = [r for r, v in sorted(by_rep.items())
                  if "lrs" in v and "pdftex" in v]
        if not common:
            report["cases"][case] = {"error": "no complete pair", "pass": False}
            all_cases_ok = False
            continue
        rep = common[-1]
        lrs_s = by_rep[rep]["lrs"]
        pdf_s = by_rep[rep]["pdftex"]
        lrs_dir = Path(lrs_s["cwd"])
        pdf_dir = Path(pdf_s["cwd"])
        rec = {
            "rep": rep,
            "lrs": {k: lrs_s[k] for k in
                    ("exit", "wall_ns", "log_error_lines", "count_marker",
                     "pdf_bytes", "cmd")},
            "pdftex": {k: pdf_s[k] for k in
                       ("exit", "wall_ns", "log_error_lines", "count_marker",
                        "pdf_bytes", "cmd")},
            "count_markers_equal": lrs_s["count_marker"] == pdf_s["count_marker"],
            "aux": aux_compare(lrs_dir, pdf_dir, job),
        }
        ours_pdf = lrs_dir / f"{job}.pdf"
        oracle_pdf = pdf_dir / f"{job}.pdf"
        rec["pdf"] = (compare_pdf(ours_pdf, oracle_pdf)
                      if ours_pdf.exists() and oracle_pdf.exists() else None)
        report["cases"][case] = rec
        pdf_ok = rec["pdf"] and rec["pdf"]["gate_exit"] == 0
        case_ok = (
            lrs_s["exit"] == 0 and pdf_s["exit"] == 0
            and not lrs_s["log_error_lines"] and not pdf_s["log_error_lines"]
            and rec["count_markers_equal"]
            and all(v["equal"] for v in rec["aux"].values())
            and (rec["pdf"] is None or (
                rec["pdf"]["gate_exit"] == 0 and rec["pdf"]["text_equal"]
                and rec["pdf"]["fonts_equal"]
                and rec["pdf"]["tounicode_equal"])))
        rec["pass"] = case_ok
        all_cases_ok = all_cases_ok and case_ok
        print(f"verified {case}: rep={rep} exit={lrs_s['exit']}/{pdf_s['exit']} "
              f"errors={lrs_s['log_error_lines'] + pdf_s['log_error_lines']} "
              f"pdf_gate={'yes' if pdf_ok else 'none/fail'} "
              f"fonts={rec['pdf']['fonts_equal'] if rec['pdf'] else 'n/a'} "
              f"cmap={rec['pdf']['tounicode_equal'] if rec['pdf'] else 'n/a'} "
              f"aux={all(v['equal'] for v in rec['aux'].values())}",
              flush=True)

    # Two-pass gx: same source, fresh directories, identical assets.
    base = OUT / "gx-two-pass"
    if base.exists():
        shutil.rmtree(base)
    rec = {"passes": {}, "aux": None, "pdf": None}
    for engine in ("lrs", "pdftex"):
        d = base / engine
        d.mkdir(parents=True)
        for f in [FIX / "gx-article.tex", *sorted((FIX / "gx-assets").iterdir())]:
            shutil.copy2(f, d / f.name)
        passes = []
        for p in (1, 2):
            passes.append(run(engine, d, "gx-article", "gx-article.tex"))
        rec["passes"][engine] = passes
    rec["aux"] = aux_compare(base / "lrs", base / "pdftex", "gx-article")
    rec["pdf"] = compare_pdf(base / "lrs/gx-article.pdf",
                             base / "pdftex/gx-article.pdf")
    report["gx_two_pass"] = rec
    print("gx two-pass:",
          {k: v["equal"] for k, v in rec["aux"].items()},
          "pdf_gate=", rec["pdf"]["gate_exit"] == 0,
          "fonts=", rec["pdf"]["fonts_equal"],
          "cmap=", rec["pdf"]["tounicode_equal"], flush=True)

    # Genuine-format feature status probe.
    base = OUT / "status-probe"
    if base.exists():
        shutil.rmtree(base)
    probe = HERE / "status-probe.tex"
    probe_rec = {"cmd": {}, "runs": {}}
    for engine in ("lrs", "pdftex"):
        d = base / engine
        d.mkdir(parents=True)
        shutil.copy2(probe, d / probe.name)
        probe_rec["runs"][engine] = run(
            engine, d, "status-probe", "status-probe.tex")
        probe_rec["cmd"][engine] = probe_rec["runs"][engine]["cmd"]
    lrs_status = probe_rec["runs"]["lrs"]["status_lines"]
    pdf_status = probe_rec["runs"]["pdftex"]["status_lines"]
    probe_rec["lines_equal"] = lrs_status == pdf_status
    probe_rec["lines"] = lrs_status
    probe_rec["both_zero_exit"] = (
        probe_rec["runs"]["lrs"]["exit"] == 0
        and probe_rec["runs"]["pdftex"]["exit"] == 0)
    probe_rec["both_no_errors"] = (
        not probe_rec["runs"]["lrs"]["log_error_lines"]
        and not probe_rec["runs"]["pdftex"]["log_error_lines"])
    report["status_probe"] = probe_rec
    print("status probe: exit=", probe_rec["both_zero_exit"],
          "errors_clean=", probe_rec["both_no_errors"],
          "lines_equal=", probe_rec["lines_equal"],
          f"({len(lrs_status)} STATUS lines)", flush=True)

    # Hash preservation after measurement.
    retained_debug = Path(
        "/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm")
    for name, path in [
        ("lrs_binary", LRS), ("lrs_format", LRS_FMT),
        ("pdftex_binary", PDFTEX), ("pdftex_format", PDFTEX_FMT),
        ("retained_debug_binary", retained_debug),
    ]:
        report["hashes_after"][name] = {
            "path": str(path),
            "exists": path.exists(),
            "bytes": path.stat().st_size if path.exists() else None,
            "sha256": sha256(path) if path.exists() else None,
        }
    report["hashes_after"]["retained_debug_expected_sha256"] = (
        "fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c")
    report["hashes_after"]["retained_debug_matches_expected"] = (
        report["hashes_after"]["retained_debug_binary"]["sha256"]
        == report["hashes_after"]["retained_debug_expected_sha256"])
    report["hashes_after"]["git_head"] = subprocess.check_output(
        ["git", "-C", str(WORKTREE), "rev-parse", "HEAD"], text=True).strip()
    report["hashes_after"]["git_status_porcelain"] = subprocess.check_output(
        ["git", "-C", str(WORKTREE), "status", "--porcelain"], text=True)
    (OUT / "verification-baseline.json").write_text(json.dumps(report, indent=2))

    ok = all_cases_ok
    if not all(v["equal"] for k, v in report["gx_two_pass"]["aux"].items()):
        ok = False
    if not (report["gx_two_pass"]["pdf"]["gate_exit"] == 0
            and report["gx_two_pass"]["pdf"]["fonts_equal"]
            and report["gx_two_pass"]["pdf"]["tounicode_equal"]):
        ok = False
    if not (probe_rec["lines_equal"] and probe_rec["both_zero_exit"]
            and probe_rec["both_no_errors"]):
        ok = False
    if report["meta"]["tree_digest_stable"] is not True:
        ok = False
    if report["hashes_after"]["lrs_binary"]["sha256"] != report["meta"]["lrs_binary_sha256"]:
        ok = False
    if report["hashes_after"]["lrs_format"]["sha256"] != report["meta"]["lrs_format_sha256"]:
        ok = False
    if not report["hashes_after"]["retained_debug_matches_expected"]:
        ok = False
    report["all_pass"] = ok
    (OUT / "verification-baseline.json").write_text(json.dumps(report, indent=2))
    print("ALL_PASS" if ok else "FAIL", flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
