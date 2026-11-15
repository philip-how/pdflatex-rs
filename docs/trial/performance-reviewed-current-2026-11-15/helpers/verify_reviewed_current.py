#!/usr/bin/env python3
"""Untimed correctness verification for the reviewed-current campaign.

Runs after all timing.  Checks every retained warmup and timed sample,
strict per-page PDF gate, text/font/CMap equality, full auxiliary-suffix key
union, real-case convergence and locked PDF hashes, fixed output continuity,
two-pass gx, the genuine-format status probe, frozen pins and source stability.
No timed sample is produced here.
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
ROOT = HERE.parents[3]
FIX = ROOT / "docs/trial/benchmark-2026-11-11/fixtures"
CACHE = Path(os.environ.get(
    "REVIEWED_CACHE",
    str(Path.home() / ".cache/latex-rs-perf-reviewed-current-2026-11-15")))
RUN_ID = os.environ.get("BENCH_RUN_ID", "current-2026-11-15T0730Z")
BENCH = CACHE / "bench" / RUN_ID
RAW = BENCH / "raw/raw.json"
OUT = CACHE / "verification" / RUN_ID
LRS = Path(os.environ.get(
    "LRS_VM",
    "/home/philip/.cache/latex-rs-perf-csname-assembly-2026-11-15/"
    "bin/lrs-vm-candidate"))
LRS_FMT = Path(os.environ.get(
    "LRS_FMT",
    "/home/philip/.cache/latex-rs-build-tmp/"
    "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"))
PDFTEX = Path(os.environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(os.environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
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
PINS = {
    "lrs_sha256":
        "31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96",
    "lrs_format_sha256":
        "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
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
    env.pop("LD_PRELOAD", None)
    env.update({
        "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
        "TZ": "UTC", "LC_ALL": "C", "LANG": "C", "TMPDIR": "/var/tmp",
    })
    return env


def cmd_for(engine: str, job: str, source: str) -> list[str]:
    if engine == "lrs":
        return [str(LRS), "-interaction=batchmode", "-no-shell-escape",
                f"-fmt={LRS_FMT}", f"-jobname={job}", "-progname=pdflatex",
                source]
    return [str(PDFTEX), "-interaction=batchmode", "-no-shell-escape",
            f"-fmt={PDFTEX_FMT}", f"-jobname={job}", "-progname=pdflatex",
            source]


def run(engine: str, cwd: Path, job: str, source: str) -> dict:
    t0 = time.perf_counter_ns()
    p = subprocess.run(cmd_for(engine, job, source), cwd=cwd, env=child_env(),
                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                       stderr=subprocess.PIPE,
                       preexec_fn=lambda: os.sched_setaffinity(0, {CPU}))
    log = cwd / f"{job}.log"
    text = log.read_text(errors="replace") if log.exists() else ""
    return {
        "cmd": cmd_for(engine, job, source), "cwd": str(cwd),
        "exit": p.returncode, "wall_ms": (time.perf_counter_ns() - t0) / 1e6,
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


def compare_pdf(ours: Path, oracle: Path) -> dict:
    gate = subprocess.run([sys.executable, str(PDF_VERIFY), str(ours),
                           str(oracle)], text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE)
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
        "gate_exit": gate.returncode,
        "gate_stdout": gate.stdout.strip(), "gate_stderr": gate.stderr.strip(),
        "text_equal": text_equal, "fonts_equal": fa == fb,
        "tounicode_equal": ca == cb,
    }
    a.close()
    b.close()
    return rec


def input_digest(sample: dict) -> str:
    h = hashlib.sha256()
    for rel, v in sorted(sample["input"]["files"].items()):
        h.update(os.fsencode(rel))
        h.update(b"\0")
        h.update(v["sha256"].encode())
        h.update(b"\n")
    return h.hexdigest()


def main() -> int:
    data = json.loads(RAW.read_text())
    OUT.mkdir(parents=True, exist_ok=True)
    report = {"raw": str(RAW), "meta": data["meta"], "cases": {},
              "gx_two_pass": None, "status_probe": None,
              "hashes_after": {}, "failures": []}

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
               "samples": len(entry["samples"]),
               "input_tree_sha256": None, "pdf_vs_pdftex": None,
               "fixed_hash": None, "real_candidate": None,
               "real_reference": None, "aux_equal_lrs_pdftex": None,
               "all_accepted_pdf_hashes": None, "all_accepted_aux_equal": None}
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
        digests = sorted({input_digest(s) for s in all_records})
        rec["input_tree_sha256"] = digests
        fail(len(digests) == 1, f"{case}: input seeds differ")
        fail(len(entry["warmups"]) == 4,
             f"{case}: warmup records {len(entry['warmups'])} != 4")
        fail(len(entry["samples"]) == 14,
             f"{case}: timed records {len(entry['samples'])} != 14")
        fail([s["rep"] for s in entry["samples"]
              if s["engine"] == "lrs"] == [0, 1, 2, 3, 4, 5, 6],
             f"{case}: lrs timed reps incomplete")
        fail([s["rep"] for s in entry["samples"]
              if s["engine"] == "pdftex"] == [0, 1, 2, 3, 4, 5, 6],
             f"{case}: pdftex timed reps incomplete")
        for rep in range(7):
            pair = {s["engine"]: s for s in entry["samples"]
                    if s["rep"] == rep}
            fail(set(pair) == {"lrs", "pdftex"}, f"{case}: pair {rep} missing")
            want = "lrs" if rep % 2 == 0 else "pdftex"
            fail(pair.get(want, {}).get("order", rep % 2) == rep % 2,
                 f"{case}: order label at rep {rep}")
        by_rep = {}
        for s in entry["samples"]:
            by_rep.setdefault(s["rep"], {})[s["engine"]] = s
        rep = max(by_rep)
        lrs_s, pdf_s = by_rep[rep]["lrs"], by_rep[rep]["pdftex"]
        rec["rep"] = rep
        rec["lrs"] = {k: lrs_s[k] for k in
                      ("exit", "wall_ns", "log_errors", "count_marker",
                       "pdf_bytes", "pdf_sha256", "pages", "cmd")}
        rec["pdftex"] = {k: pdf_s[k] for k in
                         ("exit", "wall_ns", "log_errors", "count_marker",
                          "pdf_bytes", "pdf_sha256", "pages", "cmd")}
        fail(lrs_s["count_marker"] == pdf_s["count_marker"],
             f"{case}: COUNT markers differ")
        if expected_pages is not None:
            job = entry["config"]["job"]
            ours = Path(lrs_s["cwd"]) / f"{job}.pdf"
            oracle = Path(pdf_s["cwd"]) / f"{job}.pdf"
            rec["pdf_vs_pdftex"] = compare_pdf(ours, oracle)
            cmp = rec["pdf_vs_pdftex"]
            fail(cmp["gate_exit"] == 0, f"{case}: strict PDF gate failed")
            fail(cmp["text_equal"], f"{case}: text differs")
            fail(cmp["fonts_equal"], f"{case}: fonts differ")
            fail(cmp["tounicode_equal"], f"{case}: ToUnicode/CMap differs")
            fail(cmp["ours_pages"] == expected_pages,
                 f"{case}: lrs pages {cmp['ours_pages']}")
            fail(cmp["oracle_pages"] == expected_pages,
                 f"{case}: pdftex pages {cmp['oracle_pages']}")
        if case in FIXED_EXPECTED:
            exp = FIXED_EXPECTED[case]
            observed = rec["pdf_vs_pdftex"]["ours_sha256"]
            rec["fixed_hash"] = {"expected": exp, "observed": observed,
                                 "unchanged": observed == exp}
            fail(observed == exp, f"{case}: fixed output hash changed")
        if case in REAL_EXPECTED:
            exp = REAL_EXPECTED[case]
            cand = rec["pdf_vs_pdftex"]["ours_sha256"]
            ref = rec["pdf_vs_pdftex"]["oracle_sha256"]
            rec["real_candidate"] = {
                "expected_sha256": exp["candidate_sha256"],
                "observed_sha256": cand,
                "expected_bytes": exp["candidate_bytes"],
                "observed_bytes": rec["pdf_vs_pdftex"]["ours_bytes"],
                "equal": cand == exp["candidate_sha256"],
            }
            rec["real_reference"] = {
                "expected_sha256": exp["reference_sha256"],
                "observed_sha256": ref,
                "expected_bytes": exp["reference_bytes"],
                "observed_bytes": rec["pdf_vs_pdftex"]["oracle_bytes"],
                "equal": ref == exp["reference_sha256"],
            }
            fail(rec["real_candidate"]["equal"],
                 f"{case}: lrs PDF differs from retained candidate")
            fail(rec["real_reference"]["equal"],
                 f"{case}: pdfTeX PDF differs from locked reference")
            for engine, s in (("lrs", lrs_s), ("pdftex", pdf_s)):
                converged = True
                for name, inp in s["input"]["files"].items():
                    suffix = Path(name).suffix
                    if suffix not in AUX_SUFFIXES:
                        continue
                    found = next((x for x in s["aux_after"][suffix]
                                  if x["name"] == name), None)
                    converged = (converged and found is not None
                                 and found["sha256"] == inp["sha256"])
                rec[f"real_{engine}_aux_converged"] = converged
                fail(converged, f"{case}/{engine}: aux did not converge")
        rec["aux_equal_lrs_pdftex"] = {
            suffix: lrs_s["aux_after"][suffix] == pdf_s["aux_after"][suffix]
            for suffix in AUX_SUFFIXES
        }
        fail(all(rec["aux_equal_lrs_pdftex"].values()),
             f"{case}: aux suffix union differs")
        rec["all_accepted_pdf_hashes"] = sorted(
            {s["pdf_sha256"] for s in entry["samples"]
             if s["engine"] == "lrs" and s["pdf_sha256"]})
        fail(len(rec["all_accepted_pdf_hashes"]) <= 1,
             f"{case}: accepted lrs PDF hashes differ")
        first = next(s for s in entry["samples"] if s["engine"] == "lrs")
        rec["all_accepted_aux_equal"] = all(
            s["aux_after"] == first["aux_after"]
            for s in entry["samples"] if s["engine"] == "lrs")
        fail(rec["all_accepted_aux_equal"],
             f"{case}: accepted lrs aux differs")
        rec["pass"] = not any(f.startswith(case + ":")
                              for f in report["failures"])
        report["cases"][case] = rec
        print(f"verified {case}: warmups={len(entry['warmups'])} "
              f"samples={len(entry['samples'])} "
              f"pdf_gate={(rec.get('pdf_vs_pdftex') or {}).get('gate_exit', 'n/a')} "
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
    rec["aux"] = {
        suffix: aux_records(base / "lrs")[suffix]
        == aux_records(base / "pdftex")[suffix]
        for suffix in AUX_SUFFIXES
    }
    rec["pdf"] = compare_pdf(base / "lrs/gx-article.pdf",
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
    print("gx two-pass:", rec["aux"], "pdf_gate=", rec["pdf"]["gate_exit"],
          flush=True)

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
    probe_rec["marker_count"] = sum(ln.count("STATUS-") for ln in lrs_status)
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
    print("status probe:", probe_rec["both_zero_exit"],
          probe_rec["both_no_errors"], probe_rec["lines_equal"],
          probe_rec["marker_count"], flush=True)

    # Post-run pins and source stability.
    for name, path, expected in [
        ("lrs", LRS, PINS["lrs_sha256"]),
        ("lrs_format", LRS_FMT, PINS["lrs_format_sha256"]),
        ("pdftex", PDFTEX.resolve(), PINS["pdftex_sha256"]),
        ("pdftex_format", PDFTEX_FMT, PINS["pdftex_format_sha256"]),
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
    fail(status == "", f"source/scripts/bench/Cargo/vendor change: {status}")
    report["all_pass"] = not report["failures"]
    (OUT / "verification.json").write_text(json.dumps(report, indent=2))
    print("ALL_PASS" if report["all_pass"] else "FAIL", flush=True)
    if report["failures"]:
        for failure in report["failures"]:
            print("FAILURE:", failure, file=sys.stderr)
    return 0 if report["all_pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
