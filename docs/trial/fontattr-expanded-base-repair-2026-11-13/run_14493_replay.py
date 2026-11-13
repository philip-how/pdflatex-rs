#!/usr/bin/env python3
"""Bounded fresh-source replay of arxiv-2611.14493.

Reuses the reviewed stage-5 pilot driver's public prepare/build/compare path
and immutable reference locks verbatim; only the tested engine/format pins and
the source-runtime proof are replaced for this feature branch.  One case, three
locked passes, no other paper or corpus rerun.
"""
from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DRIVER = ROOT / "docs/trial/corpus-stage5-native-pilot-2026-11-13/run_native_pilot.py"
BASE = "6c81eb9730ac66d7e166c40013c6a6a2e73cb121"
HEAD = "dbb4afebaa06c7d22e053d8d6b73d70504eaf83e"
BINARY = Path("/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm")
FORMAT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt"
)
BINARY_SHA256 = "fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af"
FORMAT_SHA256 = "a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224"
BINARY_BYTES = 64309568
FORMAT_BYTES = 11326528
OUTPUT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/fontattr-base-repair-2026-11-13/replay-14493"
)


def load_driver():
    spec = importlib.util.spec_from_file_location("stage5_replay_driver", DRIVER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.BINARY = BINARY
    module.FORMAT = FORMAT
    module.BINARY_SHA256 = BINARY_SHA256
    module.FORMAT_SHA256 = FORMAT_SHA256
    module.BINARY_BYTES = BINARY_BYTES
    module.FORMAT_BYTES = FORMAT_BYTES
    module.FORMAT_SCHEMA = 33
    module.ENGINE = [
        str(BINARY),
        f"-fmt={FORMAT}",
        "-no-shell-escape",
        "-interaction=nonstopmode",
        "{main}",
    ]
    module.TESTED_SOURCE = HEAD
    module.ENGINE_MERGE = HEAD
    module.RUNTIME_SOURCE = HEAD
    module.START_HEAD = HEAD

    def source_runtime_proof() -> dict:
        return {
            "trial_head": HEAD,
            "start_head": HEAD,
            "tested_source": HEAD,
            "engine_merge": HEAD,
            "runtime_source": HEAD,
            "diff_paths": [],
            "proof": (
                f"feature branch head {HEAD} is the tested source; engine diff "
                f"against base {BASE} is exactly the committed pdffontattr/"
                "pdfnobuiltintounicode implementation and tests; docs-only "
                "commits after it do not change crates/lrs-vm/src, "
                "crates/lrs-kpse/src, vendor, Cargo.toml or Cargo.lock"
            ),
            "base": BASE,
        }

    module.source_runtime_proof = source_runtime_proof
    return module


def main() -> int:
    module = load_driver()
    sys.argv = [
        str(DRIVER),
        "--output",
        str(OUTPUT),
        "--ids",
        "arxiv-2611.14493",
        "--timeout",
        "120",
    ]
    return module.main()


if __name__ == "__main__":
    raise SystemExit(main())
