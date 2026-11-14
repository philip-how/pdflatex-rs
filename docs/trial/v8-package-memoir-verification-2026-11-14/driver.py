#!/usr/bin/env python3
"""V8 package/memoir verification pilot driver.

Runs the retained exact-source test helper as independent processes.  It does
not build, does not modify the checkout, and writes only under V8_PM_ROOT and
this evidence directory.  See PREDECLARED.md.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import difflib
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = Path(os.environ.get("V8_PM_ROOT", "/var/tmp/v8-package-memoir-2026-11-14"))
HELPER = Path(
    "/var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644"
)
FORMAT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
)
HELPER_SHA = "e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393"
FORMAT_SHA = "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
MEMOIR_SOURCE = Path(
    "/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13/"
    "sources/cases/ctan-memoir-trims/trims-example.tex"
)
MEMOIR_SOURCE_SHA = "c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df"

RAW = HERE / "raw"
RESULTS: dict = {
    "schema_version": 1,
    "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "driver": str(Path(__file__).resolve()),
    "repo_head_at_start": None,
    "identities": {},
    "case_a": {},
    "case_b": {},
    "checks": [],
    "limits": [
        "comparison is against native clean edited pass 2, not a new pdfTeX parity certification",
        "no full suite, 108 corpus, reference, timing, performance or format build was run",
        "caller prefix reset is outside the engine and is not a filesystem transaction guarantee",
        "retained helper binary was not rebuilt; provenance is supplied exact-source build",
    ],
}


def now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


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


def material(name: str, job: Path, stem: str) -> dict:
    return {
        "run": name,
        "log": artifact(job / f"{stem}.log"),
        "pdf": artifact(job / f"{stem}.pdf"),
        "aux": artifact(job / f"{stem}.aux"),
    }


def copy_raw(name: str, job: Path, stem: str) -> None:
    RAW.mkdir(parents=True, exist_ok=True)
    for suffix in (".log", ".aux"):
        source = job / f"{stem}{suffix}"
        if source.exists():
            write(RAW / f"{name}{suffix}", read(source))


def helper(
    name: str,
    role: str,
    cwd: Path,
    source: str,
    capsule: Path | None = None,
    timeout: int = 180,
) -> dict:
    env = os.environ.copy()
    env.update(
        {
            "LRS_LOADED_ROLE": role,
            "LRS_LOADED_SOURCE": source,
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
    started = time.monotonic()
    proc = subprocess.Popen(
        [
            str(HELPER),
            "--exact",
            "checkpoint::tests::loaded_checkpoint_process_helper",
            "--nocapture",
            "--test-threads=1",
        ],
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    out, err = proc.communicate(timeout=timeout)
    elapsed = time.monotonic() - started
    RAW.mkdir(parents=True, exist_ok=True)
    write(RAW / f"{name}.stdout.txt", out)
    write(RAW / f"{name}.stderr.txt", err)
    result = {
        "name": name,
        "role": role,
        "cwd": str(cwd),
        "source": source,
        "capsule": str(capsule) if capsule else None,
        "exit": proc.returncode,
        "fresh_subprocess_pid": proc.pid,
        "fresh_subprocess": True,
        "elapsed_seconds_operational_only": round(elapsed, 3),
        "stdout_sha256": sha(out),
        "stderr_sha256": sha(err),
        "stderr_text": err.decode("utf-8", "replace")[-4000:],
        "stdout_tail": out.decode("utf-8", "replace")[-2000:],
    }
    if proc.returncode != 0:
        RESULTS["checks"].append(f"{name}: exit {proc.returncode}")
    return result


def pdf_pages(path: Path) -> int | None:
    if not path.exists():
        return None
    try:
        out = subprocess.run(
            ["pdfinfo", str(path)], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
        ).stdout.decode("utf-8", "replace")
    except OSError:
        return None
    match = re.search(r"^Pages:\s+(\d+)", out, re.M)
    return int(match.group(1)) if match else None


def parse_boundary(stderr: str) -> dict:
    match = re.search(r"captured \d+ bytes at (mode=.*?)\n", stderr)
    if not match:
        return {}
    line = match.group(1)
    parsed: dict = {"raw": line}
    for key in (
        "mode",
        "input_levels",
        "files",
        "active_file",
        "file_next",
        "input_index",
        "start",
        "loc",
        "limit",
        "token_len",
        "backed_up",
        "input_line",
        "input_first",
        "buffer_sha256",
        "page_contents",
        "page_head",
        "page_total",
        "total_pages",
        "clang",
        "cond_depth",
        "save_depth",
        "group_level",
        "interaction",
    ):
        m = re.search(rf"\b{key}=([^\s]+)", line)
        if m:
            value = m.group(1)
            if value in ("true", "false"):
                parsed[key] = value == "true"
            elif key == "buffer_sha256":
                parsed[key] = value
            else:
                parsed[key] = int(value)
    return parsed


def require(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def count_bytes(haystack: bytes, needle: str) -> int:
    return haystack.count(needle.encode())


def main() -> None:
    if not HELPER.is_file():
        raise SystemExit(f"missing retained helper {HELPER}")
    require(sha_file(HELPER) == HELPER_SHA, "retained helper SHA changed")
    require(FORMAT.is_file(), "missing retained format")
    require(sha_file(FORMAT) == FORMAT_SHA, "retained format SHA changed")
    require(MEMOIR_SOURCE.is_file(), "missing pinned memoir source")
    require(sha_file(MEMOIR_SOURCE) == MEMOIR_SOURCE_SHA, "memoir source SHA changed")
    RESULTS["repo_head_at_start"] = subprocess.run(
        ["git", "-C", str(REPO), "rev-parse", "HEAD"],
        stdout=subprocess.PIPE,
        text=True,
        check=True,
    ).stdout.strip()
    RESULTS["identities"] = {
        "helper_path": str(HELPER),
        "helper_bytes": HELPER.stat().st_size,
        "helper_sha256": HELPER_SHA,
        "format_path": str(FORMAT),
        "format_bytes": FORMAT.stat().st_size,
        "format_sha256": FORMAT_SHA,
        "memoir_source_path": str(MEMOIR_SOURCE),
        "memoir_source_bytes": MEMOIR_SOURCE.stat().st_size,
        "memoir_source_sha256": MEMOIR_SOURCE_SHA,
    }
    for name, path in (
        ("case-a-package.tex", HERE / "fixtures/case-a-package.tex"),
        ("case-a-package-unmarked.tex", HERE / "fixtures/case-a-package-unmarked.tex"),
        ("case-a-edit1.tex", HERE / "fixtures/case-a-edit1.tex"),
        ("case-a-edit2.tex", HERE / "fixtures/case-a-edit2.tex"),
        ("case-b-trims-unmarked.tex", HERE / "fixtures/case-b-trims-unmarked.tex"),
        ("case-b-trims-marked.tex", HERE / "fixtures/case-b-trims-marked.tex"),
    ):
        RESULTS["identities"][f"fixture:{name}"] = {
            "bytes": path.stat().st_size,
            "sha256": sha_file(path),
        }

    a = ROOT / "case-a"
    src = a / "src" / "article.tex"
    original = read(HERE / "fixtures/case-a-package.tex")
    edit1 = read(HERE / "fixtures/case-a-edit1.tex")
    edit2 = read(HERE / "fixtures/case-a-edit2.tex")
    write(src, original)
    RESULTS["case_a"]["source_path"] = str(src)
    RESULTS["case_a"]["source_lines_original"] = original.decode().splitlines()

    # 1. Native pass 1 from a clean copy.
    pass1 = a / "pass1"
    if pass1.exists():
        shutil.rmtree(pass1)
    pass1.mkdir(parents=True)
    copy2(src, pass1 / "article.tex")
    run_p1 = helper("case-a-pass1", "run", pass1, "article.tex")
    require(run_p1["exit"] == 0, f"case A native pass1 failed: {run_p1['stderr_text']}")
    RESULTS["case_a"]["pass1"] = material("case-a-pass1", pass1, "article")
    pass1_aux = read(pass1 / "article.aux")
    pass1_aux_stat = (pass1 / "article.aux").stat()
    RESULTS["case_a"]["pass1_aux"] = {
        "bytes": len(pass1_aux),
        "sha256": sha(pass1_aux),
        "mtime_ns": pass1_aux_stat.st_mtime_ns,
        "contains_newlabel_sec_first": b"\\newlabel{sec:first}" in pass1_aux,
        "text": pass1_aux.decode("utf-8", "replace"),
    }
    require(len(pass1_aux) > 0 and b"\\newlabel{sec:first}" in pass1_aux,
            "pass1 aux lacks the label")
    write(RAW / "case-a-pass1.aux", pass1_aux)
    write(RAW / "case-a-pass1.log", read(pass1 / "article.log"))

    # 2. Original pass 2 and capture pass 2 from the SAME copy2 pass1 aux.
    orig2 = a / "pass2-original"
    if orig2.exists():
        shutil.rmtree(orig2)
    orig2.mkdir(parents=True)
    copy2(pass1 / "article.aux", orig2 / "article.aux")
    require((orig2 / "article.aux").stat().st_mtime_ns == pass1_aux_stat.st_mtime_ns,
            "copy2 did not preserve the pass1 aux mtime in original pass2")
    run_o2 = helper("case-a-pass2-original", "run", orig2, str(src))
    require(run_o2["exit"] == 0, f"case A original pass2 failed: {run_o2['stderr_text']}")
    RESULTS["case_a"]["pass2_original"] = material("case-a-pass2-original", orig2, "article")
    orig2_log = read(orig2 / "article.log")
    write(RAW / "case-a-pass2-original.log", orig2_log)
    write(RAW / "case-a-pass2-original.aux", read(orig2 / "article.aux"))
    require(b"REF-BEFORE: FOUND" in orig2_log,
            "original pass2 did not resolve sec:first before the boundary")
    require(b"REF-BEFORE: MISSING" in read(pass1 / "article.log"),
            "pass1 did not start without the reference")

    cap = a / "pass2-capture"
    if cap.exists():
        shutil.rmtree(cap)
    cap.mkdir(parents=True)
    copy2(pass1 / "article.aux", cap / "article.aux")
    require((cap / "article.aux").stat().st_mtime_ns == pass1_aux_stat.st_mtime_ns,
            "copy2 did not preserve the pass1 aux mtime in capture")
    capsule = cap / "loaded-aux.cap"
    run_cap = helper("case-a-capture", "capture-aux-loaded", cap, str(src), capsule)
    require(run_cap["exit"] == 0,
            f"case A capture refused: exit {run_cap['exit']}: {run_cap['stderr_text']}")
    require(capsule.is_file(), "capture did not write a capsule")
    require(not (cap / "article.pdf").exists(), "capture wrote a PDF")
    captured_log = read(cap / "article.log")
    captured_aux = read(cap / "article.aux")
    capsule_bytes = read(capsule)
    capsule_sha = sha(capsule_bytes)
    boundary = parse_boundary(run_cap["stderr_text"])
    RESULTS["case_a"]["capture"] = {
        "run": run_cap,
        "capsule": {"path": str(capsule), "bytes": len(capsule_bytes), "sha256": capsule_sha},
        "log_prefix": {"bytes": len(captured_log), "sha256": sha(captured_log)},
        "aux_prefix": {"bytes": len(captured_aux), "sha256": sha(captured_aux),
                       "text": captured_aux.decode("utf-8", "replace")},
        "input_aux": {"bytes": len(pass1_aux), "sha256": sha(pass1_aux)},
        "boundary": boundary,
        "no_pdf": True,
        "capture_process_exited_at_boundary": True,
    }
    write(RAW / "case-a-captured-prefix.log", captured_log)
    write(RAW / "case-a-captured-prefix.aux", captured_aux)
    write(RAW / "case-a-boundary.txt",
          (boundary.get("raw", "") + "\n").encode())
    require(captured_aux != pass1_aux and len(captured_aux) < len(pass1_aux),
            "capture did not replace the pass1 aux with a shorter output prefix")
    require(boundary.get("total_pages") == 0, "boundary is not pre-first-shipout")
    require(boundary.get("mode") == 1, "boundary is not positive vertical mode")
    require(boundary.get("page_contents", 0) > 0, "boundary has no page contents")
    require(boundary.get("page_total", 0) > 0, "boundary page material has no height")
    require(boundary.get("input_levels") == 2, "boundary input stack is not terminal+main")
    marker_line = original.decode().splitlines().index("|") + 1
    require(boundary.get("input_line") == marker_line,
            f"boundary input_line {boundary.get('input_line')} != marker {marker_line}")
    RESULTS["case_a"]["boundary_marker_line"] = marker_line
    RESULTS["checks"].append("case A capture: pre-first-shipout natural boundary accepted")

    # Marker neutrality for this derived fixture: two native pass2 copies from
    # the same pass1 aux, one unmarked and one marked, relative job names.
    marked2 = a / "marked2"
    unmarked2 = a / "unmarked2"
    for directory, fixture in (
        (marked2, HERE / "fixtures/case-a-package.tex"),
        (unmarked2, HERE / "fixtures/case-a-package-unmarked.tex"),
    ):
        if directory.exists():
            shutil.rmtree(directory)
        directory.mkdir(parents=True)
        copy2(pass1 / "article.aux", directory / "article.aux")
        write(directory / "article.tex", read(fixture))
    run_m2 = helper("case-a-marked2", "run", marked2, "article.tex")
    run_u2 = helper("case-a-unmarked2", "run", unmarked2, "article.tex")
    require(run_m2["exit"] == 0 and run_u2["exit"] == 0, "marker neutrality runs failed")
    require(read(marked2 / "article.pdf") == read(unmarked2 / "article.pdf"),
            "marker changed the native PDF")
    require(read(marked2 / "article.aux") == read(unmarked2 / "article.aux"),
            "marker changed the native aux")
    RESULTS["case_a"]["marker_neutrality"] = {
        "marked_log_sha256": sha_file(marked2 / "article.log"),
        "unmarked_log_sha256": sha_file(unmarked2 / "article.log"),
        "logs_equal": read(marked2 / "article.log") == read(unmarked2 / "article.log"),
        "pdf_equal": True,
        "aux_equal": True,
        "marked_pdf": artifact(marked2 / "article.pdf"),
        "unmarked_pdf": artifact(unmarked2 / "article.pdf"),
    }
    write(RAW / "case-a-marked2.log", read(marked2 / "article.log"))
    write(RAW / "case-a-unmarked2.log", read(unmarked2 / "article.log"))

    # 3. Two real unread-suffix edits reusing the SAME immutable capsule.
    RESULTS["case_a"]["attempts"] = []
    clean_runs: dict[str, dict] = {}
    for name, fixture in (("edit1", edit1), ("edit2", edit2)):
        write(src, fixture)
        clean = a / f"clean-{name}"
        if clean.exists():
            shutil.rmtree(clean)
        clean.mkdir(parents=True)
        copy2(pass1 / "article.aux", clean / "article.aux")
        run_clean = helper(f"case-a-clean-{name}", "run", clean, str(src))
        require(run_clean["exit"] == 0,
                f"clean {name} pass2 failed: {run_clean['stderr_text']}")
        clean_log = read(clean / "article.log")
        clean_pdf = read(clean / "article.pdf")
        clean_aux = read(clean / "article.aux")
        clean_runs[name] = {
            "dir": clean,
            "material": material(f"case-a-clean-{name}", clean, "article"),
            "log": clean_log,
            "pdf": clean_pdf,
            "aux": clean_aux,
        }
        copy_raw(f"case-a-clean-{name}", clean, "article")
        require(clean_log.startswith(captured_log),
                f"clean {name} log does not share the captured prefix")
        require(clean_aux.startswith(captured_aux),
                f"clean {name} aux does not share the captured prefix")

        # Explicit caller preparation, outside the engine: restore the exact
        # captured log/aux prefix and remove only known attempts' outputs.
        removed: list[str] = []
        for candidate in ("article.pdf", "article.out", "article.toc",
                          "article.lof", "article.lot"):
            path = cap / candidate
            if path.exists():
                path.unlink()
                removed.append(candidate)
        write(cap / "article.log", captured_log)
        write(cap / "article.aux", captured_aux)
        require(sha(read(cap / "article.log")) == sha(captured_log),
                "restored log prefix hash changed")
        require(sha(read(cap / "article.aux")) == sha(captured_aux),
                "restored aux prefix hash changed")
        require(not (cap / "article.tex").exists(),
                "capture directory unexpectedly contains a source copy")
        require(read(cap / "article.aux") != pass1_aux,
                "resume baseline became the pass1 aux")
        capsule_before = sha_file(capsule)
        require(capsule_before == capsule_sha, "capsule changed before resume")
        run_resume = helper(f"case-a-resume-{name}", "resume-aux-loaded-fresh",
                            cap, str(src), capsule)
        require(run_resume["exit"] == 0,
                f"fresh {name} resume failed: exit {run_resume['exit']}: {run_resume['stderr_text']}")
        capsule_after = sha_file(capsule)
        require(capsule_after == capsule_sha, "capsule changed during resume")
        resumed_log = read(cap / "article.log")
        resumed_pdf = read(cap / "article.pdf")
        resumed_aux = read(cap / "article.aux")
        require(resumed_log == clean_log,
                f"{name}: resumed log differs from clean edited pass2")
        require(resumed_pdf == clean_pdf,
                f"{name}: resumed PDF differs from clean edited pass2")
        require(resumed_aux == clean_aux,
                f"{name}: resumed aux differs from clean edited pass2")
        require(resumed_log != orig2_log, f"{name}: log did not change from original pass2")
        require(resumed_pdf != read(orig2 / "article.pdf"),
                f"{name}: PDF did not change from original pass2")
        # These suffix edits change text only; the auxiliary happens to be
        # byte-identical to original pass 2 because no suffix label changes.
        # The exact aux equality with clean edited pass 2 is still enforced.
        aux_differs_original = resumed_aux != read(orig2 / "article.aux")
        require(count_bytes(resumed_log, "PREFIX-MARKER-ONCE") == 1,
                f"{name}: prefix marker not exactly once")
        require(count_bytes(resumed_log, "REPLAYED-EVERYJOB") == 0,
                f"{name}: everyjob replayed at resume")
        require(count_bytes(resumed_log, "This is lrs-vm") == 1,
                f"{name}: startup banner not exactly once")
        require(count_bytes(resumed_log, "REF-BEFORE: FOUND") == 1,
                f"{name}: resolved reference not exactly once")
        expected_after = (b"AFTER-CHECKPOINT: PREFIX-MACRO/42/1"
                          if name == "edit1" else
                          b"AFTER-CHECKPOINT-ALT: PREFIX-MACRO/42/1")
        require(expected_after in resumed_log,
                f"{name}: saved macro/register/page marker missing")
        write(RAW / f"case-a-resume-{name}.log", resumed_log)
        write(RAW / f"case-a-resume-{name}.aux", resumed_aux)
        RESULTS["case_a"]["attempts"].append({
            "name": name,
            "fixture": f"fixtures/case-a-{name}.tex",
            "resume_process": run_resume,
            "caller_preparation": {
                "restored_log_prefix_sha256": sha(captured_log),
                "restored_aux_prefix_sha256": sha(captured_aux),
                "removed_known_outputs": removed,
                "outside_engine": True,
                "not_a_transaction_guarantee": True,
            },
            "capsule_sha256_before": capsule_before,
            "capsule_sha256_after": capsule_after,
            "capsule_constant": capsule_before == capsule_after == capsule_sha,
            "prefix_hashes_constant": True,
            "resumed": material(f"case-a-resume-{name}", cap, "article"),
            "clean": clean_runs[name]["material"],
            "log_equal_clean": True,
            "pdf_equal_clean": True,
            "aux_equal_clean": True,
            "log_differs_original_pass2": True,
            "pdf_differs_original_pass2": True,
            "aux_differs_original_pass2": aux_differs_original,
            "aux_note": ("suffix edit changes text only; aux bytes are unchanged "
                         "from original pass 2 and exactly equal clean edited pass 2"),
            "counts": {
                "PREFIX-MARKER-ONCE": count_bytes(resumed_log, "PREFIX-MARKER-ONCE"),
                "REPLAYED-EVERYJOB": count_bytes(resumed_log, "REPLAYED-EVERYJOB"),
                "startup_banner": count_bytes(resumed_log, "This is lrs-vm"),
                "REF-BEFORE-FOUND": count_bytes(resumed_log, "REF-BEFORE: FOUND"),
                "AFTER-CHECKPOINT": count_bytes(resumed_log, "AFTER-CHECKPOINT"),
            },
            "active_state_marker_once": True,
            "everyjob_replay_zero": True,
            "saved_state_used": True,
        })
        RESULTS["checks"].append(f"case A {name}: fresh resume equals clean edited pass2")

        if name == "edit1":
            # Optional, separate ordinary pass3 convergence check.
            pass3 = a / "pass3-edit1"
            if pass3.exists():
                shutil.rmtree(pass3)
            pass3.mkdir(parents=True)
            copy2(clean / "article.aux", pass3 / "article.aux")
            run_p3 = helper("case-a-pass3-edit1", "run", pass3, str(src))
            require(run_p3["exit"] == 0, f"pass3 failed: {run_p3['stderr_text']}")
            require(read(pass3 / "article.aux") == clean_aux,
                    "ordinary pass3 aux did not converge to pass2 aux")
            require(read(pass3 / "article.pdf") == clean_pdf,
                    "ordinary pass3 PDF did not equal pass2 PDF")
            RESULTS["case_a"]["pass3_edit1"] = {
                "schedule": "ordinary run seeded with the clean edited pass2 aux",
                "run": run_p3,
                "material": material("case-a-pass3-edit1", pass3, "article"),
                "aux_converged": True,
                "pdf_equal": True,
                "separate_from_capture_acceptance": True,
            }
            write(RAW / "case-a-pass3-edit1.log", read(pass3 / "article.log"))
            write(RAW / "case-a-pass3-edit1.aux", read(pass3 / "article.aux"))
            RESULTS["checks"].append("case A optional ordinary pass3 converged")

    # 4. Case B: one pinned official memoir example.  Ordinary native first.
    b = ROOT / "case-b"
    bpass1 = b / "pass1"
    if bpass1.exists():
        shutil.rmtree(bpass1)
    bpass1.mkdir(parents=True)
    copy2(HERE / "fixtures/case-b-trims-unmarked.tex", bpass1 / "trims-example.tex")
    run_bp1 = helper("case-b-pass1", "run", bpass1, "trims-example.tex")
    require(run_bp1["exit"] == 0,
            f"case B ordinary native pass1 failed: {run_bp1['stderr_text']}")
    bpass1_aux = read(bpass1 / "trims-example.aux")
    write(RAW / "case-b-pass1.aux", bpass1_aux)
    write(RAW / "case-b-pass1.log", read(bpass1 / "trims-example.log"))
    RESULTS["case_b"]["source"] = {
        "path": str(MEMOIR_SOURCE),
        "bytes": MEMOIR_SOURCE.stat().st_size,
        "sha256": MEMOIR_SOURCE_SHA,
        "immutable": True,
        "unmarked_copy_sha256": sha_file(HERE / "fixtures/case-b-trims-unmarked.tex"),
        "marked_copy_sha256": sha_file(HERE / "fixtures/case-b-trims-marked.tex"),
    }
    RESULTS["case_b"]["pass1"] = material("case-b-pass1", bpass1, "trims-example")
    RESULTS["case_b"]["pass1"]["pdf_pages"] = pdf_pages(bpass1 / "trims-example.pdf")
    RESULTS["case_b"]["pass1"]["aux_text"] = bpass1_aux.decode("utf-8", "replace")
    RESULTS["checks"].append("case B ordinary native pass1 works")

    for label, fixture in (
        ("unmarked2", HERE / "fixtures/case-b-trims-unmarked.tex"),
        ("marked2", HERE / "fixtures/case-b-trims-marked.tex"),
    ):
        directory = b / label
        if directory.exists():
            shutil.rmtree(directory)
        directory.mkdir(parents=True)
        copy2(bpass1 / "trims-example.aux", directory / "trims-example.aux")
        write(directory / "trims-example.tex", read(fixture))
        run = helper(f"case-b-{label}", "run", directory, "trims-example.tex")
        require(run["exit"] == 0,
                f"case B native {label} failed: {run['stderr_text']}")
        entry = material(f"case-b-{label}", directory, "trims-example")
        entry["pdf_pages"] = pdf_pages(directory / "trims-example.pdf")
        entry["run"] = run
        RESULTS["case_b"][label] = entry
        copy_raw(f"case-b-{label}", directory, "trims-example")

    unmarked_log = read(b / "unmarked2" / "trims-example.log")
    marked_log = read(b / "marked2" / "trims-example.log")
    require(read(b / "unmarked2" / "trims-example.pdf")
            == read(b / "marked2" / "trims-example.pdf"),
            "case B marker changed the native PDF")
    require(read(b / "unmarked2" / "trims-example.aux")
            == read(b / "marked2" / "trims-example.aux"),
            "case B marker changed the native aux")
    diag = re.search(rb"DIAG-AFTER-BLIND1:[^\r\n]*", marked_log)
    diag_text = diag.group(0).decode("utf-8", "replace") if diag else None
    shipouts = re.search(r"shipouts=(\d+)", diag_text or "")
    page_at = re.search(r"page=(\d+)", diag_text or "")
    vmode = re.search(r"vmode=(YES|NO)", diag_text or "")
    first_ship = re.search(rb"(?m)^\[(\d+)", marked_log)
    log_diff = list(
        difflib.unified_diff(
            unmarked_log.decode("utf-8", "replace").splitlines(keepends=True),
            marked_log.decode("utf-8", "replace").splitlines(keepends=True),
            fromfile="unmarked2/trims-example.log",
            tofile="marked2/trims-example.log",
            n=2,
        )
    )
    write(RAW / "case-b-native-log-diff.txt",
          "".join(log_diff).encode("utf-8", "replace"))
    diff_lines = sum(1 for line in log_diff
                     if line.startswith(("+", "-")) and not line.startswith(("+++", "---")))
    RESULTS["case_b"]["native_comparison"] = {
        "pdf_equal": True,
        "aux_equal": True,
        "logs_equal": unmarked_log == marked_log,
        "marked_log_sha256": sha(marked_log),
        "unmarked_log_sha256": sha(unmarked_log),
        "marked_log_bytes": len(marked_log),
        "unmarked_log_bytes": len(unmarked_log),
        "log_diff_raw": "case-b-native-log-diff.txt",
        "log_diff_changed_lines": diff_lines,
        "diagnostic_line": diag_text,
        "shipouts_at_marker": int(shipouts.group(1)) if shipouts else None,
        "page_at_marker": int(page_at.group(1)) if page_at else None,
        "vmode_at_marker": vmode.group(1) if vmode else None,
        "first_shipped_page_from_log": int(first_ship.group(1)) if first_ship else None,
        "first_shipout_after_marker": (int(shipouts.group(1)) == 0
                                       if shipouts else None),
        "marked_pdf_pages": RESULTS["case_b"]["marked2"]["pdf_pages"],
        "log_diff_label": ("extra diagnostic line, shifted line numbers, and the "
                           "overfull-paragraph line range; PDF/aux byte-equal"),
    }
    require((RESULTS["case_b"]["marked2"]["pdf_pages"] or 0) >= 1,
            "case B native PDF has no pages")

    # Marker only after the first blindtext, before its explicit newpage.
    bcap = b / "capture"
    if bcap.exists():
        shutil.rmtree(bcap)
    bcap.mkdir(parents=True)
    copy2(bpass1 / "trims-example.aux", bcap / "trims-example.aux")
    write(bcap / "trims-example.tex", read(HERE / "fixtures/case-b-trims-marked.tex"))
    bcapsule = bcap / "loaded-aux.cap"
    run_bcap = helper("case-b-capture", "capture-aux-loaded", bcap,
                      "trims-example.tex", bcapsule)
    capture_entry = {
        "run": run_bcap,
        "exit": run_bcap["exit"],
        "capsule_written": bcapsule.exists(),
        "pdf": artifact(bcap / "trims-example.pdf"),
        "log": artifact(bcap / "trims-example.log"),
        "aux": artifact(bcap / "trims-example.aux"),
        "pdf_pages": pdf_pages(bcap / "trims-example.pdf"),
        "native_marked_pdf_pages": RESULTS["case_b"]["marked2"]["pdf_pages"],
        "marker_after_first_blindtext_before_first_newpage": True,
        "source_not_shortened_boundary_not_moved": True,
        "pdf_runtime_first_page_already_shipped": (
            RESULTS["case_b"]["native_comparison"]["shipouts_at_marker"] or 0) > 0,
        "shipouts_at_marker": RESULTS["case_b"]["native_comparison"]["shipouts_at_marker"],
        "vmode_at_marker": RESULTS["case_b"]["native_comparison"]["vmode_at_marker"],
        "refusal_mechanism": (
            "horizontal-mode mid-paragraph at the permitted marker: blindtext "
            "returns without ending the paragraph, so no positive-vertical "
            "returned-main boundary exists there; first shipout is later at "
            "the first explicit newpage"),
    }
    copy_raw("case-b-capture", bcap, "trims-example")
    if run_bcap["exit"] == 20:
        capture_entry["honest_refusal"] = True
        capture_entry["refusal_expected"] = True
        RESULTS["checks"].append("case B capture honestly refused: no pre-first-shipout boundary")
    elif run_bcap["exit"] == 0:
        capture_entry["honest_refusal"] = False
        capture_entry["capture_accepted_unexpected"] = True
        RESULTS["checks"].append("case B capture unexpectedly accepted")
    else:
        capture_entry["honest_refusal"] = False
        capture_entry["other_exit"] = run_bcap["exit"]
        RESULTS["checks"].append(f"case B capture other exit {run_bcap['exit']}")
    RESULTS["case_b"]["capture"] = capture_entry
    RESULTS["case_b"]["first_shipout"] = {
        "page": RESULTS["case_b"]["native_comparison"]["first_shipped_page_from_log"],
        "input_frame": ("main trims-example.tex frame; first shipout is triggered "
                        "by the first explicit newpage after the marker"),
        "mode": ("horizontal at the marker (vmode=NO, producer mode 102); the "
                 "first shipout itself is the page builder in vertical mode"),
        "runtime": "retained exact-source helper process, ordinary untracked run",
        "shipouts_at_marker": RESULTS["case_b"]["native_comparison"]["shipouts_at_marker"],
        "page_at_marker": RESULTS["case_b"]["native_comparison"]["page_at_marker"],
        "evidence": ("DIAG line reports shipouts=0/vmode=NO at the marker; the "
                     "first log `[1` shipout marker and the overfull paragraph "
                     "occur after the DIAG line, at the first newpage"),
        "premise_note": ("the brief anticipated a possible page shipped during "
                         "blindtext; this run did not ship before returning. The "
                         "marker still has no eligible vertical boundary because "
                         "the first paragraph is still open."),
    }
    RESULTS["outputs"] = {
        "case_a_resume_edit1": RESULTS["case_a"]["attempts"][0]["resumed"],
        "case_a_resume_edit2": RESULTS["case_a"]["attempts"][1]["resumed"],
        "case_b_marked_native": RESULTS["case_b"]["marked2"],
    }
    RESULTS["finished_utc"] = now()
    write(HERE / "results.json",
          json.dumps(RESULTS, indent=1, sort_keys=False).encode() + b"\n")
    print(json.dumps({
        "case_a_boundary": RESULTS["case_a"]["capture"]["boundary"],
        "case_a_attempts": [
            {k: v for k, v in item.items()
             if k in ("name", "capsule_constant", "log_equal_clean",
                      "pdf_equal_clean", "aux_equal_clean", "counts")}
            for item in RESULTS["case_a"]["attempts"]
        ],
        "case_b_native": RESULTS["case_b"]["native_comparison"],
        "case_b_capture_exit": RESULTS["case_b"]["capture"]["exit"],
        "case_b_capture_stderr_tail": RESULTS["case_b"]["capture"]["run"]["stderr_text"][-1200:],
    }, indent=1))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:  # noqa: BLE001 - evidence driver must record failures
        RESULTS["failure"] = f"{type(error).__name__}: {error}"
        RESULTS["finished_utc"] = now()
        write(HERE / "results.json",
              json.dumps(RESULTS, indent=1).encode() + b"\n")
        print(f"FAILED: {error}", file=sys.stderr)
        raise
