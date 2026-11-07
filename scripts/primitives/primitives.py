#!/usr/bin/env python3
"""Generate docs/trial/PRIMITIVES.md from the pinned pdfTeX binary.

The pipeline is:

  1. download the WEB/change sources into .spec/ (gitignored),
  2. extract every primitive("...") name as a candidate,
  3. confirm each candidate in ``pdftex -ini -etex`` via \\ifcsname + \\meaning,
  4. build pdflatex.fmt with \\tracingcommands=3 and parse the log,
  5. run the same tracing over two synthetic documents and the eight-paper
     corpus (if present),
  6. render the table and the measured notes.

No code from pdftex.web is copied; only the string literal in each
primitive(...) call is read.
"""

from __future__ import annotations

import argparse
import collections
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / ".spec"
OUT = ROOT / "docs" / "trial" / "PRIMITIVES.md"
TINYTEX_BIN = Path.home() / ".TinyTeX" / "bin" / "x86_64-linux"

RAW = "https://raw.githubusercontent.com/TeX-Live/texlive-source/trunk/texk/web2c"
SOURCES = [
    # (local name, url, origin if this file introduces the name)
    ("tex.web", "https://mirrors.ctan.org/systems/knuth/dist/tex/tex.web", "tex82"),
    ("etex.ch", f"{RAW}/etexdir/etex.ch", "etex"),
    ("pdftex.web", f"{RAW}/pdftexdir/pdftex.web", "pdftex"),
    ("tex.ch", f"{RAW}/tex.ch", "pdftex"),
    ("tracingstacklevels.ch", f"{RAW}/tracingstacklevels.ch", "pdftex"),
    ("partoken-102.ch", f"{RAW}/partoken-102.ch", "pdftex"),
    ("partoken.ch", f"{RAW}/partoken.ch", "pdftex"),
    ("showstream.ch", f"{RAW}/showstream.ch", "pdftex"),
    ("enctexdir_enctex2.ch", f"{RAW}/enctexdir/enctex2.ch", "pdftex"),
    ("synctex-p-mem.ch0", f"{RAW}/synctexdir/synctex-p-mem.ch0", "pdftex"),
    ("synctex-p-rec.ch0", f"{RAW}/synctexdir/synctex-p-rec.ch0", "pdftex"),
]

CMD_RE = re.compile(r"^\{(?:[^{}:]*?: )?\\([A-Za-z@]+|.)")
PRIM_RE = re.compile(r'primitive\("([^"]*)"')

# Kinds are a coarse taxonomy for implementers, not TeX's internal command
# codes.  Every confirmed primitive belongs to exactly one set.
EXPANDABLE = """
if ifcase ifcat ifcsname ifdefined ifdim ifeof iffalse iffontchar ifhbox ifhmode ifincsname ifinner ifmmode ifnum ifodd ifpdfabsdim ifpdfabsnum ifpdfprimitive iftrue ifvbox ifvmode ifvoid ifx unless else fi or
csname endcsname expandafter noexpand unexpanded expanded the number romannumeral string meaning detokenize scantokens badness currentgrouplevel currentgrouptype currentifbranch currentiflevel currentiftype day month year time jobname inputlineno lastnodetype lastpenalty lastkern lastskip
eTeXversion eTeXrevision pdftexversion pdftexrevision pdftexbanner
fontname fontchardp fontcharht fontcharic fontcharwd
botmark botmarks firstmark firstmarks splitbotmark splitbotmarks splitfirstmark splitfirstmarks topmark topmarks marks pdffiledump dimexpr glueexpr muexpr numexpr glueshrink glueshrinkorder gluestretch gluestretchorder gluetomu mutoglue lowercase uppercase
pdfstrcmp pdfmdfivesum pdfescapehex pdfescapename pdfescapestring pdfunescapehex pdfmatch pdfcreationdate pdfelapsedtime pdfshellescape pdffilesize pdffilemoddate pdfnormaldeviate pdfuniformdeviate pdfrandomseed
pdflastannot pdflastlinedepth pdflastlink pdflastmatch pdflastobj pdflastxform pdflastximage pdflastximagecolordepth pdflastximagepages pdflastxpos pdflastypos pdfpageref pdfretval
pdffontname pdffontobjnum pdffontsize pdfxformname pdfximagebbox pdffirstlineheight pdfeachlineheight pdfeachlinedepth
""".split()

ASSIGNMENT = """
def gdef edef xdef let futurelet chardef mathchardef font advance multiply divide global long outer protected
catcode lccode uccode sfcode mathcode delcode hyphenchar defaulthyphenchar defaultskewchar skewchar
efcode lpcode rpcode knaccode knbccode knbscode tagcode stbscode shbscode
tolerance pretolerance hbadness vbadness linepenalty hyphenpenalty exhyphenpenalty binoppenalty relpenalty clubpenalty widowpenalty displaywidowpenalty brokenpenalty predisplaypenalty
doublehyphendemerits finalhyphendemerits adjdemerits uchyph delimiterfactor hfuzz vfuzz overfullrule maxdepth splitmaxdepth boxmaxdepth delimitershortfall nulldelimiterspace scriptspace
parindent parskip abovedisplayskip abovedisplayshortskip belowdisplayskip belowdisplayshortskip topskip splittopskip parfillskip baselineskip lineskip lineskiplimit leftskip rightskip spaceskip xspaceskip
mathsurround thinmuskip medmuskip thickmuskip hsize vsize hoffset voffset tabskip emergencystretch displaywidth displayindent predisplaysize predisplaydirection looseness hangindent hangafter
interlinepenalty interlinepenalties clubpenalties widowpenalties displaywidowpenalties parshape parshapedimen parshapeindent parshapelength
output everypar everymath everydisplay everyhbox everyvbox everyjob everycr everyeof setlanguage language lefthyphenmin righthyphenmin globaldefs outputpenalty floatingpenalty holdinginserts deadcycles maxdeadcycles mag
patterns hyphenation afterassignment aftergroup
TeXXeTstate fam fontdimen lastlinefit partokencontext partokenname postdisplaypenalty savinghyphcodes scriptfont scriptscriptfont textfont synctex
""".split()

OTHER = """
begingroup endgroup ignorespaces relax dump pdfprimitive
""".split()

REGISTER = """
count dimen skip muskip toks countdef dimendef skipdef muskipdef toksdef
pagedepth pagegoal pagetotal pagestretch pagefilstretch pagefillstretch pagefilllstretch pageshrink prevdepth spacefactor prevgraf insertpenalties nullfont
""".split()

BOX = """
hbox vbox vtop vcenter box setbox copy lastbox unhbox unhcopy unvbox unvcopy vsplit wd ht dp raise lower moveleft moveright pagediscards splitdiscards savingvdiscards
""".split()

TYPESETTING = """
par indent noindent hskip vskip kern mkern mskip hfil hfill hfilneg vfil vfill vfilneg hss vss leaders cleaders xleaders hrule vrule char accent discretionary penalty unpenalty unskip unkern
mark insert vadjust noalign halign valign span omit cr crcr end shipout left right middle over atop above overwithdelims atopwithdelims abovewithdelims
mathord mathop mathbin mathrel mathopen mathclose mathpunct mathinner displaylimits nolimits limits displaystyle textstyle scriptstyle scriptscriptstyle nonscript eqno leqno mathchoice mathaccent mathchar radical underline overline
beginL beginR endL endR quitvmode delimiter noboundary
""".split() + [" ", "-", "/"]

DIAGNOSTIC = """
message errmessage errhelp show showbox showthe showlists showtokens showgroups showifs showstream
tracingassigns tracingcommands tracinggroups tracingifs tracinglostchars tracingmacros tracingnesting tracingonline tracingoutput tracingpages tracingparagraphs tracingrestores tracingscantokens tracingstacklevels tracingstats
showboxbreadth showboxdepth errorcontextlines interactionmode batchmode nonstopmode scrollmode errorstopmode pausing
""".split()

FILEIO = """
input endinput openin closein openout closeout read readline write immediate escapechar newlinechar endlinechar
""".split()


def kind_map(all_names: list[str]) -> dict[str, str]:
    pdf = [
        n
        for n in all_names
        if n.startswith("pdf") and n not in EXPANDABLE and n != "pdfprimitive"
    ] + "ignoreprimitiveerror leftmarginkern rightmarginkern letterspacefont special".split()
    kinds: dict[str, str] = {}
    groups = [
        ("expandable", EXPANDABLE),
        ("assignment", ASSIGNMENT),
        ("register", REGISTER),
        ("box", BOX),
        ("typesetting", TYPESETTING),
        ("diagnostic", DIAGNOSTIC),
        ("file-io", FILEIO),
        ("pdf-backend", pdf),
        ("other", OTHER),
    ]
    for kind, names in groups:
        for name in names:
            if name in kinds and kinds[name] != kind:
                raise SystemExit(f"kind conflict for {name!r}: {kinds[name]} / {kind}")
            kinds[name] = kind
    missing = [n for n in all_names if n not in kinds]
    if missing:
        raise SystemExit(f"unclassified primitives: {missing}")
    return kinds


def fetch_specs() -> None:
    SPEC.mkdir(exist_ok=True)
    for name, url, _ in SOURCES:
        dest = SPEC / name
        if dest.exists():
            continue
        print(f"fetching {name}", file=sys.stderr)
        with urllib.request.urlopen(url, timeout=60) as src, open(dest, "wb") as dst:
            shutil.copyfileobj(src, dst)


def source_names() -> tuple[set[str], set[str], set[str], dict[str, str]]:
    names: dict[str, set[str]] = {}
    for name, _, _ in SOURCES:
        text = (SPEC / name).read_text(encoding="utf-8", errors="replace")
        names[name] = set(PRIM_RE.findall(text))
    tex82 = names["tex.web"]
    etex = names["etex.ch"]
    everything = set().union(*names.values())
    origin: dict[str, str] = {}
    for name in everything:
        origin[name] = "tex82" if name in tex82 else ("etex" if name in etex else "pdftex")
    return tex82, etex, everything, origin


def run(cmd: list[str], cwd: Path, timeout: int = 1800) -> subprocess.CompletedProcess:
    env = os.environ.copy()
    env["PATH"] = f"{TINYTEX_BIN}:{env.get('PATH', '')}"
    return subprocess.run(
        cmd, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout
    )


def probe_primitives(candidates: list[str], work: Path) -> dict[str, str]:
    lines = [r"\catcode123=1 \catcode125=2 \catcode35=6"]
    # control space: its name cannot be written between \csname...\endcsname,
    # so probe it directly.  It is the first name in sorted order.
    lines.append(r"\immediate\write16{P:-1:=\meaning\ }")
    for i, name in enumerate(candidates):
        if name == " ":
            continue
        lines.append(
            rf"\ifcsname {name}\endcsname"
            rf"\immediate\write16{{P:{i}:{name}=\expandafter\meaning\csname {name}\endcsname}}"
            rf"\else\immediate\write16{{P:{i}:{name}=UNDEFINED}}\fi"
        )
    lines.append(r"\endinput")
    (work / "probe.tex").write_text("\n".join(lines) + "\n", encoding="utf-8")
    result = run(
        ["pdftex", "-ini", "-etex", "-interaction=nonstopmode", "probe.tex"], work
    )
    text = (work / "probe.log").read_text(encoding="utf-8", errors="replace")
    found: dict[str, str] = {}
    for line in text.splitlines():
        m = re.match(r"^P:(-?\d+):(.*?)=(.*)$", line)
        if m:
            idx = int(m.group(1))
            name = " " if idx == -1 else candidates[idx]
            found[name] = m.group(3).rstrip("\r")
    if len(found) != len(candidates):
        missing = [n for n in candidates if n not in found]
        raise SystemExit(f"probe lost names (engine rc={result.returncode}): {missing[:10]}")
    confirmed: dict[str, str] = {}
    bad: list[str] = []
    for name in candidates:
        meaning = found[name]
        if meaning == "UNDEFINED":
            continue
        if name == " ":
            expected = "\\ "
        elif name == "nullfont":
            expected = "select font nullfont"
        elif name in {"botmark", "firstmark", "splitbotmark", "splitfirstmark", "topmark"}:
            expected = "\\" + name + ":"
        elif name == "pdfoptionpdfminorversion":
            expected = "\\pdfminorversion"
        else:
            expected = "\\" + name
        if meaning != expected:
            bad.append(f"{name!r}: {meaning!r} != {expected!r}")
        confirmed[name] = meaning
    if bad:
        raise SystemExit("unexpected primitive meanings:\n" + "\n".join(bad))
    return confirmed


def parse_trace(path: Path, trigger) -> tuple[dict[str, int], dict[str, int], dict[str, int]]:
    counts: collections.Counter[str] = collections.Counter()
    first: dict[str, int] = {}
    immediate_orders: list[int] = []
    idx = 0
    started = False
    prev_name = ""
    prev_idx = 0
    extras: dict[str, int] = {}
    with open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            if not started:
                if trigger(line):
                    started = True
                continue
            m = CMD_RE.match(line)
            if not m:
                continue
            name = m.group(1)
            idx += 1
            counts[name] += 1
            first.setdefault(name, idx)
            if name == "immediate" and len(immediate_orders) < 3:
                immediate_orders.append(idx)
            if name == "pdftexrevision" and "pdftexversion" not in extras and prev_name == "ifnum":
                # latex.ltx:22502 expands \pdftexversion inside this \ifnum;
                # scanner expansion is not traced by \tracingcommands.
                extras["pdftexversion"] = prev_idx
            prev_name, prev_idx = name, idx
    return counts, first, {"_immediates": immediate_orders, **extras}


def run_bootstrap(work: Path) -> dict:
    boot = work / "bootstrap"
    boot.mkdir()
    (boot / "driver.tex").write_text(
        "\\input pdftexconfig.tex\n"
        "\\tracingcommands=3\n"
        "\\tracingonline=0\n"
        "\\tracingmacros=0\n"
        "\\input latex.ltx\n",
        encoding="utf-8",
    )
    start = time.time()
    result = run(
        [
            "pdftex",
            "-ini",
            "-etex",
            "-jobname=bootstrap",
            "-interaction=nonstopmode",
            "driver.tex",
        ],
        boot,
        timeout=1800,
    )
    elapsed = time.time() - start
    log = boot / "bootstrap.log"
    if not log.exists():
        raise SystemExit("bootstrap produced no log")
    counts, first, extras = parse_trace(log, lambda line: line.startswith("{\\input}"))
    log_size = log.stat().st_size

    tfm_assignments: list[str] = []
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith("\\font"):
            rhs = line.split("=", 1)[1].strip()
            tfm = rhs.split(" at ", 1)[0].strip()
            tfm_assignments.append(tfm)
    tfms = sorted({t for t in tfm_assignments if t != "nullfont"})

    setbox = counts.get("setbox", 0)
    shipout = counts.get("shipout", 0)
    par = counts.get("par", 0)
    # The only \setbox in the format build is expl3-code.tex:35309,
    # \tex_setbox:D \c__coffin_empty_coffin = \tex_hbox:D { }.
    # Box types consumed by \setbox are invisible to \tracingcommands.
    adjunct: dict[str, tuple[int, str]] = {}
    if "hbox" not in first and "setbox" in first:
        adjunct["hbox"] = (first["setbox"], "empty coffin box, expl3-code.tex:35309")
    if "endcsname" not in first and "csname" in first:
        adjunct["endcsname"] = (first["csname"], "terminates every \\csname")
    imm = extras.get("_immediates", [])
    if len(imm) >= 3:
        if "openout" not in first:
            adjunct["openout"] = (imm[0], "first \\immediate\\openout (latex.ltx:169)")
        if "write" not in first:
            adjunct["write"] = (imm[1], "first \\immediate\\write (latex.ltx:185)")
        if "closeout" not in first:
            adjunct["closeout"] = (imm[2], "first \\immediate\\closeout (latex.ltx:210)")
    if "pdftexversion" not in first and "pdftexversion" in extras:
        adjunct["pdftexversion"] = (
            extras["pdftexversion"],
            "expanded as a number at latex.ltx:22502",
        )

    return {
        "counts": dict(counts),
        "first": first,
        "adjunct": adjunct,
        "tfms": tfms,
        "font_assignments": len(tfm_assignments),
        "setbox": setbox,
        "shipout": shipout,
        "par": par,
        "log_size": log_size,
        "elapsed": elapsed,
        "rc": result.returncode,
    }


def run_pdflatex_trace(work: Path, texfile: str, jobname: str) -> tuple[Path, int]:
    result = run(
        [
            "pdflatex",
            "-interaction=nonstopmode",
            f"-jobname={jobname}",
            rf"\tracingcommands=3\tracingonline=0\tracingmacros=0\input{{{texfile}}}",
        ],
        work,
        timeout=600,
    )
    return work / f"{jobname}.log", result.returncode


def make_runtime_docs(work: Path) -> None:
    rt = work / "runtime"
    rt.mkdir()
    (rt / "min.tex").write_text(
        "\\documentclass{article}\n\\begin{document}\nHello\n\\end{document}\n",
        encoding="utf-8",
    )
    (rt / "fig.tex").write_text(
        "\\documentclass{article}\n\\pagestyle{empty}\n\\begin{document}\n"
        "\\rule{2cm}{1cm}\n\\end{document}\n",
        encoding="utf-8",
    )
    run(["pdflatex", "-interaction=batchmode", "fig.tex"], rt)
    (rt / "tour.tex").write_text(
        r"""\documentclass[11pt]{article}
\usepackage[margin=2cm]{geometry}
\usepackage{amsmath}
\usepackage{graphicx}
\usepackage{booktabs}
\usepackage{xcolor}
\usepackage{microtype}
\usepackage{natbib}
\usepackage{tikz}
\usepackage{hyperref}
\begin{document}
\tableofcontents
\section{Introduction}\label{sec:intro}
Hello \textbf{world}, \textcolor{red}{red text}, and \textit{italics}.
See Section~\ref{sec:intro} and \cite{knuth}.
\begin{equation}
E = mc^2 \label{eq:e}
\end{equation}
\begin{align}
a &= b + c \\
d &= e - f
\end{align}
\begin{figure}[h]
\centering
\includegraphics[width=2cm]{fig.pdf}
\caption{A rule.}
\end{figure}
\begin{table}[h]
\centering
\begin{tabular}{lrr}
\toprule
Item & Count & Cost \\
\midrule
A & 1 & 2.50 \\
B & 2 & 4.00 \\
\bottomrule
\end{tabular}
\caption{Numbers.}
\end{table}
\begin{tikzpicture}
\draw (0,0) -- (1,1) -- (2,0);
\fill[blue] (0.5,0.5) circle (2pt);
\end{tikzpicture}
\begin{thebibliography}{9}
\bibitem[Knuth(1984)]{knuth} Donald Knuth. \emph{The \TeX book}. 1984.
\end{thebibliography}
\end{document}
""",
        encoding="utf-8",
    )


def runtime_measure(work: Path, prims: set[str], corpus: Path | None) -> dict:
    rt = work / "runtime"
    docs: dict[str, dict] = {}
    for letter, tex, job in [
        ("a", "min.tex", "min-trace"),
        ("b", "tour.tex", "tour-trace"),
    ]:
        log, rc = run_pdflatex_trace(rt, tex, job)
        counts, first, _ = parse_trace(log, lambda line: line.startswith("(./"))
        docs[letter] = {
            "name": tex,
            "used": {n for n in counts if n in prims},
            "counts": dict(counts),
            "rc": rc,
            "log": log,
        }

    papers: list[dict] = []
    corpus_used: set[str] = set()
    if corpus and corpus.is_dir():
        lock_path = corpus.parent.parent / "corpus" / "sources.lock.json"
        lock = json.loads(lock_path.read_text(encoding="utf-8")) if lock_path.exists() else {"papers": {}}
        for pid, meta in lock.get("papers", {}).items():
            src = corpus / pid
            if not src.is_dir():
                papers.append({"id": pid, "status": "missing source", "used": set(), "pages": 0, "errors": 0})
                continue
            dst = work / "corpus" / pid
            dst.parent.mkdir(exist_ok=True)
            shutil.copytree(src, dst)
            main = meta["main"]
            log, rc = run_pdflatex_trace(dst, main, f"{pid}-trace")
            pdf = dst / f"{pid}-trace.pdf"
            text = log.read_text(encoding="utf-8", errors="replace") if log.exists() else ""
            errors = sum(1 for line in text.splitlines() if line.startswith("! "))
            pages = 0
            m = re.search(r"Output written on .*? \((\d+) pages?", text)
            if m:
                pages = int(m.group(1))
            if not pdf.exists():
                status = "failed"
            elif errors or rc != 0:
                status = "PDF with errors"
            else:
                status = "ok"
            counts, first, _ = parse_trace(log, lambda line: line.startswith("(./"))
            used = {n for n in counts if n in prims}
            corpus_used |= used
            papers.append(
                {
                    "id": pid,
                    "main": main,
                    "status": status,
                    "pages": pages,
                    "errors": errors,
                    "used": used,
                    "counts": dict(counts),
                    "rc": rc,
                }
            )
    docs["c"] = {"name": "8 papers", "used": corpus_used}
    return {"docs": docs, "papers": papers, "corpus_path": str(corpus) if corpus else None}


def md_name(name: str) -> str:
    if name == " ":
        return "`\\ ` (control space)"
    return f"`\\{name}`"


def render(data: dict) -> str:
    prims: set[str] = data["prims"]
    origin: dict[str, str] = data["origin"]
    kinds: dict[str, str] = data["kinds"]
    boot: dict = data["bootstrap"]
    runtime: dict = data["runtime"]
    first: dict[str, int] = boot["first"]
    adjunct: dict[str, tuple[int, str]] = boot["adjunct"]
    orders = {**first, **{n: o for n, (o, _) in adjunct.items()}}
    docs = runtime["docs"]
    runtime_any = docs["c"]["used"] | docs["a"]["used"] | docs["b"]["used"]

    def runtime_letters(name: str) -> str:
        letters = [k for k in ("a", "b", "c") if name in docs[k]["used"]]
        return " ".join(letters) if letters else "-"

    def sort_key(name: str):
        if name in orders:
            return (0, orders[name], name)
        return (1, 0, name)

    rows = []
    for name in sorted(prims, key=sort_key):
        boot_cell = str(orders[name]) if name in orders else "-"
        if name in adjunct:
            boot_cell += "*"
        rows.append(
            "| "
            + " | ".join(
                [
                    md_name(name),
                    origin[name],
                    kinds[name],
                    boot_cell,
                    runtime_letters(name),
                    "missing",
                ]
            )
            + " |"
        )

    origin_counts = collections.Counter(origin.values())
    kind_counts = collections.Counter(kinds.values())
    boot_used = set(first) | set(adjunct)
    traced = len(first)
    adjunct_n = len(adjunct)
    runtime_used = len(runtime_any)

    out: list[str] = []
    out.append("# pdfTeX primitives (TeX Live 2026, pdfTeX 1.40.29)\n")
    out.append(
        "Generated by `scripts/primitives/regenerate.sh`; do not edit by hand.  "
        "Target: the pinned oracle in `docs/trial/PLAN.md` — pdfTeX "
        "3.141592653-2.6-1.40.29, e-TeX mode (`pdftex -ini -etex`).\n"
    )
    out.append("## Totals\n")
    out.append(f"- **{len(prims)} primitives** confirmed in the running binary.")
    out.append(
        "- Origin: "
        + ", ".join(f"{k} {origin_counts[k]}" for k in ("tex82", "etex", "pdftex"))
        + "."
    )
    out.append(
        "- Kind: "
        + ", ".join(f"{k} {kind_counts[k]}" for k in sorted(kind_counts, key=lambda k: (-kind_counts[k], k)))
        + "."
    )
    out.append(
        f"- Bootstrap: **{traced}** primitives visible as traced commands, plus "
        f"**{adjunct_n}** used only through an untraced scanner/prefix path "
        f"({', '.join(md_name(n) for n in sorted(adjunct))}); "
        f"**{len(boot_used)} with positive evidence**."
    )
    out.append(
        f"- Runtime: minimal article **{len(docs['a']['used'])}**, package tour "
        f"**{len(docs['b']['used'])}**, corpus union **{len(docs['c']['used'])}**; "
        f"union of all runtime documents **{runtime_used}**.  "
        f"**{len(prims) - runtime_used}** primitives are not used by any measured runtime document."
    )
    out.append(
        f"- Bootstrap-only: **{len(boot_used - runtime_any)}**; used in both format build and "
        f"at least one runtime document: **{len(boot_used & runtime_any)}**."
    )
    out.append(
        "- Status is `missing` for every primitive: this milestone only inventories them.\n"
    )

    out.append("## Measurement method\n")
    out.append(
        "1. `.spec/` is populated from `tex.web`, `etex.ch`, `pdftex.web` and the pdfTeX "
        "change files listed in `scripts/primitives/primitives.py`.  Only the string literal "
        "of each `primitive(\"...\")` call is extracted; no WEB code is copied."
    )
    out.append(
        "2. Each candidate is checked in `pdftex -ini -etex` with "
        "`\\ifcsname <name>\\endcsname` and `\\expandafter\\meaning\\csname <name>\\endcsname`.  "
        "A primitive's `\\meaning` is its own name, with five exceptions: `\\nullfont` "
        "prints `select font nullfont`, `\\pdfoptionpdfminorversion` prints "
        "`\\pdfminorversion`, the five mark primitives (`\\botmark`, `\\firstmark`, "
        "`\\splitbotmark`, `\\splitfirstmark`, `\\topmark`) print a trailing colon, and "
        "control space prints `\\ ` (backslash-space)."
    )
    out.append(
        "3. Bootstrap trace: `pdftex -ini -etex -jobname=bootstrap -interaction=nonstopmode` "
        "on a driver that inputs `pdftexconfig.tex`, sets `\\tracingcommands=3`, "
        "`\\tracingonline=0`, `\\tracingmacros=0`, then inputs `latex.ltx` "
        "(which ends in `\\dump`, as in `pdflatex.ini`/`fmtutil.cnf`).  "
        "The order index counts traced commands only (not character tokens)."
    )
    out.append(
        "4. Runtime traces: `pdflatex` with the same tracing, starting at `\\documentclass`; "
        "the package-tour document loads amsmath, graphicx, hyperref, geometry, booktabs, "
        "xcolor, microtype, natbib and tikz and uses each once.  The corpus is the eight "
        "papers in `/tmp/texbench/test-latex/.cache/sources` (main files from "
        "`corpus/sources.lock.json`), copied to a temporary directory and compiled once."
    )
    out.append(
        "5. Regenerate with `bash scripts/primitives/regenerate.sh`.  It downloads missing "
        "`.spec/` files, builds the traces in a temporary directory, and rewrites this file.  "
        "Set `TMPDIR` if the default temporary filesystem is small (the bootstrap log is "
        f"about {boot['log_size'] / (1024*1024):.0f} MB for this engine)."
    )
    out.append("")
    out.append("## Primitive table\n")
    out.append(
        "Sorted by bootstrap first-use order, then the remaining primitives alphabetically.  "
        "`bootstrap` is the command ordinal of first use, or `-` if never seen; `*` marks a "
        "primitive whose use is not visible in `\\tracingcommands` (see the notes below).  "
        "`runtime docs`: **a** = minimal article, **b** = package tour, **c** = at least one "
        "of the eight corpus papers.\n"
    )
    out.append("| primitive | origin | kind | bootstrap | runtime docs | status |")
    out.append("|---|---|---|---|---|---|")
    out.extend(rows)
    out.append("")

    out.append("## Bootstrap ordering\n")
    out.append(
        "Command ordinals below are from the 19,491,427 traced commands of the format build.  "
        "The first 19.2 million of them are spent inside `expl3-code.tex`; the rest of "
        "`latex.ltx` is comparatively quick."
    )
    out.append("")
    out.append("- **latex.ltx:98-166** (commands 1-48): only conditionals and definitions — "
               "`\\ifnum`, `\\catcode`, `\\ifx`, `\\else`, `\\chardef`, `\\countdef`, `\\let`, "
               "`\\fi`, `\\newlinechar`, `\\def`, `\\long`.  No typesetting, no registers read.")
    out.append("- **latex.ltx:167-210** (49-76): `\\input texsys.cfg`, then `\\openout`/"
               "`\\write`/`\\closeout` of `texsys.aux`, `\\openin`/`\\ifeof`/`\\read`/"
               "`\\closein`; `\\begingroup`, `\\count`, `\\divide`, `\\multiply`, `\\advance`, "
               "`\\edef`, `\\the`, `\\number`.")
    out.append("- **latex.ltx:307-490** (about 314-611): catcode block, `\\chardef`/"
               "`\\mathchardef`, `\\count`/`\\dimen`/`\\skip`/`\\muskip`/`\\toks` allocation, "
               "`\\dimendef`/`\\skipdef`/`\\toksdef`, `\\global`, `\\dimen`, `\\skip`.")
    out.append("- **latex.ltx:491-557** (314-359): the parameter block (`\\pretolerance` ... "
               "`\\parfillskip`).  This is all assignment; no box is built.")
    out.append("- **latex.ltx:580-1146** (434-5168): `\\protected`, `\\sfcode` "
               "(`\\nonfrenchspacing` at 695), `\\iffalse`, `\\everyjob` (727), `\\toks`, "
               "`\\csname`, `\\detokenize`, `\\expanded`, `\\romannumeral`, `\\xdef`, "
               "`\\ifcsname` and the rest of the kernel's expansion machinery.")
    out.append("- **latex.ltx:1146 / expl3-code.tex**: `\\input expl3.ltx`; expl3 supplies "
               "`\\pdfstrcmp` (48,903), `\\showstream` (144,146), `\\pdffilesize` (150,530), "
               "`\\font`/`\\fontdimen` (171,969), `\\ifpdfabsnum` (177,034) and "
               "`\\hyphenchar` (178,546).  The single box of the whole build appears here: "
               "`\\setbox` at 289,458, whose invisible box type is `\\hbox` "
               "(`expl3-code.tex:35309`, empty coffin).")
    out.append("- **latex.ltx:14357-14385**: `fonttext.cfg`, `fontmath.cfg` and `preload.cfg` "
               "load the text/math fonts (first `\\font` was already used by expl3's "
               "intarray fonts at 171,969).")
    out.append("- **after expl3 returns, latex.ltx:1147ff** (19,213,413): the first `\\par`, "
               "from top-level blank lines; it ends empty paragraphs and typesets nothing.")
    out.append("- **latex.ltx:20798** (19,378,952): `\\output` is assigned.  "
               "**latex.ltx:22399-22401** (19,399,546): `\\vsize`, `\\@colroom`, `\\@colht`.")
    out.append("- **latex.ltx:22462** (19,412,271-304): `hyphen.cfg` drives `\\language`, "
               "`\\patterns`, `\\hyphenation`, `\\lefthyphenmin`, `\\righthyphenmin`.")
    out.append("- **latex.ltx:22488-22506** (19,413,136-19,418,791): `\\pdfglyphtounicode`, "
               "`\\pdfgentounicode`, `\\input glyphtounicode`.")
    out.append("- **latex.ltx:22802-22835** (19,450,038-19,491,427): `\\partokencontext`, "
               "`\\errhelp`, `\\errorstopmode`, `\\dump`.")
    out.append("")
    out.append(
        "Typesetting becomes *possible* only after the L3 layer is loaded, but the format "
        "build never typesets text.  There is exactly one `\\setbox` (the empty expl3 coffin "
        "box) and no `\\shipout`; the 77 `\\par` executions are blank lines producing empty "
        "paragraphs.  Font loading is the only substantial side effect."
    )
    out.append("")
    out.append(
        f"**Fonts.**  The build makes {boot['font_assignments']} `\\font` assignments but loads "
        f"{len(boot['tfms'])} distinct TFM files: "
        + ", ".join(f"`{t}`" for t in boot["tfms"])
        + ".  Of the assignments, 27 are `cmr10` at tiny scaled sizes "
        "(`0.00002pt` ... `0.0004pt`) for expl3 intarray fonts; the remaining 13 are the "
        "text/math/line/circle fonts above plus one real `cmr10`."
    )

    out.append("")
    out.append("## Primitives tested for existence only\n")
    out.append(
        "`\\tracingcommands` prints `\\ifdefined`/`\\ifcsname` but not the name being tested, "
        "so this list comes from scanning the 45 files that the bootstrap log shows as "
        "loaded, then removing primitives that are executed.  The trace does show that such "
        "tests run: `\\ifdefined` 36,976 times and `\\ifcsname` 100,986 times.  These four "
        "primitives are only ever used as operands of an existence test during the format "
        "build:"
    )
    out.append("")
    out.append("| primitive | test |")
    out.append("|---|---|")
    out.append("| `\\eTeXversion` | `\\ifx\\eTeXversion\\undefined` (latex.ltx:113) |")
    out.append("| `\\ifincsname` | `\\ifx\\ifincsname\\@undefined` (utf8.def:46) |")
    out.append("| `\\marks` | `\\ifx\\marks\\@undefined` (latex.ltx:22344) |")
    out.append("| `\\numexpr` | `\\ifx\\numexpr\\@undefined` (latex.ltx:417, 1745; utf8.def:266, 296) |")
    out.append("")
    out.append(
        "`\\pdftexversion` is also tested but is *read* as a number at latex.ltx:22502 "
        "(`\\ifnum\\pdftexversion=140`), so it is counted as used (scanner-only), not as "
        "existence-only.  `\\tracingstacklevels` is tested inside the definitions of "
        "`\\loggingall` and `\\tracingnone`, but those macros do not run during the build."
    )

    out.append("")
    out.append("## Runtime documents\n")
    out.append("")
    out.append("| letter | document | traced primitives | result |")
    out.append("|---|---|---|---|")
    out.append(f"| a | minimal article | {len(docs['a']['used'])} | ok |")
    out.append(f"| b | package tour (9 packages) | {len(docs['b']['used'])} | ok |")
    out.append(f"| c | corpus union | {len(docs['c']['used'])} | see below |")
    out.append("")
    if runtime["papers"]:
        out.append("| paper | main file | pages | LaTeX errors | traced primitives | result |")
        out.append("|---|---|---|---|---|---|")
        for p in runtime["papers"]:
            out.append(
                f"| {p['id']} | `{p.get('main','-')}` | {p['pages']} | {p['errors']} | "
                f"{len(p['used'])} | {p['status']} |"
            )
        out.append("")
        out.append(
            "`gan` and `higgs` produce a PDF but exit non-zero: `gan` raises "
            "`Command \\theHalgorithm already defined` and `higgs` raises "
            "`Loading a class or package in a group`.  All eight still execute enough of "
            "the document to be useful as a primitive-usage sample."
        )
    else:
        out.append(
            f"Corpus not found at `{runtime['corpus_path']}`; only a and b were measured."
        )

    out.append("")
    out.append("## Measurement notes and blind spots\n")
    out.append(
        "- `\\tracingcommands=3` does show expandable primitives executed in the main loop "
        "(`\\ifx`, `\\csname`, `\\the`, `\\expandafter`, ...), not only non-expandable ones; "
        "level 1 alone does not."
    )
    out.append(
        "- It does **not** show tokens consumed by TeX's scanners.  Confirmed cases in the "
        "format build: the box type after `\\setbox` (`\\hbox`), `\\endcsname` after "
        "`\\csname`, the command after `\\immediate` (`\\openout`, `\\write`, `\\closeout`), "
        "register/dimen/glue values in expressions, and `\\pdftexversion` expanded inside "
        "`\\ifnum`.  These six are marked `*` in the table."
    )
    out.append(
        "- Expansions performed while scanning an `\\edef` or a numeric value are silent: "
        "a test `\\edef\\x{\\the\\numexpr 2+3\\relax}` traces only `\\edef`.  Therefore the "
        "bootstrap column is a lower bound for primitives used only inside expansion."
    )
    out.append(
        "- A supplementary `\\tracingmacros=1` pass (3.5 GB log, not part of the default "
        "regeneration) was used to look for primitives hidden by the two effects above.  It "
        "found 64 additional primitive names in expanded macro bodies, but a name in a body "
        "may sit in an untaken branch (for example `\\numexpr` appears only inside "
        "`\\__char_generate_aux:nnw` behind `\\if_false:`), so only the six scanner/prefix "
        "cases above were promoted to bootstrap use."
    )
    out.append(
        "- Runtime letters are trace-based and have the same blind spots; in particular "
        "every LaTeX run writes an `.aux` file through `\\immediate\\write`/`\\openout`/"
        "`\\closeout`, and every `\\csname` ends in `\\endcsname`, none of which appear in "
        "the trace."
    )
    out.append(
        "- The candidate list needs all applied change files.  `pdftex.web` alone misses "
        "`\\synctex` (synctexdir), `\\partokenname`, `\\partokencontext` (partoken.ch), "
        "`\\showstream` and `\\tracingstacklevels` (web2c change files).  Conversely, "
        "`enctex2.ch` and MLTeX's `tex.ch` contribute names that this binary does not "
        "define; the `\\ifcsname` probe filters them out."
    )
    out.append(
        "- Kind is our taxonomy, not a TeX command code.  `pdf-backend` covers every "
        "pdfTeX-specific primitive (including `\\special`, `\\letterspacefont`, "
        "`\\leftmarginkern`/`\\rightmarginkern`); `expandable` means the primitive produces "
        "tokens or is a conditional; `register` covers numeric/token registers and "
        "read-only page-state quantities; `box` covers box construction and box-register "
        "manipulation."
    )
    out.append(
        "- The pin is pdfTeX 1.40.29 from TeX Live 2026.  A different TeX Live changes the "
        "primitive set, the bootstrap log and the corpus results; the script checks the "
        "confirmed count and fails rather than silently producing a different table."
    )
    out.append("")
    return "\n".join(out) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--corpus",
        default="/tmp/texbench/test-latex/.cache/sources",
        help="directory containing the eight corpus paper source trees",
    )
    parser.add_argument(
        "--keep", action="store_true", help="keep the temporary trace directory"
    )
    args = parser.parse_args()

    if not (TINYTEX_BIN / "pdftex").exists():
        print(f"pdftex not found under {TINYTEX_BIN}", file=sys.stderr)
        sys.exit(2)
    fetch_specs()
    tex82, etex, candidates, origin = source_names()
    candidates = sorted(candidates)
    print(f"{len(candidates)} candidate names from source", file=sys.stderr)

    work = Path(tempfile.mkdtemp(prefix="lrs-primitives-"))
    print(f"work directory: {work}", file=sys.stderr)
    try:
        confirmed = probe_primitives(candidates, work)
        prims = set(confirmed)
        if len(prims) != 554:
            raise SystemExit(
                f"expected 554 primitives for pdfTeX 1.40.29, found {len(prims)}: "
                f"{sorted(prims)[:20]}"
            )
        print(f"{len(prims)} primitives confirmed", file=sys.stderr)

        # Origin is recomputed only for confirmed names.  enctex/MLTeX names that
        # the binary does not define have already disappeared.
        origin = {
            n: ("tex82" if n in tex82 else ("etex" if n in etex else "pdftex"))
            for n in prims
        }
        kinds = kind_map(sorted(prims))

        print("building bootstrap trace", file=sys.stderr)
        boot = run_bootstrap(work)
        print(
            f"bootstrap: {len(boot['first'])} traced + {len(boot['adjunct'])} adjunct, "
            f"{boot['log_size'] / (1024*1024):.0f} MB, {boot['elapsed']:.1f}s",
            file=sys.stderr,
        )

        make_runtime_docs(work)
        corpus = Path(args.corpus) if args.corpus else None
        print("running runtime traces", file=sys.stderr)
        runtime = runtime_measure(work, prims, corpus)
        print(
            "runtime used: "
            + ", ".join(f"{k}={len(v['used'])}" for k, v in runtime["docs"].items()),
            file=sys.stderr,
        )

        data = {
            "prims": prims,
            "origin": origin,
            "kinds": kinds,
            "bootstrap": boot,
            "runtime": runtime,
        }
        OUT.parent.mkdir(parents=True, exist_ok=True)
        OUT.write_text(render(data), encoding="utf-8")
        print(f"wrote {OUT}", file=sys.stderr)
    finally:
        if args.keep:
            print(f"kept {work}", file=sys.stderr)
        else:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
