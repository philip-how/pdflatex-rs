#!/usr/bin/env python3
"""Summarise the edited-suffix measurement evidence (actual bytes only)."""
import collections
import statistics
import sys
from pathlib import Path

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else "/var/tmp/lrs-edit-measure-2026-11-16/instrumented")


def read_tsv(name):
    path = ROOT / name
    if not path.exists():
        return []
    return [line.rstrip("\n").split("\t") for line in path.open() if line.strip()]


samples = read_tsv("samples.tsv")
by = collections.defaultdict(lambda: collections.defaultdict(list))
for row in samples:
    if len(row) < 15:
        continue
    tag, sample, order, variant = row[0], int(row[1]), row[2], row[3]
    if sample < 2:
        continue
    vals = [int(value) for value in row[4:9]] + [value for value in row[9:14]] + [int(row[14])]
    by[(tag, variant)][sample] = vals

labels = {
    "branch": ["admit", "instantiate", "continue", "commit", "overhead", "prefix", "durable", "artifacts", "terminal", "marker", "total"],
    "clean-untracked": ["session", "setup", "run", "commit", "overhead", "ok", "durable", "artifacts", "terminal", "marker", "total"],
    "clean-tracked": ["session", "setup", "run", "commit", "overhead", "ok", "durable", "artifacts", "terminal", "marker", "total"],
}
print("## End-to-end medians (ms), n=7 after 2 warmups")
print("row\tvariant\tsession\tsetup\trun/admit\tinstantiate\tcontinue\tcommit\ttotal")
order = ["plain-EndPreamble", "plain-AfterFirstShipout", "hyperref-pass2-EndPreamble", "hyperref-pass2-AfterFirstShipout", "02010-warmaux-EndPreamble", "02010-warmaux-AfterFirstShipout"]
for tag in order:
    for variant in ["branch", "clean-untracked", "clean-tracked"]:
        rows = [by[(tag, variant)][s] for s in sorted(by[(tag, variant)])]
        if not rows:
            continue
        med = []
        for i in range(11):
            col = [v[i] for v in rows]
            med.append(statistics.median(col) / 1e6 if isinstance(col[0], int) else col[0])
        if variant == "branch":
            print(f"{tag}\t{variant}\t-\t-\t{med[0]:.3f}\t{med[1]:.3f}\t{med[2]:.3f}\t{med[3]:.3f}\t{med[10]:.3f}")
        else:
            print(f"{tag}\t{variant}\t{med[0]:.3f}\t{med[1]:.3f}\t{med[2]:.3f}\t-\t-\t{med[3]:.3f}\t{med[10]:.3f}")

print("\n## Branch phase share of end-to-end (median)")
taps = read_tsv("taps.tsv")
tap_by = collections.defaultdict(lambda: collections.defaultdict(list))
for row in taps:
    if len(row) < 4:
        continue
    tag, ctx, name, ns = row[0], row[1], row[-2], int(row[-1])
    if ctx.startswith("sample") and ctx[6:].isdigit() and int(ctx[6:]) >= 2:
        tap_by[tag][name].append(ns)
for tag in order:
    if (tag, "branch") not in by:
        continue
    total = statistics.median(by[(tag, "branch")][s][10] for s in by[(tag, "branch")])
    parts = {
        "admission_total": statistics.median(by[(tag, "branch")][s][0] for s in by[(tag, "branch")]),
        "instantiate_total": statistics.median(by[(tag, "branch")][s][1] for s in by[(tag, "branch")]),
        "continuation": statistics.median(by[(tag, "branch")][s][2] for s in by[(tag, "branch")]),
        "commit_total": statistics.median(by[(tag, "branch")][s][3] for s in by[(tag, "branch")]),
    }
    for name in [
        "admit.build_readset",
        "admit.validate_readset",
        "validate.resolver",
        "validate.local",
        "instantiate.deep_clone",
        "instantiate.derive",
        "commit.guard",
        "guard.readset",
        "guard.late_lookups",
        "guard.late_resources",
        "guard.main_source",
        "commit.preflight",
    ]:
        vals = tap_by[tag].get(name)
        if vals:
            parts[name] = statistics.median(vals)
    print(tag)
    for name, ns in parts.items():
        print(f"  {name:26s} {ns/1e6:8.3f} ms  {100*ns/total:5.1f}%")

print("\n## One-time setup/capture medians (ms)")
for row in read_tsv("one-time.tsv"):
    tag, session, setup, boundary, capture = row[0], *[int(x) for x in row[1:5]]
    print(f"{tag}\tsession={session/1e6:.3f}\tsetup={setup/1e6:.3f}\trun_to_boundary={boundary/1e6:.3f}\tcapture={capture/1e6:.3f}\tsum={(session+setup+boundary+capture)/1e6:.3f}")

print("\n## Same-snapshot second distinct edit (ms)")
for row in read_tsv("second-edit.tsv"):
    tag, reset, admit, inst, cont, commit, *flags = row
    print(f"{tag}\treset={int(reset)/1e6:.3f}\tadmit={int(admit)/1e6:.3f}\tinst={int(inst)/1e6:.3f}\tcontinue={int(cont)/1e6:.3f}\tcommit={int(commit)/1e6:.3f}\tflags={flags}")

print("\n## Local-root fanout control")
for row in read_tsv("fanout.tsv"):
    print("\t".join(row))

print("\n## RSS memory (KiB)")
for row in read_tsv("memory.tsv"):
    print("\t".join(row))

print("\n## Exactness counters")
print("branches:", sum(1 for row in samples if row[3] == "branch"))
print("clean-untracked:", sum(1 for row in samples if row[3] == "clean-untracked"))
print("clean-tracked:", sum(1 for row in samples if row[3] == "clean-tracked"))
print("artifact-differ rows:", sum(1 for row in read_tsv("exactness-sample.tsv") if "DIFFER" in "\t".join(row)))
print("guard FAIL rows:", sum(1 for row in read_tsv("guards.tsv") if "FAIL" in row))
print("commit problem rows:", sum(1 for row in read_tsv("committed.tsv") if any(x in row for x in ("mismatch", "unexpected", "missing"))))
