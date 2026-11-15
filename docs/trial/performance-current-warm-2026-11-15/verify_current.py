#!/usr/bin/env python3
"""Validate the 2026-11-15 current warm-compile measurements.

All checks run outside timed samples: every accepted sample exit/log/page
check, identical input seeds, full auxiliary-suffix key union, public strict
PDF gate, text/font/CMap equality, exact real-case candidate/reference PDF
hashes, fixed-output continuity, two-pass gx, genuine-format status probe and
post-run pin/source checks.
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
ROOT = HERE.parents[2]
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CACHE = Path(os.environ.get(
    "CURRENT_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-current-warm-2026-11-15")))
RAW = CACHE / "raw/raw-current.json"
OUT = CACHE / "verification"
RUNS = CACHE / "verify-runs"
LRS = Path(os.environ.get(
    "LRS_VM",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "perf-current-warm-2026-11-15-target/release/lrs-vm"))
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
CORPUS = Path(os.environ.get(
    "CORPUS_SNAPSHOT",
    str(Path.home() / ".cache/latex-rs-build-tmp/"
        "corpus-current-108-readiness-2026-11-13")))
PDF_VERIFY = ROOT / "scripts/pdf-verify.py"
CPU = 3
AUX_SUFFIXES = (".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot",
                ".nav", ".out", ".snm", ".toc")
FIXED_EXPECTED = {
    "hello": "cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea",
    "long": "108994398ceca2ad574db8992b801b6a1daccc22e5eeb2ca0e12307f0f3484e6",
    "gx": "a8e6df63264f070014eb38a13810278f31b98decbef891802cd773f35234ff19",
}
REAL_EXPECTED = {
    "arxiv-2611.14493": {
        "pages": 10,
        "candidate_sha256": "8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f",
        "candidate_bytes": 585407,
        "reference_sha256": "8990b4254559772f39412e313105ec545abb895e5dbca86c3c99d191a8958ea6",
        "reference_bytes": 577493,
        "aux": ("main.aux", "main.bbl", "main.out"),
    },
    "arxiv-2401.02010": {
        "pages": 27,
        "candidate_sha256": "f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139",
        "candidate_bytes": 389815,
        "reference_sha256": "7d66687a4a648faada7fea62f18704ed3874ec707ac16574768255c8ff99bf4c",
        "reference_bytes": 389941,
        "aux": ("main.aux",),
    },
}
PINS = {
    "lrs_format_sha256":
        "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
    "lrs_format_bytes": 11326570,
    "pdftex_sha256":
        "1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b",
    "pdftex_format_sha256":
        "4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946",
}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def child_env() -> dict:
    env = os.environ.copy()
    env.update({
        "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
    })
    return env


def cmd_for(engine: str, cwd: Path, job: str, source: str) -> list[str]:
    if engine == "lrs":
        return [str(LRS), "-interaction=batchmode", "-no-shell-escape",
                f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
                source]
    return [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
            f"-fmt={PDFTEX_FMT}", f"-jobname={job}", "-progname=pdflatex",
            source]


def run(engine: str, cwd: Path, job: str, source: str) -> dict:
    t0 = time.perf_counter_ns()
    p = subprocess.run(cmd_for(engine, cwd, job, source), cwd=cwd,
                       env=child_env(), stdin=subprocess.DEVNULL,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                       preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    log = cwd / f"{job}.log"
    log_text = log.read_text(errors="replace") if log.exists() else ""
    return {
        "cmd": cmd_for(engine, cwd, job, source), "cwd": str(cwd),
        "exit": p.returncode,
        "wall_ms": (time.perf_counter_ns() - t0) / 1e6,
        "log": str(log) if log.exists() else None,
        "log_errors": [ln for ln in log_text.splitlines()
                       if ln.startswith("!")],
        "status_lines": [ln for ln in log_text.splitlines()
                         if "STATUS-" in ln],
    }


def font_inventory(doc: fitz.Document) -> tuple[set, dict]:
    fonts, tounicode = set(), {}
    for page in doc:
        for f in page.get_fonts(full=True):
            xref, ext, ftype, basefont, _name, encoding = f[:6]
            base = basefont.split("+")[-1]
            fonts.add((base, ext, ftype, encoding))
            kind, value = doc.xref_get_key(xref, "ToUnicode")
            tounicode[base] = (
                doc.xref_stream(int(value.split()[0])).decode("latin1")
                if kind == "xref" else None)
    return fonts, tounicode


def compare_pdf(ours: Path, oracle: Path) -> dict:
    gate = subprocess.run([sys.executable, str(PDF_VERIFY), str(ours),
                           str(oracle)], text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE)
    a, b = fitz.open(ours), fitz.open(oracle)
    n = min(a.page_count, b.page_count)
    text_equal = all(a[i].get_text() == b[i].get_text() for i in range(n))
    fa, ca = font_inventory(a)
    fb, cb = font_inventory(b)
    return {
        "ours": str(ours), "oracle": str(oracle),
        "ours_pages": a.page_count, "oracle_pages": b.page_count,
        "ours_bytes": ours.stat().st_size, "oracle_bytes": oracle.stat().st_size,
        "ours_sha256": sha256(ours), "oracle_sha256": sha256(oracle),
        "gate_exit": gate.returncode,
        "gate_stdout": gate.stdout.strip(),
        "gate_stderr": gate.stderr.strip(),
        "text_equal": text_equal, "fonts_equal": fa == fb,
        "tounicode_equal": ca == cb,
    }


def aux_equal(a: dict, b: dict) -> dict:
    out = {}
    for suffix in AUX_SUFFIXES:
        out[suffix] = a.get(suffix, []) == b.get(suffix, [])
    return out


def input_digest(sample: dict) -> str:
    h = hashlib.sha256()
    for rel, v in sorted(sample["input"]["files"].items()):
        h.update(os.fsencode(rel))
        h.update(b"\0")
        h.update(v["sha256"].encode())
        h.update(b"\n")
    return h.hexdigest()


def fail_if(report: dict, ok: bool, msg: str) -> None:
    if not ok:
        report.setdefault("failures", []).append(msg)


def main() -> int:
    data = json.loads(RAW.read_text())
    OUT.mkdir(parents=True, exist_ok=True)
    report = {"raw": str(RAW), "meta": data["meta"], "cases": {},
              "gx_two_pass": None, "status_probe": None,
              "hashes_after": {}, "failures": []}
    by_case_attempts = {}
    for a in data["attempts"]:
        by_case_attempts.setdefault(a["case"], []).append(a)
    for case, entry in data["cases"].items():
        rec = {"pass": True, "accepted": {}, "attempts": {},
               "fixed_hash": None}
        attempts = by_case_attempts.get(case, [])
        accepted = {eng: sorted([s for s in entry["samples"]
                                 if s["engine"] == eng
                                 and not s["discard"]
                                 and not s["timed_out"]],
                                key=lambda s: s["rep"])
                    for eng in ("lrs", "pdftex")}
        rec["accepted"] = {k: len(v) for k, v in accepted.items()}
        rec["attempts"] = {
            "total": len(attempts),
            "discarded": sum(1 for a in attempts if a["discard"]),
            "fatal": sum(1 for a in attempts if a["fatal"]),
        }
        fail_if(report, len(accepted["lrs"]) == entry["config"]["reps"],
                f"{case}: accepted lrs {len(accepted['lrs'])}")
        fail_if(report, len(accepted["pdftex"]) == entry["config"]["reps"],
                f"{case}: accepted pdftex {len(accepted['pdftex'])}")
        digests = {input_digest(a) for a in attempts}
        rec["input_tree_sha256"] = sorted(digests)
        fail_if(report, len(digests) == 1,
                f"{case}: input seeds differ across attempts")
        for eng, samples in accepted.items():
            for s in samples:
                fail_if(report, s["exit"] == 0,
                        f"{case}/{eng}/r{s['rep']}: exit {s['exit']}")
                fail_if(report, not s["log_errors"],
                        f"{case}/{eng}/r{s['rep']}: TeX errors")
                if entry["config"]["expected_pages"] is not None:
                    fail_if(report,
                            s["pages"] == entry["config"]["expected_pages"],
                            f"{case}/{eng}/r{s['rep']}: pages {s['pages']}")
        by_rep = {}
        for s in accepted["lrs"] + accepted["pdftex"]:
            by_rep.setdefault(s["rep"], {})[s["engine"]] = s
        complete = [r for r, v in sorted(by_rep.items())
                    if "lrs" in v and "pdftex" in v]
        if not complete:
            rec["pass"] = False
            report["failures"].append(f"{case}: no complete pair")
            report["cases"][case] = rec
            continue
        rep = complete[-1]
        lrs_s = by_rep[rep]["lrs"]
        pdf_s = by_rep[rep]["pdftex"]
        lrs_dir = Path(lrs_s["cwd"])
        pdf_dir = Path(pdf_s["cwd"])
        job = entry["config"]["job"]
        expected_pages = entry["config"]["expected_pages"]
        rec["rep"] = rep
        rec["lrs"] = {k: lrs_s[k] for k in
                      ("exit", "wall_ns", "log_errors", "count_marker",
                       "pdf_bytes", "pdf_sha256", "pages", "cmd")}
        rec["pdftex"] = {k: pdf_s[k] for k in
                         ("exit", "wall_ns", "log_errors", "count_marker",
                          "pdf_bytes", "pdf_sha256", "pages", "cmd")}
        rec["count_markers_equal"] = (
            lrs_s["count_marker"] == pdf_s["count_marker"])
        fail_if(report, rec["count_markers_equal"],
                f"{case}: COUNT markers differ")
        if expected_pages is not None:
            ours = lrs_dir / f"{job}.pdf"
            oracle = pdf_dir / f"{job}.pdf"
            rec["pdf_vs_pdftex"] = compare_pdf(ours, oracle)
            ok = (rec["pdf_vs_pdftex"]["gate_exit"] == 0
                  and rec["pdf_vs_pdftex"]["text_equal"]
                  and rec["pdf_vs_pdftex"]["fonts_equal"]
                  and rec["pdf_vs_pdftex"]["tounicode_equal"]
                  and rec["pdf_vs_pdftex"]["ours_pages"] == expected_pages
                  and rec["pdf_vs_pdftex"]["oracle_pages"] == expected_pages)
            fail_if(report, ok, f"{case}: strict gate/font/CMap failed")
            if case in FIXED_EXPECTED:
                rec["fixed_hash"] = {
                    "expected": FIXED_EXPECTED[case],
                    "observed": rec["pdf_vs_pdftex"]["ours_sha256"],
                    "unchanged": (rec["pdf_vs_pdftex"]["ours_sha256"]
                                  == FIXED_EXPECTED[case]),
                }
                # A changed fixed output is reported, not silently replaced.
                fail_if(report, rec["fixed_hash"]["unchanged"],
                        f"{case}: fixed output hash changed")
            if case in REAL_EXPECTED:
                exp = REAL_EXPECTED[case]
                rec["real_candidate"] = {
                    "expected_sha256": exp["candidate_sha256"],
                    "observed_sha256": rec["pdf_vs_pdftex"]["ours_sha256"],
                    "expected_bytes": exp["candidate_bytes"],
                    "observed_bytes": rec["pdf_vs_pdftex"]["ours_bytes"],
                    "equal": (rec["pdf_vs_pdftex"]["ours_sha256"]
                              == exp["candidate_sha256"]),
                }
                rec["real_reference"] = {
                    "expected_sha256": exp["reference_sha256"],
                    "observed_sha256": rec["pdf_vs_pdftex"]["oracle_sha256"],
                    "expected_bytes": exp["reference_bytes"],
                    "observed_bytes": rec["pdf_vs_pdftex"]["oracle_bytes"],
                    "equal": (rec["pdf_vs_pdftex"]["oracle_sha256"]
                              == exp["reference_sha256"]),
                }
                fail_if(report, rec["real_candidate"]["equal"],
                        f"{case}: lrs PDF differs from retained candidate")
                fail_if(report, rec["real_reference"]["equal"],
                        f"{case}: pdfTeX PDF differs from locked reference")
                aux_ok = True
                for name in exp["aux"]:
                    inp = lrs_s["input"]["files"].get(name)
                    after = lrs_s["aux_after"].get(Path(name).suffix, [])
                    found = next((x for x in after if x["name"] == name), None)
                    aux_ok = aux_ok and inp is not None and found is not None
                    aux_ok = aux_ok and found["sha256"] == inp["sha256"]
                rec["real_aux_converged"] = aux_ok
                rec["real_aux_input_keys"] = sorted(
                    {Path(n).suffix for n in exp["aux"]})
                rec["real_aux_after_keys"] = sorted(
                    {suf for suf, v in lrs_s["aux_after"].items() if v})
                fail_if(report, aux_ok, f"{case}: lrs aux did not converge")
                pdf_aux_ok = True
                for name in exp["aux"]:
                    inp = pdf_s["input"]["files"].get(name)
                    after = pdf_s["aux_after"].get(Path(name).suffix, [])
                    found = next((x for x in after if x["name"] == name), None)
                    pdf_aux_ok = (pdf_aux_ok and inp is not None
                                  and found is not None
                                  and found["sha256"] == inp["sha256"])
                fail_if(report, pdf_aux_ok, f"{case}: pdfTeX aux did not converge")
                rec["aux_equal_lrs_pdftex"] = aux_equal(
                    lrs_s["aux_after"], pdf_s["aux_after"])
            else:
                rec["aux_equal_lrs_pdftex"] = aux_equal(
                    lrs_s["aux_after"], pdf_s["aux_after"])
                fail_if(report,
                        all(rec["aux_equal_lrs_pdftex"].values()),
                        f"{case}: aux suffix union differs")
        rec["all_accepted_pdf_hashes"] = sorted(
            {s["pdf_sha256"] for s in accepted["lrs"] if s["pdf_sha256"]})
        rec["all_accepted_aux_equal"] = all(
            aux_equal(s["aux_after"], accepted["lrs"][0]["aux_after"])
            == {k: True for k in AUX_SUFFIXES} for s in accepted["lrs"])
        fail_if(report, rec["all_accepted_aux_equal"],
                f"{case}: accepted aux outputs differ")
        rec["pass"] = not any(f.startswith(case + ":")
                              for f in report["failures"])
        report["cases"][case] = rec
        print(f"verified {case}: rep={rep} exit={lrs_s['exit']}/"
              f"{pdf_s['exit']} errors="
              f"{len(lrs_s['log_errors']) + len(pdf_s['log_errors'])} "
              f"pdf_gate="
              f"{rec.get('pdf_vs_pdftex', {}).get('gate_exit', 'n/a')} "
              f"pass={rec['pass']}", flush=True)

    # Two-pass gx: same source, fresh directories, identical assets.
    base = OUT / "gx-two-pass"
    if base.exists():
        shutil.rmtree(base)
    rec = {"passes": {}, "aux": None, "pdf": None}
    for engine in ("lrs", "pdftex"):
        d = base / engine
        d.mkdir(parents=True)
        for f in [FIX / "gx-article.tex",
                  *sorted((FIX / "gx-assets").iterdir())]:
            shutil.copy2(f, d / f.name)
        rec["passes"][engine] = [
            run(engine, d, "gx-article", "gx-article.tex") for _ in (1, 2)]
    rec["aux"] = aux_equal(
        {suf: [{"name": p.name, "bytes": p.stat().st_size, "sha256": sha256(p)}
               for p in sorted((base / "lrs").iterdir())
               if p.is_file() and p.suffix == suf]
         for suf in AUX_SUFFIXES},
        {suf: [{"name": p.name, "bytes": p.stat().st_size, "sha256": sha256(p)}
               for p in sorted((base / "pdftex").iterdir())
               if p.is_file() and p.suffix == suf]
         for suf in AUX_SUFFIXES})
    rec["pdf"] = compare_pdf(base / "lrs/gx-article.pdf",
                             base / "pdftex/gx-article.pdf")
    rec["pass"] = (all(rec["aux"].values())
                   and rec["pdf"]["gate_exit"] == 0
                   and rec["pdf"]["text_equal"]
                   and rec["pdf"]["fonts_equal"]
                   and rec["pdf"]["tounicode_equal"])
    report["gx_two_pass"] = rec
    fail_if(report, rec["pass"], "gx two-pass failed")
    print("gx two-pass:", {k: v for k, v in rec["aux"].items()},
          "pdf_gate=", rec["pdf"]["gate_exit"], flush=True)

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
    probe_rec["both_zero_exit"] = all(
        v["exit"] == 0 for v in probe_rec["runs"].values())
    probe_rec["both_no_errors"] = all(
        not v["log_errors"] for v in probe_rec["runs"].values())
    probe_rec["pass"] = (probe_rec["lines_equal"]
                         and probe_rec["both_zero_exit"]
                         and probe_rec["both_no_errors"])
    report["status_probe"] = probe_rec
    fail_if(report, probe_rec["pass"], "status probe failed")
    print("status probe: exit=", probe_rec["both_zero_exit"],
          "errors_clean=", probe_rec["both_no_errors"],
          "lines_equal=", probe_rec["lines_equal"],
          f"({len(lrs_status)} STATUS lines)", flush=True)

    # Post-run pins and source stability.
    for name, path, expected in [
        ("lrs_binary", LRS, data["meta"]["lrs_binary_sha256"]),
        ("lrs_format", LRS_FMT, PINS["lrs_format_sha256"]),
        ("pdftex_binary", PDFTEX.resolve(), PINS["pdftex_sha256"]),
        ("pdftex_format", PDFTEX_FMT, PINS["pdftex_format_sha256"]),
    ]:
        observed = sha256(path) if path.exists() else None
        report["hashes_after"][name] = {
            "path": str(path), "exists": path.exists(),
            "bytes": path.stat().st_size if path.exists() else None,
            "observed_sha256": observed, "expected_sha256": expected,
            "equal": observed == expected,
        }
        fail_if(report, observed == expected, f"pin changed: {name}")
    report["hashes_after"]["git_head"] = subprocess.check_output(
        ["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip()
    report["hashes_after"]["git_status_porcelain"] = subprocess.check_output(
        ["git", "-C", str(ROOT), "status", "--porcelain"], text=True)
    report["source_tree_stable"] = data["meta"].get("source_tree_stable")
    fail_if(report, report["source_tree_stable"] is True,
            "source tree digest changed during timing")
    report["all_pass"] = not report["failures"]
    (OUT / "verification-current.json").write_text(
        json.dumps(report, indent=2))
    print("ALL_PASS" if report["all_pass"] else "FAIL", flush=True)
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
