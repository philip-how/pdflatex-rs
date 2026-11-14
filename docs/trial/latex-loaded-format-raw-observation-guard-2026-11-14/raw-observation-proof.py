#!/usr/bin/env python3
"""Focused proof for the loaded-format raw-file observation guard.

Requires:
  EXE   path to the lrs-vm lib test executable
  FORMAT path to the retained genuine schema-33 .lfmt
The script creates an isolated work tree under WORK_ROOT (default:
/var/tmp/raw-observation-guard-proof) and drives the ignored loaded-format
process helper.  It does not use the reference engine.
"""
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import threading

WORK = pathlib.Path(os.environ.get("WORK_ROOT", "/var/tmp/raw-observation-guard-proof"))
EXE = os.environ.get("EXE")
FORMAT = os.environ.get(
    "FORMAT",
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt",
)
if not EXE:
    sys.exit("set EXE to the lrs-vm lib test executable")

BASE = (
    r"""\documentclass{article}
\begin{document}
\def\savedmacro{SAVED-MACRO}
\newcount\savedcount
\savedcount=42
First paragraph uses \savedmacro{} and register \the\savedcount; \textbf{bold text} loads the bold face before capture.

\catcode`\|=13 \let|=\relax
|
Second paragraph writes a label\label{sec:first} and references \ref{sec:first}.

\end{document}
"""
).encode()

ENV = dict(
    os.environ,
    SOURCE_DATE_EPOCH="1763000000",
    FORCE_SOURCE_DATE="1",
    LRS_LOADED_FORMAT=FORMAT,
)
ENV.pop("LRS_MAX_PRINT_LINE", None)
ENV.pop("LRS_LOG_OPENOUT", None)


def split_lines(data):
    """Mirror Host::split_lines: drop trailing blanks and CR before LF."""
    lines, cur = [], bytearray()
    for byte in data:
        if byte == 0x0A:
            if cur[-1:] == b"\r":
                cur = cur[:-1]
            lines.append(bytes(cur))
            cur = bytearray()
        else:
            cur.append(byte)
    if cur:
        lines.append(bytes(cur))
    if not lines:
        lines.append(b"")
    return [line.rstrip(b" ") for line in lines]


def run(role, cwd, source, capsule=None):
    env = dict(ENV, LRS_LOADED_ROLE=role, LRS_LOADED_SOURCE=str(source))
    if capsule is not None:
        env["LRS_LOADED_CAPSULE"] = str(capsule)
    proc = subprocess.run(
        [
            EXE,
            "--exact",
            "checkpoint::tests::loaded_checkpoint_process_helper",
            "--nocapture",
            "--test-threads=1",
        ],
        cwd=cwd,
        env=env,
        capture_output=True,
    )
    (cwd / (role + ".stdout")).write_bytes(proc.stdout)
    (cwd / (role + ".stderr")).write_bytes(proc.stderr)
    return proc


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def raw_semantic(root):
    case = root / "raw-semantic"
    (case / "src").mkdir(parents=True)
    job = case / "job"
    job.mkdir()
    source = case / "src" / "article.tex"
    text = (
        BASE.replace(
            b"\\begin{document}",
            b"\\input{reviewpkg.sty}\n"
            b"\\edef\\reviewword{\\pdfmdfivesum file {reviewpkg.sty}}\n"
            b"\\begin{document}\n\\openin2=sync.pipe \\closein2\n",
        ).replace(b"First paragraph", b"\\reviewword{} First paragraph")
    )
    source.write_bytes(text)
    shutil.copy(source, job / source.name)
    package = job / "reviewpkg.sty"
    old = b"\\def\\reviewword{OLDWORD}\n"
    new = b"\\def\\reviewword{OLDWORD}   \r\n"
    package.write_bytes(old)
    assert split_lines(old) == split_lines(new), "control bytes are not normalized-equal"
    fifo = job / "sync.pipe"
    os.mkfifo(fifo)

    def release():
        fd = os.open(fifo, os.O_WRONLY)
        package.write_bytes(new)
        os.close(fd)
        fd = os.open(fifo, os.O_WRONLY)
        os.write(fd, b"go\n")
        os.close(fd)

    thread = threading.Thread(target=release, daemon=True)
    thread.start()
    proc = run("capture", job, source, job / "loaded.cap")
    thread.join(timeout=5)
    stderr = (job / "capture.stderr").read_bytes()
    assert proc.returncode == 20, (proc.returncode, stderr.decode(errors="replace"))
    assert b"raw-file:" in stderr and b"pdfmdfivesum file" in stderr
    assert b"no longer matches the current file" in stderr
    assert not (job / "loaded.cap").exists(), "rejected capture wrote a capsule"
    assert not (job / "article.pdf").exists(), "rejected capture wrote a PDF"
    assert package.read_bytes() == new
    return {
        "capture_exit": proc.returncode,
        "capsule_written": (job / "loaded.cap").exists(),
        "pdf_written": (job / "article.pdf").exists(),
        "old_md5": hashlib.md5(old).hexdigest().upper(),
        "new_md5": hashlib.md5(new).hexdigest().upper(),
        "old_bytes": len(old),
        "new_bytes": len(new),
        "normalized_equal": split_lines(old) == split_lines(new),
        "stderr": stderr.decode(errors="replace").strip(),
    }


def normalized_main(root):
    case = root / "normalized-main"
    (case / "src").mkdir(parents=True)
    job = case / "job"
    job.mkdir()
    source = case / "src" / "article.tex"
    text = BASE.replace(
        b"\\begin{document}", b"\\begin{document}\n\\openin2=sync.pipe \\closein2\n"
    )
    source.write_bytes(text)
    shutil.copy(source, job / source.name)
    fifo = job / "sync.pipe"
    os.mkfifo(fifo)
    new = text.replace(b"\n", b"   \r\n")
    assert split_lines(text) == split_lines(new), "main change is not normalized-equal"

    def release():
        fd = os.open(fifo, os.O_WRONLY)
        source.write_bytes(new)
        os.close(fd)
        fd = os.open(fifo, os.O_WRONLY)
        os.write(fd, b"go\n")
        os.close(fd)

    thread = threading.Thread(target=release, daemon=True)
    thread.start()
    capture = run("capture", job, source, job / "loaded.cap")
    thread.join(timeout=5)
    assert capture.returncode == 0, (capture.returncode, (job / "capture.stderr").read_text())
    assert (job / "loaded.cap").exists()
    fifo.unlink()
    fifo.write_bytes(b"go\n")
    resume = run("resume", job, source, job / "loaded.cap")
    assert resume.returncode == 0, resume.stderr.decode(errors="replace")
    native = case / "native"
    native.mkdir()
    shutil.copy(source, native / source.name)
    (native / "sync.pipe").write_bytes(b"go\n")
    current = run("run", native, source)
    assert current.returncode == 0, current.stderr.decode(errors="replace")
    pdf_equal = (job / "article.pdf").read_bytes() == (native / "article.pdf").read_bytes()
    aux_equal = (job / "article.aux").read_bytes() == (native / "article.aux").read_bytes()
    assert pdf_equal and aux_equal, (pdf_equal, aux_equal)
    return {
        "capture_exit": capture.returncode,
        "resume_exit": resume.returncode,
        "native_exit": current.returncode,
        "pdf_equal": pdf_equal,
        "aux_equal": aux_equal,
        "source_bytes_before": len(text),
        "source_bytes_after": len(new),
        "normalized_equal": split_lines(text) == split_lines(new),
        "pdf_sha256": sha256(job / "article.pdf"),
        "aux_sha256": sha256(job / "article.aux"),
        "stderr": (job / "capture.stderr").read_text(errors="replace").strip(),
    }


def string_md5(root):
    case = root / "string-md5"
    (case / "src").mkdir(parents=True)
    job = case / "job"
    job.mkdir()
    source = case / "src" / "article.tex"
    marker = "\\catcode`\\|=13 \\let|=\\relax\n|\n"
    prelude = "\\edef\\rawprobe{\\pdfmdfivesum{ordinary-string}}\n"
    text = BASE.replace(marker.encode(), (prelude + marker).encode(), 1)
    source.write_bytes(text)
    shutil.copy(source, job / source.name)
    capture = run("capture", job, source, job / "loaded.cap")
    assert capture.returncode == 0, capture.stderr.decode(errors="replace")
    resume = run("resume", job, source, job / "loaded.cap")
    assert resume.returncode == 0, resume.stderr.decode(errors="replace")
    assert (job / "article.pdf").exists()
    return {
        "capture_exit": capture.returncode,
        "resume_exit": resume.returncode,
        "pdf_sha256": sha256(job / "article.pdf"),
        "stderr": (job / "capture.stderr").read_text(errors="replace").strip(),
    }


def main():
    if WORK.exists():
        shutil.rmtree(WORK)
    WORK.mkdir(parents=True)
    result = {
        "exe": str(pathlib.Path(EXE).resolve()),
        "exe_sha256": sha256(pathlib.Path(EXE)),
        "format": str(pathlib.Path(FORMAT).resolve()),
        "format_sha256": sha256(pathlib.Path(FORMAT)),
        "raw_semantic": raw_semantic(WORK),
        "normalized_main": normalized_main(WORK),
        "string_md5": string_md5(WORK),
    }
    (WORK / "summary.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
