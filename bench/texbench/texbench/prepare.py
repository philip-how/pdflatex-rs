"""Source staging: unmodified by default, audited preparation only on request."""

import json
from pathlib import Path
import shutil

from .build import execute
from .corpus import ROOT, CorpusError, tree_digest


VARIANTS = ("unmodified", "prepared")


def prepare(case: dict, destination: Path, *, timeout: float, variant: str = "unmodified") -> dict:
    """Copy a source tree, optionally applying the old preparation recipe.

    ``unmodified`` is the default and is what PLAN requires.  ``prepared`` is
    an explicitly labelled variant that applies the compatibility edits from
    ``corpus/preparations.json``, injects Latin Modern and converts EPS assets
    (the recipe used before the trial plan tightened the corpus).
    """
    if variant not in VARIANTS:
        raise ValueError(f"Unknown source variant: {variant}")
    shutil.copytree(case["source"], destination)
    spec = json.loads((ROOT / "corpus/preparations.json").read_text())["papers"].get(case["id"], {})
    info = {"variant": variant, "replacements": [], "converted_eps": [],
            "latin_modern_injected": False}
    if variant == "prepared":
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
            for eps in sorted(destination.rglob("*.eps")):
                pdf = eps.with_suffix(".pdf")
                converted = eps.with_name(eps.stem + "-eps-converted-to.pdf")
                if pdf.exists() or converted.exists():
                    raise CorpusError(f"Refusing to overwrite an upstream EPS companion: {eps}")
                execute(["epstopdf", "--outfile=" + str(pdf), str(eps)], destination,
                        eps.with_suffix(".conversion.txt"), timeout)
                shutil.copyfile(pdf, converted)
                info["converted_eps"].append(eps.relative_to(destination).as_posix())
    info["prepared_tree_sha256"] = tree_digest(destination)
    return info
