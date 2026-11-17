#!/usr/bin/env python3
"""Independent check of retained repeat-latency evidence (read-only)."""
import csv, hashlib, json, statistics, sys
from pathlib import Path

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "/var/tmp/lrs-repeat-latency-2026-11-17")
EV = OUT / "evidence"
ROWS = ["normal-firstpage", "real02010-firstpage", "real02010-page25"]
PASSES = ["p0"] + [f"e{i}" for i in range(1, 10)]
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


def digest_artifacts(files):
    h = hashlib.sha256()
    for path in sorted(files):
        h.update(path.name.encode())
        h.update(b"\0")
        h.update(bytes.fromhex(sha(path)))
    return h.hexdigest()


raw = []
for line in (OUT / "raw.jsonl").read_text().splitlines():
    line = line.strip()
    if line.startswith("{"):
        raw.append(json.loads(line))

by_row = {}
for rec in raw:
    if rec.get("row") in ROWS and rec.get("pass", "").startswith("e"):
        by_row.setdefault(rec["row"], []).append(rec)

check(len(raw) == 36, "raw.jsonl has 36 valid records")
for row in ROWS:
    edits = by_row[row]
    check(len(edits) == 9, f"{row}: nine edits retained")
    for i, rec in enumerate(edits, 1):
        check(rec["kind"] == ("warmup" if i <= 2 else "measured"), f"{row} e{i}: class retained")
        check(rec["head"] == i + 1, f"{row} e{i}: head {i+1}")
        check(rec["request_epoch"] == i + 1, f"{row} e{i}: request epoch {i+1}")
        check(rec["expected_head"] == i, f"{row} e{i}: current-head admission")
    caps = {(r["capture_fp"], r["capture_id"], r["capture_head"], r["capture_epoch"], r["world_digest"]) for r in edits}
    check(len(caps) == 1, f"{row}: C fingerprint/id/head/epoch/world stable")
    check(len({r["aux_sha"] for r in edits}) == 1, f"{row}: aux bytes stable across all edits")
    check(len({r["pdf_sha"] for r in edits}) == 9, f"{row}: nine distinct PDFs")
    for rec in edits:
        label = f"{row} {rec['pass']}"
        cand = EV / row / rec["pass"] / "artifacts"
        orac = EV / row / ("oracle-p0" if rec["pass"] == "p0" else "oracle-" + rec["pass"]) / "artifacts"
        check(digest_artifacts(list(cand.iterdir())) == rec["artifacts_sha"], f"{label}: artifact digest matches record")
        names_c = sorted(p.name for p in cand.iterdir())
        names_o = sorted(p.name for p in orac.iterdir())
        check(names_c == names_o, f"{label}: artifact name set equals oracle")
        for name in names_c:
            check(sha(cand / name) == sha(orac / name), f"{label}: {name} bytes equal oracle")
        term_c = (EV / row / rec["pass"] / "terminal.bin").read_bytes()
        term_o = (EV / row / ("oracle-p0" if rec["pass"] == "p0" else "oracle-" + rec["pass"]) / "terminal.bin").read_bytes()
        check(term_c == term_o, f"{label}: terminal equal oracle")
        check(hashlib.sha256(term_c).hexdigest() == rec["terminal_sha"], f"{label}: terminal digest matches record")
        for name, field in (("main.aux", "aux_sha"), ("main.pdf", "pdf_sha"), ("main.log", "log_sha")):
            check(sha(cand / name) == rec[field], f"{label}: {name} digest matches record")
            check(f"{name}={rec[field]}" in rec["published"], f"{label}: published {name} digest matches artifact")
    # Inode retention across all publications in one directory.
    inode_lines = []
    for p in PASSES:
        for line in (EV / row / p / "published.tsv").read_text().splitlines():
            parts = line.split("\t")
            if parts:
                inode_lines.append(parts[0] + "=" + parts[3])
    per_pass = {}
    for p in PASSES:
        rows = []
        for line in (EV / row / p / "published.tsv").read_text().splitlines():
            parts = line.split("\t")
            if parts:
                rows.append((parts[0], parts[3]))
        per_pass[p] = rows
    check(len({tuple(v) for v in per_pass.values()}) == 1, f"{row}: published inodes retained across p0..e9")
    # Receipts are real write-through publication receipts.
    for p in PASSES:
        text = (EV / row / p / "receipt.tsv").read_text()
        check(text.count("WriteThrough") == 3, f"{row} {p}: three write-through receipts")
        check(text.count("Output") >= 1 and text.count("Log") == 1 and text.count("Pdf") == 1, f"{row} {p}: receipt roles")

# Refusal.
ref = [r for r in raw if r.get("row") == "refusal"][0]
check(ref["category"] == "ExternalSourceChanged", "refusal: changed external source bytes refused")
check(ref["expected_refusal_class"], "refusal: expected refusal class")
check(ref["head_before"] == 1 and ref["head_after"] == 1, "refusal: publication head preserved")
check(ref["epoch_before"] == 1 and ref["epoch_after"] == 2, "refusal: explicit request advanced epoch only")
check(ref["durable_outputs_unchanged"], "refusal: durable outputs unchanged")
check(ref["aux_same"] and ref["log_same"] and ref["pdf_same"], "refusal: aux/log/pdf bytes preserved")
check(ref["owner_current"], "refusal: continuity owner still Current")
check(ref["capture_fp_before"] == ref["capture_fp_after"], "refusal: C fingerprint preserved")

# Neutrality.
neu = [r for r in raw if r.get("row") == "neutrality"][0]
check(neu["equal"], "neutrality: taps-on/off full outputs equal")
normal = {r["pass"]: r for r in raw if r.get("row") == "normal-firstpage" and r.get("pass") in ("p0", "e1")}
check(neu["p0_artifacts_sha"] == normal["p0"]["artifacts_sha"], "neutrality: p0 matches matrix p0")
check(neu["p1_artifacts_sha"] == normal["e1"]["artifacts_sha"], "neutrality: p1 matches matrix e1")

# Measurements and summary.
phase_names = ["source_write_ns", "request_ns", "admit_ns", "instantiate_ns", "compile_ns", "commit_ns",
               "primary_total_ns", "primary_incl_request_ns", "oracle_ordinary_total_ns",
               "oracle_setup_ns", "oracle_start_ns", "oracle_compile_ns", "oracle_commit_ns",
               "internal_publication_ns"]
with open(OUT / "measurements.tsv", "w", newline="") as f:
    w = csv.writer(f, delimiter="\t")
    w.writerow(["row", "edit", "class", "pages", "head", "request_epoch"] + [p[:-3] + "_ms" for p in phase_names])
    for row in ROWS:
        for i, rec in enumerate(by_row[row], 1):
            w.writerow([row, i, rec["kind"], rec["pages"], rec["head"], rec["request_epoch"]] +
                       [f"{rec[p]/1e6:.6f}" for p in phase_names])

summary_rows = []
for row in ROWS:
    meas = [r for r in by_row[row] if r["kind"] == "measured"]
    row_out = {"row": row, "n_measured": len(meas)}
    for p in phase_names:
        vals = [r[p] / 1e6 for r in meas]
        row_out[p[:-3] + "_median_ms"] = statistics.median(vals)
        row_out[p[:-3] + "_min_ms"] = min(vals)
        row_out[p[:-3] + "_max_ms"] = max(vals)
    row_out["primary_speedup_vs_ordinary"] = statistics.median([r["oracle_ordinary_total_ns"] for r in meas]) / statistics.median([r["primary_total_ns"] for r in meas])
    summary_rows.append(row_out)
with open(OUT / "summary.csv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=list(summary_rows[0].keys()))
    w.writeheader()
    w.writerows(summary_rows)

print(f"\n{checks} checks, {len(failures)} failures")
(OUT / "verification.txt").write_text(
    "\n".join([f"checks={checks}", f"failures={len(failures)}"] + [f"FAIL {x}" for x in failures]) + "\n")
sys.exit(1 if failures else 0)
