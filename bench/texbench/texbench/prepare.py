"""Source staging: unmodified by default, audited preparation only on request."""

import json
from pathlib import Path
import shutil

from .build import execute
from .corpus import ROOT, CorpusError, tree_digest


VARIANTS = ("unmodified", "prepared")
COMPILE_FIX_VARIANT = "unmodified+compile-fix"


def _paper_specs(filename: str) -> dict:
    return json.loads((ROOT / "corpus" / filename).read_text())["papers"]


def _convert_eps(destination: Path, info: dict, timeout: float) -> None:
    for eps in sorted(destination.rglob("*.eps")):
        pdf = eps.with_suffix(".pdf")
        converted = eps.with_name(eps.stem + "-eps-converted-to.pdf")
        if pdf.exists() or converted.exists():
            raise CorpusError(f"Refusing to overwrite an upstream EPS companion: {eps}")
        execute(["epstopdf", "--outfile=" + str(pdf), str(eps)], destination,
                eps.with_suffix(".conversion.txt"), timeout)
        shutil.copyfile(pdf, converted)
        info["converted_eps"].append(eps.relative_to(destination).as_posix())


def _apply_compile_edits(destination: Path, case_id: str, edits: list[dict],
                         info: dict) -> None:
    for edit in edits:
        path = destination / edit["file"]
        text = path.read_text()
        if text.count(edit["before"]) != 1:
            raise CorpusError(
                f"{case_id}: compile fix did not match exactly once: {edit['file']}")
        path.write_text(text.replace(edit["before"], edit["after"]))
        info["compile_fixes"].append({"file": edit["file"], "before": edit["before"],
                                      "after": edit["after"],
                                      "reason": edit.get("reason", "")})


def prepare(case: dict, destination: Path, *, timeout: float, variant: str = "unmodified") -> dict:
    """Copy a source tree, applying the recorded compile fix for the case.

    ``unmodified`` is the default and is what PLAN requires.  A paper whose
    pristine source cannot compile under the pinned pdfLaTeX gets the smallest
    recorded source edit (``corpus/compile-fixes.json``) plus any asset staging
    the reference needs; the staged tree is then compiled identically by both
    engines and labelled ``unmodified+compile-fix``.  ``prepared`` is a
    separate, explicitly labelled variant that applies the compatibility edits
    from ``corpus/preparations.json``, injects Latin Modern and converts EPS
    assets (the recipe used before the trial plan tightened the corpus).
    """
    if variant not in VARIANTS:
        raise ValueError(f"Unknown source variant: {variant}")
    shutil.copytree(case["source"], destination)
    info = {"variant": variant, "compile_fixes": [], "replacements": [],
            "converted_eps": [], "latin_modern_injected": False}
    if variant == "unmodified":
        spec = _paper_specs("compile-fixes.json").get(case["id"], {})
        _apply_compile_edits(destination, case["id"], spec.get("edits", []), info)
        if spec.get("convert_eps"):
            _convert_eps(destination, info, timeout)
            info["converted_eps_reason"] = spec.get("convert_reason", "")
        if info["compile_fixes"] or info["converted_eps"]:
            info["variant"] = COMPILE_FIX_VARIANT
    else:
        spec = _paper_specs("preparations.json").get(case["id"], {})
        info["replacements"] = spec.get("replacements", [])
        for replacement in info["replacements"]:
            path = destination / replacement["file"]
            text = path.read_text()
            if text.count(replacement["before"]) != 1:
                raise CorpusError(f"{case['id']}: compatibility edit did not match exactly once: {replacement['file']}")
            path.write_text(text.replace(replacement["before"], replacement["after"]))
        # Old preparation recipe: use Latin Modern for both engines so the
        # comparison is not dominated by a Computer Modern / Latin Modern
        # design mismatch.
        main = destination / case["main"]
        if main.is_file():
            text = main.read_text()
            if (
                "\\usepackage{lmodern}" not in text
                and "\\documentclass" in text
                and "\\documentstyle" not in text
            ):
                marker = "\\begin{document}"
                if text.count(marker) >= 1:
                    text = text.replace(marker, "\\usepackage{lmodern}\n" + marker, 1)
                    main.write_text(text)
                    info["latin_modern_injected"] = True
        if spec.get("convert_eps"):
            _convert_eps(destination, info, timeout)
    info["prepared_tree_sha256"] = tree_digest(destination)
    return info
