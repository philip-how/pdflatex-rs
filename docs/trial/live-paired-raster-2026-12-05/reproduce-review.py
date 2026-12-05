"""Read-only evidence checks. Run with python3 -B; dependencies are Pillow and Poppler PDF inspection tools."""
import csv
import hashlib
import io
import json
import re
import shlex
import statistics as stats
import subprocess as sp
import tarfile
from pathlib import Path

from PIL import Image

WORK = Path("/home/philip/.t3/worktrees/latex-rs/t3-33d92ba2-bdf4c05166a68fc9")
HEAD = "f53732e57cf0dd58bbd823442d8fb83ad0b5cf1e"
BASE = "a151f186c529dab841269e9753692cec6d56d8de"
ACCEPTED = "41cc4554d22dbd793dc1fecab4f939ceb37da9df"
TREE = "475c6a7c95fa465717e14f961f71ddf933defe3e"
PREFIX = "docs/trial/live-paired-raster-2026-12-05/"
PKT = WORK / PREFIX
OLD = WORK / "docs/trial/edited-page-preview-latency-2026-11-18/primary"
TRIAL = Path("/var/tmp/lrs-live-paired-raster-2026-12-05")
RAW = TRIAL / "run-20261205T042550Z"
PRIMARY = RAW / "primary"

def git(*args):
    return sp.check_output(["git", "--no-optional-locks", "-C", str(WORK), *args])

def sha(data):
    return hashlib.sha256(data).hexdigest()

def file_sha(path):
    return sha(path.read_bytes())

def tsv(path):
    with path.open(newline="") as source:
        return list(csv.DictReader(source, delimiter="\t"))

def kv(path):
    return dict(line.split("=", 1) for line in path.read_text().splitlines() if "=" in line)

def manifest(text):
    rows = [line.split(maxsplit=1) for line in text.splitlines()]
    output = {name: digest for digest, name in rows}
    assert len(output) == len(rows)
    return output

assert git("rev-parse", "HEAD", "HEAD^").decode().splitlines() == [HEAD, BASE]
assert git("rev-parse", "HEAD:crates", "HEAD^:crates", f"{ACCEPTED}:crates").decode().splitlines() == [TREE] * 3
assert not git("status", "--porcelain=v1", "--untracked-files=all")
assert not git("diff", ACCEPTED, HEAD, "--", "crates", "scripts", "bench", "Cargo.toml", "Cargo.lock", "vendor", ".cargo")
changes = git("diff-tree", "--no-commit-id", "--name-status", "-r", HEAD).decode().splitlines()
assert len(changes) == 148 and all(line.startswith("A\t" + PREFIX) for line in changes)
assert git("show", f"{BASE}:docs/trial/raster-transport-evidence-audit-2026-12-05/ROOT-ASSESSMENT.md") == (
    WORK / "docs/trial/raster-transport-evidence-audit-2026-12-05/ROOT-ASSESSMENT.md"
).read_bytes()

with tarfile.open(fileobj=io.BytesIO(git("archive", HEAD, "--", PREFIX))) as archive:
    files = {m.name.removeprefix(PREFIX): archive.extractfile(m).read() for m in archive if m.isfile()}
packet_manifest = manifest(files.pop("MANIFEST.sha256").decode())
assert {name: sha(data) for name, data in files.items()} == packet_manifest
assert all(file_sha(PKT / name) == digest for name, digest in packet_manifest.items())
raw_manifest = manifest(files["RAW-MANIFEST.sha256"].decode())
actual = {str(p.relative_to(RAW)): p for p in RAW.rglob("*") if p.is_file()}
assert set(actual) == set(raw_manifest)
assert all(file_sha(p) == raw_manifest[name] for name, p in actual.items())
raw_bytes = sum(p.stat().st_size for p in actual.values())
overlap = set(files) & set(actual)
assert all(sha(files[name]) == raw_manifest[name] for name in overlap)
print(f"Git heads, clean/protected tree and archived brief verified. Archive {len(packet_manifest)} checksums, raw {len(raw_manifest)} checksums and {len(overlap)} common files. Raw logical size {raw_bytes:,} bytes.")

def reconstructed_patch(patch_path, expected_path):
    data = patch_path.read_bytes()
    found = {}
    for chunk in re.split(rb"(?m)(?=^diff --git )", data)[1:]:
        lines = chunk.splitlines(keepends=True)
        path = lines[0].split()[3][2:].decode()
        new = lines[2] == b"new file mode 100644\n" or any(x == b"--- /dev/null\n" for x in lines[:5])
        before = [] if new else git("show", f"{BASE}:{path}").splitlines(keepends=True)
        after, pos, hunk = [], 0, 0
        for line in lines:
            if line.startswith(b"@@ "):
                match = re.match(rb"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", line)
                old_at, old_len, new_at, new_len = [int(x or 1) for x in match.groups()]
                old_at = max(0, old_at - 1)
                assert old_at >= pos
                after.extend(before[pos:old_at])
                pos = old_at
                assert len(after) == max(0, new_at - 1)
                old_end, new_end = pos + old_len, len(after) + new_len
                hunk += 1
            elif hunk:
                marker, payload = line[:1], line[1:]
                if marker in (b" ", b"-"):
                    assert before[pos] == payload
                    pos += 1
                if marker in (b" ", b"+"):
                    after.append(payload)
                assert marker in (b" ", b"+", b"-")
        assert hunk == 1 and pos == old_end and len(after) == new_end
        after.extend(before[pos:])
        found[path] = sha(b"".join(after))
    assert found == manifest(expected_path.read_text())
    print(f"Patch {patch_path.parent.parent.name}: {len(data):,} bytes SHA256 {sha(data)} reconstructed {len(found)} pinned files.")
    return data

pins = kv(PKT / "SOURCE-PINS.txt")
patch = reconstructed_patch(RAW / "commands/temporary-cfgtest.patch", RAW / "commands/worktree-patched-file-sha256.txt")
assert sha(patch) == pins["temporary_patch_sha256"]
staged = reconstructed_patch(TRIAL / "staging/temporary-cfgtest.patch", RAW / "commands/worktree-patched-file-sha256.txt")
assert sorted(re.split(rb"(?m)(?=^diff --git )", patch)) == sorted(re.split(rb"(?m)(?=^diff --git )", staged))
assert (TRIAL / "commands/run-experiment.sh").read_bytes() == files["commands/run-experiment.sh"]

frozen = Path(pins["frozen_helper"])
assert frozen.stat().st_size == 10940296
for path, expected in [
    (frozen, pins["frozen_helper_sha256"]),
    (Path(pins["compiled_artifact"]), pins["frozen_helper_sha256"]),
    (Path(pins["renderer_binary"]), pins["renderer_sha256"]),
    (Path(pins["pdftotext_binary"]), pins["pdftotext_sha256"]),
    (Path(pins["genuine_format"]), pins["genuine_format_sha256"]),
]:
    assert file_sha(path) == expected
    print(f"Actual bytes {path}: {expected}")
assert Path(pins["genuine_format"]).stat().st_size == int(pins["genuine_format_bytes"])
test_names = (RAW / "commands/frozen/test-list.txt").read_text().splitlines()
base_names = (OLD.parent / "commands/frozen/test-list.txt").read_text().splitlines()
primary_names = {line for line in test_names if line.endswith(": test")}
accepted_names = {line for line in base_names if line.endswith(": test") and "preview_latency_tests" not in line}
assert len(primary_names) == 542
assert len([n for n in primary_names if "live_paired_raster_tests" in n]) == 2
print("Historical test-list difference (new minus old / old minus new):",
      sorted(primary_names - accepted_names), sorted(accepted_names - primary_names))
test_log = (RAW / "commands/test-execution.log").read_text()
assert test_log.count("pre_exec_frozen_sha256=" + pins["frozen_helper_sha256"]) == 2
assert test_log.count("1 passed; 0 failed; 0 ignored; 0 measured; 541 filtered out") == 2
assert len(re.findall(r"(?m)^live_paired_raster_\w+_exit=0$", test_log)) == 2

for time, build_rc, driver_rc in [("042215", 101, 101), ("042323", 0, 8), ("042550", 0, 0)]:
    run = TRIAL / f"run-20261205T{time}Z"
    cmd = run / "commands"
    driver = (cmd / "driver.log").read_text()
    restore = (cmd / "restore-trap.log").read_text()
    if driver_rc:
        previous_patch = reconstructed_patch(cmd / "temporary-cfgtest.patch", cmd / "worktree-patched-file-sha256.txt")
        assert (previous_patch == patch) == (time == "042323")
        for excerpt in (PKT / "failed-dev-runs" / run.name).iterdir():
            assert excerpt.read_bytes() == (cmd / excerpt.name).read_bytes()
        assert not (run / "primary").exists() and not (run / "controls").exists()
    assert f"release_build_exit={build_rc}\n" in driver
    assert f"driver_exit={driver_rc} ===\nhead_after={BASE}\ncrates_after={TREE}\n" in restore
    assert re.search(r"empty\) ---\n--- cached diff stat after restore \(must be empty\) ---\nprotected_diff_41cc_to_HEAD_bytes=0\n", restore)
    cargo = [json.loads(x) for x in (cmd / "cargo-release-artifacts.jsonl").read_text().splitlines()]
    assert [c["success"] for c in cargo if c["reason"] == "build-finished"] == [build_rc == 0]
    executables = [c for c in cargo if c.get("executable")]
    assert len(executables) == (build_rc == 0)
    if executables:
        exe, = executables
        assert exe["target"]["name"] == "lrs_vm" and exe["target"]["kind"] == ["lib"]
        assert exe["profile"]["opt_level"] == "3" and exe["profile"]["test"] and not exe["fresh"]
        assert exe["executable"] == pins["compiled_artifact"]
    gates = tsv(cmd / "storage-stage-gates.tsv")
    assert [x["stage"] for x in gates] == (["pre_mutation", "release_build"] +
        (["pre_freeze", "pre_run_live_paired_raster_primary_campaign",
          "post_run_live_paired_raster_primary_campaign", "pre_run_live_paired_raster_parser_controls",
          "post_run_live_paired_raster_parser_controls"] if driver_rc == 0 else []))
    for i, gate in enumerate(gates):
        floor = 5 * 1024**3 if i < 2 else (3 * 1024 + 500) * 1024**2
        assert int(gate["floor_bytes"]) == floor
        assert int(gate["hard_stop_bytes"]) == 1536 * 1024**2
        assert int(gate["margin_bytes"]) == int(gate["free_bytes"]) - floor >= 0
        assert gate["result"] == "PASS"
    trace = [int(x["free_bytes"]) for x in tsv(cmd / "build-space-trace.tsv")]
    assert min(trace) >= 5 * 1024**3
    assert f"free_min_during_build={min(trace)}" in driver
    print(f"{run.name}: gate free readings {[x['free_bytes'] for x in gates]}, sampled build min {min(trace):,}, Cargo exit {build_rc}, restore exit {driver_rc}.")

PHASES = "write request admission instantiate continue staged_capture extra_clone export_pdf".split()
rows = tsv(PRIMARY / "rows.tsv")
append = (PRIMARY / "rows-raw-append.log").read_text().splitlines()
argv = tsv(PRIMARY / "argv.tsv")
assert len(rows) == len(append) == 9 and len(argv) == 18
order_groups = {"A_then_B": [], "B_then_A": []}
residuals = []
pair_digests = set()
expected_metrics = {}
preview_mtimes = []
print("pair order A_wall B_wall A_minus_B A_pre B_pre A_render_decode B_capture_parse A_tail_continue A_tail_commit B_tail_continue B_tail_commit (ns)")
for pair, row in enumerate(rows, 1):
    order = "A_then_B" if pair % 2 else "B_then_A"
    assert [row[key] for key in ("pair", "edit_id", "measured", "order")] == [
        str(pair), f"EDITED{pair}", str(pair >= 3).lower(), order]
    appended = append[pair-1].split("\t")
    assert appended[:4] == list(row.values())[:4]
    assert appended[4:] == [f"{name}={row[name]}" for name in [
        "a_wall_ns", "a_phase_sum_ns", "a_wall_minus_phase_sum_ns",
        "b_wall_ns", "b_phase_sum_ns", "b_wall_minus_phase_sum_ns", "a_minus_b_wall_ns"]]
    for arm, transport in (("a", ("render", "decode")), ("b", ("render_capture", "parse_convert"))):
        values = [int(row[f"{arm}_{name}_ns"]) for name in PHASES + list(transport)]
        assert min(values) > 0
        phase_sum = sum(values)
        residual = int(row[f"{arm}_wall_ns"]) - phase_sum
        assert phase_sum == int(row[f"{arm}_phase_sum_ns"])
        assert residual == int(row[f"{arm}_wall_minus_phase_sum_ns"]) >= 0
        residuals.append(residual)
        row[f"{arm}_pre"] = sum(values[:8])
        row[f"{arm}_raster"] = sum(values[8:])
    aw, bw, diff = (int(row[k]) for k in ("a_wall_ns", "b_wall_ns", "a_minus_b_wall_ns"))
    assert aw - bw == diff
    tails = [int(row[f"{arm}_tail_{phase}_ns"]) for arm in "ab" for phase in ("continue", "commit")]
    assert min(tails) > 0
    assert [row[k] for k in ("width", "height", "a_rgba_len", "b_rgba_len", "b_ppm_len")] == ["1241", "1754", "8706856", "8706856", "6530159"]
    assert all(row[k] == "true" for k in ["equal_a_b_rgba", "equal_a_clean_rgba", "equal_b_clean_rgba", "alpha255"])
    print(pair, order, aw, bw, diff, row["a_pre"], row["b_pre"], row["a_raster"], row["b_raster"], *tails)
    if pair >= 3:
        order_groups[order].append((aw, bw, diff))
    for arm in "ab":
        cmd = argv[2 * (pair - 1) + (arm == "b")]
        pdf = PRIMARY / f"preview-{arm}/pair-{pair:02}-{arm}.pdf"
        expect = ["/usr/bin/pdftoppm"] + (["-png"] if arm == "a" else [])
        expect += ["-r", "150", "-f", "1", "-l", "1", "-singlefile", str(pdf)]
        if arm == "a":
            expect.append(str(PRIMARY / f"render-a/pair-{pair:02}-a"))
        assert (cmd["pair"], cmd["arm"], cmd["order"]) == (str(pair), arm.upper(), order)
        assert shlex.split(cmd["argv_joined"]) == expect
        assert pdf.stat().st_nlink == 1
        preview_mtimes.append((pdf.stat().st_mtime_ns, pdf.stat().st_ino))
    a_stat, b_stat = preview_mtimes[-2:]
    assert (a_stat[0] < b_stat[0]) == (pair % 2 == 1)
    assert (PRIMARY / "PREDECLARED.txt").stat().st_mtime_ns < min(a_stat[0], b_stat[0])
assert len({ino for _, ino in preview_mtimes}) == 18
print(f"Wall-minus-phase residuals {min(residuals)}–{max(residuals)} ns. Both argv shapes and persisted PDF mtime order match all rows.")
predeclared = kv(PRIMARY / "PREDECLARED.txt")
measured = rows[2:]
summary = kv(PRIMARY / "summary.txt")

def get(key):
    return [int(row[key]) for row in measured]

def f_ms(ns):
    return f"{ns/1e6:.3f}"

def metric(label, samples, signed=False):
    result = (min(samples), stats.median(samples), stats.mean(samples), max(samples))
    for name, val in zip(("min", "median", "mean", "max"), result):
        formula = float if label == "a_over_b_ratio" else lambda x: x / 1e6
        rendered = f"{formula(val):.3f}"
        assert summary[f"{label}_{'ms_' if label != 'a_over_b_ratio' else ''}{name}"] == rendered, (label, name, val)
    print(label, "min/median/mean/max", result, "(ns except ratio)")

pairs = get("a_minus_b_wall_ns")
metric("a_wall", get("a_wall_ns"))
metric("b_wall", get("b_wall_ns"))
metric("a_minus_b_wall", pairs)
metric("b_minus_a_wall", [-x for x in pairs])
metric("a_over_b_ratio", [a/b for a, b in zip(get("a_wall_ns"), get("b_wall_ns"))])
for key, output in [("pre", "prerender_group"), ("raster", "raster_decode_group")]:
    a, b = get("a_" + key), get("b_" + key)
    metric("a_" + output, a)
    metric("b_" + output, b)
    metric("a_minus_b_" + output, [x-y for x, y in zip(a, b)])
for order, values in order_groups.items():
    assert summary[f"order_{order}_count"] == str(len(values))
    medians = [stats.median(sample) for sample in zip(*values)]
    for key, median in zip(("a_wall", "b_wall", "a_minus_b"), medians):
        assert summary[f"order_{order}_{key}_ms_median"] == f_ms(median)
    print(f"Order {order}: n={len(values)} median A, B, paired A-B (ns) {medians}")
for arm in "ab":
    phases = PHASES + (["render", "decode"] if arm == "a" else ["render_capture", "parse_convert"])
    for phase in phases + ["tail_continue", "tail_commit"]:
        key = f"{arm}_{phase}"
        median = stats.median(get(key + "_ns"))
        assert f_ms(median) == summary[key + "_ms_median"], (key, median)
        expected_metrics[key] = median
print("All phase and tail medians (ns)", expected_metrics)
assert "65000000 ns" in predeclared["predeclared_criterion_1"]
assert "60000000 ns" in predeclared["predeclared_criterion_2"]
assert stats.median(get("b_wall_ns")) <= 65_000_000
assert stats.median(pairs) >= 60_000_000
assert summary["predeclared_criterion_1_result"] == summary["predeclared_criterion_2_result"] == "PASS"

def png_rgba(path):
    with Image.open(path) as image:
        assert image.format == "PNG" and image.size == (1241, 1754)
        return image.convert("RGBA").tobytes()

def ppm_rgba(blob):
    # Anchor to the exact header observed on all captures, never strip pixel bytes.
    header = b"P6\n1241 1754\n255\n"
    assert blob.startswith(header)
    pixels = blob[len(header):]
    area = 1241 * 1754
    assert len(pixels) == 3 * area and len(blob) == 6_530_159
    out = bytearray(4 * area)
    for channel in range(3):
        out[channel::4] = pixels[channel::3]
    out[3::4] = bytes([255]) * area
    return bytes(out)

def pdf_pages(path):
    out = sp.check_output(["/usr/bin/pdfinfo", str(path)], text=True)
    return int(re.search(r"^Pages:\s+(\d+)$", out, re.M)[1])

def page_text(path, n):
    return sp.check_output(["/usr/bin/pdftotext", "-f", str(n), "-l", str(n), str(path), "-"], text=True)

def inventory(p):
    return {entry["rel"]: entry for entry in tsv(p)}

def linkage(folder, captured):
    for name, entry in captured.items():
        file = folder / name
        assert file.stat().st_size == int(entry["len"])
        assert file_sha(file) == entry["sha256"]

cas = tsv(PRIMARY / "content-address.tsv")
pngs = tsv(PRIMARY / "png-inventory.tsv")
assert len(cas) == 9 and len(pngs) == 18
names = {"embedded.pdf", "loom.png", "main.aux", "main.log", "main.pdf", "main.tex"}
aux = (PRIMARY / "baseline/main.aux").read_bytes()
article = (PRIMARY / "template/article.tex").read_bytes()
assert sha(aux) == kv(OLD / "primary-facts.txt")["warm_aux_sha256"]
assert kv(PRIMARY / "facts.txt")["chain_a_capture_fingerprint"] == kv(OLD / "primary-facts.txt")["capture_fingerprint"]
assert kv(PRIMARY / "facts.txt")["chain_b_capture_fingerprint"] == kv(OLD / "primary-facts.txt")["capture_fingerprint"]
for name, older in [("article.tex", "oracle0/main.tex"), ("loom.png", "oracle0/loom.png"),
                    ("embedded.pdf", "oracle0/embedded.pdf")]:
    assert (PRIMARY / "template" / name).read_bytes() == (OLD / older).read_bytes()
for i in range(10):
    tag = "p0" if i == 0 else f"edit{i}"
    prior = [inventory(PRIMARY / f"prepass-{arm}-{tag}-inventory.tsv") for arm in "ab"]
    assert set(prior[0]) == set(prior[1]) == names
    for name in names:
        a, b = (inv[name] for inv in prior)
        assert (a["len"], a["sha256"]) == (b["len"], b["sha256"])
        assert a["ino"] != b["ino"] and (a["nlink"], b["nlink"]) == ("1", "1")
    oracle_a, oracle_b = (PRIMARY / (f"oracle-{arm}-edit{i}" if i else f"oracle0-{arm}") for arm in "ab")
    for arm, oracle, inv in zip("ab", (oracle_a, oracle_b), prior):
        preceding = "baseline" if i == 0 else f"oracle-{arm}-edit{i-1}" if i > 1 else f"oracle0-{arm}"
        linkage(PRIMARY / preceding, inv)
        candidate = PRIMARY / f"{tag}-{arm}"
        receipt = PRIMARY / f"oracle{i}-{arm}"
        for suffix in ("-status.txt", "-terminal.bin"):
            assert Path(f"{candidate}{suffix}").read_bytes() == Path(f"{receipt}{suffix}").read_bytes()
        assert Path(f"{candidate}-status.txt").read_bytes() == b"exit_failure=false\npages=3\n"
        assert Path(f"{candidate}-terminal.bin").stat().st_size > 0
        assert {p.name for p in oracle.iterdir()} == names
        assert (oracle / "main.aux").read_bytes() == aux
        for name in ("embedded.pdf", "loom.png"):
            assert (oracle / name).stat().st_ino != int(inv[name]["ino"])
            assert (oracle / name).stat().st_nlink == 1
    for name in names:
        assert (oracle_a / name).read_bytes() == (oracle_b / name).read_bytes()
    if i == 0:
        assert pdf_pages(oracle_a / "main.pdf") == pdf_pages(oracle_b / "main.pdf") == 3
        assert file_sha(oracle_a / "main.pdf") == kv(PRIMARY / "facts.txt")["p0_pdf_sha256"]
        continue
    row, cas_row = rows[i-1], cas[i-1]
    ppmbin, rgbabin = (Path(cas_row[k]) for k in ("b_ppm_cas_path", "rgba_cas_path"))
    assert str(i) == cas_row["pair"] and cas_row["edit_id"] == row["edit_id"]
    ppm_bytes = ppmbin.read_bytes()
    rgba = rgbabin.read_bytes()
    assert sha(ppm_bytes) == row["b_ppm_sha256"] == cas_row["b_ppm_sha256"] == ppmbin.stem
    assert sha(rgba) == row["rgba_sha256"] == rgbabin.stem
    assert all(cas_row[f"{which}_rgba_sha256"] == rgbabin.stem for which in ("a", "b", "clean"))
    pair_digests.add(rgbabin.stem)
    assert ppm_rgba(ppm_bytes) == rgba
    assert rgba[3::4] == b"\xff" * (1241 * 1754)
    arm_a_png = PRIMARY / f"render-a/pair-{i:02}-a.png"
    clean_png = PRIMARY / f"clean/clean-{i:02}.png"
    for expected, name, role, checksum in [
        (pngs[2*i-2], arm_a_png, "arm_a", "a_png_sha256"),
        (pngs[2*i-1], clean_png, "clean_page2", "clean_png_sha256"),
    ]:
        assert expected == dict(pair=str(i), role=role, path=str(name),
                                len=str(name.stat().st_size), sha256=row[checksum])
        assert file_sha(name) == row[checksum]
        assert png_rgba(name) == rgba
    assert arm_a_png.read_bytes() == clean_png.read_bytes()
    previews = [PRIMARY / f"preview-{arm}/pair-{i:02}-{arm}.pdf" for arm in "ab"]
    assert previews[0].read_bytes() == previews[1].read_bytes()
    oracle_source = article.replace(b"Selected page two text A B a.", f"Selected page two EDITED{i} text A B a.".encode())
    marker = f"Selected page two EDITED{i} text A B a."
    for arm, preview, oracle in zip("ab", previews, (oracle_a, oracle_b)):
        assert (oracle / "main.tex").read_bytes() == oracle_source
        assert (oracle / "main.tex").read_bytes() == (OLD / f"oracle{i}/main.tex").read_bytes()
        assert pdf_pages(preview) == 1 and file_sha(preview) == row[f"{arm}_preview_pdf_sha256"]
        text = page_text(preview, 1)
        assert marker in text and "Page three text" not in text
        published = oracle / "main.pdf"
        assert pdf_pages(published) == 3 and file_sha(published) == row["published_pdf_sha256"]
        assert marker in page_text(published, 2) and "Page three text" in page_text(published, 3)
        assert marker not in page_text(published, 1) and marker not in page_text(published, 3)
        assert file_sha(oracle / "main.aux") == row["aux_sha256"]
        if i == 9:
            for name in names:
                assert (PRIMARY / f"run-{arm}" / name).read_bytes() == (oracle / name).read_bytes()
    if i == 9:
        assert previews[0].read_bytes() == (OLD / "preview/preview-9.pdf").read_bytes()
        assert rgba == png_rgba(OLD / "render/preview-9.png")
    print(f"Exact pixel bytes {i}: {rgbabin.stem}, raw P6 {ppmbin.stem}, preview text/page count and oracle source/page/durable checks.")
assert len(pair_digests) == 9
affinity = tsv(PRIMARY / "affinity-load.tsv")
stages = ["campaign_start"] + [f"pair_{i:02}_{when}" for i in range(1, 10) for when in ["pre", "post"]] + ["campaign_end"]
assert [r["stage"] for r in affinity] == stages
assert all((r["affinity_cpus"], r["running_cpu"], r["cpus_allowed_list"]) == ("[3]", "3", "3") for r in affinity)
print("20 affinity checkpoints, 20 candidate/oracle terminal+status pairs, 20 prepass inventories linked to preceding bytes, and 9 distinct RGBA digests verified.")
print("Raw mtime ordering of 18 exports agrees with all recorded orders. No render or Rust test executable was invoked.")

# Cross-check the report table directly against exact rows. Report any
# mismatching cells without substituting for the separate evidence verdict.
report = (PKT / "REPORT.md").read_text()
report_rows = [line.split("|")[1:-1] for line in report.splitlines() if re.match(r"^\| [1-9] \| `EDITED", line)]
assert len(report_rows) == 9
table_differences = []
for cells, row in zip(report_rows, rows):
    pair, edit, role, order, a, b, d, pa, pb, ra, rb, ta, tb = [cell.strip() for cell in cells]
    assert (pair, edit.strip("`"), role, order.strip("`")) == (
        row["pair"], row["edit_id"], "measured" if row["measured"] == "true" else "warmup", row["order"])
    for label, observed, ns in [
        ("A wall", a, int(row["a_wall_ns"])), ("B wall", b, int(row["b_wall_ns"])),
        ("paired delta", d.removeprefix("+"), int(row["a_minus_b_wall_ns"])),
        ("A pre-render", pa, row["a_pre"]), ("B pre-render", pb, row["b_pre"]),
        ("A render+decode", ra, row["a_raster"]), ("B capture+parse", rb, row["b_raster"]),
        ("A tail continue", ta.split(" / ")[0], int(row["a_tail_continue_ns"])),
        ("A tail commit", ta.split(" / ")[1], int(row["a_tail_commit_ns"])),
        ("B tail continue", tb.split(" / ")[0], int(row["b_tail_continue_ns"])),
        ("B tail commit", tb.split(" / ")[1], int(row["b_tail_commit_ns"])),
    ]:
        if observed != f_ms(ns):
            table_differences.append((pair, label, ns, observed, f_ms(ns)))
print("Report table corrections (pair, phase, ns, printed ms, recomputed ms):", table_differences)

assert sha(article) == predeclared["source_sha256"]
assert file_sha(PRIMARY / "template/loom.png") == predeclared["image_sha256"]
assert file_sha(PRIMARY / "template/embedded.pdf") == predeclared["embedded_sha256"]
assert pins["genuine_format_sha256"] == predeclared["format_sha256"]
assert (PRIMARY / "template/loom.png").read_bytes() == git("show", f"{ACCEPTED}:legacy/examples/assets/loom.png")
controls = (RAW / "controls/CONTROLS-RESULT.txt").read_text()
controls_kv = kv(RAW / "controls/CONTROLS-RESULT.txt")
negatives = re.findall(r"(?m)^(\w+)=REJECTED expected_needle=(.+) accepted=true$", controls)
assert len(negatives) == len(dict(negatives)) == 22
assert all(needle in controls_kv[label + ".error"] for label, needle in negatives)
for key in ("bounded_capture_exact_limit", "binary_as_whitespace_preserved",
            "binary_all_whitespace_variants_preserved", "positive_tiny"):
    assert controls_kv[key] == "PASS"
assert controls_kv["bounded_capture_limit_plus_one"].startswith("REJECTED ")
assert controls_kv["representative_ppm"] == cas[-1]["b_ppm_cas_path"]
assert controls_kv["representative_ppm_sha256"] == rows[-1]["b_ppm_sha256"]
assert controls_kv["representative_rgba_sha256"] == rows[-1]["rgba_sha256"]
assert controls_kv["representative_parse"] == "PASS 1241x1754"
print("Control receipts: 22 negative parser reason checks plus capture boundary, binary whitespace, tiny positive, and pair-9 reparse.")
for run_time in ("042323", "042550"):
    path = TRIAL / f"run-20261205T{run_time}Z/commands/cargo-release-build.log"
    content = path.read_text()
    assert "warning: `lopdf` (lib) generated 2 warnings" in content
    print(path.name, run_time, "records two vendor warnings and finish in optimized release.")
