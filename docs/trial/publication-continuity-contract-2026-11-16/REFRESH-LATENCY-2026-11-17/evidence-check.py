#!/usr/bin/env python3
"""Independent checks for the retained refresh-latency evidence.

Recomputes the structural facts from raw.jsonl and the per-pass evidence files;
it does not trust the driver's final assertions.  Prints a count and exits
non-zero on the first failure.
"""
import hashlib
import json
import sys
from pathlib import Path

RUN = Path(sys.argv[1])
checks = 0
failures = []


def check(condition, label):
    global checks
    checks += 1
    if not condition:
        failures.append(label)


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


rows = [json.loads(line) for line in (RUN / "raw.jsonl").read_text().splitlines()]
by = {(row.get("context"), row.get("pass")): row for row in rows}

# 1. Row inventory.
p0 = [row for row in rows if row.get("pass") == "p0"]
early = [row for row in rows if row.get("pass") == "early"]
late = [row for row in rows if row.get("pass", "").startswith("e") and row.get("edit") is not None]
second = [row for row in rows if row.get("pass") == "second-early"]
check(len(p0) == 2, "two P0 rows")
check(len(early) == 2, "two early rows")
check(len(late) == 18, "eighteen late rows")
check(len(second) == 1, "one second-early row")
check(not [row for row in rows if row.get("kind") == "STOP"], "no STOP rows")

# 2. Per-context late sequence.
for context in "AB":
    context_rows = sorted(
        [row for row in late if row["context"] == context], key=lambda row: row["edit"]
    )
    check([row["edit"] for row in context_rows] == list(range(1, 10)), f"{context}: edits 1..9")
    aux = {row["aux_sha"] for row in context_rows}
    check(len(aux) == 1, f"{context}: stable aux hash set")
    check(len({row["pdf_sha"] for row in context_rows}) == 9, f"{context}: nine distinct late PDFs")
    check(len({row["source_sha"] for row in context_rows}) == 9, f"{context}: nine distinct sources")
    for row in context_rows:
        check(row["pages"] == 27, f"{context} e{row['edit']}: pages 27")
        check(row["head"] == row["edit"] + 2, f"{context} e{row['edit']}: head")
        check(row["request_epoch"] == row["edit"] + 2, f"{context} e{row['edit']}: epoch")
        check(row["ticket_head"] == row["head"] - 1, f"{context} e{row['edit']}: ticket head")
        check(row["oracle_source_sha"] == row["source_sha"], f"{context} e{row['edit']}: oracle source")
        check(row["owner_state"] == "Current", f"{context} e{row['edit']}: owner")
        check(0 <= row["residual_ns"] < 5_000_000, f"{context} e{row['edit']}: wall residual")
        if context == "A":
            check(row["expected_capture"] == "preamble", f"A e{row['edit']}: expected preamble")
            check(row["selected_prefix_len"] == 4462, f"A e{row['edit']}: prefix len")
            check(row["selected_next_line"] == 130, f"A e{row['edit']}: next line")
            check(row["selected_capture_generation"] == 0, f"A e{row['edit']}: generation")
            check(row["selected_capture_head"] == 0, f"A e{row['edit']}: capture head")
        else:
            check(row["expected_capture"] == "staged-25", f"B e{row['edit']}: expected page25")
            check(row["selected_prefix_len"] == 92553, f"B e{row['edit']}: prefix len")
            check(row["selected_next_line"] == 1510, f"B e{row['edit']}: next line")
            check(row["selected_capture_generation"] == 1, f"B e{row['edit']}: generation")
            check(row["selected_capture_head"] == 1, f"B e{row['edit']}: capture head")
            check(row["selected_capture_epoch"] == 2, f"B e{row['edit']}: capture epoch")
    ids = {row["selected_id"] for row in context_rows}
    ptrs = {row["selected_ptr"] for row in context_rows}
    fps = {row["selected_fingerprint"] for row in context_rows}
    worlds = {row["selected_world_digest"] for row in context_rows}
    check(len(ids) == 1, f"{context}: one selected id")
    check(len(ptrs) == 1, f"{context}: capture immutability pointer")
    check(len(fps) == 1, f"{context}: capture immutability fingerprint")
    check(len(worlds) == 1, f"{context}: capture immutability world")

# 3. Early rows.
check(by[("A", "early")]["kind"] == "control", "A early control")
check(by[("B", "early")]["kind"] == "refresh", "B early refresh")
for context in "AB":
    row = by[(context, "early")]
    check(row["head"] == 2, f"{context} early: head 2")
    check(row["pages"] == 27, f"{context} early: pages 27")
    check(row["selected_prefix_len"] == 4462, f"{context} early: selected preamble")
    check(row["selected_capture_generation"] == 0, f"{context} early: old generation")
    check(row["oracle_source_sha"] == row["source_sha"], f"{context} early: oracle source")
    check(0 < row["page1_offset_ns"] < row["wall_total_ns"], f"{context} early: page1 offset")
    check(0 <= row["residual_ns"] < 5_000_000, f"{context} early: wall residual")
check(by[("B", "early")]["staged25_capture_generation"] == 1, "B early: staged generation 1")
check(by[("B", "early")]["staged25_prefix_len"] == 92553, "B early: staged page25 prefix")
check(by[("B", "early")]["staged_preamble_prefix_len"] == 4462, "B early: staged preamble prefix")
check(by[("B", "early")]["staged_preamble_boundary"] == "EndPreamble", "B early: preamble boundary")

# 4. Second early fallback + chained refusal.
row = by[("B", "second-early")]
check(row["head"] == 12, "second early: head 12")
check(row["pages"] == 27, "second early: pages 27")
check(row["selected_capture_generation"] == 1, "second early: gen1 fallback")
check(row["selected_prefix_len"] == 4462, "second early: preamble fallback prefix")
check("chained staged promotion is unsupported" in row["begin_staged_refusal"], "second early: chained refusal")
check(row["staged_state_leaked"] is False, "second early: no staged leak")
check(row["oracle_source_sha"] == row["source_sha"], "second early: oracle source")

# 5. Controls.
control = [row for row in rows if row.get("control") == "external-alias-refusal"]
check(len(control) == 1, "one alias refusal row")
if control:
    check(control[0]["result"] == "REFUSED", "alias refusal refused")
    check("LookupPathChanged" in control[0]["error"], "alias refusal category")
    check(control[0]["head_before"] == control[0]["head_after"] == 1, "alias refusal head")
    check(control[0]["outputs_unchanged"] is True, "alias refusal outputs")
    check(control[0]["owner_state"] == "Current", "alias refusal owner")
neutral = [row for row in rows if row.get("control") == "taps-neutrality"]
check(len(neutral) == 1 and neutral[0]["equal"] is True, "taps neutrality equal")

# 6. Evidence directories: every pass has actual candidate + oracle bytes.
evidence = RUN / "evidence"
for context in "AB":
    check((evidence / context / "p0" / "artifacts" / "main.pdf").is_file(), f"{context} p0 pdf")
    check((RUN / context / "oracle-p0" / "main.pdf").is_file(), f"{context} oracle p0 pdf")
    check((evidence / context / "early" / "artifacts" / "main.pdf").is_file(), f"{context} early pdf")
    for index in range(1, 10):
        base = evidence / context / f"e{index}"
        check((base / "artifacts" / "main.pdf").is_file(), f"{context} e{index} pdf")
        check((base / "prepass.tsv").is_file(), f"{context} e{index} prepass")
        check((base / "published.tsv").is_file(), f"{context} e{index} published")
        check((base / "receipt.tsv").is_file(), f"{context} e{index} receipt")
    check((evidence / context / "second-early" / "artifacts" / "main.pdf").is_file() or context == "A", f"{context} second early pdf")

# 7. Distinct PDF hashes across a whole context, aux stable against P0.
for context in "AB":
    aux0 = by[(context, "p0")]["aux_sha"]
    pdfs = [by[(context, "p0")]["pdf_sha"], by[(context, "early")]["pdf_sha"]]
    pdfs += [by[(context, f"e{i}")]["pdf_sha"] for i in range(1, 10)]
    check(len(set(pdfs)) == len(pdfs), f"{context}: all PDFs distinct")
    check(by[(context, "early")]["aux_sha"] == aux0, f"{context}: early aux stable")
    check(all(by[(context, f"e{i}")]["aux_sha"] == aux0 for i in range(1, 10)), f"{context}: late aux stable")
    check(by[(context, "p0")]["aux_sha"] == "d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca", f"{context}: warm aux")

# 8. Wall accounting: every timed row has sum <= total and positive total.
for context in "AB":
    for label, wall in [("early", by[(context, "early")])] + [(f"e{i}", by[(context, f"e{i}")]) for i in range(1, 10)]:
        check(wall["wall_total_ns"] > 0, f"{context} {label}: positive wall")
        check(wall["accounted_ns"] <= wall["wall_total_ns"], f"{context} {label}: accounted")

# 9. Report ordinary oracle is outside the wall: wall < oracle on every measured row.
for row in late:
    check(row["wall_total_ns"] < row["oracle_total_ns"], f"{row['context']} {row['pass']}: oracle separate")

# 10. P0 contexts are byte-identical.
check(by[("A", "p0")]["artifacts_sha"] == by[("B", "p0")]["artifacts_sha"], "P0 artifacts identical")
check(by[("A", "p0")]["pdf_sha"] == by[("B", "p0")]["pdf_sha"], "P0 pdf identical")
check(by[("A", "p0")]["aux_sha"] == by[("B", "p0")]["aux_sha"], "P0 aux identical")

# 11. Aux is measured, not assumed: every prepass aux in evidence equals P0 aux.
for context in "AB":
    aux0 = by[(context, "p0")]["aux_sha"]
    for index in range(1, 10):
        prepass = (evidence / context / f"e{index}" / "prepass.tsv").read_text().splitlines()
        found = [line.split("\t") for line in prepass if line.startswith("main.aux\t")]
        check(len(found) == 1 and found[0][-1] == aux0, f"{context} e{index}: prepass aux")

report = {
    "run": str(RUN),
    "checks": checks,
    "failures": failures,
}
if failures:
    print(json.dumps(report, indent=2))
    sys.exit(1)
print(json.dumps(report, indent=2))
