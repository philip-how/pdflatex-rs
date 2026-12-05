"""Read-only reproduction of the Neon audit review, using original artifacts."""
import ast
import csv
from datetime import datetime, timezone
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import re
from statistics import mean, median
from subprocess import check_output
import tarfile
from PIL import Image

candidate = Path("/home/philip/.t3/worktrees/latex-rs/t3-dd4f10ac-535f4369a4150f15")
commit = "7173c54f97bb7942b8bbe6dffddca89c10598e4e"
audit = "docs/trial/raster-transport-evidence-audit-2026-12-05"
original = Path("/home/philip/.t3/worktrees/latex-rs/t3-2087aee5-06d43f0cefd0133e")
base = "6b50acedc40c1da2b2bc39d9c284043d64d54da2"
engine = "41cc4554d22dbd793dc1fecab4f939ceb37da9df"
tree = "475c6a7c95fa465717e14f961f71ddf933defe3e"
blocked = candidate / "docs/trial/raster-transport-blocked-2026-11-18"
accepted = candidate / "docs/trial/edited-page-preview-latency-2026-11-18"
raw = Path("/var/tmp/lrs-raster-transport-2026-11-18")
preserved = Path("/var/tmp/lrs-raster-transport-root-preservation-2026-11-18T1214Z")
prior = Path("/var/tmp/lrs-preview-latency-2026-11-18-1056")


def git(root, *args):
    return check_output(["git", "--no-optional-locks", "-C", str(root), *args])


def manifest(data):
    return {rel: digest for digest, rel in (line.split(None, 1) for line in data.decode().splitlines())}


def digest(data):
    return sha256(data).hexdigest()


def files(root):
    return {str(p.relative_to(root)): p.read_bytes() for p in root.rglob("*") if p.is_file()}


def records(path):
    with path.open(newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def key_values(path):
    return dict(line.split("=", 1) for line in path.read_text().splitlines())


def rgba(source, dimensions):
    with Image.open(source) as image:
        assert image.size == dimensions and image.mode == "RGB"
        return image.convert("RGBA").tobytes()


def extract_function(data, name):
    pattern = rb"(?m)^\+fn " + name.encode() + rb"\(.*?^\+\}$"
    return re.search(pattern, data, re.S).group()


def utc(path):
    ns = path.stat().st_mtime_ns
    seconds, nanoseconds = divmod(ns, 10**9)
    return datetime.fromtimestamp(seconds, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S") + f".{nanoseconds:09d}Z"


assert git(candidate, "rev-parse", "HEAD").decode().strip() == commit
for root, ref in ((candidate, commit), (original, base)):
    assert git(root, "rev-parse", "HEAD").decode().strip() == ref
    assert git(root, "rev-parse", f"{ref}:crates").decode().strip() == tree
    assert git(root, "diff", engine, "--", "crates", "legacy", "src") == b""
    assert git(root, "status", "--porcelain") == b""
print("Both specified checkouts clean and protected content matches accepted engine.")
archive = git(candidate, "archive", "--format=tar", commit, "--", audit)
with tarfile.open(fileobj=BytesIO(archive)) as packet:
    parts = {member.name: packet.extractfile(member).read() for member in packet if member.isfile()}
audit_m = manifest(parts.pop(audit + "/MANIFEST.sha256"))
assert audit_m == {Path(name).name: digest(data) for name, data in parts.items()}
assert all((candidate / name).read_bytes() == data for name, data in parts.items())
print("Candidate audit archive", len(parts), "manifest entries verified.")
assert not any(name.startswith(str(blocked.relative_to(candidate)) + "/") for name in parts)
print("Packet-only archive lacks blocked inputs and old accepted preview packet expected by the verifier.")

raw_files = files(raw)
blocked_files = files(blocked)
assert manifest(blocked_files.pop("MANIFEST.sha256")) == {name: digest(data) for name, data in blocked_files.items()}
blocked_files.pop("README.md")
assert blocked_files == files(preserved)
assert manifest(blocked_files["RAW-MANIFEST.sha256"]) == {name: digest(data) for name, data in raw_files.items()}
print("Manifests 18/18 blocked and 67/67 raw with exact file sets. Preservation bundle matches.")

patch = raw_files["commands/temporary-cfgtest.patch"]
assert patch == blocked_files["commands/temporary-cfgtest.patch"]
patch_lines = patch.splitlines(keepends=True)
mod_path = "crates/lrs-vm/src/session/mod.rs"
new_path = "crates/lrs-vm/src/session/raster_transport_tests.rs"
mod_before = git(candidate, "show", f"{base}:{mod_path}")
assert mod_before == git(candidate, "show", f"{engine}:{mod_path}")
mod_lines = mod_before.splitlines(keepends=True)
assert mod_lines[37:43] == [line[1:] for line in patch_lines[5:13] if line.startswith(b" ")]
mod_after = b"".join(mod_lines[:37] + [line[1:] for line in patch_lines[5:13]] + mod_lines[43:])
assert len(patch_lines[19:]) == 1011 and all(line.startswith(b"+") for line in patch_lines[19:])
new_file = b"".join(line[1:] for line in patch_lines[19:])
assert manifest(raw_files["commands/worktree-patched-file-sha256.txt"]) == {
    mod_path: digest(mod_after),
    new_path: digest(new_file),
}
accepted_patch = (accepted / "commands/temporary-cfgtest.patch").read_bytes()
for function in ("render_page", "decode_png_rgba", "assert_bitmaps_equal", "pdf_text"):
    assert extract_function(patch, function) == extract_function(accepted_patch, function)
print("Patch reconstructed in memory. Both stored SHA256 match. Four copied helpers exact.")

frozen = raw / "commands/frozen/lrs_vm-raster-transport-release"
target = Path("/var/tmp/hyperref-canonical-role-2026-11-15/target/release/deps/lrs_vm-2e9ad020dd81c7a8")
test_list = raw / "commands/frozen/test-list.txt"
frozen_data = frozen.read_bytes()
assert frozen_data == target.read_bytes()
assert digest(frozen_data) in raw_files["commands/frozen/helper-sha256.txt"].decode()
names = test_list.read_text().splitlines()
previous_names = (accepted / "commands/frozen/test-list.txt").read_text().splitlines()
assert len(names) == len(set(names)) == 543
assert len(set(names).intersection(previous_names)) == 540
for name in set(names).difference(previous_names):
    assert name.removesuffix(": test").split("::")[-1].encode() in frozen_data
assert len(re.findall(rb"(?m)^  Executable ", raw_files["commands/cargo-release-build.log"])) == 20
print("Helper match", len(frozen_data), digest(frozen_data), "543 names, 540 in common, 20 build products")
for path in (raw / "commands/temporary-cfgtest.patch", target, frozen, test_list, raw / "driver-transcript.log"):
    print(utc(path), path.name)

variants = (
    ("primary-out", "primary_edit9", "primary/preview/preview-9.pdf", "primary/render/preview-9.png",
     "Selected page two EDITED9 text A B a.", (1241, 1754), ("dev-stdout2.ppm", "dev-stdout3.ppm")),
    ("probe-out", "probe_page27", "probe/probe-preview.pdf", "probe/probe-preview.png",
     "Edited suffix after the captured warm-aux first page.", (1275, 1650), ("dev-stdout-probe.ppm", "-.ppm")),
)
for subdir, label, pdf_path, png_path, marker, dimensions, dev_names in variants:
    print("\n", label, sep="")
    out = raw / subdir
    pdf = prior / pdf_path
    pdf_bytes = pdf.read_bytes()
    assert pdf_bytes == (accepted / pdf_path).read_bytes()
    pins = key_values(out / "PREDECLARED.txt")
    assert digest(pdf_bytes) == pins["input_pdf_sha256"]
    text = check_output(["/usr/bin/pdftotext", str(pdf), "-"])
    assert text == (out / "input-text.txt").read_bytes() and text.count(marker.encode()) == 1
    info = check_output(["/usr/bin/pdfinfo", str(pdf)]).decode()
    assert re.search(r"(?m)^Pages:\s+1$", info)
    print("PDF", len(pdf_bytes), digest(pdf_bytes), "1 page, marker matches exactly once")

    png = (accepted / png_path).read_bytes()
    ppm_path = out / "ppm-representative-pair-09.ppm"
    ppm = ppm_path.read_bytes()
    header = re.match(rb"P6\n([1-9]\d*) ([1-9]\d*)\n255\n", ppm)
    assert header and tuple(map(int, header.groups())) == dimensions
    w, h = dimensions
    rgb = ppm[header.end():]
    assert len(rgb) == w * h * 3
    explicit_rgba = bytearray(b"\xff" * (w * h * 4))
    for channel in range(3):
        explicit_rgba[channel::4] = rgb[channel::3]
    assert explicit_rgba == rgba(ppm_path, dimensions)
    for arm in ("a", "b"):
        assert explicit_rgba == (out / f"rgba-representative-{arm}-pair-09.bin").read_bytes()
    for name in dev_names:
        assert ppm == raw_files[f"dev-argcheck/{name}"]
    print("P6", header[0], len(ppm), "RGBA", len(explicit_rgba), digest(explicit_rgba),
          "alpha all 255", "dev PPM artifacts exact")

    assert (out / "rows.tsv").read_bytes().split(b"\n", 1)[1] == (out / "rows-raw-append.log").read_bytes()
    rows = records(out / "rows.tsv")
    png_inv = records(out / "png-inventory.tsv")
    references = records(out / "content-address.tsv")
    fact = key_values(out / "facts.txt")
    assert len(rows) == len(png_inv) == len(references) == 9
    times = []
    for i, (row, entry, refs) in enumerate(zip(rows, png_inv, references), 1):
        assert int(row["pair"]) == int(refs["pair"]) == i
        assert row["measured"] == ("true" if i >= 3 else "false")
        assert row["order"] == ("A_then_B" if i % 2 else "B_then_A")
        path = out / "render" / f"pair-{i:02d}-a.png"
        assert Path(row["a_png_path"]) == Path(entry["path"]) == path
        assert path.read_bytes() == png and len(png) == int(entry["len"])
        assert digest(png) == entry["sha256"] == row["a_png_sha256"]
        assert rgba(path, dimensions) == explicit_rgba
        times.append(path.stat().st_mtime_ns)
        for payload in ("b_ppm", "a_rgba", "b_rgba"):
            key = payload + "_sha256"
            ref = Path(refs[payload + "_retained_as"])
            assert ref.parent == out and ref.is_file()
            assert digest(ref.read_bytes()) == row[key] == refs[key] == fact[f"{label}_pair{i:02d}.{key}"]
        assert tuple(int(row[k]) for k in ("width", "height")) == dimensions
        assert int(row["b_ppm_len"]) == len(ppm)
        assert int(row["a_rgba_len"]) == int(row["b_rgba_len"]) == len(explicit_rgba)
        assert row["equal_rgba"] == row["alpha255"] == "true"
        for arm, phase_1, phase_2 in (("a", "a_render", "a_decode"), ("b", "b_render_capture", "b_parse_convert")):
            wall, first, second, overhead = (int(row[k + "_ns"]) for k in
                                              (arm + "_wall", phase_1, phase_2, arm + "_wall_minus_phases"))
            assert min(first, second) > 0 and wall - first - second == overhead > 0
            assert fact[f"{label}_pair{i:02d}.{arm}_wall_ms"] == f"{wall / 1e6:.3f}"
        delta = int(row["b_wall_ns"]) - int(row["a_wall_ns"])
        assert fact[f"{label}_pair{i:02d}.b_minus_a_ns"] == str(delta)
        assert fact[f"{label}_pair{i:02d}.order"] == row["order"]

    metrics = ("a_wall", "b_wall", "a_render", "a_decode", "b_render_capture", "b_parse_convert")
    vals = [{k: int(row[k + "_ns"]) for k in metrics} for row in rows]
    meas = vals[2:]
    summary = key_values(out / "summary.txt")
    deltas = [row["b_wall"] - row["a_wall"] for row in meas]
    assert ast.literal_eval(summary["b_minus_a_ns_per_pair"]) == sorted(deltas)
    for key, numbers in [(k, [row[k] for row in meas]) for k in metrics] + [("b_minus_a", deltas)]:
        stats = [f"{fn(numbers) / 1e6:.3f}" for fn in (min, median, mean, max)]
        assert stats == [summary[f"{key}_ms_{field}"] for field in ("min", "median", "mean", "max")]
        print(key, "min/median/mean/max", *stats)
    for a_phase, b_phase in (("a_render", "b_render_capture"), ("a_decode", "b_parse_convert")):
        phase_delta = median([v[b_phase] - v[a_phase] for v in meas]) / 1e6
        print(f"paired phase median {b_phase}-{a_phase} = {phase_delta:.6f} ms")
    for order in ("A_then_B", "B_then_A"):
        ordered = [val for row, val in zip(rows[2:], meas) if row["order"] == order]
        print(order, "medians:", *(f"{k}={median([v[k] for v in ordered]) / 1e6:.6f}" for k in metrics),
              f"B-A={median([v['b_wall'] - v['a_wall'] for v in ordered]) / 1e6:.6f}")
    for k in ("a_wall_minus_phases_ns", "b_wall_minus_phases_ns"):
        print(k, min(int(row[k]) for row in rows), max(int(row[k]) for row in rows))
    ratios = [row["a_wall"] / row["b_wall"] for row in meas]
    reductions = [100 * (1 - 1 / ratio) for ratio in ratios]
    for key, values in (("ratio", ratios), ("reduction pct", reductions)):
        print(key, *(f"{fn(values):.6f}" for fn in (min, median, max)))
    print("warmups (A/B/B-A ms)", [(v["a_wall"]/1e6, v["b_wall"]/1e6, (v["b_wall"]-v["a_wall"])/1e6) for v in vals[:2]])
    print("raw retained A/B RGBA + PPM payload bytes:", 9 * (2 * len(explicit_rgba) + len(ppm)))
    print("predeclared mtime", utc(out / "PREDECLARED.txt"))
    print("mtime gaps, ms: observed, timed work predicted from alternating order, residual excluding write-boundary uncertainty")
    for i, (left, right) in enumerate(zip(vals, vals[1:])):
        observed = times[i + 1] - times[i]
        expected = left["a_decode"] + right["a_render"]
        if i % 2 == 0:
            expected += left["b_wall"] + right["b_wall"]
        print(f"{i+1}->{i+2} {observed / 1e6:.6f} {expected / 1e6:.6f} {(observed-expected) / 1e6:.6f}")

storage = int(re.search(rb"free=(\d+)", raw_files["storage-stage-gates.tsv"])[1])
print("\nFirst-build free bytes", storage, "shortfalls",
      4 * 2**30 + 500 * 10**6 - storage, 4 * 2**30 + 500 * 2**20 - storage)
print("Driver sha commands:", len(re.findall(rb"(?m)^sha256sum ", raw_files["driver.sh"])))
for test_name in ("primary", "probe", "controls"):
    print(test_name, raw_files[f"commands/test-{test_name}.log"].decode().strip().splitlines()[-1])

controls = key_values(raw / "controls-out/CONTROLS-RESULT.txt")
assert sum(v.startswith("REJECTED ") and v.endswith(" accepted=true") for v in controls.values()) == 14
assert controls["binary_as_whitespace_preserved"] == controls["positive_tiny"] == "PASS"
assert controls["representative_parse"] == "PASS 1241x1754"
print("Controls record: 14 accepted rejections, 2 tiny positives, primary representative parse")
