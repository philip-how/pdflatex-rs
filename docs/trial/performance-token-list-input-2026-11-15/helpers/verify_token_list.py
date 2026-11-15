#!/usr/bin/env python3
"""Untimed verification for the token-list fast-path experiment.

The production change was reverted after the measured primary campaign failed
the predeclared KEEP rule.  This helper verifies the retained candidate
evidence: every campaign record is valid; candidate and baseline outputs are
byte/aux identical; the candidate still matches fresh pdfTeX on representative
documents through the public strict gate; real aux is converged; the status
probe and two-pass gx agree; and the final source/binary pins are stable.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import fitz

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location(
    "bench", HERE / "bench_token_list.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

CACHE = Path(os.environ.get(
    "TOKEN_LIST_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-token-list-input-2026-11-15")))
RUN_ID = os.environ.get("BENCH_RUN_ID", "primary-2026-11-15T0807Z")
RAW = CACHE / "bench" / RUN_ID / "raw/raw.json"
OUT = CACHE / "verification" / RUN_ID
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
PDF_VERIFY = ROOT / "scripts/pdf-verify.py"
CPU = 3
AUX_SUFFIXES = bench.AUX_SUFFIXES
FIXED_EXPECTED = {
    "hello": "cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea",
    "long": "108994398ceca2ad574db8992b801b6a1daccc22e5eeb2ca0e12307f0f3484e6",
    "gx": "a8e6df63264f070014eb38a13810278f31b98decbef891802cd773f35234ff19",
}
REAL_EXPECTED = {
    "arxiv-2611.14493": {
        "pages": 10,
        "candidate_sha256":
            "8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f",
        "candidate_bytes": 585407,
        "reference_sha256":
            "8990b4254559772f39412e313105ec545abb895e5dbca86c3c99d191a8958ea6",
        "reference_bytes": 577493,
    },
    "arxiv-2401.02010": {
        "pages": 27,
        "candidate_sha256":
            "f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139",
        "candidate_bytes": 389815,
        "reference_sha256":
            "7d66687a4a648faada7fea62f18704ed3874ec707ac16574768255c8ff99bf4c",
        "reference_bytes": 389941,
    },
}


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def cmd_for(engine: str, job: str, source: str) -> list[str]:
    exe = PDFTEX if engine == "pdftex" else bench.NEW
    fmt = PDFTEX_FMT if engine == "pdftex" else bench.FMT
    return [str(exe), "-interaction=batchmode", "-no-shell-escape",
            f"-fmt={fmt}", f"-jobname={job}", "-progname=pdflatex", source]


def run(engine: str, cwd: Path, job: str, source: str) -> dict:
    p = subprocess.run(cmd_for(engine, job, source), cwd=cwd,
                       env=bench.child_env(), stdin=subprocess.DEVNULL,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                       preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    log = cwd / f"{job}.log"
    text = log.read_text(errors="replace") if log.exists() else ""
    return {
        "cmd": cmd_for(engine, job, source), "cwd": str(cwd),
        "exit": p.returncode,
        "log": str(log) if log.exists() else None,
        "log_errors": [ln for ln in text.splitlines()
                       if ln.startswith("!")],
        "status_lines": [ln for ln in text.splitlines()
                         if "STATUS-" in ln],
    }


def aux_records(d: Path) -> dict:
    out = {}
    for suffix in AUX_SUFFIXES:
        out[suffix] = [
            {"name": p.name, "bytes": p.stat().st_size, "sha256": sha256(p)}
            for p in sorted(d.iterdir())
            if p.is_file() and p.suffix == suffix
        ]
    return out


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


def compare_pdf(ours: Path, oracle: Path, strict: bool = True) -> dict:
    gate = None
    if strict:
        gate = subprocess.run([sys.executable, str(PDF_VERIFY), str(ours),
                               str(oracle)], text=True,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    a, b = fitz.open(ours), fitz.open(oracle)
    n = min(a.page_count, b.page_count)
    text_equal = all(a[i].get_text() == b[i].get_text() for i in range(n))
    fa, ca = font_inventory(a)
    fb, cb = font_inventory(b)
    rec = {
        "ours": str(ours), "oracle": str(oracle),
        "ours_pages": a.page_count, "oracle_pages": b.page_count,
        "ours_bytes": ours.stat().st_size, "oracle_bytes": oracle.stat().st_size,
        "ours_sha256": sha256(ours), "oracle_sha256": sha256(oracle),
        "gate_exit": gate.returncode if gate else None,
        "gate_stdout": gate.stdout.strip() if gate else None,
        "gate_stderr": gate.stderr.strip() if gate else None,
        "text_equal": text_equal, "fonts_equal": fa == fb,
        "tounicode_equal": ca == cb,
    }
    a.close()
    b.close()
    return rec


def oracle_dir(case: str, fixture: str | None, assets: list[str]) -> Path:
    d = OUT / "oracle" / case
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    bench.copy_inputs(case, fixture, assets, d)
    return d


def main() -> int:
    data = json.loads(RAW.read_text())
    OUT.mkdir(parents=True, exist_ok=True)
    report = {"raw": str(RAW), "meta": data["meta"], "cases": {},
              "oracle_comparisons": {}, "gx_two_pass": None,
              "status_probe": None, "hashes_after": {}, "failures": []}

    def fail(ok: bool, msg: str) -> None:
        if not ok:
            report["failures"].append(msg)

    fail(not data["failures"], f"benchmark failures: {data['failures']}")
    fail(data["meta"]["source_tree_stable"] is True,
         "source tree digest changed during timing")
    fail(data["meta"]["pins_stable"] is True,
         "frozen pin changed during timing")

    for case, entry in data["cases"].items():
        expected_pages = entry["config"]["expected_pages"]
        rec = {"pass": True, "all_records": 0, "warmups": len(entry["warmups"]),
               "samples": len(entry["samples"]), "pdf_new_equals_base": None,
               "aux_new_equals_base": None, "fixed_hash": None,
               "real_candidate": None, "all_new_pdf_hashes": None}
        all_records = entry["warmups"] + entry["samples"]
        rec["all_records"] = len(all_records)
        for s in all_records:
            tag = f"{case}/{s['engine']}/{s['phase']}r{s['rep']}"
            fail(s["invalid_reason"] is None, f"{tag}: {s['invalid_reason']}")
            fail(s["exit"] == 0, f"{tag}: exit {s['exit']}")
            fail(not s["log_errors"], f"{tag}: TeX errors")
            if expected_pages is not None:
                fail(s["pages"] == expected_pages,
                     f"{tag}: pages {s['pages']} != {expected_pages}")
            fail(s["pdf_open_error"] is None, f"{tag}: PDF open error")
        digests = sorted({s["input"]["tree_sha256"] for s in all_records})
        fail(len(digests) == 1, f"{case}: input seeds differ")
        fail(len(entry["warmups"]) == 4,
             f"{case}: warmup records {len(entry['warmups'])} != 4")
        fail(len(entry["samples"]) == 14,
             f"{case}: timed records {len(entry['samples'])} != 14")
        for engine in ("base", "new"):
            fail([s["rep"] for s in entry["samples"] if s["engine"] == engine]
                 == [0, 1, 2, 3, 4, 5, 6],
                 f"{case}: {engine} timed reps incomplete")
        for rep in range(7):
            pair = {s["engine"]: s for s in entry["samples"]
                    if s["rep"] == rep}
            fail(set(pair) == {"base", "new"}, f"{case}: pair {rep} missing")
            want = "base" if rep % 2 == 0 else "new"
            fail(pair.get(want, {}).get("order", rep % 2) == rep % 2,
                 f"{case}: order label at rep {rep}")
        new_hashes = {s["pdf_sha256"] for s in entry["samples"]
                      if s["engine"] == "new" and s["pdf_sha256"]}
        base_hashes = {s["pdf_sha256"] for s in entry["samples"]
                       if s["engine"] == "base" and s["pdf_sha256"]}
        rec["all_new_pdf_hashes"] = sorted(new_hashes)
        rec["pdf_new_equals_base"] = new_hashes == base_hashes
        fail(rec["pdf_new_equals_base"], f"{case}: new/base PDF bytes differ")
        aux_equal = True
        for rep in range(7):
            pair = {s["engine"]: s for s in entry["samples"]
                    if s["rep"] == rep}
            aux_equal = aux_equal and (pair["new"]["aux_after"]
                                       == pair["base"]["aux_after"])
        rec["aux_new_equals_base"] = aux_equal
        fail(aux_equal, f"{case}: new/base aux differs")
        if case in FIXED_EXPECTED:
            exp = FIXED_EXPECTED[case]
            observed = sorted(new_hashes)
            rec["fixed_hash"] = {"expected": exp, "observed": observed,
                                 "unchanged": observed == [exp]}
            fail(observed == [exp], f"{case}: fixed output hash changed")
        if case in REAL_EXPECTED:
            exp = REAL_EXPECTED[case]
            observed = sorted(new_hashes)
            rec["real_candidate"] = {
                "expected_sha256": exp["candidate_sha256"],
                "observed_sha256": observed,
                "expected_bytes": exp["candidate_bytes"],
                "observed_bytes": sorted(
                    {s["pdf_bytes"] for s in entry["samples"]
                     if s["engine"] == "new" and s["pdf_bytes"] is not None}),
                "equal": observed == [exp["candidate_sha256"]],
            }
            fail(rec["real_candidate"]["equal"],
                 f"{case}: candidate PDF differs from retained candidate")
        rec["pass"] = not any(f.startswith(case + ":")
                              for f in report["failures"])
        report["cases"][case] = rec
        print(f"verified {case}: records={len(all_records)} "
              f"pdf/base={rec['pdf_new_equals_base']} "
              f"aux/base={rec['aux_new_equals_base']} pass={rec['pass']}",
              flush=True)

    # Fresh pdfTeX oracle comparisons for representative actual PDFs.
    for case, fixture, assets, job, pages in [
        ("hello", "hello.tex", [], "hello", 1),
        ("long", "long.tex", [], "long", 55),
        ("gx", "gx-article.tex", ["gx-assets"], "gx-article", 1),
        ("arxiv-2611.14493", None, [], "main", 10),
        ("arxiv-2401.02010", None, [], "main", 27),
    ]:
        entry = data["cases"][case]
        latest = next(s for s in entry["samples"]
                      if s["engine"] == "new" and s["rep"] == 0)
        new_pdf = Path(latest["cwd"]) / f"{job}.pdf"
        base_pdf = Path(next(s for s in entry["samples"]
                             if s["engine"] == "base" and s["rep"] == 0)["cwd"]) / f"{job}.pdf"
        d = oracle_dir(case, fixture, assets)
        oracle_run = run("pdftex", d, job, fixture if fixture else "main.tex")
        fail(oracle_run["exit"] == 0, f"{case}: oracle exit {oracle_run['exit']}")
        fail(not oracle_run["log_errors"], f"{case}: oracle TeX errors")
        oracle_pdf = d / f"{job}.pdf"
        cmp_new = compare_pdf(new_pdf, oracle_pdf)
        cmp_base = compare_pdf(base_pdf, oracle_pdf)
        rec = {"oracle_run": oracle_run, "new_vs_oracle": cmp_new,
               "base_vs_oracle": cmp_base,
               "aux_new_vs_oracle": None}
        fail(cmp_new["gate_exit"] == 0, f"{case}: strict new-vs-oracle gate")
        fail(cmp_new["text_equal"], f"{case}: new-vs-oracle text differs")
        fail(cmp_new["fonts_equal"], f"{case}: new-vs-oracle fonts differ")
        fail(cmp_new["tounicode_equal"],
             f"{case}: new-vs-oracle ToUnicode/CMap differs")
        fail(cmp_new["ours_pages"] == pages,
             f"{case}: new pages {cmp_new['ours_pages']}")
        fail(cmp_new["oracle_pages"] == pages,
             f"{case}: oracle pages {cmp_new['oracle_pages']}")
        fail(cmp_base["gate_exit"] == 0, f"{case}: strict base-vs-oracle gate")
        aux_new = aux_records(Path(latest["cwd"]))
        aux_oracle = aux_records(d)
        rec["aux_new_vs_oracle"] = {
            suffix: aux_new[suffix] == aux_oracle[suffix]
            for suffix in AUX_SUFFIXES
        }
        fail(all(rec["aux_new_vs_oracle"].values()),
             f"{case}: new/oracle aux differs")
        if case in REAL_EXPECTED:
            exp = REAL_EXPECTED[case]
            fail(cmp_new["oracle_sha256"] == exp["reference_sha256"],
                 f"{case}: oracle PDF differs from locked reference")
            fail(cmp_new["oracle_bytes"] == exp["reference_bytes"],
                 f"{case}: oracle PDF bytes differ from locked reference")
        report["oracle_comparisons"][case] = rec
        print(f"oracle {case}: strict={cmp_new['gate_exit']} "
              f"pages={cmp_new['ours_pages']}/{cmp_new['oracle_pages']} "
              f"aux={all(rec['aux_new_vs_oracle'].values())}", flush=True)

    # Two-pass gx: candidate and pdfTeX, fresh directories.
    base = OUT / "gx-two-pass"
    if base.exists():
        shutil.rmtree(base)
    rec = {"passes": {}, "aux": None, "pdf": None}
    for engine in ("new", "pdftex"):
        d = base / engine
        d.mkdir(parents=True)
        for f in [bench.FIX / "gx-article.tex",
                  *sorted((bench.FIX / "gx-assets").iterdir())]:
            shutil.copy2(f, d / f.name)
        rec["passes"][engine] = [
            run(engine, d, "gx-article", "gx-article.tex") for _ in (1, 2)]
    rec["aux"] = {
        suffix: aux_records(base / "new")[suffix]
        == aux_records(base / "pdftex")[suffix]
        for suffix in AUX_SUFFIXES
    }
    rec["pdf"] = compare_pdf(base / "new/gx-article.pdf",
                             base / "pdftex/gx-article.pdf")
    rec["pass"] = (
        all(rec["aux"].values())
        and all(not p["log_errors"] and p["exit"] == 0
                for v in rec["passes"].values() for p in v)
        and rec["pdf"]["gate_exit"] == 0
        and rec["pdf"]["text_equal"] and rec["pdf"]["fonts_equal"]
        and rec["pdf"]["tounicode_equal"])
    report["gx_two_pass"] = rec
    fail(rec["pass"], "gx two-pass failed")
    print("gx two-pass:", rec["pass"], flush=True)

    # Genuine-format status probe.
    base = OUT / "status-probe"
    if base.exists():
        shutil.rmtree(base)
    probe = HERE / "status-probe.tex"
    probe_rec = {"cmd": {}, "runs": {}}
    for engine in ("new", "pdftex"):
        d = base / engine
        d.mkdir(parents=True)
        shutil.copy2(probe, d / probe.name)
        probe_rec["runs"][engine] = run(
            engine, d, "status-probe", "status-probe.tex")
        probe_rec["cmd"][engine] = probe_rec["runs"][engine]["cmd"]
    new_status = probe_rec["runs"]["new"]["status_lines"]
    pdf_status = probe_rec["runs"]["pdftex"]["status_lines"]
    probe_rec["lines_equal"] = new_status == pdf_status
    probe_rec["lines"] = new_status
    probe_rec["marker_count"] = sum(ln.count("STATUS-") for ln in new_status)
    probe_rec["both_zero_exit"] = all(
        v["exit"] == 0 for v in probe_rec["runs"].values())
    probe_rec["both_no_errors"] = all(
        not v["log_errors"] for v in probe_rec["runs"].values())
    probe_rec["pass"] = (probe_rec["lines_equal"]
                         and probe_rec["both_zero_exit"]
                         and probe_rec["both_no_errors"]
                         and probe_rec["marker_count"] == 11)
    report["status_probe"] = probe_rec
    fail(probe_rec["pass"], "status probe failed")
    print("status probe:", probe_rec["marker_count"],
          probe_rec["lines_equal"], flush=True)

    # Final pins and source state (production intentionally reverted).
    for name, path, expected in [
        ("base", bench.BASE, bench.PINS["base_sha256"]),
        ("format", bench.FMT, bench.PINS["format_sha256"]),
        ("candidate", bench.NEW,
         "c7743c12cc293e75abb86f3efc475f0104d4822a87304697b307e474c3aaf773"),
        ("pdftex", PDFTEX.resolve(),
         "1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b"),
        ("pdftex_format", PDFTEX_FMT,
         "4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946"),
    ]:
        observed = sha256(path) if path.exists() else None
        report["hashes_after"][name] = {
            "path": str(path), "exists": path.exists(),
            "bytes": path.stat().st_size if path.exists() else None,
            "observed_sha256": observed, "expected_sha256": expected,
            "equal": observed == expected,
        }
        fail(observed == expected, f"pin changed: {name}")
    status = subprocess.check_output(
        ["git", "-C", str(ROOT), "status", "--porcelain",
         "--", "crates", "scripts", "bench", "Cargo.toml", "Cargo.lock",
         "vendor", ".cargo"], text=True).strip()
    report["source_status_porcelain"] = status
    fail(status == "", f"production source not reverted: {status}")
    report["all_pass"] = not report["failures"]
    (OUT / "verification.json").write_text(json.dumps(report, indent=2))
    print("ALL_PASS" if report["all_pass"] else "FAIL", flush=True)
    if report["failures"]:
        for failure in report["failures"]:
            print("FAILURE:", failure, file=sys.stderr)
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
