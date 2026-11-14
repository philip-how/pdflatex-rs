#!/usr/bin/env python3
"""Verify internal consistency of the committed V7 suffix-edit measurement."""
from __future__ import annotations

import hashlib
import json
import statistics
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIXTURES = {"tiny": 0, "prefix-100k": 100_000, "prefix-1m": 1_000_000}
PAGES = 1


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read(path: Path) -> bytes:
    return path.read_bytes()


def med(vals):
    return statistics.median(vals)


def check(cond: bool, message: str) -> None:
    if not cond:
        raise AssertionError(message)
    print(f"PASS {message}")


def main() -> int:
    acc = json.loads(read(HERE / "raw-acceptance.json"))
    timed = json.loads(read(HERE / "raw-timed.json"))
    meta = timed["meta"]
    check(meta["test_binary_sha256"] ==
          sha256_bytes(read(Path(meta["test_binary"]))),
          "test binary sha256 matches the measured executable")
    check(meta["format_sha256"] ==
          sha256_bytes(read(Path(meta["format"]))),
          "genuine format sha256 matches the reused immutable format")
    check(meta["reps"] == 7 and meta["warmups"] == 2,
          "predeclared 2 warmups and 7 timed repetitions")
    check(len(timed["warmups"]) == 6, "six warmup records retained")
    check(all(not any(w[r]["discard"] for r in ("full", "capture", "resume"))
              for w in timed["warmups"]),
          "no warmup discarded")

    for name, count in FIXTURES.items():
        a = acc["fixtures"][name]
        check(a["count"] == count, f"{name}: predeclared loop count")
        check(a["prefix_bytes"] == len(
            (HERE / f"article-{name}-original.tex").read_text(
                encoding="ascii").split("\n|\n", 1)[0].encode()) + 3,
              f"{name}: source prefix length")
        for tag in ("original", "edited", "resume"):
            for suffix in ("log", "aux"):
                path = HERE / "accept" / name / f"{tag}.{suffix}"
                want = a["edited" if tag == "resume" else tag][f"{suffix}_sha256"]
                check(sha256_bytes(read(path)) == want,
                      f"{name}: retained {tag}.{suffix} hash")
        check(a["resumed_equals_edited"], f"{name}: acceptance resume==edited")
        check(a["original_differs"], f"{name}: acceptance original differs")
        check(a["edited"]["pages"] == PAGES and a["resume"]["pages"] == PAGES,
              f"{name}: acceptance one page")
        check(a["edited"]["error_lines"] == 0 and
              a["resume"]["error_lines"] == 0,
              f"{name}: acceptance zero error lines")

        samples = timed["samples"][name]
        check(len(samples) == 7, f"{name}: seven timed samples")
        check(all(s["count"] == count for s in samples),
              f"{name}: every sample uses the predeclared count")
        check(all(not any(s[r]["discard"] for r in
                          ("full", "capture", "resume")) for s in samples),
              f"{name}: no timed sample discarded")
        check(all(s[r]["exit"] == 0 for s in samples for r in
                  ("full", "capture", "resume")),
              f"{name}: all timed exits zero")
        check(all(s["capture"]["stdout_tail"] or
                  "checkpoint-test: captured" in s["capture"]["stderr_tail"]
                  for s in samples), f"{name}: capture reached boundary")
        check(all("RESUME-LOADED-EDIT-OK" in s["resume"]["stdout_tail"]
                  for s in samples), f"{name}: every resume reported success")
        check(all(s["prefixes_preserved"] and s["resume_matches_full"] and
                  s["accepted_hashes_match"] for s in samples),
              f"{name}: every sample prefix/output accepted")
        check(all(s["outputs"]["capture"]["pdf_exists"] is False
                  for s in samples), f"{name}: capture never wrote PDF")
        check(all(s["outputs"]["resume"]["pages"] == PAGES and
                  s["outputs"]["full"]["pages"] == PAGES for s in samples),
              f"{name}: every timed output one page")
        check(all(s["outputs"]["resume"]["error_lines"] == 0 and
                  s["outputs"]["full"]["error_lines"] == 0 for s in samples),
              f"{name}: every timed log has zero error lines")
        check(all(s["outputs"]["capture"]["log_bytes"] ==
                  a["captured_log_prefix_bytes"] for s in samples),
              f"{name}: captured log prefix size constant")
        check(all(s["outputs"]["capture"]["aux_bytes"] ==
                  a["captured_aux_prefix_bytes"] for s in samples),
              f"{name}: captured aux prefix size constant")
        check(all(s["outputs"]["resume"]["log_sha256"] ==
                  a["edited"]["log_sha256"] and
                  s["outputs"]["resume"]["pdf_sha256"] ==
                  a["edited"]["pdf_sha256"] and
                  s["outputs"]["resume"]["aux_sha256"] ==
                  a["edited"]["aux_sha256"] for s in samples),
              f"{name}: every resume hash equals the accepted artifact")

        s = timed["summary"][name]
        F = [x["full"]["wall_ns"] / 1e6 for x in samples]
        C = [x["capture"]["wall_ns"] / 1e6 for x in samples]
        R = [x["resume"]["wall_ns"] / 1e6 for x in samples]
        P = [c + r for c, r in zip(C, R)]
        check(len(s["raw_pair_ratio_list"]) == 7 and
              len(s["raw_resume_ratio_list"]) == 7 and
              len(s["raw_capture_ratio_list"]) == 7,
              f"{name}: raw ratio lists retain all seven pairs")
        check(abs(s["full_ms"]["median"] - med(F)) < 1e-9 and
              abs(s["capture_ms"]["median"] - med(C)) < 1e-9 and
              abs(s["resume_ms"]["median"] - med(R)) < 1e-9 and
              abs(s["capture_plus_resume_ms"]["median"] - med(P)) < 1e-9,
              f"{name}: reported medians recompute")
        check(abs(s["ratio_of_medians_pair_over_full"] -
                  med(P) / med(F)) < 1e-9 and
              abs(s["median_paired_ratio"] -
                  med([p / f for p, f in zip(P, F)])) < 1e-9,
              f"{name}: ratio-of-medians and median paired ratio recompute")
        be = med(C) / (med(F) - med(R)) if med(F) > med(R) else None
        if be is None:
            check(s["break_even_edits"] is None,
                  f"{name}: no break-even when resume is not faster")
        else:
            check(abs(s["break_even_edits"] - be) < 1e-9,
                  f"{name}: break-even formula recomputes")

    print("PASS all committed measurement consistency checks")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
