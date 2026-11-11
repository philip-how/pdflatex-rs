#!/usr/bin/env python3
"""Verify output parity for the benchmark's last fresh run of each case.

Uses PyMuPDF for page count, MediaBox, extracted text, font inventories,
ToUnicode/CMap presence, decompressed content streams and 144 dpi RGB rasters.
Also checks engine logs for TeX errors and runs a separate two-pass
graphicx/xcolor/hyperref build with byte comparison of aux/out.
"""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

import fitz

ROOT = Path(__import__("os").environ.get(
    "BENCH_ROOT", str(Path(__file__).resolve().parent)))
TAG = __import__("os").environ.get("BENCH_TAG", "")
RAW = ROOT / ("raw/raw-%s.json" % TAG if TAG else "raw/raw.json")
WORKTREE = Path(__import__("os").environ.get(
    "LRS_WORKTREE", "/home/philip/.t3/worktrees/latex-rs/t3-346ada0e"))
LRS = Path(__import__("os").environ.get(
    "LRS_VM", str(WORKTREE / "target/release/lrs-vm")))
LRS_FMT = Path(__import__("os").environ.get(
    "LRS_FMT", "/tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt"))
PDFTEX = Path(__import__("os").environ.get(
    "PDFTEX", "/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"))
PDFTEX_FMT = Path(__import__("os").environ.get(
    "PDFTEX_FMT",
    "/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"))
FIX = ROOT / "fixtures"
OUT = ROOT / (f"verification-{TAG}" if TAG else "verification")
CPU = 3

RASTER_PAGES = {
    "hello": None,
    "long": [0, 13, 27, 40, 54],
    "gx": None,
}


def norm_stream(stream: bytes) -> str:
    return " ".join(stream.decode("latin1").split())


def font_inventory(doc: fitz.Document) -> tuple[set, dict]:
    fonts = set()
    tounicode = {}
    for page in doc:
        for f in page.get_fonts(full=True):
            xref, ext, ftype, basefont, name, encoding = f[:6]
            base = basefont.split("+")[-1]
            fonts.add((base, ext, ftype, encoding))
            kind, value = doc.xref_get_key(xref, "ToUnicode")
            if kind == "xref":
                # Object numbers are not semantic; compare decoded CMap bytes.
                tounicode[base] = doc.xref_stream(int(value.split()[0])).decode(
                    "latin1")
            else:
                tounicode[base] = None
    return fonts, tounicode


def compare_pdfs(ours_path: Path, oracle_path: Path, raster_pages):
    ours = fitz.open(ours_path)
    oracle = fitz.open(oracle_path)
    result = {
        "ours": str(ours_path),
        "oracle": str(oracle_path),
        "ours_bytes": ours_path.stat().st_size,
        "oracle_bytes": oracle_path.stat().st_size,
        "ours_pages": ours.page_count,
        "oracle_pages": oracle.page_count,
        "page_count_equal": ours.page_count == oracle.page_count,
        "mediabox_equal": True,
        "text_equal": True,
        "text_first_diff_page": None,
        "streams_equal": True,
        "stream_first_diff_page": None,
        "fonts_equal": None,
        "ours_fonts": None,
        "oracle_fonts": None,
        "tounicode_equal": None,
        "rasters": [],
        "raster_all_equal": True,
    }
    n = min(ours.page_count, oracle.page_count)
    for i in range(n):
        a, b = ours[i], oracle[i]
        for field in ("x0", "y0", "x1", "y1"):
            if abs(getattr(a.mediabox, field) - getattr(b.mediabox, field)) > 1e-6:
                result["mediabox_equal"] = False
        ta, tb = a.get_text(), b.get_text()
        if ta != tb and result["text_equal"]:
            result["text_equal"] = False
            result["text_first_diff_page"] = i
        if norm_stream(a.read_contents()) != norm_stream(b.read_contents()) and result["streams_equal"]:
            result["streams_equal"] = False
            result["stream_first_diff_page"] = i
    fonts_a, tcu_a = font_inventory(ours)
    fonts_b, tcu_b = font_inventory(oracle)
    result["ours_fonts"] = sorted([list(x) for x in fonts_a])
    result["oracle_fonts"] = sorted([list(x) for x in fonts_b])
    result["fonts_equal"] = fonts_a == fonts_b
    result["tounicode_equal"] = tcu_a == tcu_b
    pages = raster_pages if raster_pages is not None else list(range(n))
    for i in pages:
        if i >= n:
            continue
        pa = ours[i].get_pixmap(dpi=144, colorspace=fitz.csRGB, alpha=False)
        pb = oracle[i].get_pixmap(dpi=144, colorspace=fitz.csRGB, alpha=False)
        rec = {"page": i, "width": pa.width, "height": pa.height,
               "size_equal": (pa.width, pa.height) == (pb.width, pb.height)}
        if rec["size_equal"]:
            sa, sb = pa.samples, pb.samples
            changed = sum(1 for x, y in zip(sa, sb) if x != y)
            rec["changed_samples"] = changed
            rec["changed_fraction"] = changed / len(sa) if sa else 0.0
            rec["max_abs_diff"] = max((abs(x - y) for x, y in zip(sa, sb)), default=0)
            rec["equal"] = changed == 0
        else:
            rec["equal"] = False
        result["rasters"].append(rec)
        if not rec["equal"]:
            result["raster_all_equal"] = False
    return result


def log_check(path: Path) -> dict:
    text = path.read_text(errors="replace") if path.exists() else ""
    lines = text.splitlines()
    return {
        "exists": path.exists(),
        "bytes": path.stat().st_size if path.exists() else 0,
        "tex_error_lines": [ln for ln in lines if ln.startswith("!")],
        "warning_lines": [ln for ln in lines if "Warning" in ln],
        "output_line": next((ln for ln in lines if ln.startswith("Output written")), None),
        "count_marker": next((ln for ln in lines if "COUNT=" in ln), None),
    }


def two_pass_gx() -> dict:
    base = OUT / "gx-two-pass"
    if base.exists():
        shutil.rmtree(base)
    result = {"engine": {}, "aux_equal": None, "out_equal": None,
              "pdf_equal": None, "pdf": {}}
    for engine in ("lrs", "pdftex"):
        d = base / engine
        d.mkdir(parents=True)
        for f in [FIX / "gx-article.tex", *sorted((FIX / "gx-assets").iterdir())]:
            shutil.copy2(f, d / f.name)
        elbow = LRS if engine == "lrs" else PDFTEX
        fmt = LRS_FMT if engine == "lrs" else PDFTEX_FMT
        cmd = [str(elbow), "-interaction=batchmode", f"-fmt={fmt}",
               "-jobname=gx-article", "-progname=pdflatex", "gx-article.tex"]
        passes = []
        for p in (1, 2):
            t0 = time.perf_counter_ns()
            run = subprocess.run(cmd, cwd=d, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 preexec_fn=lambda: __import__("os").sched_setaffinity(0, {CPU}))
            passes.append({"pass": p, "exit": run.returncode,
                           "wall_ms": (time.perf_counter_ns() - t0) / 1e6})
        result["engine"][engine] = passes
    for ext in ("aux", "out", "toc"):
        a = base / "lrs" / f"gx-article.{ext}"
        b = base / "pdftex" / f"gx-article.{ext}"
        same = a.exists() == b.exists() and (
            not a.exists() or a.read_bytes() == b.read_bytes())
        result[f"{ext}_equal"] = same
    pdf = compare_pdfs(base / "lrs/gx-article.pdf",
                       base / "pdftex/gx-article.pdf", None)
    result["pdf"] = pdf
    result["pdf_equal"] = (pdf["page_count_equal"] and pdf["mediabox_equal"]
                           and pdf["text_equal"] and pdf["fonts_equal"]
                           and pdf["raster_all_equal"])
    return result


def main() -> int:
    data = json.loads(RAW.read_text())
    OUT.mkdir(parents=True, exist_ok=True)
    report = {"cases": {}}
    for case, entry in data["cases"].items():
        cfg = entry["config"]
        job = cfg["job"]
        last = {}
        for engine in ("lrs", "pdftex"):
            samples = [s for s in entry["samples"] if s["engine"] == engine]
            last[engine] = sorted(samples, key=lambda s: s["rep"])[-1]
        ours_dir = Path(last["lrs"]["cwd"])
        oracle_dir = Path(last["pdftex"]["cwd"])
        rec = {
            "note": cfg["note"],
            "lrs_exit": last["lrs"]["exit"],
            "pdftex_exit": last["pdftex"]["exit"],
            "lrs_log": log_check(ours_dir / f"{job}.log"),
            "pdftex_log": log_check(oracle_dir / f"{job}.log"),
        }
        ours_pdf = ours_dir / f"{job}.pdf"
        oracle_pdf = oracle_dir / f"{job}.pdf"
        if ours_pdf.exists() and oracle_pdf.exists():
            rec["pdf"] = compare_pdfs(ours_pdf, oracle_pdf,
                                      RASTER_PAGES.get(case, None))
        else:
            rec["pdf"] = None
        report["cases"][case] = rec
        print(f"verified {case}: "
              f"pdf={'yes' if rec['pdf'] else 'none'} "
              f"text={rec['pdf']['text_equal'] if rec['pdf'] else 'n/a'} "
              f"raster={rec['pdf']['raster_all_equal'] if rec['pdf'] else 'n/a'}",
              flush=True)
    report["gx_two_pass"] = two_pass_gx()
    (OUT / "verification.json").write_text(json.dumps(report, indent=2))
    print("two-pass aux/out/pdf:",
          report["gx_two_pass"]["aux_equal"],
          report["gx_two_pass"]["out_equal"],
          report["gx_two_pass"]["pdf_equal"], flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
