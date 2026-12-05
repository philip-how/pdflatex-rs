#!/usr/bin/env python3
"""Standalone read-only evidence audit verifier for the interrupted
2026-11-18 raster transport experiment.

Zero builds, zero helper executions, zero renderer invocations, zero edits
to evidence or worktrees. Reads existing files, verifies hashes/manifests,
reconstructs temporary cfg(test) files in a scratch directory, independently decodes
retained PNG/PPM/RGBA artifacts with Pillow and a standalone P6 parser,
checks PDF markers via pdftotext/pdfinfo, audits all rows and summaries,
and checks storage/process gates.
"""

from __future__ import annotations

import datetime
import hashlib
import os
import pathlib
import statistics
import subprocess
import sys
import tempfile

from PIL import Image

REPO_ROOT = pathlib.Path(__file__).resolve().parents[3]
BLOCKED_DIR = REPO_ROOT / "docs/trial/raster-transport-blocked-2026-11-18"
ACCEPTED_PL_DIR = REPO_ROOT / "docs/trial/edited-page-preview-latency-2026-11-18"
PRESERVATION_DIR = pathlib.Path(
    "/var/tmp/lrs-raster-transport-root-preservation-2026-11-18T1214Z"
)
RAW_DIR = pathlib.Path("/var/tmp/lrs-raster-transport-2026-11-18")
ORIG_WORKTREE = pathlib.Path(
    "/home/philip/.t3/worktrees/latex-rs/t3-2087aee5-06d43f0cefd0133e"
)
CANONICAL_DEP_BIN = pathlib.Path(
    "/var/tmp/hyperref-canonical-role-2026-11-15/target/release/deps/lrs_vm-2e9ad020dd81c7a8"
)

ACCEPTED_ENGINE_COMMIT = "41cc4554d22dbd793dc1fecab4f939ceb37da9df"
ACCEPTED_CRATES_TREE = "475c6a7c95fa465717e14f961f71ddf933defe3e"
ORIG_BASE_COMMIT = "6b50acedc40c1da2b2bc39d9c284043d64d54da2"

EXPECTED_HELPER_SHA = (
    "2e07e229a32af4c89661a562dceca6a0dfdc277fba8c41c15a7d1db90424f20c"
)
EXPECTED_HELPER_BYTES = 10736768
EXPECTED_PATCH_SHA = (
    "1a129dff5bec2cded2e694a86d52d51147ea68bce9f406f9d2a55ad45853908e"
)
EXPECTED_PATCH_BYTES = 43287

FIXED_INPUTS = [
    {
        "label": "primary_edit9",
        "subdir": "primary-out",
        "pdf": pathlib.Path(
            "/var/tmp/lrs-preview-latency-2026-11-18-1056/primary/preview/preview-9.pdf"
        ),
        "accepted_pdf": ACCEPTED_PL_DIR / "primary/preview/preview-9.pdf",
        "accepted_png": ACCEPTED_PL_DIR / "primary/render/preview-9.png",
        "pdf_bytes": 57374,
        "pdf_sha256": "7eeee7d5fd631601019aabe708948d3a9880692ddb6ae9bf533583450b528ff3",
        "width": 1241,
        "height": 1754,
        "marker": "Selected page two EDITED9 text A B a.",
        "png_bytes": 28776,
        "png_sha256": "b17c84723e01dd993ca3f1823abade00efd8b6edb932b8ea8d58a4f70e34672a",
        "ppm_bytes": 6530159,
        "ppm_sha256": "c6cc15a0677c8e89c31da86064e021dd4cb7e95be2acb9aebcb2ee0e45f11526",
        "rgba_sha256": "03c57b1e27255f606912cf13b02bdae430eff7c558a6f7f4004b5d59ca5b26bc",
    },
    {
        "label": "probe_page27",
        "subdir": "probe-out",
        "pdf": pathlib.Path(
            "/var/tmp/lrs-preview-latency-2026-11-18-1056/probe/probe-preview.pdf"
        ),
        "accepted_pdf": ACCEPTED_PL_DIR / "probe/probe-preview.pdf",
        "accepted_png": ACCEPTED_PL_DIR / "probe/probe-preview.png",
        "pdf_bytes": 389401,
        "pdf_sha256": "a45155b8afe79c6d1d041b5a05705fe2c59bce5f119bea5486a4f132410c657f",
        "width": 1275,
        "height": 1650,
        "marker": "Edited suffix after the captured warm-aux first page.",
        "png_bytes": 403953,
        "png_sha256": "0509e169b32d4bd4a88f0c839071237d847b87c52406e6f2aa48641fdb9ef28d",
        "ppm_bytes": 6311267,
        "ppm_sha256": "ab17ca89c1435fc30e0d1648ed34dba064a5c3e2cde713f692e0420362b9d865",
        "rgba_sha256": "2313d4d57d68e9e789742460fc66d04896de17c53aa8de939371866da88332d1",
    },
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: pathlib.Path) -> str:
    return sha256_bytes(path.read_bytes())


def git_out(cwd: pathlib.Path, *args: str) -> str:
    return subprocess.check_output(["git", "-C", str(cwd), *args], text=True).strip()


def independent_parse_p6_rgba(data: bytes) -> tuple[int, int, bytes, bytes]:
    assert data[:2] == b"P6", f"bad P6 magic: {data[:8]!r}"
    pos = 2
    ws = {0x20, 0x09, 0x0A, 0x0D, 0x0C}
    assert data[pos] in ws, f"missing ws after magic at {pos}"
    pos += 1

    def read_uint() -> int:
        nonlocal pos
        start = pos
        while pos < len(data) and 48 <= data[pos] <= 57:
            pos += 1
        assert pos > start, f"expected digits at {start}"
        return int(data[start:pos].decode("ascii"))

    w = read_uint()
    assert data[pos] in ws, f"missing ws after width at {pos}"
    pos += 1
    h = read_uint()
    assert data[pos] in ws, f"missing ws after height at {pos}"
    pos += 1
    maxval = read_uint()
    assert maxval == 255, f"unsupported maxval {maxval}"
    assert data[pos] in ws, f"missing single separator after maxval at {pos}"
    pos += 1

    header = data[:pos]
    rgb = data[pos:]
    assert len(rgb) == w * h * 3, f"expected {w*h*3} RGB bytes, got {len(rgb)}"
    rgba = bytearray(w * h * 4)
    rgba[0::4] = rgb[0::3]
    rgba[1::4] = rgb[1::3]
    rgba[2::4] = rgb[2::3]
    rgba[3::4] = b"\xff" * (w * h)
    return w, h, header, bytes(rgba)


def extract_added_fn(patch_text: str, fn_sig: str) -> str:
    added = [
        line[1:]
        for line in patch_text.splitlines()
        if line.startswith("+") and not line.startswith("+++")
    ]
    out: list[str] = []
    capturing = False
    depth = 0
    for line in added:
        if not capturing and fn_sig in line:
            capturing = True
        if capturing:
            out.append(line)
            depth += line.count("{") - line.count("}")
            if depth == 0 and "{" in "".join(out):
                break
    return "\n".join(out)


def verify_manifest(root: pathlib.Path, manifest_path: pathlib.Path) -> int:
    lines = [l for l in manifest_path.read_text().splitlines() if l.strip()]
    for line in lines:
        expected_hash, rel = line.split(None, 1)
        target = root / rel
        assert target.is_file(), f"missing manifest file: {target}"
        actual = sha256_file(target)
        assert actual == expected_hash, f"hash mismatch for {target}: {actual} != {expected_hash}"
    return len(lines)


def main() -> int:
    utc_now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    print(f"audit_verify_utc={utc_now}")
    print(f"repo_root={REPO_ROOT}")

    # 1. Protected engine tree and original worktree checks
    if (REPO_ROOT / ".git").exists():
        audit_head = git_out(REPO_ROOT, "rev-parse", "HEAD")
        audit_crates = git_out(REPO_ROOT, "rev-parse", "HEAD:crates")
        audit_prot_diff = subprocess.check_output(
            ["git", "-C", str(REPO_ROOT), "diff", ACCEPTED_ENGINE_COMMIT, "--", "crates", "legacy", "src"]
        )
        assert audit_crates == ACCEPTED_CRATES_TREE
        assert len(audit_prot_diff) == 0
        git_show_repo = REPO_ROOT
    else:
        audit_head = "ARCHIVE_NO_GIT"
        audit_crates = "ARCHIVE_NO_GIT"
        git_show_repo = ORIG_WORKTREE

    orig_head = git_out(ORIG_WORKTREE, "rev-parse", "HEAD")
    orig_branch = git_out(ORIG_WORKTREE, "branch", "--show-current")
    orig_status = git_out(ORIG_WORKTREE, "status", "--porcelain")
    orig_crates = git_out(ORIG_WORKTREE, "rev-parse", "HEAD:crates")
    orig_prot_diff = subprocess.check_output(
        ["git", "-C", str(ORIG_WORKTREE), "diff", ACCEPTED_ENGINE_COMMIT, "--", "crates", "legacy", "src"]
    )
    assert orig_head == ORIG_BASE_COMMIT
    assert orig_status == ""
    assert orig_crates == ACCEPTED_CRATES_TREE
    assert len(orig_prot_diff) == 0
    print(
        f"[OK] worktrees: audit_head={audit_head} orig_head={orig_head} "
        f"orig_branch={orig_branch} orig_clean=True orig_crates={orig_crates} "
        f"protected_diff_vs_41cc=0B"
    )

    # 2. Manifests and preservation bundle equivalence
    blocked_n = verify_manifest(BLOCKED_DIR, BLOCKED_DIR / "MANIFEST.sha256")
    raw_n = verify_manifest(RAW_DIR, PRESERVATION_DIR / "RAW-MANIFEST.sha256")
    raw_actual_files = sorted(p for p in RAW_DIR.rglob("*") if p.is_file())
    assert len(raw_actual_files) == raw_n == 67
    assert (BLOCKED_DIR / "RAW-MANIFEST.sha256").read_bytes() == (
        PRESERVATION_DIR / "RAW-MANIFEST.sha256"
    ).read_bytes()
    diff_res = subprocess.run(
        [
            "diff",
            "-ru",
            "--exclude=README.md",
            "--exclude=MANIFEST.sha256",
            str(BLOCKED_DIR),
            str(PRESERVATION_DIR),
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    assert diff_res.stdout == ""
    print(
        f"[OK] manifests: blocked={blocked_n}/18 raw={raw_n}/67 "
        f"raw_total_files={len(raw_actual_files)} preservation_match=True"
    )

    # 3. In-memory patch reconstruction and copied helper equality
    patch_path = RAW_DIR / "commands/temporary-cfgtest.patch"
    patch_bytes = patch_path.read_bytes()
    assert len(patch_bytes) == EXPECTED_PATCH_BYTES
    assert sha256_bytes(patch_bytes) == EXPECTED_PATCH_SHA
    assert (RAW_DIR / "commands/built-tree-base.txt").read_text().strip() == ORIG_BASE_COMMIT

    with tempfile.TemporaryDirectory() as td:
        td_path = pathlib.Path(td)
        base_mod = subprocess.check_output(
            ["git", "-C", str(git_show_repo), "show", f"{ORIG_BASE_COMMIT}:crates/lrs-vm/src/session/mod.rs"]
        )
        acc_mod = subprocess.check_output(
            ["git", "-C", str(git_show_repo), "show", f"{ACCEPTED_ENGINE_COMMIT}:crates/lrs-vm/src/session/mod.rs"]
        )
        assert base_mod == acc_mod
        mod_file = td_path / "crates/lrs-vm/src/session/mod.rs"
        mod_file.parent.mkdir(parents=True, exist_ok=True)
        mod_file.write_bytes(base_mod)
        subprocess.run(["patch", "-p1", "--quiet"], cwd=td_path, input=patch_bytes, check=True)
        recorded = dict(
            line.split()[::-1]
            for line in (RAW_DIR / "commands/worktree-patched-file-sha256.txt").read_text().splitlines()
        )
        for rel, expected_sha in recorded.items():
            actual_sha = sha256_file(td_path / rel)
            assert actual_sha == expected_sha, f"reconstructed {rel}: {actual_sha} != {expected_sha}"
    print(
        f"[OK] patch_reconstruction: patch_bytes={len(patch_bytes)} "
        f"patch_sha={EXPECTED_PATCH_SHA} reconstructed_files={len(recorded)}/2 exact"
    )

    pl_patch_text = (ACCEPTED_PL_DIR / "commands/temporary-cfgtest.patch").read_text()
    rt_patch_text = patch_bytes.decode("utf-8")
    for fn_sig in ("fn render_page(", "fn decode_png_rgba(", "fn assert_bitmaps_equal(", "fn pdf_text("):
        a = extract_added_fn(pl_patch_text, fn_sig)
        b = extract_added_fn(rt_patch_text, fn_sig)
        assert a and a == b, f"copied helper mismatch for {fn_sig}"
    print("[OK] copied_helpers: render_page, decode_png_rgba, assert_bitmaps_equal, pdf_text byte-identical to accepted preview-latency")

    # 4. Frozen helper binary, canonical target binary, test-list, and symbols
    frozen_bin = RAW_DIR / "commands/frozen/lrs_vm-raster-transport-release"
    assert frozen_bin.stat().st_size == EXPECTED_HELPER_BYTES
    assert sha256_file(frozen_bin) == EXPECTED_HELPER_SHA
    canonical_matches = (
        CANONICAL_DEP_BIN.is_file()
        and CANONICAL_DEP_BIN.stat().st_size == EXPECTED_HELPER_BYTES
        and sha256_file(CANONICAL_DEP_BIN) == EXPECTED_HELPER_SHA
    )
    if not canonical_matches:
        print("[INFO] canonical cache no longer holds the historical executable; "
              "the frozen helper is verified against its historical pin")

    test_list = (RAW_DIR / "commands/frozen/test-list.txt").read_text().splitlines()
    pl_test_list = [
        l for l in (ACCEPTED_PL_DIR / "commands/frozen/test-list.txt").read_text().splitlines()
        if l.endswith(": test")
    ]
    assert len(test_list) == 543
    assert all(l.endswith(": test") for l in test_list)
    new_tests = sorted(set(test_list) - set(pl_test_list))
    assert new_tests == [
        "session::raster_transport_tests::raster_transport_parser_negative_controls: test",
        "session::raster_transport_tests::raster_transport_primary_edit9: test",
        "session::raster_transport_tests::raster_transport_probe_page27: test",
    ]
    assert len(set(test_list) & set(pl_test_list)) == 540

    bin_bytes = frozen_bin.read_bytes()
    for needle in (
        b"raster_transport_primary_edit9",
        b"raster_transport_probe_page27",
        b"raster_transport_parser_negative_controls",
        b"LRS_TRANSPORT_PROOF",
        b"ppm parse: wrong magic",
        b"ppm parse: trailing extra data",
        b"ppm parse: truncated binary raster",
        b"ppm parse: pixel byte count overflows",
        b"7eeee7d5fd631601019aabe708948d3a9880692ddb6ae9bf533583450b528ff3",
        b"a45155b8afe79c6d1d041b5a05705fe2c59bce5f119bea5486a4f132410c657f",
    ):
        assert needle in bin_bytes, f"missing expected literal in frozen helper: {needle!r}"

    # Verify freeze preceded execution by mtimes
    t_freeze = frozen_bin.stat().st_mtime_ns
    t_list = (RAW_DIR / "commands/frozen/test-list.txt").stat().st_mtime_ns
    t_run1 = (RAW_DIR / "primary-out/PREDECLARED.txt").stat().st_mtime_ns
    assert t_freeze <= t_list < t_run1
    if canonical_matches:
        assert CANONICAL_DEP_BIN.stat().st_mtime_ns < t_freeze
    print(
        f"[OK] helper_pin: bytes={EXPECTED_HELPER_BYTES} sha={EXPECTED_HELPER_SHA} "
        f"matches_canonical_target_now={canonical_matches} test_list=543 (540 base + 3 new) freeze_before_run=True"
    )

    # 5. Process/storage violation audit (explicitly flag the violation!)
    gate_line = (RAW_DIR / "storage-stage-gates.tsv").read_text().strip()
    fields = dict(tok.split("=", 1) for tok in gate_line.split()[1:])
    free_b = int(fields["free"])
    floor_used = int(fields["floor"])
    strict_ref = int(fields["strict_reference"])
    floor_4gib_500mb = 4 * (1024**3) + 500 * (10**6)
    floor_4gib_500mib = 4 * (1024**3) + 500 * (1024**2)
    floor_3gib_500mib = 3 * (1024**3) + 500 * (1024**2)
    assert free_b == 4610686976
    assert floor_used == floor_3gib_500mib == 3745513472
    assert strict_ref == floor_4gib_500mib == 4819255296
    assert free_b < floor_4gib_500mb < floor_4gib_500mib
    print(
        f"[VIOLATION-CONFIRMED] first_build_storage_floor: free={free_b}B "
        f"shortfall_vs_4GiB+500MB={floor_4gib_500mb - free_b}B "
        f"shortfall_vs_4GiB+500MiB={floor_4gib_500mib - free_b}B "
        f"improperly_used_later_floor={floor_used}B"
    )

    # 6. Dev argcheck and -.ppm investigation audit
    dev = RAW_DIR / "dev-argcheck"
    assert (dev / "dev-stdout.ppm").stat().st_size == 0
    assert sha256_file(dev / "dev-stdout2.ppm") == FIXED_INPUTS[0]["ppm_sha256"]
    assert sha256_file(dev / "dev-stdout3.ppm") == FIXED_INPUTS[0]["ppm_sha256"]
    assert sha256_file(dev / "dev-stdout-probe.ppm") == FIXED_INPUTS[1]["ppm_sha256"]
    assert sha256_file(dev / "-.ppm") == FIXED_INPUTS[1]["ppm_sha256"]
    for err_name in ("dev-stderr.txt", "dev-stderr2.txt", "dev-stderr3.txt", "dev-stderr4.txt", "dev-stderr-probe.txt"):
        assert (dev / err_name).stat().st_size == 0
    assert not (RAW_DIR / "pdftoppm-help.txt").exists()
    assert not (dev / "pdftoppm-help.txt").exists()
    poppler_ver = subprocess.check_output(
        ["dpkg-query", "-W", "-f=${Package} ${Version}\n", "poppler-utils"], text=True
    ).strip()
    print(
        f"[OK] dev_argcheck: literal_dash_ppm_matches_probe=True (overwritten by check 5, not check 3) "
        f"five_empty_stderr_logs=True pdftoppm_help_missing=True dpkg={poppler_ver}"
    )

    # 7. Per-input full audit (PDF text/info, 5-way RGBA equality, rows, refs, stats, mtime order)
    for cfg in FIXED_INPUTS:
        label = cfg["label"]
        out_dir = RAW_DIR / cfg["subdir"]
        assert cfg["pdf"].stat().st_size == cfg["pdf_bytes"]
        assert sha256_file(cfg["pdf"]) == cfg["pdf_sha256"]
        assert sha256_file(cfg["accepted_pdf"]) == cfg["pdf_sha256"]
        assert sha256_file(cfg["accepted_png"]) == cfg["png_sha256"]

        # Independent pdftotext & pdfinfo
        txt = subprocess.check_output(["/usr/bin/pdftotext", str(cfg["pdf"]), "-"])
        assert txt == (out_dir / "input-text.txt").read_bytes()
        decoded_txt = txt.decode("utf-8")
        assert decoded_txt.count(cfg["marker"]) == 1
        assert decoded_txt.count("\x0c") == 1
        pdfinfo = subprocess.check_output(["/usr/bin/pdfinfo", str(cfg["pdf"])], text=True)
        assert "Pages:           1" in pdfinfo

        # Verify all 9 PNGs and mtime alternation corroborating counterbalanced order
        png_mtimes_ms: list[float] = []
        for pair in range(1, 10):
            png_p = out_dir / "render" / f"pair-{pair:02d}-a.png"
            assert png_p.stat().st_size == cfg["png_bytes"]
            assert sha256_file(png_p) == cfg["png_sha256"]
            png_mtimes_ms.append(png_p.stat().st_mtime_ns / 1e6)
        gaps = [png_mtimes_ms[i + 1] - png_mtimes_ms[i] for i in range(8)]
        odd_gaps = gaps[0::2]   # pair 1->2, 3->4, 5->6, 7->8 (includes B+B+A_render)
        even_gaps = gaps[1::2]  # pair 2->3, 4->5, 6->7, 8->9 (includes A_decode+A_render)
        assert min(odd_gaps) > max(even_gaps), f"{label}: mtime gaps do not alternate as expected: {gaps}"

        # Five-way independent RGBA equality on representative pair 9
        rep_png = out_dir / "render/pair-09-a.png"
        rep_ppm = out_dir / "ppm-representative-pair-09.ppm"
        rep_rgba_a = (out_dir / "rgba-representative-a-pair-09.bin").read_bytes()
        rep_rgba_b = (out_dir / "rgba-representative-b-pair-09.bin").read_bytes()
        assert rep_ppm.stat().st_size == cfg["ppm_bytes"]
        assert sha256_file(rep_ppm) == cfg["ppm_sha256"]

        with Image.open(rep_png) as im_png:
            assert im_png.mode == "RGB"
            assert im_png.size == (cfg["width"], cfg["height"])
            pil_png_rgba = im_png.convert("RGBA").tobytes()

        with Image.open(rep_ppm) as im_ppm:
            assert im_ppm.mode == "RGB"
            assert im_ppm.size == (cfg["width"], cfg["height"])
            pil_ppm_rgba = im_ppm.convert("RGBA").tobytes()

        pw, ph, phead, py_p6_rgba = independent_parse_p6_rgba(rep_ppm.read_bytes())
        assert (pw, ph) == (cfg["width"], cfg["height"])
        assert len(phead) == 17
        assert pil_png_rgba == pil_ppm_rgba == py_p6_rgba == rep_rgba_a == rep_rgba_b
        assert len(pil_png_rgba) == cfg["width"] * cfg["height"] * 4
        assert all(b == 255 for b in pil_png_rgba[3::4])
        assert sha256_bytes(pil_png_rgba) == cfg["rgba_sha256"]

        # Verify rows.tsv, rows-raw-append.log, png-inventory.tsv, content-address.tsv, facts.txt, summary.txt
        rows_lines = (out_dir / "rows.tsv").read_text().splitlines()
        raw_append_lines = (out_dir / "rows-raw-append.log").read_text().splitlines()
        assert rows_lines[1:] == raw_append_lines
        hdr = rows_lines[0].split("\t")
        rows = [dict(zip(hdr, l.split("\t"))) for l in rows_lines[1:]]
        assert len(rows) == 9

        inv_lines = (out_dir / "png-inventory.tsv").read_text().splitlines()
        inv_hdr = inv_lines[0].split("\t")
        inv = [dict(zip(inv_hdr, l.split("\t"))) for l in inv_lines[1:]]
        assert len(inv) == 9
        for row, item in zip(rows, inv):
            p = pathlib.Path(row["a_png_path"])
            assert str(p) == item["path"]
            assert p.stat().st_size == int(item["len"]) == cfg["png_bytes"]
            assert sha256_file(p) == item["sha256"] == row["a_png_sha256"] == cfg["png_sha256"]

        ca_lines = (out_dir / "content-address.tsv").read_text().splitlines()
        ca_hdr = ca_lines[0].split("\t")
        ca = [dict(zip(ca_hdr, l.split("\t"))) for l in ca_lines[1:]]
        assert len(ca) == 9
        for row, item in zip(rows, ca):
            assert row["pair"] == item["pair"]
            for k_sha, k_ref in (
                ("b_ppm_sha256", "b_ppm_retained_as"),
                ("a_rgba_sha256", "a_rgba_retained_as"),
                ("b_rgba_sha256", "b_rgba_retained_as"),
            ):
                p = pathlib.Path(item[k_ref])
                assert p.is_file()
                assert sha256_file(p) == item[k_sha] == row[k_sha]

        facts = dict(
            line.split("=", 1) for line in (out_dir / "facts.txt").read_text().splitlines()
        )
        for r in rows:
            pair = int(r["pair"])
            assert (r["measured"] == "true") == (pair >= 3)
            exp_order = "A_then_B" if pair % 2 == 1 else "B_then_A"
            assert r["order"] == exp_order
            aw, ar, ad, awm = (
                int(r["a_wall_ns"]),
                int(r["a_render_ns"]),
                int(r["a_decode_ns"]),
                int(r["a_wall_minus_phases_ns"]),
            )
            bw, br, bp, bwm = (
                int(r["b_wall_ns"]),
                int(r["b_render_capture_ns"]),
                int(r["b_parse_convert_ns"]),
                int(r["b_wall_minus_phases_ns"]),
            )
            assert aw - (ar + ad) == awm >= 0
            assert bw - (br + bp) == bwm >= 0
            assert int(r["width"]) == cfg["width"] and int(r["height"]) == cfg["height"]
            assert int(r["a_rgba_len"]) == int(r["b_rgba_len"]) == cfg["width"] * cfg["height"] * 4
            assert int(r["b_ppm_len"]) == cfg["ppm_bytes"]
            assert r["equal_rgba"] == "true" and r["alpha255"] == "true"
            assert facts[f"{label}_pair{pair:02d}.order"] == exp_order
            assert facts[f"{label}_pair{pair:02d}.b_minus_a_ns"] == str(bw - aw)

        meas = [r for r in rows if r["measured"] == "true"]
        assert len(meas) == 7
        sum_map = dict(
            line.split("=", 1) for line in (out_dir / "summary.txt").read_text().splitlines()
        )
        a_walls = sorted(int(r["a_wall_ns"]) for r in meas)
        b_walls = sorted(int(r["b_wall_ns"]) for r in meas)
        deltas = sorted(int(r["b_wall_ns"]) - int(r["a_wall_ns"]) for r in meas)
        assert sum_map["b_minus_a_ns_per_pair"] == str(deltas)
        assert sum_map["a_wall_ms_median"] == f"{a_walls[3]/1e6:.3f}"
        assert sum_map["b_wall_ms_median"] == f"{b_walls[3]/1e6:.3f}"
        assert sum_map["b_minus_a_ms_median"] == f"{deltas[3]/1e6:.3f}"
        assert sum_map["b_minus_a_ms_mean"] == f"{(sum(deltas)/7)/1e6:.3f}"
        for col, prefix in (
            ("a_render_ns", "a_render"),
            ("a_decode_ns", "a_decode"),
            ("b_render_capture_ns", "b_render_capture"),
            ("b_parse_convert_ns", "b_parse_convert"),
        ):
            vals = sorted(int(r[col]) for r in meas)
            assert sum_map[f"{prefix}_ms_min"] == f"{vals[0]/1e6:.3f}"
            assert sum_map[f"{prefix}_ms_median"] == f"{vals[3]/1e6:.3f}"
            assert sum_map[f"{prefix}_ms_mean"] == f"{(sum(vals)//7)/1e6:.3f}"
            assert sum_map[f"{prefix}_ms_max"] == f"{vals[6]/1e6:.3f}"
        ratios = sorted(int(r["a_wall_ns"]) / int(r["b_wall_ns"]) for r in meas)
        ab_deltas = [int(r["b_wall_ns"]) - int(r["a_wall_ns"]) for r in meas if r["order"] == "A_then_B"]
        ba_deltas = [int(r["b_wall_ns"]) - int(r["a_wall_ns"]) for r in meas if r["order"] == "B_then_A"]
        print(
            f"[OK] {label}: 9/9 pairs (2 warmup + 7 measured), 5-way RGBA exact "
            f"(sha={cfg['rgba_sha256'][:16]}.., alpha255=True), marker_count=1, "
            f"A_med={a_walls[3]/1e6:.6f}ms B_med={b_walls[3]/1e6:.6f}ms "
            f"B-A_med={deltas[3]/1e6:.6f}ms (range {deltas[0]/1e6:.6f}..{deltas[-1]/1e6:.6f}ms, "
            f"ratio_med={ratios[3]:.2f}x, A_then_B_med={statistics.median(ab_deltas)/1e6:.3f}ms, "
            f"B_then_A_med={statistics.median(ba_deltas)/1e6:.3f}ms), "
            f"mtime_order_corroborated=True"
        )

    # 8. Driver, restore-trap, and controls log checks
    driver_src = (RAW_DIR / "driver.sh").read_text()
    assert driver_src.count("taskset -c 3 ") == 3
    transcript = (RAW_DIR / "driver-transcript.log").read_text()
    assert f"{EXPECTED_HELPER_SHA}  /var/tmp/lrs-raster-transport-2026-11-18/commands/frozen/lrs_vm-raster-transport-release" in transcript
    for token in (
        "free_before_runs=4571774976",
        "primary_exit=0",
        "probe_exit=0",
        "controls_exit=0",
        "free_after_runs=4520587264",
        "driver_complete",
    ):
        assert token in transcript, f"missing in driver-transcript.log: {token}"
    restore_log = (RAW_DIR / "restore-trap.log").read_text()
    assert "git_status_after_restore: [ D crates/lrs-vm/src/session/raster_transport_tests.rs]" in restore_log
    assert "protected_diff_bytes_vs_41cc=0" in restore_log

    ctrl_lines = (RAW_DIR / "controls-out/CONTROLS-RESULT.txt").read_text().splitlines()
    rejected = [l for l in ctrl_lines if "=REJECTED " in l and "accepted=true" in l]
    assert len(rejected) == 14
    assert "binary_as_whitespace_preserved=PASS" in ctrl_lines
    assert "positive_tiny=PASS" in ctrl_lines
    assert f"representative_ppm_sha256={FIXED_INPUTS[0]['ppm_sha256']}" in ctrl_lines
    assert f"representative_rgba_sha256={FIXED_INPUTS[0]['rgba_sha256']}" in ctrl_lines
    for log_name, test_name in (
        ("test-primary.log", "raster_transport_primary_edit9"),
        ("test-probe.log", "raster_transport_probe_page27"),
        ("test-controls.log", "raster_transport_parser_negative_controls"),
    ):
        txt = (RAW_DIR / "commands" / log_name).read_text()
        assert f"test session::raster_transport_tests::{test_name} ... ok" in txt
        assert "1 passed; 0 failed; 0 ignored; 0 measured; 542 filtered out" in txt
    print(
        "[OK] executed_tests: 3 exact runs (1 passed / 542 filtered each; 540 base tests not executed); "
        "controls=14 rejected + 2 tiny positive + 1 primary representative PPM"
    )
    print("AUDIT_VERIFIER_COMPLETE=PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
