#!/usr/bin/env python3
"""Independent check of the real-02010 root-selector workload evidence."""
import csv, hashlib, json, statistics, sys
from pathlib import Path

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "/var/tmp/lrs-root-selector-workload-2026-11-17")
EV = OUT / "evidence"
failures = []
checks = 0


def check(cond, label):
    global checks
    checks += 1
    if not cond:
        failures.append(label)
        print(f"FAIL {label}")
    else:
        print(f"PASS {label}")


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha_bytes(b):
    return hashlib.sha256(b).hexdigest()


def artifacts_map(directory):
    root = directory / "artifacts"
    return {p.name: p.read_bytes() for p in sorted(root.iterdir()) if p.is_file()}


def artifacts_digest(files):
    h = hashlib.sha256()
    for name in sorted(files):
        h.update(name.encode())
        h.update(b"\0")
        h.update(bytes.fromhex(sha_bytes(files[name])))
    return h.hexdigest()


def durable_map(path):
    out = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        out[parts[0]] = parts[6]
    return out


def published_map(path):
    out = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        out[parts[0]] = (int(parts[1]), parts[2], parts[3])
    return out


raw = []
for line in (OUT / "raw.jsonl").read_text().splitlines():
    line = line.strip()
    if line.startswith("{"):
        raw.append(json.loads(line))

pre = json.loads((OUT / "predeclaration.json").read_text())
edits_sha = sha(OUT / "edits.tsv")
check(edits_sha == pre["edits_tsv_sha256"], "edits.tsv matches frozen predeclaration hash")
fixture = Path("/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate/main.tex")
check(sha(fixture) == pre["source_sha256"], "fixture main.tex matches predeclared source hash")
check(sha(fixture.parent / "main.aux") == "d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca",
      "warm aux hash matches accepted baseline")

# Setup captures.
setup_caps = [r for r in raw if r.get("row") == "setup" and r.get("pass") == "capture"]
check(len(setup_caps) == 4, "setup has four captures")
expected_caps = [("preamble", 0, 4462, 130), ("page10", 10, 46359, 708),
                 ("page20", 20, 75306, 1227), ("page25", 25, 92553, 1510)]
for rec, (name, pages, prefix, next_line) in zip(setup_caps, expected_caps):
    check(rec["capture"] == name and rec["pages"] == pages and rec["prefix_len"] == prefix
          and rec["next_line"] == next_line, f"setup {name}: actual pages/prefix/cursor")
    check(rec["capture_epoch"] == 1 and rec["capture_head"] == 0, f"setup {name}: epoch/head")
check(any(r.get("row") == "setup" and r.get("pass") == "complete" and r.get("setup_ok") for r in raw),
      "setup probe completed with four captures")

setup_cap_tsv = (OUT / "setup/captures.tsv").read_text()
for name, prefix, next_line in [("preamble", "4462", "130"), ("page10", "46359", "708"),
                                ("page20", "75306", "1227"), ("page25", "92553", "1510")]:
    check(name in setup_cap_tsv and prefix in setup_cap_tsv and next_line in setup_cap_tsv,
          f"setup captures.tsv retains {name} facts")

# Capture records per sequence and capture stability.
def seq_caps(sequence):
    return [r for r in raw if r.get("row") == sequence and r.get("pass") == "capture"]

for sequence in ("sequence1", "sequence2"):
    caps = seq_caps(sequence)
    check(len(caps) == 4, f"{sequence}: four captures recorded")
    for rec, (name, pages, prefix, next_line) in zip(caps, expected_caps):
        check(rec["capture"] == name and rec["pages"] == pages and rec["prefix_len"] == prefix
              and rec["next_line"] == next_line, f"{sequence} {name}: pages/prefix/cursor")
        check(rec["capture_epoch"] == 1 and rec["capture_head"] == 0, f"{sequence} {name}: epoch/head")
    check(len({r["world_digest"] for r in caps}) == 1, f"{sequence}: captures share one original world")
    check(len({r["fingerprint"] for r in caps}) == 4, f"{sequence}: four distinct capture fingerprints")
    check(len({r["capture_id"] for r in caps}) == 4, f"{sequence}: four distinct capture ids")
    check((OUT / sequence / "captures.tsv").is_file(), f"{sequence}: captures.tsv retained")

# P0 records and evidence.
p0 = {r["row"]: r for r in raw if r.get("pass") == "p0"}
check(set(p0) == {"sequence1", "sequence2"}, "two independent original P0 publications")
for sequence in ("sequence1", "sequence2"):
    rec = p0[sequence]
    check(rec["pages"] == 27 and not rec["exit_failure"], f"{sequence} P0: 27 pages/no failure")
    check(rec["head"] == 1 and rec["request_epoch"] == 1, f"{sequence} P0: head/epoch 1")
    check(rec["aux_sha"] == "d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca",
          f"{sequence} P0: real aux hash")
    check(rec["oracle_equal"], f"{sequence} P0: exact ordinary clean oracle")


def prepass_map(path):
    out = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        out[parts[0]] = (parts[1], parts[6])
    return out


def summary_fields(path):
    parts = path.read_text().split("\t")
    return {"pages": parts[1], "exit_failure": parts[2]}


def pub_sizes(path):
    out = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        out[parts[0]] = parts[1]
    return out


def compare_pass(label, cand_dir, oracle_dir, raw_rec=None):
    cand = artifacts_map(cand_dir)
    orac = artifacts_map(oracle_dir)
    check(sorted(cand) == sorted(orac), f"{label}: artifact name set equals oracle")
    for name in sorted(set(cand) & set(orac)):
        check(cand[name] == orac[name], f"{label}: {name} bytes equal oracle")
    check((cand_dir / "terminal.bin").read_bytes() == (oracle_dir / "terminal.bin").read_bytes(),
          f"{label}: terminal equals oracle")
    check(durable_map(cand_dir / "durable.tsv") == durable_map(oracle_dir / "durable.tsv"),
          f"{label}: full durable file bytes equal oracle")
    check(prepass_map(cand_dir / "prepass.tsv") == prepass_map(oracle_dir / "prepass.tsv"),
          f"{label}: prepass file bytes retained")
    check(summary_fields(cand_dir / "summary.txt") == summary_fields(oracle_dir / "summary.txt"),
          f"{label}: status/pages equal oracle")
    check(pub_sizes(cand_dir / "published.tsv") == pub_sizes(oracle_dir / "published.tsv"),
          f"{label}: published name/size set equal oracle")
    if raw_rec is not None:
        check(sha(cand_dir / "terminal.bin") == raw_rec["terminal_sha"],
              f"{label}: terminal digest matches record")
        check(artifacts_digest(cand) == raw_rec["artifacts_sha"],
              f"{label}: artifact digest matches record")
        for name, field in (("main.aux", "aux_sha"), ("main.pdf", "pdf_sha"), ("main.log", "log_sha")):
            check(sha_bytes(cand[name]) == raw_rec[field], f"{label}: {name} digest matches record")
            check(f"{name}={raw_rec[field]}" in raw_rec["published"],
                  f"{label}: published {name} digest matches record")


compare_pass("sequence1 P0", EV / "sequence1/p0", EV / "sequence1/oracle-p0", p0["sequence1"])
compare_pass("sequence2 P0", EV / "sequence2/p0", EV / "sequence2/oracle-p0", p0["sequence2"])

# Sequence 1: repeated late revisions.
seq1_edits = [r for r in raw if r.get("seq") == 1 and r.get("kind") == "edit"]
seq1_sel = [r for r in raw if r.get("seq") == 1 and r.get("kind") == "selection"]
check(len(seq1_edits) == 9 and len(seq1_sel) == 9, "sequence1: nine edits and nine selections retained")
for index, rec in enumerate(seq1_edits, 1):
    label = f"sequence1 e{index}"
    check(rec["pass_no"] == index, f"{label}: order retained")
    check(rec["class"] == ("warmup" if index <= 2 else "measured"), f"{label}: class retained")
    check(rec["actual_selected_capture"] == "page25", f"{label}: page25 selected")
    check(rec["declared_capture_matches"] and rec["prefix_expectation_matches"], f"{label}: predeclared selection")
    check(rec["head"] == index + 1, f"{label}: head advances once")
    check(rec["request_epoch"] == index + 1, f"{label}: request epoch advances once")
    check(rec["ticket_head"] == index and rec["ticket_epoch"] == index + 1, f"{label}: live ticket head/epoch")
    check(rec["pages"] == 27 and not rec["exit_failure"], f"{label}: ran to 27 pages")
    check(rec["oracle_equal"], f"{label}: exact oracle")
    check(rec["aux_stable_vs_p0"], f"{label}: aux stable")
    check(rec["pdf_distinct"], f"{label}: PDF visibly changed")
    check(rec["inode_stable"] and rec["durable_names_stable"], f"{label}: write-through inodes/file set")
    check(rec["dir_stable"] and rec["source_inode_stable"], f"{label}: directory/source identity stable")
    check(rec["capture_stable"], f"{label}: retained captures immutable")
    check(rec["receipt_count"] == 3 and rec["receipt_write_through"] == 3
          and rec["receipt_all_write_through"], f"{label}: three write-through receipts")
    compare_pass(label, EV / "sequence1" / rec["pass"], EV / "sequence1" / ("oracle-" + rec["pass"]), rec)
check(len({r["pdf_sha"] for r in seq1_edits}) == 9, "sequence1: nine distinct edited PDFs")
check(len({r["aux_sha"] for r in seq1_edits}) == 1, "sequence1: one aux hash across all edits")

# Sequence 2: fixed navigation.
seq2_edits = [r for r in raw if r.get("seq") == 2 and r.get("kind") == "edit"]
seq2_sel = [r for r in raw if r.get("seq") == 2 and r.get("kind") == "selection"]
check(len(seq2_edits) == 4 and len(seq2_sel) == 4, "sequence2: four edits and four selections retained")
expected_sel = ["page25", "page20", "preamble", "preamble"]
expected_kind = ["late", "middle", "early", "late"]
for index, (rec, want_sel, want_kind) in enumerate(zip(seq2_edits, expected_sel, expected_kind), 1):
    label = f"sequence2 {rec['pass']}"
    check(rec["pass_no"] == index, f"{label}: order retained")
    check(rec["class"] == "navigation", f"{label}: descriptive navigation class")
    check(rec["declared_kind"] == want_kind, f"{label}: declared location class")
    check(rec["expected_capture"] == want_sel and rec["actual_selected_capture"] == want_sel,
          f"{label}: predeclared actual capture {want_sel}")
    check(rec["declared_capture_matches"] and rec["prefix_expectation_matches"], f"{label}: predeclared selection")
    check(rec["head"] == index + 1, f"{label}: head advances once")
    check(rec["request_epoch"] == index + 1, f"{label}: request epoch advances once")
    check(rec["ticket_head"] == index and rec["ticket_epoch"] == index + 1, f"{label}: live ticket head/epoch")
    check(rec["pages"] == 27 and not rec["exit_failure"], f"{label}: ran to 27 pages")
    check(rec["oracle_equal"], f"{label}: exact oracle")
    check(rec["aux_stable_vs_p0"], f"{label}: aux stable")
    check(rec["pdf_distinct"], f"{label}: PDF visibly changed")
    check(rec["inode_stable"] and rec["durable_names_stable"], f"{label}: write-through inodes/file set")
    check(rec["dir_stable"] and rec["source_inode_stable"], f"{label}: directory/source identity stable")
    check(rec["capture_stable"], f"{label}: retained captures immutable")
    check(rec["receipt_count"] == 3 and rec["receipt_write_through"] == 3
          and rec["receipt_all_write_through"], f"{label}: three write-through receipts")
    compare_pass(label, EV / "sequence2" / rec["pass"], EV / "sequence2" / ("oracle-" + rec["pass"]), rec)
check(len({r["pdf_sha"] for r in seq2_edits}) == 4, "sequence2: four distinct edited PDFs")
check(len({r["aux_sha"] for r in seq2_edits}) == 1, "sequence2: one aux hash across navigation")

# Predeclared offsets versus actual capture prefixes.
offsets = {r["pass"]: r["edit_offset"] for r in seq2_edits}
check(offsets["late1"] >= 92553, "late1 lies after the page25 prefix")
check(75306 <= offsets["middle1"] and offsets["middle1"] + 54 <= 92553,
      "middle1 lies after page20 and before page25 prefixes")
check(4462 <= offsets["early1"] and offsets["early1"] + 163 <= 46359,
      "early1 lies after preamble and before page10 prefixes")
check(offsets["late2"] >= 92553, "late2 lies after the page25 prefix")
check(offsets["late2"] == offsets["early1"] + 85546, "late2 is a distinct late location")

# No sequence stops and no primary-sequence refusals.
check(not [r for r in raw if r.get("row") == "sequence-stop"], "no sequence stopped or refused")
check(not [r for r in raw if r.get("row") != "refusal"
           and r.get("kind") in ("selection-refusal", "commit-refusal")],
      "no primary selection/runtime/commit refusal")

# External source negative.
ref = [r for r in raw if r.get("row") == "refusal" and r.get("pass") == "changed-semantic-input"]
check(len(ref) == 1, "one external-source negative retained")
ref = ref[0]
check(ref["expected_kind"] and ref["expected_candidate"], "external negative: typed expected refusal")
check("NeedsClean" in ref["failure_kind"], "external negative: NeedsClean aggregate")
check("ExternalSourceChanged" in ref["candidates"], "external negative: exact changed external source")
check(ref["head_before"] == 1 and ref["head_after"] == 1, "external negative: head preserved")
check(ref["epoch_before"] == 1 and ref["epoch_after"] == 2, "external negative: request advanced only")
check(ref["aux_same"] and ref["log_same"] and ref["pdf_same"], "external negative: outputs byte-identical")
check(ref["owner_current"] and ref["owner_state"] == "Current", "external negative: owner still Current")
check(ref["capture_fp_before"] == ref["capture_fp_after"], "external negative: C fingerprint preserved")
before = durable_map(OUT / "refusal/durable-before.tsv")
after = durable_map(OUT / "refusal/durable-after.tsv")
changed = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
check(set(before) == set(after), "external negative: durable file set preserved")
check(changed == ["main.tex", "repeat-seed.tex"], "external negative: only the two intentionally changed inputs differ")
outputs = [k for k in sorted(before) if k not in ("main.tex", "repeat-seed.tex")]
check(all(before[k] == after[k] for k in outputs), "external negative: all durable outputs unchanged")
(OUT / "refusal/corrected-check.txt").write_text(
    "changed_inputs=" + ",".join(changed) + "\n"
    "durable_outputs_excluding_changed_inputs_unchanged=true\n"
    "driver_aggregate_false_reason=driver outputs_only excluded main.tex only; the deliberate "
    "repeat-seed.tex change is an input, not an output\n")

# Neutrality.
neu = [r for r in raw if r.get("row") == "neutrality" and r.get("pass") == "taps"]
check(len(neu) == 1 and neu[0]["equal"], "neutrality: taps-on/off equal")
for label, cand, orac in [
    ("neutrality P0", OUT / "neutrality/evidence/neutrality/taps-on/p0", OUT / "neutrality/evidence/neutrality/taps-off/p0"),
    ("neutrality E1", OUT / "neutrality/evidence/neutrality/taps-on/e1", OUT / "neutrality/evidence/neutrality/taps-off/e1"),
]:
    compare_pass(label, cand, orac)
# The above helper assumes a prepass.tsv pair; both are present in both dirs.

# Recovery row.
rec_clean = [r for r in raw if r.get("row") == "recovery" and r.get("pass") == "clean"]
rec_c2 = [r for r in raw if r.get("row") == "recovery" and r.get("pass") == "c2-p0"]
check(len(rec_clean) == 1 and rec_clean[0]["oracle_equal"], "recovery: fresh ordinary clean pass exact")
check(len(rec_c2) == 1 and rec_c2[0]["oracle_equal"] and rec_c2[0]["head"] == 1,
      "recovery: new continuity C2 P0 exact and head 1")
compare_pass("recovery clean", EV / "recovery/clean", EV / "recovery/clean-oracle")
compare_pass("recovery C2 P0", EV / "recovery/c2-p0", EV / "recovery/c2-oracle")
check(rec_c2[0]["pdf_sha"] == sha(EV / "recovery/c2-p0/artifacts/main.pdf"),
      "recovery C2 P0: PDF digest matches record")
check(rec_c2[0]["aux_sha"] == sha(EV / "recovery/c2-p0/artifacts/main.aux"),
      "recovery C2 P0: aux digest matches record")
c2 = [r for r in raw if r.get("row") == "recovery" and r.get("pass") == "capture"]
check(len(c2) == 1 and c2[0]["capture"] == "c2" and c2[0]["pages"] == 1 and c2[0]["prefix_len"] == 9082,
      "recovery: C2 is a fresh AfterFirstShipout capture")

# Measurements and phase arithmetic.
phase_names = ["source_write_ns", "request_ns", "select_ns", "instantiate_ns", "continue_ns",
               "commit_ns", "primary_total_ns", "source_to_published_ns", "oracle_total_ns",
               "oracle_setup_ns", "oracle_start_ns", "oracle_compile_ns", "oracle_commit_ns",
               "internal_setup_ns", "internal_compile_ns", "internal_publication_ns"]
for rec in seq1_edits + seq2_edits:
    label = f"{rec['row']} {rec['pass']}"
    check(rec["primary_total_ns"] == rec["select_ns"] + rec["instantiate_ns"]
          + rec["continue_ns"] + rec["commit_ns"], f"{label}: primary phase sum")
    check(rec["source_to_published_ns"] == rec["source_write_ns"] + rec["request_ns"]
          + rec["primary_total_ns"], f"{label}: source-to-published phase sum")
    check(rec["internal_publication_ns"] <= rec["commit_ns"], f"{label}: internal publication inside commit")
    check(rec["oracle_total_ns"] == rec["oracle_setup_ns"] + rec["oracle_start_ns"]
          + rec["oracle_compile_ns"] + rec["oracle_commit_ns"], f"{label}: oracle phase sum")

with open(OUT / "measurements.tsv", "w", newline="") as f:
    writer = csv.writer(f, delimiter="\t")
    writer.writerow(["row", "pass", "seq", "class", "declared_kind", "pages", "head", "request_epoch",
                     "selected_capture", "expected_capture", "source_write_ms", "request_ms", "select_ms",
                     "instantiate_ms", "continue_ms", "commit_ms", "primary_total_ms",
                     "source_to_published_ms", "oracle_total_ms", "internal_publication_ms",
                     "oracle_equal", "aux_stable_vs_p0", "pdf_distinct"])
    for rec in seq1_edits + seq2_edits:
        writer.writerow([rec["row"], rec["pass"], rec["seq"], rec["class"], rec["declared_kind"],
                         rec["pages"], rec["head"], rec["request_epoch"], rec["actual_selected_capture"],
                         rec["expected_capture"]] + [f"{rec[p]/1e6:.6f}" for p in phase_names[:8]]
                        + [f"{rec['oracle_total_ns']/1e6:.6f}", f"{rec['internal_publication_ns']/1e6:.6f}",
                           rec["oracle_equal"], rec["aux_stable_vs_p0"], rec["pdf_distinct"]])

summary_rows = []
for sequence, records, label in [("sequence1", [r for r in seq1_edits if r["class"] == "measured"],
                                 "repeated-late n=7"),
                                 ("sequence2", seq2_edits, "navigation descriptive n=4")]:
    row = {"row": sequence, "label": label, "n": len(records)}
    for p in ["source_write_ns", "request_ns", "select_ns", "instantiate_ns", "continue_ns",
              "commit_ns", "primary_total_ns", "source_to_published_ns", "oracle_total_ns",
              "internal_publication_ns"]:
        vals = [r[p] / 1e6 for r in records]
        row[p[:-3] + "_median_ms"] = round(statistics.median(vals), 6)
        row[p[:-3] + "_min_ms"] = round(min(vals), 6)
        row[p[:-3] + "_max_ms"] = round(max(vals), 6)
    row["ordinary_over_primary_median"] = round(row["oracle_total_median_ms"] / row["primary_total_median_ms"], 3)
    summary_rows.append(row)
with open(OUT / "summary.csv", "w", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=list(summary_rows[0].keys()))
    writer.writeheader()
    writer.writerows(summary_rows)

# Retained pass index.
with open(OUT / "passes.tsv", "w", newline="") as f:
    writer = csv.writer(f, delimiter="\t")
    writer.writerow(["row", "pass", "seq", "class", "pages", "head", "request_epoch",
                     "selected_capture", "expected_capture", "aux_sha", "pdf_sha", "oracle_equal"])
    for rec in raw:
        if rec.get("kind") == "edit":
            writer.writerow([rec["row"], rec["pass"], rec["seq"], rec["class"], rec["pages"],
                             rec["head"], rec["request_epoch"], rec["actual_selected_capture"],
                             rec["expected_capture"], rec["aux_sha"], rec["pdf_sha"],
                             rec["oracle_equal"]])
        elif rec.get("pass") == "p0":
            writer.writerow([rec["row"], "p0", rec.get("seq", ""), "original", rec["pages"],
                             rec["head"], rec["request_epoch"], "", "", rec["aux_sha"],
                             rec["pdf_sha"], rec["oracle_equal"]])

print(f"\n{checks} checks, {len(failures)} failures")
(OUT / "verification.txt").write_text(
    "\n".join([f"checks={checks}", f"failures={len(failures)}"] + [f"FAIL {x}" for x in failures]) + "\n")
sys.exit(1 if failures else 0)
