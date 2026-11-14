#!/usr/bin/env python3
"""Part A driver: aux-changing unread-suffix edit against the retained V8 helper.

This reproduces the evidence in REPORT.md without a build.  It does not run
Part B (which requires applying diagnostic.patch and building a test binary)
and it never modifies a retained target or prior evidence tree.

Usage:
    TMPDIR=/var/tmp python3 driver.py --part-a
Environment:
    LRS_HORIZONTAL_ROOT  scratch root (default /var/tmp/v8-horizontal-2026-11-14)
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
HELPER = Path("/var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644")
FORMAT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
)
HELPER_SHA = "e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393"
FORMAT_SHA = "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
BASE_SHA = "e8151516d78f2b08e8187012d39066fc8a4025dd92982314be2ce2df876632be"
EDIT_SHA = "9712f8a2b7b365aa141c3f6aef27ed425526e1f7f743f2864bf7f139966ff83c"


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read(path: Path) -> bytes:
    return path.read_bytes()


def write(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def copy2(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


def artifact(path: Path) -> dict:
    if not path.exists():
        return {"present": False}
    data = read(path)
    return {"present": True, "bytes": len(data), "sha256": sha(data)}


def require(condition: bool, detail: str) -> None:
    if not condition:
        raise SystemExit(f"FAIL: {detail}")


def helper(
    name: str,
    role: str,
    cwd: Path,
    source: str,
    capsule: Path | None = None,
    timeout: int = 300,
) -> dict:
    env = os.environ.copy()
    env.update(
        {
            "LRS_LOADED_ROLE": role,
            "LRS_LOADED_SOURCE": str(source),
            "LRS_LOADED_FORMAT": str(FORMAT),
            "SOURCE_DATE_EPOCH": "1763000000",
            "FORCE_SOURCE_DATE": "1",
            "TZ": "UTC",
            "LC_ALL": "C",
            "LANG": "C",
        }
    )
    env.pop("LRS_MAX_PRINT_LINE", None)
    env.pop("LRS_LOG_OPENOUT", None)
    if capsule is not None:
        env["LRS_LOADED_CAPSULE"] = str(capsule)
    proc = subprocess.run(
        [
            str(HELPER),
            "--exact",
            "checkpoint::tests::loaded_checkpoint_process_helper",
            "--nocapture",
            "--test-threads=1",
        ],
        cwd=cwd,
        env=env,
        capture_output=True,
        timeout=timeout,
    )
    return {
        "run": name,
        "role": role,
        "exit": proc.returncode,
        "stdout": proc.stdout.decode("utf-8", "replace"),
        "stderr": proc.stderr.decode("utf-8", "replace"),
    }


def parse_boundary(stderr: str) -> dict:
    raw = ""
    for line in stderr.splitlines():
        if "captured " in line and " bytes at " in line:
            raw = line.split(" at ", 1)[1]
    parsed: dict = {"raw": raw}
    for part in raw.split():
        if "=" not in part:
            continue
        key, value = part.split("=", 1)
        try:
            parsed[key] = int(value)
        except ValueError:
            parsed[key] = value
    return parsed


def count(data: bytes, needle: bytes) -> int:
    return data.count(needle)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--part-a", action="store_true", help="run Part A (default)")
    parser.add_argument("--all", action="store_true", help="alias for --part-a; Part B is in commands.sh")
    args = parser.parse_args()
    if not (args.part_a or args.all or len(sys.argv) == 1):
        parser.print_help()
        return 2
    if not HELPER.is_file():
        raise SystemExit(f"retained helper missing: {HELPER}")
    require(sha_file(HELPER) == HELPER_SHA, "retained helper SHA-256 changed")
    require(FORMAT.is_file() and sha_file(FORMAT) == FORMAT_SHA, "retained format SHA-256 changed")
    base = read(HERE / "fixtures/case-a-base.tex")
    edit = read(HERE / "fixtures/case-a-edit-second-label.tex")
    require(sha(base) == BASE_SHA, "base fixture SHA-256 changed")
    require(sha(edit) == EDIT_SHA, "edit fixture SHA-256 changed")

    root = Path(os.environ.get("LRS_HORIZONTAL_ROOT", "/var/tmp/v8-horizontal-2026-11-14"))
    root.mkdir(parents=True, exist_ok=True)
    raw = root / "raw"
    raw.mkdir(exist_ok=True)
    results: dict = {
        "driver": str(Path(__file__).resolve()),
        "helper": {"path": str(HELPER), "bytes": HELPER.stat().st_size, "sha256": HELPER_SHA},
        "format": {"path": str(FORMAT), "bytes": FORMAT.stat().st_size, "sha256": FORMAT_SHA},
        "base": {"bytes": len(base), "sha256": sha(base)},
        "edit": {"bytes": len(edit), "sha256": sha(edit)},
        "checks": [],
    }

    case = root / "case-a"
    src = case / "src" / "article.tex"
    write(src, base)
    for name in ("pass1", "pass2-original", "pass2-capture", "clean-edited"):
        shutil.rmtree(case / name, ignore_errors=True)
        (case / name).mkdir(parents=True)

    copy2(src, case / "pass1" / "article.tex")
    run = helper("pass1", "run", case / "pass1", "article.tex")
    require(run["exit"] == 0, f"pass1 failed: {run['stderr']}")
    pass1_aux = read(case / "pass1" / "article.aux")
    pass1_mtime = (case / "pass1" / "article.aux").stat().st_mtime_ns
    require(b"\\newlabel{sec:first}" in pass1_aux, "pass1 aux lacks sec:first")
    require(b"sec:second" not in pass1_aux, "pass1 aux unexpectedly has sec:second")
    results["pass1"] = {
        "run": run,
        "log": artifact(case / "pass1" / "article.log"),
        "pdf": artifact(case / "pass1" / "article.pdf"),
        "aux": artifact(case / "pass1" / "article.aux"),
        "aux_text": pass1_aux.decode("utf-8", "replace"),
    }
    write(raw / "pass1.aux", pass1_aux)
    write(raw / "pass1.log", read(case / "pass1" / "article.log"))
    results["checks"].append("pass1 genuine sec:first aux")

    copy2(case / "pass1" / "article.aux", case / "pass2-original" / "article.aux")
    require(
        (case / "pass2-original" / "article.aux").stat().st_mtime_ns == pass1_mtime,
        "copy2 did not preserve pass1 aux mtime in original pass2",
    )
    run = helper("pass2-original", "run", case / "pass2-original", str(src))
    require(run["exit"] == 0, f"original pass2 failed: {run['stderr']}")
    original_log = read(case / "pass2-original" / "article.log")
    original_aux = read(case / "pass2-original" / "article.aux")
    require(b"REF-BEFORE: FOUND" in original_log, "original pass2 did not resolve sec:first")
    results["pass2_original"] = {
        "run": run,
        "log": artifact(case / "pass2-original" / "article.log"),
        "pdf": artifact(case / "pass2-original" / "article.pdf"),
        "aux": artifact(case / "pass2-original" / "article.aux"),
    }
    write(raw / "pass2-original.log", original_log)
    write(raw / "pass2-original.aux", original_aux)
    write(raw / "pass2-original.pdf", read(case / "pass2-original" / "article.pdf"))

    copy2(case / "pass1" / "article.aux", case / "pass2-capture" / "article.aux")
    require(
        (case / "pass2-capture" / "article.aux").stat().st_mtime_ns == pass1_mtime,
        "copy2 did not preserve pass1 aux mtime in capture",
    )
    capsule = case / "pass2-capture" / "loaded-aux.cap"
    run = helper("capture", "capture-aux-loaded", case / "pass2-capture", str(src), capsule)
    require(run["exit"] == 0, f"capture refused: {run['stderr']}")
    require(capsule.is_file(), "capture did not write a capsule")
    require(not (case / "pass2-capture" / "article.pdf").exists(), "capture wrote a PDF")
    captured_log = read(case / "pass2-capture" / "article.log")
    captured_aux = read(case / "pass2-capture" / "article.aux")
    boundary = parse_boundary(run["stderr"])
    require(boundary.get("mode") == 1, "capture boundary is not positive vertical")
    require(boundary.get("total_pages") == 0, "capture boundary is not pre-first-shipout")
    require(boundary.get("page_contents", 0) > 0, "capture boundary has no page material")
    require(boundary.get("page_total", 0) > 0, "capture boundary page has no height")
    require(boundary.get("input_levels") == 2, "capture boundary input stack is not terminal+main")
    marker_line = base.decode().splitlines().index("|") + 1
    require(boundary.get("input_line") == marker_line, "capture boundary is not at the marker")
    require(captured_aux != pass1_aux and len(captured_aux) < len(pass1_aux), "capture aux prefix is not new/short")
    capsule_bytes = read(capsule)
    results["capture"] = {
        "run": run,
        "capsule": {"path": str(capsule), "bytes": len(capsule_bytes), "sha256": sha(capsule_bytes)},
        "log_prefix": {"bytes": len(captured_log), "sha256": sha(captured_log)},
        "aux_prefix": {"bytes": len(captured_aux), "sha256": sha(captured_aux), "text": captured_aux.decode("utf-8", "replace")},
        "input_aux": {"bytes": len(pass1_aux), "sha256": sha(pass1_aux)},
        "boundary": boundary,
        "marker_line": marker_line,
        "no_pdf": True,
    }
    write(raw / "captured-prefix.log", captured_log)
    write(raw / "captured-prefix.aux", captured_aux)
    write(raw / "captured-boundary.txt", (boundary["raw"] + "\n").encode())
    results["checks"].append("natural returned-main positive-vertical pre-shipout boundary accepted")

    # The one real edit is applied only after capture.
    write(src, edit)
    copy2(case / "pass1" / "article.aux", case / "clean-edited" / "article.aux")
    require(
        (case / "clean-edited" / "article.aux").stat().st_mtime_ns == pass1_mtime,
        "copy2 did not preserve pass1 aux mtime in clean edited pass2",
    )
    run = helper("clean-edited", "run", case / "clean-edited", str(src))
    require(run["exit"] == 0, f"clean edited pass2 failed: {run['stderr']}")
    clean_log = read(case / "clean-edited" / "article.log")
    clean_pdf = read(case / "clean-edited" / "article.pdf")
    clean_aux = read(case / "clean-edited" / "article.aux")
    require(clean_log.startswith(captured_log), "clean edited log does not share the captured prefix")
    require(clean_aux.startswith(captured_aux), "clean edited aux does not share the captured prefix")
    require(b"\\newlabel{sec:second}" in clean_aux, "edited aux lacks sec:second")
    require(clean_aux != original_aux, "edited aux is unchanged from original pass2")
    results["clean_edited"] = {
        "run": run,
        "log": artifact(case / "clean-edited" / "article.log"),
        "pdf": artifact(case / "clean-edited" / "article.pdf"),
        "aux": artifact(case / "clean-edited" / "article.aux"),
        "aux_text": clean_aux.decode("utf-8", "replace"),
    }
    write(raw / "clean-edited.log", clean_log)
    write(raw / "clean-edited.aux", clean_aux)
    write(raw / "clean-edited.pdf", clean_pdf)
    results["checks"].append("real disk edit adds sec:second and changes aux")

    removed = []
    for name in ("article.pdf", "article.out", "article.toc", "article.lof", "article.lot"):
        path = case / "pass2-capture" / name
        if path.exists():
            path.unlink()
            removed.append(name)
    write(case / "pass2-capture" / "article.log", captured_log)
    write(case / "pass2-capture" / "article.aux", captured_aux)
    require(not (case / "pass2-capture" / "article.tex").exists(), "resume directory contains a source copy")
    require(read(case / "pass2-capture" / "article.aux") != pass1_aux, "resume baseline became the pass1 aux")
    capsule_before = sha(read(capsule))
    run = helper("resume", "resume-aux-loaded-fresh", case / "pass2-capture", str(src), capsule)
    require(run["exit"] == 0, f"fresh resume failed: {run['stderr']}")
    capsule_after = sha(read(capsule))
    require(capsule_before == capsule_after, "capsule changed during resume")
    resumed_log = read(case / "pass2-capture" / "article.log")
    resumed_pdf = read(case / "pass2-capture" / "article.pdf")
    resumed_aux = read(case / "pass2-capture" / "article.aux")
    require(resumed_log == clean_log, "resumed log differs from clean edited pass2")
    require(resumed_pdf == clean_pdf, "resumed PDF differs from clean edited pass2")
    require(resumed_aux == clean_aux, "resumed aux differs from clean edited pass2")
    require(resumed_aux != original_aux, "resumed aux is unchanged from original pass2")
    require(count(resumed_log, b"PREFIX-MARKER-ONCE") == 1, "prefix marker count is not one")
    require(count(resumed_log, b"REPLAYED-EVERYJOB") == 0, "everyjob was replayed")
    require(count(resumed_log, b"This is lrs-vm") == 1, "startup banner count is not one")
    require(count(resumed_log, b"REF-BEFORE: FOUND") == 1, "resolved reference count is not one")
    require(b"AFTER-CHECKPOINT: PREFIX-MACRO/42/1" in resumed_log, "saved state marker missing")
    results["resume"] = {
        "run": run,
        "log": artifact(case / "pass2-capture" / "article.log"),
        "pdf": artifact(case / "pass2-capture" / "article.pdf"),
        "aux": artifact(case / "pass2-capture" / "article.aux"),
        "caller_preparation": {
            "removed_known_outputs": removed,
            "restored_log_prefix_sha256": sha(captured_log),
            "restored_aux_prefix_sha256": sha(captured_aux),
            "outside_engine": True,
            "not_a_transaction_guarantee": True,
        },
        "capsule_sha256_before": capsule_before,
        "capsule_sha256_after": capsule_after,
        "log_equal_clean": True,
        "pdf_equal_clean": True,
        "aux_equal_clean": True,
        "aux_differs_original_pass2": True,
        "counts": {
            "PREFIX-MARKER-ONCE": count(resumed_log, b"PREFIX-MARKER-ONCE"),
            "REPLAYED-EVERYJOB": count(resumed_log, b"REPLAYED-EVERYJOB"),
            "startup_banner": count(resumed_log, b"This is lrs-vm"),
            "REF-BEFORE-FOUND": count(resumed_log, b"REF-BEFORE: FOUND"),
            "AFTER-CHECKPOINT": count(resumed_log, b"AFTER-CHECKPOINT"),
        },
    }
    results["checks"].append("fresh resume equals clean edited pass2 for log/PDF/all aux")
    results["checks"].append("prefix once, everyjob zero, saved state used")
    write(raw / "resume.log", resumed_log)
    write(raw / "resume.aux", resumed_aux)
    write(raw / "resume.pdf", resumed_pdf)
    write(root / "driver-results.json", json.dumps(results, indent=1).encode())
    print(json.dumps({
        "ok": True,
        "boundary": boundary,
        "capsule": results["capture"]["capsule"],
        "pass1_aux": results["pass1"]["aux"],
        "original_aux": results["pass2_original"]["aux"],
        "clean_aux": results["clean_edited"]["aux"],
        "resume_log": results["resume"]["log"],
        "resume_pdf": results["resume"]["pdf"],
        "resume_aux": results["resume"]["aux"],
        "raw_root": str(root),
    }, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
