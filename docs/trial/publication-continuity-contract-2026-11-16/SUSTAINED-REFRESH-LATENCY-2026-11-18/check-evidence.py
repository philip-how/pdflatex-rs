#!/usr/bin/env python3
"""Independent checker for the sustained repeated-generation refresh evidence.

Reads the frozen predeclaration, actual raw JSONL, per-pass evidence directories
and reconstructs every edited source from the pinned fixture.  It does not run
the driver and is not skip-tolerant for any claimed pass.
"""
import hashlib
import json
import pathlib
import sys

RUN = pathlib.Path(sys.argv[1])
PKT = pathlib.Path(sys.argv[2])
FIXTURE = pathlib.Path(
    "/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate/main.tex"
)
AUX_SHA = "d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca"
AUX_LEN = 9160
checks = 0
failures = []


def check(cond, label):
    global checks
    checks += 1
    if not cond:
        failures.append(label)


def sha(b):
    return hashlib.sha256(b).hexdigest()


def parse_tsv(text):
    out = []
    for line in text.splitlines():
        if not line:
            continue
        out.append(line.split("\t"))
    return out


# --- frozen declaration and reconstructed sources -------------------------
edits = parse_tsv((PKT / "edits.tsv").read_text())[1:]
check(len(edits) == 18, "edits.tsv has 18 declared passes")
fixture = FIXTURE.read_bytes()
cur = fixture
pass_sources = {}
by_cycle = {}
for row in edits:
    cycle, phase, line, offset, length, oldw, neww, oldsha, newsha, before, after, klass = row
    cycle, line, offset, length = int(cycle), int(line), int(offset), int(length)
    check(sha(cur) == before, f"declared source before c{cycle} {phase}")
    old_line, new_line = cur.split(b"\n")[line - 1], None
    check(sha(old_line) == oldsha, f"old line hash c{cycle} {phase}")
    check(oldw.encode() in old_line and neww.encode() not in old_line, f"old word c{cycle} {phase}")
    new_line = old_line.replace(oldw.encode(), neww.encode(), 1)
    check(len(new_line) == length, f"same length c{cycle} {phase}")
    check(sha(new_line) == newsha, f"new line hash c{cycle} {phase}")
    nxt = cur[:offset] + new_line + cur[offset + length:]
    check(sha(nxt) == after, f"declared source after c{cycle} {phase}")
    cur = nxt
    pass_sources[(cycle, phase)] = cur
    by_cycle.setdefault(cycle, {})[phase] = cur
check(sha(cur) == "ecdcd5e890e632c1505e005e0f3c8da13e7048e9ffba08f3b1a58a3a1147967b", "final source hash")

# --- raw rows -------------------------------------------------------------
rows = [json.loads(line) for line in (RUN / "raw.jsonl").read_text().splitlines() if line]
p0 = [r for r in rows if r.get("pass") == "p0"]
passes = [r for r in rows if r.get("phase") in ("early", "late")]
control = [r for r in rows if "control" in r]
check(len(rows) == 40, f"raw row count {len(rows)}")
check(len(p0) == 2, "two P0 rows")
check(len(passes) == 36, "36 edit rows")
check(len(control) == 2, "two control rows")

for r in p0:
    check(r["pages"] == 27 and r["head"] == 1, f"{r['context']} P0 pages/head")
    check(r["aux_sha"] == AUX_SHA, f"{r['context']} P0 aux")
    check(r["owner_state"] == "Current", f"{r['context']} P0 owner")
    ev = RUN / "evidence" / r["context"] / "p0"
    for name, key in (("main.aux", "aux_sha"), ("main.pdf", "pdf_sha"), ("main.log", "log_sha")):
        check((ev / "artifacts" / name).exists(), f"{r['context']} P0 artifact {name}")
        check(sha((ev / "artifacts" / name).read_bytes()) == r[key], f"{r['context']} P0 {name} hash")
check(p0[0]["artifacts_sha"] == p0[1]["artifacts_sha"], "P0 artifacts equal A/B")
check(p0[0]["pdf_sha"] == p0[1]["pdf_sha"], "P0 PDF equal A/B")

# expected selection matrix
def expected_selection(ctx, cycle, phase):
    if phase == "early":
        if cycle == 1:
            return (0, 0, 1, 0, 4462, 130, 0)
        if ctx == "B":
            return (cycle - 1, 2 * cycle - 3, 2 * cycle - 2, 0, 4462, 130, 0)
        return (1, 1, 2, 0, 4462, 130, 0)
    if cycle == 1:
        return (1, 1, 2, 25, 92553, 1510, 3)
    if ctx == "B":
        return (cycle, 2 * cycle - 1, 2 * cycle, 25, 92553, 1510, 3)
    return (1, 1, 2, 0, 4462, 130, 0)


ok_rows = {}
for r in passes:
    ctx, cycle, phase = r["context"], int(r["cycle"]), r["phase"]
    label = f"{ctx} c{cycle} {phase}"
    check(r["head"] == (2 * cycle if phase == "early" else 2 * cycle + 1), f"{label} head")
    check(r["request_epoch"] == r["head"] and r["ticket_epoch"] == r["head"], f"{label} epoch")
    check(r["ticket_head"] == r["head"] - 1, f"{label} ticket head")
    check(r["pages"] == 27, f"{label} pages")
    check(r["kind"] == ("warmup" if cycle <= 2 else "measured"), f"{label} class")
    check(r["source_sha"] == sha(pass_sources[(cycle, phase)]), f"{label} source bytes")
    check(r["oracle_source_sha"] == r["source_sha"], f"{label} oracle source")
    check(r["aux_sha"] == AUX_SHA, f"{label} aux")
    check(r["owner_state"] == "Current", f"{label} owner")
    exp = expected_selection(ctx, cycle, phase)
    check(
        (
            r["selected_capture_generation"],
            r["selected_capture_head"],
            r["selected_capture_epoch"],
            r["selected_pages"],
            r["selected_prefix_len"],
            r["selected_next_line"],
            r["selected_id"],
        )
        == exp,
        f"{label} selected matrix {exp}",
    )
    if exp[3] == 0:
        check(r["selected_boundary"] == "EndPreamble", f"{label} selected boundary")
        check(r["selected_prefix_sha"] == "4ab91f571c0ba6396097ed2657cabe9cf0766768a68fca6a7a7b95275784c310", f"{label} preamble prefix")
    else:
        check(r["selected_boundary"].startswith("AfterShippedPages"), f"{label} selected boundary")
        early_source = by_cycle[cycle]["early"]
        check(r["selected_prefix_sha"] == sha(early_source[:92553]), f"{label} page25 prefix from source")
    refresh = phase == "early" and ((cycle == 1) or (ctx == "B"))
    check(r.get("refresh", False) == refresh, f"{label} refresh flag")
    if refresh:
        facts = r.get("staged_facts", "")
        for page, plen, nline in (("pre", 4462, 130), ("p10", 46359, 708), ("p20", 75306, 1227), ("p25", 92553, 1510)):
            check(f"{page}=Some(({plen}, {nline}," in facts, f"{label} staged {page}")
        check(f", {cycle}))" in facts, f"{label} staged generation {cycle}")
        early_source = by_cycle[cycle]["early"]
        for plen in (4462, 46359, 75306, 92553):
            check(sha(early_source[:plen]) in facts, f"{label} staged prefix {plen}")
    else:
        check(r.get("staged_facts", "pre=None;p10=None;p20=None;p25=None") == "pre=None;p10=None;p20=None;p25=None", f"{label} no staged facts")
    check(r["pool_witness"].startswith(f"generation={1 if ctx == 'A' else cycle} "), f"{label} pool witness generation")
    # wall accounting from the per-pass phase TSV
    timing_file = RUN / ctx / f"timing-c{cycle}-{phase}.tsv"
    check(timing_file.is_file(), f"{label} timing tsv")
    tvals = {}
    for field in timing_file.read_text().strip().split("\t"):
        if "=" in field:
            k, v = field.split("=", 1)
            tvals[k] = v
    phases = [
        "source_write_ns", "request_ns", "select_ns", "instantiate_ns", "continue_all_ns",
        "stage_begin_ns", "stage_pre_ns", "stage10_ns", "stage20_ns", "stage25_ns",
        "artifact_ns", "diag_ns", "commit_ns", "promote_ns",
    ]
    accounted = sum(int(tvals[p]) for p in phases)
    check(int(tvals["accounted_ns"]) == accounted, f"{label} accounted sum")
    check(int(tvals["wall_total_ns"]) == r["wall_total_ns"], f"{label} wall total matches row")
    check(int(tvals["accounted_ns"]) == r["accounted_ns"], f"{label} accounted matches row")
    check(int(tvals["residual_ns"]) == r["residual_ns"], f"{label} residual matches row")
    check(r["wall_total_ns"] >= accounted, f"{label} wall >= accounted")
    check(0 <= r["residual_ns"] < 5_000_000, f"{label} residual")
    check(r["wall_total_ns"] > 0, f"{label} wall positive")
    check((r["page1_offset_ns"] > 0) == (phase == "early"), f"{label} page1 offset presence")
    check(r["oracle_total_ns"] > 0, f"{label} oracle time")
    # evidence files
    ev = RUN / "evidence" / ctx / f"c{cycle}-{phase}"
    check(ev.is_dir(), f"{label} evidence dir")
    for name in ("main.aux", "main.log", "main.pdf"):
        art = ev / "artifacts" / name
        check(art.is_file(), f"{label} artifact {name}")
    check(sha((ev / "artifacts" / "main.aux").read_bytes()) == AUX_SHA, f"{label} aux file")
    check(sha((ev / "artifacts" / "main.pdf").read_bytes()) == r["pdf_sha"], f"{label} pdf file")
    check(sha((ev / "artifacts" / "main.log").read_bytes()) in r["published"], f"{label} log published")
    check(sha((ev / "terminal.bin").read_bytes()) == r["terminal_sha"], f"{label} terminal file")
    summary = (ev / "summary.txt").read_text()
    check(r["artifacts_sha"] in summary and r["terminal_sha"] in summary, f"{label} summary")
    pub = parse_tsv((ev / "published.tsv").read_text())
    check(len(pub) == 3, f"{label} published count")
    pubmap = {p[0]: p for p in pub}
    check(pubmap["main.aux"][3] and pubmap["main.pdf"][1] == str((ev / "artifacts" / "main.pdf").stat().st_size), f"{label} published pdf len")
    prepass = parse_tsv((ev / "prepass.tsv").read_text())
    durable = parse_tsv((ev / "durable.tsv").read_text())
    before = {p[0]: p for p in prepass}
    after = {p[0]: p for p in durable}
    check(before["main.aux"][1] == str(AUX_LEN) and before["main.aux"][6] == AUX_SHA, f"{label} prepass aux")
    check(after["main.aux"][1] == str(AUX_LEN) and after["main.aux"][6] == AUX_SHA, f"{label} durable aux")
    check(before["main.aux"][6] == after["main.aux"][6], f"{label} aux before==after")
    if phase == "early":
        expected_parent = 0 if cycle == 1 else (cycle - 1 if ctx == "B" else 1)
        check(r["witness_generation"] == expected_parent, f"{label} parent witness generation")
    else:
        expected_parent = 1 if ctx == "A" else cycle
        check(r["witness_generation"] == expected_parent, f"{label} late parent witness generation")
    ok_rows[(ctx, cycle, phase)] = r

# --- order / counterbalance ----------------------------------------------
seq = [(r["context"], int(r["cycle"]), r["phase"]) for r in passes]
expected = []
for cycle in range(1, 10):
    order = ["A", "B"] if cycle % 2 == 1 else ["B", "A"]
    for phase in ("early", "late"):
        for ctx in order:
            expected.append((ctx, cycle, phase))
check(seq == expected, "actual run order equals counterbalanced declaration")

# --- identity / inode / distinctness -------------------------------------
for ctx in ("A", "B"):
    inode_sets = []
    tex_inodes = set()
    for cycle in range(1, 10):
        for phase in ("early", "late"):
            ev = RUN / "evidence" / ctx / f"c{cycle}-{phase}"
            pub = {p[0]: p for p in parse_tsv((ev / "published.tsv").read_text())}
            inode_sets.append((pub["main.aux"][3], pub["main.log"][3], pub["main.pdf"][3]))
            dur = {p[0]: p for p in parse_tsv((ev / "durable.tsv").read_text())}
            check("main.tex" in dur, f"{ctx} c{cycle} {phase} durable main.tex")
            if "main.tex" in dur:
                tex_inodes.add(dur["main.tex"][4])
    check(len(set(inode_sets)) == 1, f"{ctx} write-through inodes retained")
    check(len(tex_inodes) == 1, f"{ctx} main source inode retained")
    pdfs = [r["pdf_sha"] for r in passes if r["context"] == ctx]
    check(len(pdfs) == 18 and len(set(pdfs)) == 18, f"{ctx} 18 distinct edit PDFs")

for cycle in range(1, 10):
    for phase in ("early", "late"):
        left = ok_rows[("A", cycle, phase)]
        right = ok_rows[("B", cycle, phase)]
        for key in ("artifacts_sha", "terminal_sha", "pdf_sha", "published", "source_sha", "aux_sha"):
            check(left[key] == right[key], f"c{cycle} {phase} A/B {key}")

# --- diagnostics constant across generations -----------------------------
diag_constant = ("late_resources", "late_lookups", "late_lookup_bytes", "late_scalars", "late_hashed_bytes", "late_cap_remaining_bytes", "lookup_cap_remaining_bytes", "ledger_entries", "token_list_len", "fonts", "object_slots")
for key in diag_constant:
    values = {r[key] for r in passes}
    check(len(values) == 1, f"diagnostic {key} constant {sorted(values)}")
check({r["ledger_hashed_bytes"] for r in passes} == {3739987, 3739988, 3739989, 3739990}, "ledger hashed bytes bounded 3.74MB variation")

# --- controls and result --------------------------------------------------
refusal = control[0]
check(refusal["result"] == "REFUSED", "alias control refused")
check(refusal["head_before"] == 1 and refusal["head_after"] == 1, "alias control head unchanged")
check(refusal["outputs_unchanged"] is True, "alias control outputs unchanged")
check(refusal["owner_state"] == "Current", "alias control owner current")
check("LookupPathChanged" in refusal["error"], "alias control typed reason")
neutral = control[1]
check(neutral["equal"] is True, "taps neutrality equal")
result = dict(line.split("=", 1) for line in (RUN / "result.txt").read_text().splitlines() if "=" in line)
for key in ("aux_stable_a", "aux_stable_b", "distinct_pdfs_a", "distinct_pdfs_b", "pdf_sets_equal"):
    check(result[key] == "true", f"result {key}")
check(result["a_passes"] == "18" and result["b_passes"] == "18", "result pass counts")
check(result["a_head"] == "Some(19)" and result["b_head"] == "Some(19)", "result final heads")
check(result["a_generation"] == "Some(1)" and result["b_generation"] == "Some(9)", "result generations")
check(result["a_pool_gen"] == "1" and result["b_pool_gen"] == "9", "result pool generations")

print(json.dumps({"run": str(RUN), "checks": checks, "failures": failures}, indent=2))
sys.exit(1 if failures else 0)
