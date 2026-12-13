from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

from .build import REFERENCE, command
from .compare import compare_pdfs
from .corpus import ROOT, fetch, read_manifest
from .report import write_reports
from .runner import load_cases, run


def argv_json(value: str) -> list[str]:
    try:
        result = json.loads(value)
        command(result, "main.tex", Path.cwd())
        if not isinstance(result, list):
            raise ValueError("expected an array")
        return result
    except (ValueError, TypeError) as exc:
        raise argparse.ArgumentTypeError(
            f"Use a JSON argv array, e.g. '[\"/path/to/engine\",\"{{main}}\"]': {exc}") from exc


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="PLAN compatibility harness for LaTeX engines")
    sub = parser.add_subparsers(dest="action", required=True)
    get = sub.add_parser("fetch", help="Download and verify versioned paper sources")
    get.add_argument("--cache", type=Path, default=ROOT / ".cache")
    get.add_argument("--cases", nargs="+")
    get.add_argument("--update-lock", action="store_true",
                     help="Explicitly accept new source hashes; review and commit the lock")
    listing = sub.add_parser("list", help="List coverage and pinned papers")
    listing.add_argument("--suite", choices=["all", "smoke", "papers"], default="all")
    for action, help_text in [("run", "Compile both engines and compare"),
                              ("calibrate", "Verify this environment with pdfLaTeX on both sides")]:
        execute = sub.add_parser(action, help=help_text)
        if action == "run":
            execute.add_argument("--candidate", choices=["old", "vm", "vm-pgo"], default="old",
                                 help="old: legacy; vm: native release; vm-pgo: native distribution build with PGO")
            execute.add_argument("--engine", type=argv_json,
                                 help="Advanced: explicit JSON argv override with {main}/{pdf} placeholders")
            execute.add_argument("--format", type=Path,
                                 help="Native engine format (default LRS_REAL_FORMAT or the schema34 cache)")
        execute.add_argument("--reference", type=argv_json, default=REFERENCE)
        execute.add_argument("--suite", choices=["all", "smoke", "papers"], default="all")
        execute.add_argument("--cases", nargs="+")
        execute.add_argument("--cache", type=Path, default=ROOT / ".cache")
        execute.add_argument("--output", type=Path, required=True)
        execute.add_argument("--dpi", type=int, default=144)
        execute.add_argument("--timeout", type=float, default=120)
        execute.add_argument("--max-passes", type=int, default=4)
        execute.add_argument("--prepared", action="store_true",
                             help="Apply the old labelled preparation recipe (lmodern, patches, EPS)")
    compare = sub.add_parser("compare", help="Diagnose an existing reference/candidate PDF pair")
    compare.add_argument("reference", type=Path)
    compare.add_argument("candidate", type=Path)
    compare.add_argument("--output", type=Path, required=True)
    compare.add_argument("--dpi", type=int, default=144)
    args = parser.parse_args(argv)
    try:
        if args.action == "list":
            for case in load_cases(args.suite, ROOT / ".cache", None):
                print(f"{case['suite']:6} {case['id']:14} {case.get('arxiv', ''):22} {', '.join(case['features'])}")
            return 0
        if args.action == "fetch":
            papers = read_manifest(ROOT / "corpus/papers.json")
            if args.cases:
                unknown = set(args.cases) - {p["id"] for p in papers}
                if unknown:
                    raise ValueError(f"Unknown papers: {sorted(unknown)}")
                papers = [p for p in papers if p["id"] in args.cases]
            fetch(papers, args.cache.resolve(), ROOT / "corpus/sources.lock.json",
                  update_lock=args.update_lock)
            return 0
        if not 36 <= args.dpi <= 600:
            raise ValueError("DPI must be between 36 and 600")
        if args.action in {"run", "calibrate"}:
            if args.timeout <= 0 or not 2 <= args.max_passes <= 4:
                raise ValueError("Timeout must be positive; max-passes must be 2..4")
            cases = load_cases(args.suite, args.cache.resolve(), args.cases)
            variant = "prepared" if getattr(args, "prepared", False) else "unmodified"
            if args.action == "calibrate":
                report = run(cases, args.reference, args.output, dpi=args.dpi,
                             timeout=args.timeout, max_passes=args.max_passes,
                             reference=args.reference, variant=variant,
                             candidate="calibrate")
            else:
                report = run(cases, args.engine, args.output, dpi=args.dpi,
                             timeout=args.timeout, max_passes=args.max_passes,
                             reference=args.reference, variant=variant,
                             candidate=args.candidate, format_path=args.format)
            report["selection"] = {"suite": args.suite, "cases": args.cases,
                                   "full_corpus": args.suite == "all" and not args.cases,
                                   "calibration": args.action == "calibrate",
                                   "prepared": variant == "prepared"}
            write_reports(report, args.output.resolve())
        else:
            if args.output.exists():
                raise ValueError("Output already exists; choose a fresh --output")
            try:
                comparison = compare_pdfs(args.reference, args.candidate,
                                          args.output.resolve() / "pair/diff", dpi=args.dpi)
                case = {"id": "pair", "suite": "pdf",
                        "status": "passed" if comparison["gate_passed"] else "different",
                        "gate_passed": comparison["gate_passed"],
                        "target_passed": comparison["target_passed"],
                        "near_passed": comparison["near_passed"],
                        "byte_equal": comparison["byte_equal"],
                        "comparison": comparison}
            except Exception as exc:
                case = {"id": "pair", "suite": "pdf", "status": "comparison_error",
                        "error": f"{type(exc).__name__}: {exc}"}
            report = {"schema_version": 2, "contract": "latex-gate-v1", "complete": True,
                      "variant": "pair", "candidate": "pair",
                      "selection": {"full_corpus": False}, "cases": [case]}
            write_reports(report, args.output.resolve())
        summary = report["summary"]
        print(f"{summary['gate_passed_cases']}/{summary['total']} gate passes "
              f"({summary['pass_percent']}%), {summary['target_passed_cases']}/{summary['total']} target matches. "
              f"Report: {args.output / 'report.html'}")
        return 0 if summary["perfect"] else 1
    except (Exception, KeyboardInterrupt) as exc:
        print(f"texbench: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
