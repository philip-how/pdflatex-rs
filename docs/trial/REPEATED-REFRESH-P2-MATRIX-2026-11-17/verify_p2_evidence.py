#!/usr/bin/env python3
"""Verify retained P2 evidence without trusting the test result line.

Usage: verify_p2_evidence.py <evidence-root>
The real 2401.02010 fixture is required; this verifier never skips it.
"""
import hashlib
import sys
from pathlib import Path

ROOT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else None
if ROOT is None:
    raise SystemExit("usage: verify_p2_evidence.py <evidence-root>")

errors = []
checks = 0


def req(condition, message):
    global checks
    checks += 1
    if not condition:
        errors.append(message)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def file_names(directory):
    return sorted(p.name for p in directory.iterdir() if p.is_file())


pass_root = ROOT / "pass-bytes"
req(pass_root.is_dir(), "missing pass-bytes root")
labels = {p.name for p in pass_root.iterdir() if p.is_dir()} if pass_root.is_dir() else set()

for label in sorted(labels):
    entry = pass_root / label
    cand = entry / "candidate"
    orac = entry / "oracle"
    req(cand.is_dir(), f"{label}: missing candidate bytes")
    req(orac.is_dir(), f"{label}: missing oracle bytes")
    if cand.is_dir() and orac.is_dir():
        names = file_names(cand)
        req(names == file_names(orac) and bool(names), f"{label}: candidate/oracle name set")
        for name in names:
            req(sha(cand / name) == sha(orac / name), f"{label}: {name} candidate != oracle")
    req(
        (entry / "candidate-terminal.bin").is_file()
        and (entry / "oracle-terminal.bin").is_file()
        and (entry / "candidate-terminal.bin").read_bytes()
        == (entry / "oracle-terminal.bin").read_bytes(),
        f"{label}: terminal mismatch",
    )
    status = entry / "status.txt"
    req(status.is_file(), f"{label}: missing status")
    if status.is_file():
        pair = status.read_text().splitlines()
        req(len(pair) == 2 and pair[0] == pair[1], f"{label}: status pair mismatch")

real_fixture = Path(
    "/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/"
    "arxiv-2401.02010/candidate"
)
req(real_fixture.joinpath("main.tex").is_file(), "real 02010 fixture missing")
real_labels = {
    "02010-g2-P0",
    "02010-g2-early1",
    "02010-g2-late1",
    "02010-g2-early2",
    "02010-g2-late2",
}
for label in sorted(real_labels):
    req(label in labels, f"real control pass set missing: {label}")

proofs = [
    "controlled-g2",
    "third-generation",
    "real-02010-g2",
    "alias2-stable",
    "alias2-before-g2-admission",
    "alias2-after-g2-admission",
    "alias2-after-g2-promotion-before-late2",
    "alias2-after-late2-admission-before-commit",
    "alias2-resource-changed-after-g2",
    "alias2-resource-changed-after-late2-admission",
]
for proof in proofs:
    directory = ROOT / proof
    req((directory / "run/main.tex").is_file(), f"{proof}: missing retained production source")
    published = directory / "published-passes"
    req(published.is_dir(), f"{proof}: missing published-passes")
    if not published.is_dir():
        continue
    durable = sorted(p for p in published.iterdir() if p.name.endswith("-durable"))
    oracle = sorted(p for p in published.iterdir() if p.name.endswith("-oracle"))
    req(durable and oracle, f"{proof}: no published bytes")
    for item in durable:
        label = item.name[: -len("-durable")]
        candidate = pass_root / label / "candidate"
        req(candidate.is_dir(), f"{proof}: published durable label missing pass set: {label}")
        if candidate.is_dir():
            names = file_names(candidate)
            req(
                set(names).issubset(set(file_names(item))),
                f"{proof}/{label}: published durable name set",
            )
            for name in names:
                if (item / name).is_file():
                    req(sha(item / name) == sha(candidate / name), f"{proof}/{label}: {name}")
    for item in oracle:
        label = item.name[: -len("-oracle")]
        oracle_bytes = pass_root / label / "oracle"
        req(oracle_bytes.is_dir(), f"{proof}: published oracle label missing pass set: {label}")
        if oracle_bytes.is_dir():
            names = file_names(oracle_bytes)
            req(
                set(names).issubset(set(file_names(item))),
                f"{proof}/{label}: published oracle name set",
            )
            for name in names:
                if (item / name).is_file():
                    req(sha(item / name) == sha(oracle_bytes / name), f"{proof}/{label}: {name}")

fact_expect = {
    "controlled-g2/early2-selection.txt": (0, 1),
    "controlled-g2/late-selection.txt": (25, 1),
    "controlled-g2/late2-selection.txt": (25, 2),
    "third-generation/third-late3-selection.txt": (1, 3),
    "real-02010-g2/early2-selection.txt": (0, 1),
    "real-02010-g2/late1-selection.txt": (25, 1),
    "real-02010-g2/late2-selection.txt": (25, 2),
}
for name, (pages, generation) in fact_expect.items():
    path = ROOT / name
    req(path.is_file(), f"missing selection facts: {name}")
    if not path.is_file():
        continue
    fields = {}
    for line in path.read_text().splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            fields[key] = value
    req(fields.get("pages") == str(pages), f"{name}: pages")
    req(fields.get("generation") == str(generation), f"{name}: generation")
    req(fields.get("witness_generation") == str(generation), f"{name}: witness generation")
    req(int(fields.get("next_line", "0")) > 0, f"{name}: next_line")
    req(int(fields.get("cursor_limit", "0")) >= 0, f"{name}: cursor")
    source_sha = fields.get("source_sha256", "")
    if source_sha.startswith("[") and source_sha.endswith("]"):
        source_sha = "".join(
            f"{int(value, 16):02x}" for value in source_sha[1:-1].split(",") if value.strip()
        )
    sources = {sha(p) for p in (ROOT / name.split("/")[0]).rglob("main.tex")}
    req(source_sha in sources, f"{name}: source digest does not match a retained source")

negative = {
    "alias2-before-g2-admission": ("LateLookupIdentityChanged", 3, 1, 3),
    "alias2-after-g2-admission": ("EditEpochChanged", 3, 1, 3),
    "alias2-after-g2-promotion-before-late2": ("LateLookupIdentityChanged", 4, 2, 4),
    "alias2-after-late2-admission-before-commit": ("EditEpochChanged", 4, 2, 4),
    "alias2-resource-changed-after-g2": ("ExternalInputChanged", 4, 2, 4),
    "alias2-resource-changed-after-late2-admission": ("LateResourceChanged", 4, 2, 4),
}
for name, (category, head, generation, durable_count) in negative.items():
    directory = ROOT / name
    result = directory / "alias-result.txt"
    req(result.is_file(), f"{name}: missing refusal facts")
    if result.is_file():
        text = result.read_text()
        req(category in text, f"{name}: missing refusal category {category}")
        req(f"head={head}" in text, f"{name}: head")
        req(f"generation={generation}" in text, f"{name}: generation")
    published = directory / "published-passes"
    count = len(list(published.glob("*-durable"))) if published.is_dir() else 0
    req(count == durable_count, f"{name}: published pass count {count} != {durable_count}")

aux = ROOT / "real-02010-g2/aux-facts.txt"
req(aux.is_file(), "real control aux facts missing")
if aux.is_file():
    text = aux.read_text()
    for phase in ("P0", "early1", "late1", "early2", "late2"):
        req(f"{phase} before" in text and f"{phase} after" in text, f"aux facts missing {phase}")
        before = [line.split(" before ", 1)[1] for line in text.splitlines() if line.startswith(phase + " before ")]
        after = [line.split(" after ", 1)[1] for line in text.splitlines() if line.startswith(phase + " after ")]
        req(len(before) == 1 and len(after) == 1 and before == after, f"aux changed during {phase}")
        if len(before) == 1:
            tokens = before[0].strip("[]").split(",")
            req(len(tokens) == 32 and all(0 <= int(v.strip(), 16) <= 255 for v in tokens), f"aux digest malformed {phase}")

test_list = Path(__file__).with_name("test-list.txt")
if test_list.is_file():
    names = test_list.read_text()
    for required in (
        "refresh_real_02010_two_promotions_selects_new_c2_page25",
        "refresh_g1_stale_head_refuses_promotion",
        "refresh_alias_survives_two_promotions_and_refuses_at_g2_edges",
    ):
        req(required in names, f"test list missing {required}")

if errors:
    for error in errors[:40]:
        print("FAIL:", error)
    print(f"{len(errors)} failures / {checks} checks")
    raise SystemExit(1)
print(f"PASS: {checks} actual evidence checks; {len(labels)} pass sets")
