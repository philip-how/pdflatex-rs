"""Isolated multi-pass engine execution. Commands are argv, never shell strings.

The reference run determines the pass count and every external-tool output.
The candidate run is then forced to the same number of passes and receives the
identical BibTeX/Biber/makeindex outputs, so auxiliary-file differences are
differences produced by the engines rather than by a different schedule.
"""

from __future__ import annotations

import hashlib
import os
from pathlib import Path
import re
import signal
import subprocess


REFERENCE = ["pdflatex", "-no-shell-escape", "-interaction=nonstopmode", "-halt-on-error",
             "-file-line-error", "-recorder", "-synctex=1", "{main}"]
AUX_SUFFIXES = {".aux", ".toc", ".lof", ".lot", ".out", ".bbl", ".idx", ".ind", ".bcf", ".nav", ".snm"}
EXTERNAL_OUTPUT_SUFFIXES = {".bbl", ".ind"}


class BuildError(RuntimeError):
    def __init__(self, message: str, *, log: str | None = None):
        super().__init__(message)
        self.log = log


class CandidateMissing(BuildError):
    pass


def environment() -> dict[str, str]:
    return {**os.environ, "SOURCE_DATE_EPOCH": "946684800", "FORCE_SOURCE_DATE": "1",
            "TZ": "UTC", "LC_ALL": "C", "openin_any": "p", "openout_any": "p"}


def command(template: list[str], main: str, work: Path) -> list[str]:
    if not template or any(not isinstance(s, str) for s in template):
        raise ValueError("Engine command must be a nonempty JSON array of strings")
    values = {"main": main, "pdf": Path(main).stem + ".pdf",
              "jobname": Path(main).stem, "work": str(work)}
    result = []
    for arg in template:
        # Replace only our tokens; braces in a TeX snippet or wrapper remain literal.
        for name, value in values.items():
            arg = arg.replace("{" + name + "}", value)
        result.append(arg)
    return result


def execute(argv: list[str], cwd: Path, log: Path, timeout: float) -> None:
    with log.open("wb") as output:
        try:
            proc = subprocess.Popen(argv, cwd=cwd, env=environment(), stdout=output,
                                    stderr=subprocess.STDOUT, start_new_session=True)
        except OSError as exc:
            raise BuildError(f"Cannot start {argv[0]}: {exc}", log=str(log)) from exc
        try:
            code = proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired as exc:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
            raise BuildError(f"Timed out after {timeout}s: {argv[0]}", log=str(log)) from exc
    if code:
        tail = log.read_text(errors="replace")[-5000:]
        errors = re.findall(r"(?m)^(?:[^\n]+:\d+:.*|!.*|l\.\d+.*)$", tail)
        context = "\n".join(errors[:10]) + "\n" + tail[-1800:] if errors else tail
        raise BuildError(f"Command exited {code}: {argv[0]}\n{context}", log=str(log))


def _aux_files(work: Path) -> dict[str, bytes]:
    return {p.relative_to(work).as_posix(): p.read_bytes()
            for p in sorted(work.rglob("*"))
            if p.is_file() and p.suffix in AUX_SUFFIXES}


def _hashes(files: dict[str, bytes]) -> dict[str, str]:
    return {name: hashlib.sha256(data).hexdigest() for name, data in sorted(files.items())}


def _external_outputs(work: Path) -> dict[str, bytes]:
    return {p.relative_to(work).as_posix(): p.read_bytes()
            for p in sorted(work.rglob("*"))
            if p.is_file() and p.suffix in EXTERNAL_OUTPUT_SUFFIXES}


def _run_external_tools(work: Path, main: str, number: int, timeout: float,
                        bib_state: dict[str, str], index_state: dict[str, str],
                        bcf_state: list[str | None]) -> list[dict]:
    commands = []
    # Biber is driven by a .bcf file and replaces BibTeX.
    bcfs = sorted(work.rglob("*.bcf"))
    if bcfs:
        state = hashlib.sha256(b"".join(p.read_bytes() for p in bcfs)).hexdigest()
        bbl = work / (Path(main).stem + ".bbl")
        if not bbl.exists() or state != bcf_state[0]:
            log = work / f"biber-{number}.txt"
            argv = ["biber", Path(main).stem]
            execute(argv, work, log, timeout)
            commands.append({"argv": argv, "log": log.name, "tool": "biber", "pass": number})
        bcf_state[0] = state
    for aux in sorted(work.rglob("*.aux")):
        data = aux.read_text(errors="replace")
        if "\\bibdata{" not in data:
            continue
        # Reference/citation changes require another BibTeX run, but ignore
        # pagination labels which cannot affect bibliography generation.
        bib_input = "\n".join(re.findall(r"\\(?:citation|bibdata|bibstyle)\{[^\n]*", data))
        state = hashlib.sha256(bib_input.encode()).hexdigest()
        key = aux.relative_to(work).as_posix()
        if not aux.with_suffix(".bbl").exists() or (key in bib_state and bib_state[key] != state):
            log = work / f"bibtex-{number}-{aux.stem}.txt"
            argv = ["bibtex", aux.relative_to(work).with_suffix("").as_posix()]
            execute(argv, work, log, timeout)
            commands.append({"argv": argv, "log": log.name, "tool": "bibtex", "pass": number})
        bib_state[key] = state
    for idx in sorted(work.rglob("*.idx")):
        state = hashlib.sha256(idx.read_bytes()).hexdigest()
        key = idx.relative_to(work).as_posix()
        if not idx.with_suffix(".ind").exists() or (key in index_state and index_state[key] != state):
            log = work / f"makeindex-{number}-{idx.stem}.txt"
            argv = ["makeindex", idx.relative_to(work).with_suffix("").as_posix()]
            execute(argv, work, log, timeout)
            commands.append({"argv": argv, "log": log.name, "tool": "makeindex", "pass": number})
        index_state[key] = state
    return commands


def build(template: list[str], main: str, work: Path, *, timeout: float = 120,
          max_passes: int = 4, passes: int | None = None,
          external: dict[int, dict[str, bytes]] | None = None,
          run_tools: bool = True) -> dict:
    """Run an engine, optionally with the reference's fixed pass schedule.

    ``passes`` forces an exact number of engine invocations (candidate mode).
    ``external`` maps a pass number to files that must be installed after that
    pass (the reference's BibTeX/Biber/makeindex outputs).  ``run_tools`` is
    true for the reference run, which determines those files.
    """
    if max_passes < 2:
        raise ValueError("At least two passes are required to establish convergence")
    if passes is not None and passes < 1:
        raise ValueError("Forced pass count must be positive")
    # TeX emits job files in cwd, even when the input is in a subdirectory.
    pdf = work / (Path(main).stem + ".pdf")
    argv = command(template, main, work)
    previous = None
    bib_state: dict[str, str] = {}
    index_state: dict[str, str] = {}
    bcf_state: list[str | None] = [None]
    commands = []
    snapshots: list[dict] = []
    external_outputs: dict[int, dict[str, bytes]] = {}
    tools: list[dict] = []
    converged = False
    total = passes if passes is not None else max_passes
    for number in range(1, total + 1):
        # An engine that exits successfully without writing output must not reuse
        # a PDF from an earlier pass.
        pdf.unlink(missing_ok=True)
        log = work / f"engine-pass-{number}.txt"
        execute(argv, work, log, timeout)
        commands.append({"argv": argv, "log": log.name, "pass": number})
        if pdf.is_symlink():
            raise BuildError("Engine output PDF is a symlink", log=str(log))
        if not pdf.is_file() or not pdf.stat().st_size:
            raise BuildError(f"Engine produced no PDF at {pdf.name}", log=str(log))
        did_tool = False
        if run_tools:
            ran = _run_external_tools(work, main, number, timeout, bib_state, index_state, bcf_state)
            if ran:
                did_tool = True
                tools.extend(ran)
            external_outputs[number] = _external_outputs(work)
        elif external and number in external:
            for relative, data in external[number].items():
                path = work / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
        files = _aux_files(work)
        snapshots.append({"pass": number, "files": files, "sha256": _hashes(files)})
        state = snapshots[-1]["sha256"]
        if passes is None and number >= 2 and state == previous and not did_tool:
            converged = True
            break
        previous = state
    if passes is None and not converged:
        raise BuildError(f"Auxiliary files did not converge after {max_passes} passes",
                         log=str(work / f"engine-pass-{total}.txt"))
    latex_log = work / (Path(main).stem + ".log")
    text = latex_log.read_text(errors="replace") if latex_log.exists() else (
        (work / f"engine-pass-{len(commands)}.txt").read_text(errors="replace"))
    if passes is None:
        unresolved = re.findall(
            r"[^\n]*(?:undefined references|undefined citations|Citation[^\n]*undefined|Reference[^\n]*undefined|Rerun to get|run LaTeX again)[^\n]*",
            text, re.I)
        if unresolved:
            raise BuildError("Unresolved references/citations after convergence:\n" + "\n".join(unresolved[:10]),
                             log=str(work / f"engine-pass-{len(commands)}.txt"))
    return {"pdf": pdf.name, "passes": len(commands), "commands": commands,
            "auxiliary_sha256": snapshots[-1]["sha256"],
            "snapshots": snapshots, "external_outputs": external_outputs,
            "external_commands": tools, "converged": converged,
            "warnings": re.findall(r"[^\n]*(?:Warning:|Overfull|Underfull)[^\n]*", text)[:100]}
