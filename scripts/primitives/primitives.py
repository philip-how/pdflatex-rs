#!/usr/bin/env python3
"""Inventory pdfTeX primitives from the pinned binary and measure their use.

Stages (each one writes committed evidence under ``docs/trial/primitives/``):

  probe      extract every ``primitive("...")`` name from the WEB/change
             sources, confirm it in ``pdftex -ini -etex`` and classify it;
  bootstrap  build the pdflatex format with ``\\tracingcommands=3`` and parse
             the log into first-use order and counts;
  runtime    trace one document (a, b, a corpus paper, or the corpus union);
  render     write ``docs/trial/PRIMITIVES.md``.

Only the string literal in each ``primitive(...)`` call is read; no WEB code
is copied.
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
ART = ROOT / "docs" / "trial" / "primitives"
OUT = ROOT / "docs" / "trial" / "PRIMITIVES.md"
CORPUS = ROOT / "bench" / "texbench" / ".cache" / "sources"
TINYTEX_BIN = Path.home() / ".TinyTeX" / "bin" / "x86_64-linux"
EXPECTED_PRIMITIVES = 554

RAW = "https://raw.githubusercontent.com/TeX-Live/texlive-source/trunk/texk/web2c"
SOURCES = [
    # (local name, url, origin if this file introduces the name)
    ("tex.web", "https://mirrors.ctan.org/systems/knuth/dist/tex/tex.web", "tex82"),
    ("etex.ch", f"{RAW}/etexdir/etex.ch", "etex"),
    ("pdftex.web", f"{RAW}/pdftexdir/pdftex.web", "pdftex"),
    # web2c change files: names that the shipped binary defines but that are
    # not present in the three sources above.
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

# Coarse implementer-facing taxonomy; a primitive belongs to exactly one set.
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
        if dest.exists() and dest.stat().st_size:
            continue
        print(f"fetching {name}", file=sys.stderr)
        tmp = dest.with_suffix(dest.suffix + ".part")
        with urllib.request.urlopen(url, timeout=60) as src, open(tmp, "wb") as dst:
            shutil.copyfileobj(src, dst)
        tmp.replace(dest)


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
    # A control space cannot be written between \csname...\endcsname, so it
    # is probed directly instead of by name.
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


def parse_trace(path: Path, trigger) -> dict:
    """Return traced command counts, first-use ordinals and scanner context."""
    counts: collections.Counter[str] = collections.Counter()
    first: dict[str, int] = {}
    immediates: list[int] = []
    pdftexversion: int | None = None
    idx = 0
    started = False
    recent: list[tuple[int, str]] = []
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
            recent.append((idx, name))
            if len(recent) > 4:
                recent.pop(0)
            if name == "immediate" and len(immediates) < 3:
                immediates.append(idx)
            if (
                name == "pdftexrevision"
                and pdftexversion is None
                and len(recent) >= 3
                and recent[-2][1] == "ifnum"
                and recent[-3][1] == "ifnum"
            ):
                # latex.ltx:22502 nests \ifnum\pdftexversion=140
                # \ifnum\pdftexrevision<22; the outer \ifnum is where the
                # svanner reads \pdftexversion.
                pdftexversion = recent[-3][0]
    return {
        "counts": dict(counts),
        "first": first,
        "immediates": immediates,
        "pdftexversion": pdftexversion,
    }


def load_primitives() -> dict[str, dict[str, str]]:
    if not (ART / "primitives.tsv").exists():
        raise SystemExit("run `probe` first")
    result: dict[str, dict[str, str]] = {}
    with open(ART / "primitives.tsv", encoding="utf-8") as fh:
        next(fh)
        for line in fh:
            name, origin, kind = line.rstrip("\n").split("\t")
            result[name] = {"origin": origin, "kind": kind}
    return result


def write_tsv(path: Path, header: list[str], rows) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("\t".join(header) + "\n")
        for row in rows:
            fh.write("\t".join(str(v) for v in row) + "\n")


def cmd_probe(work: Path) -> None:
    fetch_specs()
    tex82, etex, candidates, origin = source_names()
    candidates = sorted(candidates)
    print(f"{len(candidates)} candidate names from source", file=sys.stderr)
    probe_dir = work / "probe"
    probe_dir.mkdir(parents=True, exist_ok=True)
    confirmed = probe_primitives(candidates, probe_dir)
    prims = set(confirmed)
    if len(prims) != EXPECTED_PRIMITIVES:
        raise SystemExit(
            f"expected {EXPECTED_PRIMITIVES} primitives for pdfTeX 1.40.29, "
            f"found {len(prims)}"
        )
    origin = {
        n: ("tex82" if n in tex82 else ("etex" if n in etex else "pdftex"))
        for n in prims
    }
    kinds = kind_map(sorted(prims))
    rows = [(n, origin[n], kinds[n]) for n in sorted(prims)]
    write_tsv(ART / "primitives.tsv", ["primitive", "origin", "kind"], rows)
    unconfirmed = sorted(set(candidates) - prims)
    print(
        f"{len(prims)} primitives confirmed; {len(unconfirmed)} source names "
        f"undefined in this binary: {', '.join(unconfirmed)}",
        file=sys.stderr,
    )
    print(f"wrote {ART / 'primitives.tsv'}", file=sys.stderr)


def run_bootstrap(work: Path, prims: dict[str, dict[str, str]]) -> dict:
    boot = work / "bootstrap"
    boot.mkdir(parents=True, exist_ok=True)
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
            "-translate-file=cp227.tcx",
            "-recorder",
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
    parsed = parse_trace(log, lambda line: line.startswith("{\\input}"))
    counts, first = parsed["counts"], parsed["first"]

    font_lines = [
        line.rstrip("\n")
        for line in log.open(encoding="utf-8", errors="replace")
        if line.startswith("\\font")
    ]
    tfm_names: list[str] = []
    tiny_cmr10 = 0
    nullfont = 0
    for line in font_lines:
        rhs = line.split("=", 1)[1].strip()
        tfm = rhs.split(" at ", 1)[0].strip()
        if tfm == "nullfont":
            nullfont += 1
        else:
            tfm_names.append(tfm)
            if tfm == "cmr10" and " at " in rhs:
                tiny_cmr10 += 1
    real_fonts = len(tfm_names) - tiny_cmr10
    tfms = sorted(set(tfm_names))

    adjunct: dict[str, dict] = {}
    if "hbox" not in first and "setbox" in first:
        adjunct["hbox"] = {
            "order": first["setbox"],
            "note": "box type consumed after \\setbox (expl3-code.tex:35309)",
        }
    if "endcsname" not in first and "csname" in first:
        adjunct["endcsname"] = {
            "order": first["csname"],
            "note": "terminates every \\csname",
        }
    imm = parsed["immediates"]
    if len(imm) >= 3:
        if "openout" not in first:
            adjunct["openout"] = {"order": imm[0], "note": "after first \\immediate (latex.ltx:176)"}
        if "write" not in first:
            adjunct["write"] = {"order": imm[1], "note": "after second \\immediate (latex.ltx:177)"}
        if "closeout" not in first:
            adjunct["closeout"] = {"order": imm[2], "note": "after third \\immediate (latex.ltx:178)"}
    if "pdftexversion" not in first and parsed["pdftexversion"] is not None:
        adjunct["pdftexversion"] = {
            "order": parsed["pdftexversion"],
            "note": "read by the scanner at latex.ltx:22502",
        }

    # Existence-only tests: scan the inputs recorded by -recorder.  Names are
    # matched against the confirmed primitive set, so macro names cannot leak
    # into the result.
    fls = boot / "bootstrap.fls"
    paths = []
    if fls.exists():
        paths = [
            Path(line[6:].rstrip("\n"))
            for line in fls.open(encoding="utf-8", errors="replace")
            if line.startswith("INPUT ")
        ]
    exts = {".tex", ".sty", ".cfg", ".def", ".ltx", ".cls", ".clo", ".fd", ".ldf", ".dfu", ".txt", ".dat"}
    patterns = [
        ("\\ifdefined", re.compile(r"\\ifdefined\s*\\([A-Za-z@]+)")),
        ("\\ifcsname", re.compile(r"\\ifcsname\s*([A-Za-z@]+)\s*\\endcsname")),
        ("\\ifx", re.compile(r"\\ifx\s*\\([A-Za-z@]+)\s*\\(?:relax|undefined|@undefined)(?![A-Za-z@])")),
        ("\\ifx", re.compile(r"\\ifx\s*\\(?:relax|undefined|@undefined)\s*\\([A-Za-z@]+)(?![A-Za-z@])")),
    ]
    tests: dict[str, list[dict]] = collections.defaultdict(list)
    scanned_files = 0
    for path in paths:
        if path.suffix not in exts or not path.exists():
            continue
        scanned_files += 1
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for kind, rx in patterns:
            for m in rx.finditer(text):
                name = m.group(1)
                if name not in prims:
                    continue
                tests[name].append(
                    {"test": kind, "file": path.name, "line": text.count("\n", 0, m.start()) + 1}
                )
    existence_only = []
    for name in sorted(tests):
        if name in first or name in adjunct:
            continue
        seen: set[tuple[str, str, int]] = set()
        entries = []
        for entry in tests[name]:
            key = (entry["test"], entry["file"], entry["line"])
            if key in seen:
                continue
            seen.add(key)
            entries.append(entry)
        existence_only.append({"primitive": name, "tests": entries})

    milestones = {}
    for name in first:
        if name in prims:
            milestones[name] = first[name]
    for name, info in adjunct.items():
        milestones[name] = info["order"]

    traced_expandable = sorted(
        name for name in first if name in prims and prims[name]["kind"] == "expandable"
    )
    data = {
        "total_commands": sum(counts.values()),
        "traced": len(first),
        "adjunct": adjunct,
        "milestones": milestones,
        "traced_expandable": traced_expandable,
        "fonts": {
            "assignments": len(font_lines),
            "nullfont": nullfont,
            "tiny_cmr10": tiny_cmr10,
            "real": real_fonts,
            "tfms": tfms,
        },
        "setbox": counts.get("setbox", 0),
        "shipout": counts.get("shipout", 0),
        "par": counts.get("par", 0),
        "scanned_files": scanned_files,
        "ifdefined_count": counts.get("ifdefined", 0),
        "ifcsname_count": counts.get("ifcsname", 0),
        "existence_only": existence_only,
        "log_bytes": log.stat().st_size,
        "rc": result.returncode,
    }
    (ART / "bootstrap.json").write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
    rows = []
    for name in sorted(first):
        if name in prims:
            rows.append((name, first[name], counts[name], "traced"))
    for name, info in sorted(adjunct.items(), key=lambda item: item[1]["order"]):
        rows.append((name, info["order"], "", "scanner"))
    rows.sort(key=lambda row: (row[1], row[0]))
    write_tsv(ART / "bootstrap.tsv", ["primitive", "first", "count", "evidence"], rows)
    print(
        f"bootstrap: {data['total_commands']} commands, {len(first)} traced + "
        f"{len(adjunct)} scanner, {data['log_bytes'] / (1024 * 1024):.0f} MB, "
        f"{elapsed:.1f}s, rc={result.returncode}",
        file=sys.stderr,
    )
    print(
        f"fonts: {data['fonts']['assignments']} assignments, "
        f"{len(tfms)} TFMs; setbox={data['setbox']} shipout={data['shipout']} par={data['par']}",
        file=sys.stderr,
    )
    print(
        f"expandable primitives traced: {len(traced_expandable)} "
        f"({', '.join(traced_expandable[:10])}, ...)",
        file=sys.stderr,
    )
    print(
        f"existence-only: {', '.join(item['primitive'] for item in existence_only)}",
        file=sys.stderr,
    )
    print(f"wrote {ART / 'bootstrap.tsv'} and bootstrap.json", file=sys.stderr)


def make_runtime_docs(work: Path) -> Path:
    rt = work / "runtime"
    rt.mkdir(parents=True, exist_ok=True)
    (rt / "min.tex").write_text(
        "\\documentclass{article}\n\\begin{document}\nHello\n\\end{document}\n",
        encoding="utf-8",
    )
    (rt / "fig.tex").write_text(
        "\\documentclass{article}\n\\pagestyle{empty}\n\\begin{document}\n"
        "\\rule{2cm}{1cm}\n\\end{document}\n",
        encoding="utf-8",
    )
    if not (rt / "fig.pdf").exists():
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
    return rt


def run_pdflatex_trace(work: Path, texfile: str, jobname: str, timeout: int = 900):
    result = run(
        [
            "pdflatex",
            "-no-shell-escape",
            "-interaction=nonstopmode",
            f"-jobname={jobname}",
            rf"\tracingcommands=3\tracingonline=0\tracingmacros=0\input{{{texfile}}}",
        ],
        work,
        timeout=timeout,
    )
    return work / f"{jobname}.log", result.returncode


def parse_status(log: Path, pdf: Path, rc: int) -> tuple[str, int, int]:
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
    return status, pages, errors


def stage_paper(pid: str, meta: dict, work: Path) -> tuple[Path, str] | None:
    src = CORPUS / pid
    if not src.is_dir():
        return None
    dst = work / "corpus" / pid
    if dst.exists():
        shutil.rmtree(dst)
    dst.parent.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(ROOT / "bench" / "texbench"))
    from texbench.prepare import prepare  # harness applies corpus/compile-fixes.json

    # higgs needs EPS conversion via epstopdf/Ghostscript.  Ghostscript in this
    # environment refuses to create its temporary files under /home, so use
    # the conventional temp filesystem for the duration of the staging.
    old_tmp = os.environ.get("TMPDIR")
    if os.access("/tmp", os.W_OK):
        os.environ["TMPDIR"] = "/tmp"
    try:
        prepare({"id": pid, "source": src}, dst, timeout=300, variant="unmodified")
    finally:
        if old_tmp is None:
            os.environ.pop("TMPDIR", None)
        else:
            os.environ["TMPDIR"] = old_tmp
    return dst, meta["main"]


def cmd_runtime(work: Path, doc: str, prims: dict[str, dict[str, str]]) -> None:
    rt = make_runtime_docs(work)
    if doc in {"a", "b"}:
        texfile, job = ("min.tex", "min-trace") if doc == "a" else ("tour.tex", "tour-trace")
        log, rc = run_pdflatex_trace(rt, texfile, job)
        parsed = parse_trace(log, lambda line: line.startswith("(./"))
        used = sorted(n for n in parsed["first"] if n in prims)
        status, pages, errors = parse_status(log, rt / f"{job}.pdf", rc)
        meta = {
            "doc": doc,
            "name": texfile,
            "status": status,
            "pages": pages,
            "errors": errors,
            "rc": rc,
            "used": used,
        }
        (ART / f"runtime-{doc}.json").write_text(json.dumps(meta, indent=1) + "\n", encoding="utf-8")
        rows = [
            (n, parsed["first"][n], parsed["counts"][n])
            for n in used
        ]
        rows.sort(key=lambda row: (row[1], row[0]))
        write_tsv(ART / f"runtime-{doc}.tsv", ["primitive", "first", "count"], rows)
        print(
            f"runtime {doc}: {status}, {pages} pages, {errors} errors, "
            f"{len(used)} primitives, rc={rc}",
            file=sys.stderr,
        )
        return

    if doc == "c":
        used: set[str] = set()
        papers = []
        for pid in sorted(json.loads((CORPUS.parent.parent / "corpus" / "sources.lock.json").read_text())["papers"]):
            path = ART / f"runtime-{pid}.json"
            if not path.exists():
                continue
            meta = json.loads(path.read_text(encoding="utf-8"))
            papers.append(meta)
            used |= set(meta.get("used", []))
        rows = []
        for name in sorted(used):
            where = [p["doc"] for p in papers if name in p.get("used", [])]
            rows.append((name, ",".join(where)))
        write_tsv(ART / "runtime-c.tsv", ["primitive", "papers"], rows)
        (ART / "runtime-c.json").write_text(
            json.dumps({"doc": "c", "name": "corpus union", "used": sorted(used),
                        "papers": [p["doc"] for p in papers]}, indent=1) + "\n",
            encoding="utf-8",
        )
        print(f"runtime c: {len(used)} primitives from {len(papers)} papers", file=sys.stderr)
        return

    # A corpus paper.
    lock = json.loads((CORPUS.parent.parent / "corpus" / "sources.lock.json").read_text())
    if doc not in lock["papers"]:
        raise SystemExit(f"unknown runtime document {doc!r}")
    meta = lock["papers"][doc]
    try:
        staged = stage_paper(doc, meta, work)
    except Exception as exc:  # noqa: BLE001 - record and skip a broken paper
        print(f"runtime {doc}: staging failed: {exc}", file=sys.stderr)
        staged = None
    if staged is None:
        result = {
            "doc": doc,
            "main": meta.get("main"),
            "status": "missing source" if not (CORPUS / doc).is_dir() else "staging failed",
            "pages": 0,
            "errors": 0,
            "rc": None,
            "used": [],
        }
    else:
        dst, main = staged
        log, rc = run_pdflatex_trace(dst, main, f"{doc}-trace")
        parsed = parse_trace(log, lambda line: line.startswith("(./"))
        used = sorted(n for n in parsed["first"] if n in prims)
        status, pages, errors = parse_status(log, dst / f"{doc}-trace.pdf", rc)
        result = {
            "doc": doc,
            "main": main,
            "status": status,
            "pages": pages,
            "errors": errors,
            "rc": rc,
            "used": used,
        }
        rows = [(n, parsed["first"][n], parsed["counts"][n]) for n in used]
        rows.sort(key=lambda row: (row[1], row[0]))
        write_tsv(ART / f"runtime-{doc}.tsv", ["primitive", "first", "count"], rows)
    (ART / f"runtime-{doc}.json").write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    print(
        f"runtime {doc}: {result['status']}, {result['pages']} pages, "
        f"{result['errors']} errors, {len(result['used'])} primitives, rc={result['rc']}",
        file=sys.stderr,
    )


def md_name(name: str) -> str:
    if name == " ":
        return "`\\ ` (control space)"
    return f"`\\{name}`"


def load_json(path: Path, default=None):
    if not path.exists():
        return default
    return json.loads(path.read_text(encoding="utf-8"))


def pdflatex_rs_binary() -> Path:
    """The engine binary whose `--list-primitives` fills the status column."""
    env = os.environ.get("PDFLATEX_RS_BIN") or os.environ.get("LRS_VM")
    return Path(env) if env else ROOT / "target" / "debug" / "pdflatex-rs"


def implemented_primitives() -> set[str]:
    """Registered primitive names, as reported by `pdflatex-rs --list-primitives`."""
    binary = pdflatex_rs_binary()
    if not binary.exists():
        raise SystemExit(
            f"{binary} not found; run `cargo build -p pdflatex-rs` first "
            "(or set PDFLATEX_RS_BIN to the binary)"
        )
    result = subprocess.run(
        [str(binary), "--list-primitives"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        timeout=120,
    )
    if result.returncode != 0:
        raise SystemExit(
            f"{binary} --list-primitives failed: {result.stderr.strip()}"
        )
    return {line.strip() for line in result.stdout.splitlines() if line.strip()}


def render() -> None:
    prims = load_primitives()
    implemented = implemented_primitives()
    unknown = implemented - set(prims)
    if unknown:
        print(
            f"warning: {len(unknown)} registered name(s) are not pdfTeX primitives: "
            + ", ".join(sorted(unknown)),
            file=sys.stderr,
        )
    boot = load_json(ART / "bootstrap.json")
    if boot is None:
        raise SystemExit("run `bootstrap` first")
    boot_rows = {}
    with open(ART / "bootstrap.tsv", encoding="utf-8") as fh:
        next(fh)
        for line in fh:
            name, first, count, evidence = line.rstrip("\n").split("\t")
            boot_rows[name] = {"first": int(first), "count": count, "evidence": evidence}
    orders = {name: row["first"] for name, row in boot_rows.items()}
    adjunct = boot["adjunct"]

    docs: dict[str, dict] = {}
    for letter in ["a", "b", "c"]:
        meta = load_json(ART / f"runtime-{letter}.json")
        if meta:
            docs[letter] = meta
    papers = []
    for path in sorted(ART.glob("runtime-*.json")):
        if path.stem in {"runtime-a", "runtime-b", "runtime-c"}:
            continue
        papers.append(json.loads(path.read_text(encoding="utf-8")))
    runtime_used = {name for meta in docs.values() for name in meta.get("used", [])}
    for paper in papers:
        runtime_used |= set(paper.get("used", []))

    def runtime_letters(name: str) -> str:
        letters = [letter for letter in ("a", "b", "c") if name in docs.get(letter, {}).get("used", [])]
        return " ".join(letters) if letters else "-"

    def sort_key(name: str):
        if name in orders:
            return (0, orders[name], name)
        return (1, 0, name)

    rows = []
    for name in sorted(prims, key=sort_key):
        order = str(orders[name]) if name in orders else "-"
        if name in adjunct:
            order += "*"
        status = "implemented" if name in implemented else "missing"
        rows.append(
            "| "
            + " | ".join(
                [md_name(name), prims[name]["origin"], prims[name]["kind"], order,
                 runtime_letters(name), status]
            )
            + " |"
        )

    origin_counts = collections.Counter(p["origin"] for p in prims.values())
    kind_counts = collections.Counter(p["kind"] for p in prims.values())
    boot_used = set(orders)
    traced = boot["traced"]
    adjunct_n = len(adjunct)
    not_runtime = len(set(prims) - runtime_used)

    out: list[str] = []
    out.append("# pdfTeX primitives (TeX Live 2026, pdfTeX 1.40.29)\n")
    out.append(
        "Generated by `scripts/primitives/regenerate.sh` from the pinned oracle in "
        "`docs/trial/PLAN.md`: pdfTeX 3.141592653-2.6-1.40.29, e-TeX mode "
        "(`pdftex -ini -etex`).  Do not edit by hand.\n"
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
        + ", ".join(f"{k} {n}" for k, n in sorted(kind_counts.items(), key=lambda kv: (-kv[1], kv[0])))
        + "."
    )
    out.append(
        f"- Bootstrap: **{traced}** primitives seen as traced commands, plus **{adjunct_n}** "
        f"used only through an untraced scanner/prefix path; **{len(boot_used)} with positive evidence**."
    )
    out.append(
        "- Runtime: "
        + ", ".join(f"{letter} **{len(docs[letter]['used'])}**" for letter in "abc" if letter in docs)
        + f"; union **{len(runtime_used)}**.  **{not_runtime}** primitives are not used by any "
        "measured runtime document."
    )
    out.append(
        f"- Bootstrap-only: **{len(boot_used - runtime_used)}**; used in both the format build "
        f"and at least one runtime document: **{len(boot_used & runtime_used)}**."
    )
    out.append(
        f"- Status: **{len(implemented & set(prims))} implemented**, "
        f"**{len(set(prims) - implemented)} missing** (from `pdflatex-rs --list-primitives`).\n"
    )

    out.append("## Measurement method\n")
    out.append(
        "1. `.spec/` is populated from `tex.web`, `etex.ch`, `pdftex.web` and the web2c change "
        "files listed in `scripts/primitives/primitives.py`.  Only the string literal of each "
        "`primitive(\"...\")` call is read."
    )
    out.append(
        "2. Each candidate is confirmed in `pdftex -ini -etex` with `\\ifcsname` and "
        "`\\expandafter\\meaning\\csname`; a primitive's meaning is its own name, with the "
        "documented exceptions for `\\ `, `\\nullfont`, the five mark primitives and "
        "`\\pdfoptionpdfminorversion`."
    )
    out.append(
        "3. Bootstrap: a driver inputs `pdftexconfig.tex` (as `pdflatex.ini` does), sets "
        "`\\tracingcommands=3`, `\\tracingonline=0`, `\\tracingmacros=0`, then inputs "
        "`latex.ltx`, which ends in `\\dump`.  The binary is run with the fmtutil options "
        "`-ini -etex -translate-file=cp227.tcx`.  `bootstrap.tsv` records the first-use "
        "ordinal and count of every traced primitive.  The trace contains "
        f"{len(boot['traced_expandable'])} expandable primitives "
        f"({', '.join(boot['traced_expandable'][:6])}, ...), so `\\tracingcommands=3` does "
        "expose expandable primitives executed in the main loop."
    )
    out.append(
        "4. Runtime: `pdflatex -no-shell-escape` with the same tracing, from `\\documentclass`. "
        "Document **a** is a minimal article, **b** loads amsmath, graphicx, hyperref, geometry, "
        "booktabs, xcolor, microtype, natbib and tikz and uses each once.  Corpus **c** is the "
        "eight papers staged under `bench/texbench/.cache/sources` with "
        "`bench/texbench/corpus/compile-fixes.json` applied by the texbench harness.  One "
        "`runtime-<doc>.tsv` is written per document."
    )
    out.append(
        "5. Regenerate with `bash scripts/primitives/regenerate.sh`.  Set `TMPDIR` to a "
        f"filesystem with room for the traces (the bootstrap log is "
        f"{boot['log_bytes'] / (1024 * 1024):.0f} MB for this engine).\n"
    )

    out.append("## Primitive table\n")
    out.append(
        "Sorted by bootstrap first-use order, then the remaining primitives alphabetically.  "
        "`bootstrap` is the traced-command ordinal of first use, or `-` if never seen; `*` "
        "marks a primitive whose use is consumed by a scanner and therefore invisible in "
        "`\\tracingcommands` (see below).  `runtime docs`: **a** = minimal article, "
        "**b** = package tour, **c** = at least one corpus paper.\n"
    )
    out.append("| primitive | origin | kind | bootstrap | runtime docs | status |")
    out.append("|---|---|---|---|---|---|")
    out.extend(rows)
    out.append("")

    o = lambda name: boot["milestones"].get(name, "?")  # noqa: E731
    f = lambda name: f"{o(name):,}"  # noqa: E731
    fonts = boot["fonts"]
    out.append("## Bootstrap ordering\n")
    out.append(
        f"The format build produces {boot['total_commands']:,} traced-command records (one per "
        "line that starts a traced command; several commands printed on one log line count once).  "
        "Ordinals below are from that trace; line numbers are in the installed `latex.ltx` "
        "(22,838 lines)."
    )
    out.append("")
    out.append(
        f"- **latex.ltx:98-166** (records 1-48): the bootstrap preamble.  `\\ifnum` at {o('ifnum')}, "
        f"`\\catcode` {o('catcode')}, `\\ifx` {o('ifx')}, `\\chardef` {o('chardef')}, "
        f"`\\countdef` {o('countdef')}, `\\let` {o('let')}, `\\newlinechar` {o('newlinechar')}, "
        f"`\\def` {o('def')}, `\\long` {o('long')}.  Conditionals, catcodes and definitions only; "
        "no box is built."
    )
    out.append(
        f"- **latex.ltx:166-195** (49-{o('closein')}): `\\input texsys.cfg` at 166, then "
        f"`\\begingroup` {o('begingroup')}, `\\immediate\\openout` {o('openout')} (latex.ltx:176), "
        f"`\\immediate\\write` {o('write')} (177), `\\immediate\\closeout` {o('closeout')} (178), "
        f"`\\openin` {o('openin')} (180), `\\ifeof` {o('ifeof')}, `\\read` {o('read')}, "
        f"`\\closein` {o('closein')}.  This probes the current-directory syntax via `texsys.aux`."
    )
    out.append(
        f"- **latex.ltx:307-340, 484-557** (128-{o('csname')}): the catcode block at 307, "
        f"the register allocation block at 330 (`\\count` first at {o('count')}, `\\dimen` "
        f"{o('dimen')} from `\\newdimen` at 484, `\\skip` {o('skip')}, `\\toks` {o('toks')}), "
        f"then the parameter "
        "assignments at 491 (`\\pretolerance` onward) and `\\parfillskip` at 544.  Assignment only; "
        "no box is built."
    )
    out.append(
        f"- **latex.ltx:580-1148** ({o('protected')}-{o('csname')}): `\\protected` "
        f"{o('protected')} (580), `\\sfcode` {o('sfcode')} (695), `\\everyjob` {o('everyjob')} "
        f"(727), the first `\\ifdefined` {o('ifdefined')} (509) and the first `\\csname` "
        f"{o('csname')}.  `\\input expl3.ltx` (line 1146) follows; inside the L3 kernel "
        f"`\\detokenize` {o('detokenize')}, `\\expanded` {o('expanded')}, `\\romannumeral` "
        f"{o('romannumeral')} and `\\xdef` {o('xdef')} run."
    )
    out.append(
        f"- **expl3-code.tex** (loaded at latex.ltx:1146): the L3 kernel dominates the "
        f"build.  `\\pdfstrcmp` {o('pdfstrcmp')}, `\\showstream` {o('showstream')}, "
        f"`\\pdffilesize` {o('pdffilesize')}, `\\font` {o('font')}, `\\ifpdfabsnum` "
        f"{o('ifpdfabsnum')}, `\\hyphenchar` {o('hyphenchar')}."
    )
    out.append(
        f"- **expl3-code.tex:35309** ({o('setbox'):,}): the only `\\setbox` of the build, "
        "`\\tex_setbox:D \\c__coffin_empty_coffin = \\tex_hbox:D { }`.  The `\\hbox` box type is "
        "consumed by the scanner and not traced."
    )
    out.append(
        f"- **after expl3, latex.ltx:1147ff** ({f('par')}): the first `\\par`, from top-level blank "
        f"lines; the build executes {boot['par']} `\\par`s.  No text is typeset and no horizontal "
        "list is built."
    )
    out.append(
        f"- **latex.ltx:20798** ({f('output')}): `\\output` is assigned.  **latex.ltx:22399-22401** "
        f"({f('vsize')}): `\\vsize`, `\\@colroom`, `\\@colht`."
    )
    out.append(
        f"- **latex.ltx:22462** (`hyphen.cfg`): `\\language` {f('language')}, `\\lefthyphenmin` "
        f"{f('lefthyphenmin')}, `\\patterns` {f('patterns')}, `\\hyphenation` {f('hyphenation')}."
    )
    out.append(
        f"- **latex.ltx:22488-22526**: `\\pdfglyphtounicode` {f('pdfglyphtounicode')} (22488), "
        f"`\\pdfgentounicode` {f('pdfgentounicode')}, and `\\pdftexversion` read at 22502 "
        f"(ordinal {f('pdftexversion')}, untraced)."
    )
    out.append(
        f"- **latex.ltx:22802-22835** ({f('partokencontext')}-{f('dump')}): "
        f"`\\partokencontext` (22802), `\\errhelp`, `\\errorstopmode` (22834), `\\dump` (22835)."
    )
    out.append(
        f"- **Fonts.**  {fonts['assignments']} `\\font` assignments: {fonts['nullfont']} `nullfont`, "
        f"{fonts['tiny_cmr10']} `cmr10` at tiny scaled sizes ({fonts['tiny_cmr10']} intarray fonts "
        f"from expl3, 0.00002pt-0.0004pt) and {fonts['real']} real fonts.  Distinct TFMs loaded: "
        + ", ".join(f"`{t}`" for t in fonts["tfms"])
        + "."
    )
    out.append(
        f"- **Typesetting.**  `\\shipout` never runs ({boot['shipout']} uses); no `\\hbox`, `\\vbox`, "
        f"`\\halign` or `\\mathchar` is traced.  The first box primitive is the expl3 coffin "
        f"`\\setbox` above; the first `\\par` comes only after expl3 returns.  Nothing is added to "
        "a horizontal list and no text is typeset during the format build; font loading is the "
        "only substantial side effect."
    )
    out.append("")

    out.append("## Primitives tested for existence only\n")
    out.append(
        "These primitives are never executed during the format build; they appear only as "
        "operands of `\\ifdefined`, `\\ifcsname` or `\\ifx` against `\\relax`/`\\undefined`/"
        "`\\@undefined`.  The trace confirms the tests run "
        f"(`\\ifdefined` {boot['ifdefined_count']:,} times, "
        f"`\\ifcsname` {boot['ifcsname_count']:,} times) but not the names; this list comes from "
        f"scanning the {boot['scanned_files']} text inputs recorded by `-recorder`."
    )
    out.append("")
    out.append("| primitive | test | where |")
    out.append("|---|---|---|")
    for item in boot["existence_only"]:
        tests = item["tests"]
        kinds = ", ".join(sorted({t["test"] for t in tests}))
        where = ", ".join(
            f"`{t['file']}:{t['line']}`" for t in tests[:3]
        )
        if len(tests) > 3:
            where += ", ..."
        out.append(f"| {md_name(item['primitive'])} | {kinds} | {where} |")
    out.append("")
    out.append(
        "`\\pdftexversion` is tested at latex.ltx:22500 but is also read numerically at 22502, "
        "so it is counted as used (scanner-only), not existence-only."
    )
    out.append("")

    out.append("## Runtime documents\n")
    out.append("")
    out.append("| letter | document | traced primitives | result |")
    out.append("|---|---|---|---|")
    for letter, label in [("a", "minimal article"), ("b", "package tour (9 packages)")]:
        if letter in docs:
            meta = docs[letter]
            out.append(f"| {letter} | {label} | {len(meta['used'])} | {meta['status']} |")
    if "c" in docs:
        out.append(f"| c | corpus union | {len(docs['c']['used'])} | see below |")
    out.append("")
    if papers:
        out.append("| paper | main file | pages | LaTeX errors | traced primitives | result |")
        out.append("|---|---|---|---|---|---|")
        for paper in papers:
            out.append(
                f"| {paper['doc']} | `{paper.get('main', '-')}` | {paper['pages']} | "
                f"{paper['errors']} | {len(paper['used'])} | {paper['status']} |"
            )
        out.append("")
        failed = [paper for paper in papers if paper["status"] != "ok"]
        if failed:
            out.append(
                "Skipped or incomplete documents: "
                + ", ".join(f"`{paper['doc']}` ({paper['status']})" for paper in failed)
                + "."
            )
        else:
            out.append("All corpus papers generated a PDF without LaTeX errors.")
    else:
        out.append("Corpus traces were not available for this regeneration.")
    out.append("")

    out.append("## Measurement notes and blind spots\n")
    out.append(
        "- `\\tracingcommands=3` shows expandable primitives executed in the main loop "
        "(`\\ifx`, `\\csname`, `\\the`, `\\expandafter`, ...), not only non-expandable ones."
    )
    out.append(
        "- It does not show tokens consumed by scanners.  Confirmed cases: the box type after "
        "`\\setbox`, `\\endcsname` after `\\csname`, the command after `\\immediate`, register and "
        "dimen/glue values in expressions, and `\\pdftexversion` inside `\\ifnum`.  These are "
        "marked `*`."
    )
    out.append(
        "- Expansions performed while scanning an `\\edef` or a numeric value are silent, so the "
        "bootstrap column is a lower bound for primitives used only inside expansion."
    )
    out.append(
        "- Runtime letters are trace-based and have the same blind spots; every LaTeX run writes "
        "an `.aux` file through `\\immediate\\write`/`\\openout`/`\\closeout`, and every `\\csname` "
        "ends in `\\endcsname`, none of which appear in the trace."
    )
    out.append(
        "- The candidate list needs all applied change files.  `pdftex.web` alone misses "
        "`\\synctex` (synctexdir), `\\partokenname`/`\\partokencontext` (partoken.ch), "
        "`\\showstream` and `\\tracingstacklevels` (web2c change files).  Conversely, enctex and "
        "MLTeX change files contribute 14 names that this binary does not define; the "
        "`\\ifcsname` probe filters them out."
    )
    out.append(
        "- Kind is our taxonomy, not a TeX command code.  `pdf-backend` covers every pdfTeX-specific "
        "primitive (including `\\special`, `\\letterspacefont`, `\\leftmarginkern`/`\\rightmarginkern`); "
        "`expandable` means the primitive produces tokens or is a conditional; `register` covers "
        "numeric/token registers and read-only page-state quantities; `box` covers box construction "
        "and box-register manipulation."
    )
    out.append(
        "- The pin is pdfTeX 1.40.29 from TeX Live 2026.  A different TeX Live changes the "
        "primitive set, the bootstrap log and the corpus results; the script checks the confirmed "
        "count and fails rather than silently producing a different table."
    )
    out.append("")
    OUT.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"wrote {OUT}", file=sys.stderr)


def main() -> None:
    global CORPUS  # noqa: PLW0603 - one-process command dispatch
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["probe", "bootstrap", "runtime", "render", "all"])
    parser.add_argument("--doc", default=None, help="runtime document: a, b, c or a paper id")
    parser.add_argument("--corpus", default=str(CORPUS))
    parser.add_argument("--work", default=None)
    parser.add_argument("--keep", action="store_true")
    args = parser.parse_args()

    CORPUS = Path(args.corpus).resolve()

    if not (TINYTEX_BIN / "pdftex").exists():
        print(f"pdftex not found under {TINYTEX_BIN}", file=sys.stderr)
        sys.exit(2)

    work = Path(args.work) if args.work else Path(tempfile.mkdtemp(prefix="lrs-primitives-"))
    work.mkdir(parents=True, exist_ok=True)
    print(f"work directory: {work}", file=sys.stderr)
    try:
        if args.command == "probe":
            cmd_probe(work)
        elif args.command == "bootstrap":
            cmd_bootstrap(work)
        elif args.command == "runtime":
            if not args.doc:
                raise SystemExit("runtime requires --doc")
            prims = load_primitives()
            cmd_runtime(work, args.doc, prims)
        elif args.command == "render":
            render()
        else:
            cmd_probe(work)
            cmd_bootstrap(work)
            prims = load_primitives()
            make_runtime_docs(work)
            for doc in ["a", "b"]:
                cmd_runtime(work, doc, prims)
            lock = json.loads(
                (CORPUS.parent.parent / "corpus" / "sources.lock.json").read_text(encoding="utf-8")
            )
            for pid in sorted(lock["papers"]):
                cmd_runtime(work, pid, prims)
            cmd_runtime(work, "c", prims)
            render()
    finally:
        if args.keep:
            print(f"kept {work}", file=sys.stderr)
        elif args.work is None:
            shutil.rmtree(work, ignore_errors=True)


def cmd_bootstrap(work: Path) -> None:
    cmd_probe_prims = load_primitives()
    run_bootstrap(work, cmd_probe_prims)


if __name__ == "__main__":
    main()
