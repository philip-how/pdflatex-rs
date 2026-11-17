#!/usr/bin/env python3
"""Independent check and summary for the commit-attribution evidence."""
import collections, csv, hashlib, json, statistics, sys
from pathlib import Path

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "/var/tmp/lrs-repeat-attribution-final3-2026-11-17")
EV = OUT / "evidence"
ROWS = ["normal-firstpage", "real02010-page25"]
EDITS = [f"e{i}" for i in range(1, 10)]
PASSES = ["p0"] + EDITS
failures = []
checks = 0


def check(cond, label):
    global checks
    checks += 1
    if not cond:
        failures.append(label)
        print("FAIL", label)


def sha_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha_bytes(data):
    return hashlib.sha256(data).hexdigest()


def artifact_digest(path):
    h = hashlib.sha256()
    for p in sorted(path.iterdir()):
        h.update(p.name.encode())
        h.update(b"\0")
        h.update(bytes.fromhex(sha_file(p)))
    return h.hexdigest()


raw = []
for line in (OUT / "raw.jsonl").read_text().splitlines():
    if line.strip().startswith("{"):
        raw.append(json.loads(line))
check(len(raw) >= 40, "raw.jsonl valid records")
main = {(r["row"], r["pass"]): r for r in raw
        if r.get("row") in ROWS and r.get("pass") in PASSES and "spans" not in r}
taps = {(r["row"], r["pass"]): r for r in raw
        if r.get("row") in ROWS and r.get("pass") in PASSES and "spans" in r}
check(len(main) == len(ROWS) * len(PASSES), "all row passes retained")
check(len(taps) == len(ROWS) * len(PASSES), "all row tap records retained")

# Exactness, C, heads, inodes.
for row in ROWS:
    edits = [main[(row, f"e{i}")] for i in range(1, 10)]
    check([r["kind"] for r in edits] == ["warmup"] * 2 + ["measured"] * 7,
          f"{row}: two warmups and seven measured edits")
    for i, r in enumerate(edits, 1):
        check(r["head"] == i + 1, f"{row} e{i}: head")
        check(r["request_epoch"] == i + 1, f"{row} e{i}: epoch")
        check(r["expected_head"] == i, f"{row} e{i}: current-head admission")
    caps = {(r["capture_fp"], r["capture_id"], r["capture_head"],
             r["capture_epoch"], r["world_digest"]) for r in edits}
    check(len(caps) == 1, f"{row}: C capture facts stable")
    check(len({r["aux_sha"] for r in edits}) == 1, f"{row}: aux stable")
    check(len({r["pdf_sha"] for r in edits}) == 9, f"{row}: nine distinct PDFs")
    for p in PASSES:
        cand = EV / row / p / "artifacts"
        oracle = EV / row / ("oracle-p0" if p == "p0" else "oracle-" + p) / "artifacts"
        check(sorted(x.name for x in cand.iterdir()) ==
              sorted(x.name for x in oracle.iterdir()), f"{row} {p}: artifact names")
        for name in sorted(x.name for x in cand.iterdir()):
            check(sha_file(cand / name) == sha_file(oracle / name), f"{row} {p}: {name} bytes")
        term_c = (EV / row / p / "terminal.bin").read_bytes()
        term_o = (EV / row / ("oracle-p0" if p == "p0" else "oracle-" + p) / "terminal.bin").read_bytes()
        check(term_c == term_o, f"{row} {p}: terminal")
    for p in PASSES:
        lines = (EV / row / p / "published.tsv").read_text().splitlines()
        rows_ = [(x.split("\t")[0], x.split("\t")[3]) for x in lines if x]
        if p == "p0":
            inode_rows = rows_
        else:
            check(rows_ == inode_rows, f"{row} {p}: published inode retention")
    for p in PASSES:
        receipt = (EV / row / p / "receipt.tsv").read_text()
        check(receipt.count("WriteThrough") == 3, f"{row} {p}: write-through receipts")

# Tap reconciliation.
def tap(row, p):
    return taps[(row, p)]


def spans(row, p):
    out = collections.defaultdict(int)
    for name, ns in tap(row, p)["spans"]:
        out[name] += ns
    return out


def writes(row, p):
    return sum(x[2] for x in tap(row, p)["writes"])


def posts(row, p):
    return sum(x[2] for x in tap(row, p)["posts"])


def sum_layer_children(s, wr, po):
    return (s["filelayer.flush.outputs"] + s["filelayer.flush.log"] +
            s["filelayer.editguard_revalidate"] + s["filelayer.role_collection"] +
            s["filelayer.preflight"] + s["filelayer.beforewrite"] +
            s["filelayer.own_plan"] + wr + po +
            s["filelayer.directory_delta"] + s["filelayer.receipt_build"] +
            s["filelayer.receipt_apply"] + s["filelayer.finalize"])


for row in ROWS:
    for p in PASSES:
        d = tap(row, p)
        s = spans(row, p)
        wr, po = writes(row, p), posts(row, p)
        req = ["commit.guard.total", "commit.layer_extract", "filelayer.commit.total",
               "filelayer.commit.self_drop", "commit.vm_drop",
               "filelayer.editguard_revalidate", "filelayer.preflight",
               "filelayer.beforewrite", "filelayer.own_plan",
               "filelayer.directory_delta", "filelayer.receipt_build",
               "filelayer.receipt_apply", "filelayer.finalize"]
        check(all(k in s for k in req), f"{row} {p}: required scopes")
        outer_res = d["commit_ns"] - (s["commit.guard.total"] + s["commit.layer_extract"] +
                                      s["filelayer.commit.total"] +
                                      s["filelayer.commit.self_drop"] + s["commit.vm_drop"])
        check(abs(outer_res) <= 50_000, f"{row} {p}: outer reconciliation (residual {outer_res})")
        layer_children = sum_layer_children(s, wr, po)
        layer_res = s["filelayer.commit.total"] - layer_children
        check(abs(layer_res) <= 50_000, f"{row} {p}: layer reconciliation (residual {layer_res})")
        if p != "p0":
            rev = s["filelayer.editguard_revalidate"]
            rev_children = (s["editguard.main_source"] + s["editguard.late_lookups"] +
                            s["editguard.late_resources"] + s["editguard.late_scalars"] +
                            s["editguard.readset"])
            check(abs(rev - rev_children) <= 50_000, f"{row} {p}: revalidate reconciliation")
            rs = s["editguard.readset"]
            rs_children = (s["readset.policy_resolver"] + s["readset.observation_replay"] +
                           s["readset.local_world"])
            check(abs(rs - rs_children) <= 50_000, f"{row} {p}: readset reconciliation")
            obs = s["readset.observation_replay"]
            obs_children = sum(v for k, v in s.items() if k.startswith("obs."))
            check(0 <= obs - obs_children <= 1_000_000,
                  f"{row} {p}: observation-kind reconciliation")
            bw = s["filelayer.beforewrite"]
            bw_children = (s["filelayer.beforewrite.guard"] +
                           s["filelayer.beforewrite.world"] + s["filelayer.beforewrite.main"])
            check(abs(bw - bw_children) <= 50_000, f"{row} {p}: beforewrite reconciliation")
            check(s["commit.guard.total"] >=
                  s["commit.guard.owner_world"] + s["commit.guard.main"] + s["commit.guard.bind"],
                  f"{row} {p}: guard scope ordering")
        if p != "p0":
            # Tap records carry commit_ns; the matching edit record has the
            # internal publication timer.
            internal = main[(row, p)]["internal_publication_ns"]
            check(abs(internal - (s["filelayer.commit.total"] +
                                  s["filelayer.commit.self_drop"])) <= 50_000,
                  f"{row} {p}: internal timer equals layer+self-drop")
            check(d["commit_ns"] >= internal, f"{row} {p}: outer >= internal")

# Summary tables.
phase_scopes = [
    ("outer_commit", None), ("guard_wrapper", "commit.guard.total"),
    ("layer_extract", "commit.layer_extract"),
    ("filelayer_commit", "filelayer.commit.total"),
    ("editguard_revalidate", "filelayer.editguard_revalidate"),
    ("revalidate_main_source", "editguard.main_source"),
    ("revalidate_late_lookups", "editguard.late_lookups"),
    ("revalidate_late_resources", "editguard.late_resources"),
    ("revalidate_late_scalars", "editguard.late_scalars"),
    ("readset_total", "editguard.readset"),
    ("readset_policy_resolver", "readset.policy_resolver"),
    ("readset_observation_replay", "readset.observation_replay"),
    ("readset_local_world", "readset.local_world"),
    ("obs_lookup", "obs.lookup"),
    ("obs_read_external", "obs.read.external"),
    ("obs_sourceopen_disk", "obs.sourceopen.disk"),
    ("obs_metaprobe_external", "obs.metaprobe.external"),
    ("obs_openinput_external", "obs.openinput.external"),
    ("obs_output_write", "obs.output_write"),
    ("preflight", "filelayer.preflight"),
    ("beforewrite", "filelayer.beforewrite"),
    ("beforewrite_guard", "filelayer.beforewrite.guard"),
    ("beforewrite_world", "filelayer.beforewrite.world"),
    ("beforewrite_main", "filelayer.beforewrite.main"),
    ("own_plan", "filelayer.own_plan"),
    ("directory_delta", "filelayer.directory_delta"),
    ("receipt_build", "filelayer.receipt_build"),
    ("receipt_apply", "filelayer.receipt_apply"),
    ("filelayer_self_drop", "filelayer.commit.self_drop"),
    ("vm_drop", "commit.vm_drop"),
]

summary = []
rows_tsv = []
for row in ROWS:
    recs = [main[(row, p)] for p in EDITS if main[(row, p)]["kind"] == "measured"]
    check(len(recs) == 7, f"{row}: seven measured samples")
    outrow = {"row": row, "n": len(recs)}
    for label, scope in phase_scopes:
        vals = []
        for p in EDITS:
            if main[(row, p)]["kind"] != "measured":
                continue
            s = spans(row, p)
            vals.append((main[(row, p)]["commit_ns"] if scope is None else s[scope]) / 1e6)
        outrow[label + "_median_ms"] = statistics.median(vals)
        outrow[label + "_min_ms"] = min(vals)
        outrow[label + "_max_ms"] = max(vals)
        outrow[label + "_share_pct"] = 100.0 * statistics.median(vals) / outrow["outer_commit_median_ms"]
    wr = [writes(row, p) / 1e6 for p in EDITS if main[(row, p)]["kind"] == "measured"]
    po = [posts(row, p) / 1e6 for p in EDITS if main[(row, p)]["kind"] == "measured"]
    outrow["actual_writes_median_ms"] = statistics.median(wr)
    outrow["postwrite_verify_median_ms"] = statistics.median(po)
    outrow["own_publish_verify_median_ms"] = statistics.median(
        [spans(row, p)["filelayer.own_plan"] / 1e6 + writes(row, p) / 1e6 +
         posts(row, p) / 1e6 + spans(row, p)["filelayer.directory_delta"] / 1e6 +
         spans(row, p)["filelayer.receipt_build"] / 1e6 +
         spans(row, p)["filelayer.receipt_apply"] / 1e6
         for p in EDITS if main[(row, p)]["kind"] == "measured"])
    outrow["check_replay_median_ms"] = statistics.median(
        [spans(row, p)["filelayer.editguard_revalidate"] / 1e6 +
         spans(row, p)["filelayer.beforewrite"] / 1e6 +
         spans(row, p)["filelayer.preflight"] / 1e6
         for p in EDITS if main[(row, p)]["kind"] == "measured"])
    outrow["drops_median_ms"] = statistics.median(
        [spans(row, p)["filelayer.commit.self_drop"] / 1e6 +
         spans(row, p)["commit.vm_drop"] / 1e6
         for p in EDITS if main[(row, p)]["kind"] == "measured"])
    summary.append(outrow)
    for p in EDITS:
        if main[(row, p)]["kind"] != "measured":
            continue
        s = spans(row, p)
        rows_tsv.append({
            "row": row, "edit": p, "outer_commit_ms": main[(row, p)]["commit_ns"] / 1e6,
            "guard_ms": s["commit.guard.total"] / 1e6,
            "layer_commit_ms": s["filelayer.commit.total"] / 1e6,
            "editguard_revalidate_ms": s["filelayer.editguard_revalidate"] / 1e6,
            "obs_lookup_ms": s["obs.lookup"] / 1e6,
            "obs_read_external_ms": s["obs.read.external"] / 1e6,
            "obs_sourceopen_disk_ms": s["obs.sourceopen.disk"] / 1e6,
            "beforewrite_ms": s["filelayer.beforewrite"] / 1e6,
            "own_plan_ms": s["filelayer.own_plan"] / 1e6,
            "writes_ms": writes(row, p) / 1e6,
            "postwrite_ms": posts(row, p) / 1e6,
            "directory_delta_ms": s["filelayer.directory_delta"] / 1e6,
            "receipt_apply_ms": s["filelayer.receipt_apply"] / 1e6,
            "self_drop_ms": s["filelayer.commit.self_drop"] / 1e6,
            "vm_drop_ms": s["commit.vm_drop"] / 1e6,
        })

with open(OUT / "attribution-summary.csv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=list(summary[0].keys()))
    w.writeheader()
    w.writerows(summary)
with open(OUT / "attribution.tsv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=list(rows_tsv[0].keys()), delimiter="\t")
    w.writeheader()
    w.writerows(rows_tsv)

# Overhead control.
overhead = []
for line in (OUT / "overhead" / "overhead.tsv").read_text().splitlines()[1:]:
    parts = line.split("\t")
    overhead.append({"pair": int(parts[0]), "order": parts[1],
                     "on_ns": int(parts[2]), "off_ns": int(parts[3]),
                     "on_artifacts": parts[4], "off_artifacts": parts[5]})
check(len(overhead) == 5, "overhead: five retained pairs")
check(all(x["on_artifacts"] == x["off_artifacts"] for x in overhead), "overhead: on/off artifacts equal")
for x in overhead:
    check(x["on_ns"] > 0 and x["off_ns"] > 0, "overhead: positive commit times")
on = [x["on_ns"] / 1e6 for x in overhead]
off = [x["off_ns"] / 1e6 for x in overhead]
overhead_summary = {
    "pairs": len(overhead),
    "on_median_ms": statistics.median(on),
    "off_median_ms": statistics.median(off),
    "median_abs_diff_ms": statistics.median([abs(a - b) for a, b in zip(on, off)]),
    "max_abs_diff_ms": max(abs(a - b) for a, b in zip(on, off)),
    "min_abs_diff_ms": min(abs(a - b) for a, b in zip(on, off)),
}
with open(OUT / "overhead-summary.json", "w") as f:
    json.dump(overhead_summary, f, indent=2)
    f.write("\n")
# Matrix Ctrl/E1..E5 neutrality.
for i in range(1, 6):
    matrix = main[("real02010-page25", f"e{i}")]["artifacts_sha"]
    check(overhead[i - 1]["on_artifacts"] == matrix,
          f"overhead: pair {i} matches matrix E{i} artifacts")

# Refusal.
ref = [r for r in raw if r.get("row") == "refusal"][0]
check(ref["category"] == "ExternalSourceChanged", "refusal: external source bytes changed")
check(ref["head_before"] == 1 and ref["head_after"] == 1, "refusal: head preserved")
check(ref["epoch_before"] == 1 and ref["epoch_after"] == 2, "refusal: epoch advanced once")
check(ref["durable_outputs_unchanged"] and ref["aux_same"] and ref["log_same"] and ref["pdf_same"],
      "refusal: durable outputs preserved")
check(ref["owner_current"], "refusal: owner still Current")
check(ref["capture_fp_before"] == ref["capture_fp_after"], "refusal: C preserved")

# Ledger target duplication (read-only).
ledger_summary = []
for row in ROWS:
    path = OUT / row / "ledger.tsv"
    lines = path.read_text().splitlines()[1:]
    kinds = collections.Counter()
    targets = collections.Counter()
    for line in lines:
        parts = line.split("\t")
        if len(parts) < 3:
            continue
        kinds[parts[0]] += 1
        if parts[1]:
            targets[parts[1]] += 1
    ledger_summary.append((row, len(lines), len(targets), kinds, targets))
    check(len(lines) > 0, f"ledger {row}: captured")
    check(sum(kinds.values()) == len(lines), f"ledger {row}: kind count")
with open(OUT / "ledger-summary.tsv", "w") as f:
    f.write("row\tevents\tunique_targets\tkind\tcount\n")
    for row, events, unique, kinds, _ in ledger_summary:
        f.write(f"{row}\t{events}\t{unique}\ttotal\t{events}\n")
        for kind, count in sorted(kinds.items()):
            f.write(f"{row}\t{events}\t{unique}\t{kind}\t{count}\n")

print(f"{checks} checks, {len(failures)} failures")
(OUT / "verification.txt").write_text(
    "\n".join([f"checks={checks}", f"failures={len(failures)}"] +
              [f"FAIL {x}" for x in failures]) + "\n")
if failures:
    sys.exit(1)
