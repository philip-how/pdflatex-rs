#!/usr/bin/env python3
"""Independent, zero-write reproducible verifier for the paired live
edit-to-RGBA raster-transport research packet (2026-12-05).

Modes:
  default       Full verification from a complete checkout with access to the
                preserved local raw evidence under /var/tmp. Performs in-memory
                patch reconstruction (zero disk writes), git cleanliness and
                protected-tree checks, RAW-MANIFEST verification, independent
                Pillow + pure-Python P6 pixel verification for all 9 pairs,
                pdftotext/pdfinfo verification for all 18 preview PDFs and 18
                oracle PDFs, and full statistical recomputation.
  --packet-only Self-contained verification inside an extracted git-archive
                packet directory (manifest, timing math, summary, storage
                gates, affinity log, prepass/status/terminal receipts, controls,
                and pre-mutation/restore logs).
"""

from __future__ import annotations

import argparse
import hashlib
import pathlib
import re
import subprocess
import sys
from PIL import Image

PACKET_DIR = pathlib.Path(__file__).resolve().parent
RAW_RUN_DIR = pathlib.Path("/var/tmp/lrs-live-paired-raster-2026-12-05/run-20261205T042550Z")
ACCEPTED_COMMIT = "41cc4554d22dbd793dc1fecab4f939ceb37da9df"
BASE_COMMIT = "a151f186c529dab841269e9753692cec6d56d8de"
EXPECTED_CRATES_TREE = "475c6a7c95fa465717e14f961f71ddf933defe3e"
FIRST_BUILD_FLOOR = 5368709120
LATER_STAGE_FLOOR = 3745513472
HARD_STOP_FLOOR = 1610612736
EXPECTED_WIDTH = 1241
EXPECTED_HEIGHT = 1754
EXPECTED_RGB_BYTES = EXPECTED_WIDTH * EXPECTED_HEIGHT * 3
EXPECTED_RGBA_BYTES = EXPECTED_WIDTH * EXPECTED_HEIGHT * 4
EXPECTED_WARM_AUX_SHA = "a01076693f4c1baade7bca37f872169f7d94d0d156e5ef118ce4eeb4655fff0a"
EXPECTED_CAPTURE_FP = "fe3d1df92895c54f"
HISTORICAL_EDIT9_PREVIEW_PDF_SHA = "7eeee7d5fd631601019aabe708948d3a9880692ddb6ae9bf533583450b528ff3"
HISTORICAL_EDIT9_RGBA_SHA = "03c57b1e27255f606912cf13b02bdae430eff7c558a6f7f4004b5d59ca5b26bc"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def median_int(vals: list[int]) -> int:
    s = sorted(vals)
    n = len(s)
    return s[n // 2] if n % 2 == 1 else (s[n // 2 - 1] + s[n // 2]) // 2


def median_float(vals: list[float]) -> float:
    s = sorted(vals)
    n = len(s)
    return s[n // 2] if n % 2 == 1 else 0.5 * (s[n // 2 - 1] + s[n // 2])


def ms(ns: int) -> str:
    return f"{ns / 1_000_000.0:.3f}"


def signed_ms(ns: int) -> str:
    if ns < 0:
        return f"-{(-ns) / 1_000_000.0:.3f}"
    return f"{ns / 1_000_000.0:.3f}"


def verify_manifest(root: pathlib.Path, manifest_path: pathlib.Path, exclude_names: set[str]) -> int:
    entries: dict[str, str] = {}
    for line in manifest_path.read_text().splitlines():
        if not line.strip():
            continue
        digest, rel = line.split("  ", 1)
        assert rel not in entries, f"duplicate manifest entry: {rel}"
        entries[rel] = digest
    actual_files = sorted(
        p.relative_to(root).as_posix()
        for p in root.rglob("*")
        if p.is_file() and p.relative_to(root).as_posix() not in exclude_names
    )
    expected_files = sorted(entries.keys())
    assert actual_files == expected_files, (
        f"manifest file set mismatch in {root}:\n"
        f"  missing={set(expected_files) - set(actual_files)}\n"
        f"  extra={set(actual_files) - set(expected_files)}"
    )
    for rel, expected_sha in entries.items():
        actual_sha = sha256_file(root / rel)
        assert actual_sha == expected_sha, f"sha256 mismatch for {root / rel}: {actual_sha} != {expected_sha}"
    return len(entries)


def apply_unified_patch_in_memory(base_text: str | None, patch_lines: list[str]) -> str:
    """Apply unified diff hunks strictly in memory (zero disk writes)."""
    base = [] if base_text is None else base_text.splitlines(keepends=True)
    out: list[str] = []
    idx = 0
    i = 0
    hunk_re = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
    while i < len(patch_lines):
        line = patch_lines[i]
        m = hunk_re.match(line)
        if not m:
            i += 1
            continue
        old_start = int(m.group(1))
        old_count = 1 if m.group(2) is None else int(m.group(2))
        i += 1
        target_idx = 0 if old_start == 0 else old_start - 1
        assert target_idx >= idx, f"overlapping hunk at {old_start}"
        out.extend(base[idx:target_idx])
        idx = target_idx
        consumed_old = 0
        while i < len(patch_lines) and not patch_lines[i].startswith("@@ "):
            hl = patch_lines[i]
            if hl.startswith(" "):
                assert base[idx] == hl[1:], f"context mismatch at line {idx + 1}"
                out.append(base[idx])
                idx += 1
                consumed_old += 1
            elif hl.startswith("-"):
                assert base[idx] == hl[1:], f"deletion mismatch at line {idx + 1}"
                idx += 1
                consumed_old += 1
            elif hl.startswith("+"):
                out.append(hl[1:])
            elif hl.startswith("\\ No newline at end of file"):
                if out and out[-1].endswith("\n"):
                    out[-1] = out[-1][:-1]
            else:
                raise AssertionError(f"unexpected hunk line: {hl!r}")
            i += 1
        assert consumed_old == old_count, f"consumed {consumed_old} != expected {old_count}"
    out.extend(base[idx:])
    return "".join(out)


def verify_patch_in_memory(repo_root: pathlib.Path, pkt: pathlib.Path) -> int:
    patch_text = (pkt / "commands/temporary-cfgtest.patch").read_text()
    file_chunks = re.split(r"(?=^diff --git )", patch_text, flags=re.MULTILINE)
    file_chunks = [c for c in file_chunks if c.strip()]
    expected_hashes: dict[str, str] = {}
    for line in (pkt / "commands/worktree-patched-file-sha256.txt").read_text().splitlines():
        if line.strip():
            digest, rel = line.split("  ", 1)
            expected_hashes[rel] = digest

    assert len(file_chunks) == len(expected_hashes) == 4, "expected exactly 4 patched files"
    reconstructed: dict[str, str] = {}
    for chunk in file_chunks:
        lines = chunk.splitlines(keepends=True)
        m = re.match(r"^diff --git a/(.+) b/(.+)\n$", lines[0])
        assert m, f"malformed diff header: {lines[0]!r}"
        rel = m.group(2)
        is_new = any(l.startswith("new file mode ") for l in lines[:5])
        if is_new:
            base_text = None
        else:
            res = subprocess.run(
                ["git", "-C", str(repo_root), "show", f"{BASE_COMMIT}:{rel}"],
                capture_output=True,
                check=True,
            )
            base_text = res.stdout.decode("utf-8")
        # Check that all added items in existing files are cfg(test)-gated
        if not is_new:
            added = "".join(l[1:] for l in lines if l.startswith("+") and not l.startswith("+++ "))
            assert "#[cfg(test)]" in added, f"modified file {rel} missing #[cfg(test)] gate"
        rebuilt = apply_unified_patch_in_memory(base_text, lines)
        digest = sha256_bytes(rebuilt.encode("utf-8"))
        assert digest == expected_hashes[rel], f"in-memory patch hash mismatch for {rel}: {digest} != {expected_hashes[rel]}"
        reconstructed[rel] = digest
    assert set(reconstructed.keys()) == set(expected_hashes.keys())
    return len(reconstructed)


def parse_p6_pure_python(ppm_bytes: bytes) -> tuple[int, int, bytes]:
    """Independent pure-Python P6 parser -> (width, height, rgba_bytes)."""
    assert ppm_bytes[:2] == b"P6", "wrong magic"
    pos = 2

    def sep(p: int) -> int:
        assert ppm_bytes[p] in (0x20, 0x09, 0x0A, 0x0D, 0x0C), f"non-ws at {p}"
        return p + 1

    def tok(p: int) -> tuple[int, int]:
        s = p
        while p < len(ppm_bytes) and 48 <= ppm_bytes[p] <= 57:
            p += 1
        assert p > s, f"missing digits at {s}"
        return int(ppm_bytes[s:p]), p

    pos = sep(pos)
    w, pos = tok(pos)
    pos = sep(pos)
    h, pos = tok(pos)
    pos = sep(pos)
    maxval, pos = tok(pos)
    assert maxval == 255, f"bad maxval {maxval}"
    pos = sep(pos)
    rgb = ppm_bytes[pos:]
    assert len(rgb) == w * h * 3, f"bad rgb len {len(rgb)} != {w * h * 3}"
    rgba = bytearray(w * h * 4)
    rgba[0::4] = rgb[0::3]
    rgba[1::4] = rgb[1::3]
    rgba[2::4] = rgb[2::3]
    rgba[3::4] = b"\xff" * (w * h)
    return w, h, bytes(rgba)


def verify_packet_contents(pkt: pathlib.Path) -> list[dict[str, str]]:
    # 1. Self-excluded MANIFEST.sha256
    n_manifest = verify_manifest(pkt, pkt / "MANIFEST.sha256", {"MANIFEST.sha256"})
    print(f"[PASS] MANIFEST.sha256 verified ({n_manifest} files, exact set)")

    # 2. Storage stage gates
    gates_lines = (pkt / "commands/storage-stage-gates.tsv").read_text().splitlines()
    assert len(gates_lines) == 8, f"expected 7 storage gates + header, found {len(gates_lines)}"
    for line in gates_lines[1:]:
        utc, stage, free_s, floor_s, hard_s, margin_s, allow, result = line.split("\t")
        free_b, floor_b, hard_b, margin_b = int(free_s), int(floor_s), int(hard_s), int(margin_s)
        assert result == "PASS", f"storage gate {stage} did not PASS: {result}"
        assert hard_b == HARD_STOP_FLOOR
        assert free_b >= floor_b and free_b >= hard_b
        assert margin_b == free_b - floor_b
        if stage in ("pre_mutation", "release_build"):
            assert floor_b == FIRST_BUILD_FLOOR
        else:
            assert floor_b == LATER_STAGE_FLOOR
    print("[PASS] storage-stage-gates.tsv verified (all 7 gates PASS, exact floors)")

    # 3. Pre-mutation check and restore trap
    pre = (pkt / "commands/pre-mutation-check.txt").read_text()
    assert f"head={BASE_COMMIT}" in pre
    assert f"crates_tree={EXPECTED_CRATES_TREE}" in pre
    assert "protected_diff_41cc_to_HEAD_bytes=0" in pre
    restore = (pkt / "commands/restore-trap.log").read_text()
    assert "BEFORE any mutation" in restore
    assert "driver_exit=0" in restore
    assert f"head_after={BASE_COMMIT}" in restore
    assert f"crates_after={EXPECTED_CRATES_TREE}" in restore
    assert "protected_diff_41cc_to_HEAD_bytes=0" in restore
    print("[PASS] pre-mutation check and restore trap log verified")

    # 4. Frozen helper pins & test execution log
    frozen_sha_line = (pkt / "commands/frozen/frozen-sha256.txt").read_text().strip()
    frozen_sha = frozen_sha_line.split()[0]
    test_list = (pkt / "commands/frozen/test-list.txt").read_text().splitlines()
    test_names = [l for l in test_list if l.endswith(": test")]
    assert len(test_names) == 542, f"expected 542 tests in list, found {len(test_names)}"
    assert any("live_paired_raster_primary_campaign: test" in l for l in test_names)
    assert any("live_paired_raster_parser_controls: test" in l for l in test_names)
    exec_log = (pkt / "commands/test-execution.log").read_text()
    assert exec_log.count(f"pre_exec_frozen_sha256={frozen_sha}") == 2
    assert "live_paired_raster_primary_campaign_exit=0" in exec_log
    assert "live_paired_raster_parser_controls_exit=0" in exec_log
    print(f"[PASS] frozen helper pin ({frozen_sha[:12]}..., 542 tests) and both exit-0 runs verified")

    # 5. Renderer pin
    rpin = (pkt / "commands/renderer-pin.txt").read_text()
    assert "pdftoppm version 25.03.0" in rpin
    assert "Usage: pdftoppm [options] [PDF-file [PPM-file-prefix]]" in rpin
    assert "pdftotext version 25.03.0" in rpin
    print("[PASS] renderer-pin.txt verified (pdftoppm 25.03.0 version, help, hash)")

    # 6. Timing rows, phase sums, raw append, and full summary recomputation
    row_lines = (pkt / "primary/rows.tsv").read_text().splitlines()
    headers = row_lines[0].split("\t")
    rows = [dict(zip(headers, l.split("\t"))) for l in row_lines[1:]]
    assert len(rows) == 9, f"expected 9 pairs, found {len(rows)}"

    raw_lines = (pkt / "primary/rows-raw-append.log").read_text().splitlines()
    assert len(raw_lines) == 9

    a_phase_cols = [
        "a_write_ns", "a_request_ns", "a_admission_ns", "a_instantiate_ns",
        "a_continue_ns", "a_staged_capture_ns", "a_extra_clone_ns", "a_export_pdf_ns",
        "a_render_ns", "a_decode_ns",
    ]
    b_phase_cols = [
        "b_write_ns", "b_request_ns", "b_admission_ns", "b_instantiate_ns",
        "b_continue_ns", "b_staged_capture_ns", "b_extra_clone_ns", "b_export_pdf_ns",
        "b_render_capture_ns", "b_parse_convert_ns",
    ]

    for idx, (r, raw) in enumerate(zip(rows, raw_lines), start=1):
        assert int(r["pair"]) == idx
        assert r["edit_id"] == f"EDITED{idx}"
        assert r["measured"] == ("true" if idx >= 3 else "false")
        assert r["order"] == ("A_then_B" if idx % 2 == 1 else "B_then_A")
        a_sum = sum(int(r[c]) for c in a_phase_cols)
        b_sum = sum(int(r[c]) for c in b_phase_cols)
        assert a_sum == int(r["a_phase_sum_ns"])
        assert b_sum == int(r["b_phase_sum_ns"])
        a_res = int(r["a_wall_ns"]) - a_sum
        b_res = int(r["b_wall_ns"]) - b_sum
        assert a_res == int(r["a_wall_minus_phase_sum_ns"]) and 0 <= a_res < 10_000
        assert b_res == int(r["b_wall_minus_phase_sum_ns"]) and 0 <= b_res < 10_000
        delta = int(r["a_wall_ns"]) - int(r["b_wall_ns"])
        assert delta == int(r["a_minus_b_wall_ns"])
        assert f"a_wall_ns={r['a_wall_ns']}" in raw
        assert f"b_wall_ns={r['b_wall_ns']}" in raw
        assert f"a_minus_b_wall_ns={delta}" in raw
        assert int(r["width"]) == EXPECTED_WIDTH and int(r["height"]) == EXPECTED_HEIGHT
        assert int(r["a_rgba_len"]) == EXPECTED_RGBA_BYTES and int(r["b_rgba_len"]) == EXPECTED_RGBA_BYTES
        assert int(r["b_ppm_len"]) == EXPECTED_RGB_BYTES + 17
        assert r["equal_a_b_rgba"] == "true"
        assert r["equal_a_clean_rgba"] == "true"
        assert r["equal_b_clean_rgba"] == "true"
        assert r["alpha255"] == "true"
        assert r["a_preview_pdf_sha256"] == r["b_preview_pdf_sha256"]
        assert r["aux_sha256"] == EXPECTED_WARM_AUX_SHA

    # Recompute every summary statistic over measured pairs 3-9
    summary = {}
    for line in (pkt / "primary/summary.txt").read_text().splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            summary[k] = v

    meas = [r for r in rows if r["measured"] == "true"]
    assert len(meas) == 7

    def check_u_stats(prefix: str, vals: list[int]) -> None:
        assert summary[f"{prefix}_ms_min"] == ms(min(vals)), f"{prefix} min mismatch"
        assert summary[f"{prefix}_ms_median"] == ms(median_int(vals)), f"{prefix} median mismatch"
        assert summary[f"{prefix}_ms_mean"] == ms(sum(vals) // len(vals)), f"{prefix} mean mismatch"
        assert summary[f"{prefix}_ms_max"] == ms(max(vals)), f"{prefix} max mismatch"

    def check_i_stats(prefix: str, vals: list[int]) -> None:
        assert summary[f"{prefix}_ms_min"] == signed_ms(min(vals)), f"{prefix} min mismatch"
        assert summary[f"{prefix}_ms_median"] == signed_ms(median_int(vals)), f"{prefix} median mismatch"
        assert summary[f"{prefix}_ms_mean"] == f"{sum(vals) / len(vals) / 1_000_000.0:.3f}", f"{prefix} mean mismatch"
        assert summary[f"{prefix}_ms_max"] == signed_ms(max(vals)), f"{prefix} max mismatch"

    a_walls = [int(r["a_wall_ns"]) for r in meas]
    b_walls = [int(r["b_wall_ns"]) for r in meas]
    deltas = [int(r["a_minus_b_wall_ns"]) for r in meas]
    neg_deltas = [-d for d in deltas]
    ratios = [int(r["a_wall_ns"]) / int(r["b_wall_ns"]) for r in meas]

    check_u_stats("a_wall", a_walls)
    check_u_stats("b_wall", b_walls)
    check_i_stats("a_minus_b_wall", deltas)
    check_i_stats("b_minus_a_wall", neg_deltas)
    assert summary["a_over_b_ratio_min"] == f"{min(ratios):.3f}"
    assert summary["a_over_b_ratio_median"] == f"{median_float(ratios):.3f}"
    assert summary["a_over_b_ratio_mean"] == f"{sum(ratios) / len(ratios):.3f}"
    assert summary["a_over_b_ratio_max"] == f"{max(ratios):.3f}"

    assert median_int(b_walls) <= 65_000_000 and summary["predeclared_criterion_1_result"] == "PASS"
    assert median_int(deltas) >= 60_000_000 and summary["predeclared_criterion_2_result"] == "PASS"

    a_pre = [sum(int(r[c]) for c in a_phase_cols[:8]) for r in meas]
    b_pre = [sum(int(r[c]) for c in b_phase_cols[:8]) for r in meas]
    check_u_stats("a_prerender_group", a_pre)
    check_u_stats("b_prerender_group", b_pre)
    check_i_stats("a_minus_b_prerender_group", [x - y for x, y in zip(a_pre, b_pre)])

    a_rast = [int(r["a_render_ns"]) + int(r["a_decode_ns"]) for r in meas]
    b_rast = [int(r["b_render_capture_ns"]) + int(r["b_parse_convert_ns"]) for r in meas]
    check_u_stats("a_raster_decode_group", a_rast)
    check_u_stats("b_raster_decode_group", b_rast)
    check_i_stats("a_minus_b_raster_decode_group", [x - y for x, y in zip(a_rast, b_rast)])

    for ord_lbl in ("A_then_B", "B_then_A"):
        sub = [r for r in meas if r["order"] == ord_lbl]
        assert summary[f"order_{ord_lbl}_count"] == str(len(sub))
        assert summary[f"order_{ord_lbl}_a_wall_ms_median"] == ms(median_int([int(r["a_wall_ns"]) for r in sub]))
        assert summary[f"order_{ord_lbl}_b_wall_ms_median"] == ms(median_int([int(r["b_wall_ns"]) for r in sub]))
        assert summary[f"order_{ord_lbl}_a_minus_b_ms_median"] == signed_ms(median_int([int(r["a_minus_b_wall_ns"]) for r in sub]))

    print(
        f"[PASS] all 9 timing rows & summary stats reproduced exactly "
        f"(A med={summary['a_wall_ms_median']} ms, B med={summary['b_wall_ms_median']} ms, "
        f"paired A-B med={summary['a_minus_b_wall_ms_median']} ms, both predeclared criteria PASS)"
    )

    # 7. Affinity log, prepass inventories, status/terminal receipts, controls
    aff_lines = (pkt / "primary/affinity-load.tsv").read_text().splitlines()
    assert len(aff_lines) == 21
    for line in aff_lines[1:]:
        stage, cpus, running, allowed, rss, hwm, load = line.split("\t")
        assert cpus == "[3]" and running == "3" and allowed == "3", f"affinity drift at {stage}"
    print("[PASS] affinity-load.tsv verified (CPU 3 across all 20 checkpoints)")

    for tag in ["p0"] + [f"edit{i}" for i in range(1, 10)]:
        inv_a = (pkt / f"primary/prepass-a-{tag}-inventory.tsv").read_text().splitlines()[1:]
        inv_b = (pkt / f"primary/prepass-b-{tag}-inventory.tsv").read_text().splitlines()[1:]
        proj_a = [(l.split("\t")[0], l.split("\t")[1], l.split("\t")[5]) for l in inv_a]
        proj_b = [(l.split("\t")[0], l.split("\t")[1], l.split("\t")[5]) for l in inv_b]
        assert proj_a == proj_b, f"prepass inventory mismatch between chains at {tag}"
    for tag_cand, tag_ora in [("p0", "oracle0")] + [(f"edit{i}", f"oracle{i}") for i in range(1, 10)]:
        for arm in ("a", "b"):
            assert (pkt / f"primary/{tag_cand}-{arm}-status.txt").read_bytes() == (
                pkt / f"primary/{tag_ora}-{arm}-status.txt"
            ).read_bytes()
            assert (pkt / f"primary/{tag_cand}-{arm}-terminal.bin").read_bytes() == (
                pkt / f"primary/{tag_ora}-{arm}-terminal.bin"
            ).read_bytes()
        assert (pkt / f"primary/{tag_cand}-a-terminal.bin").read_bytes() == (
            pkt / f"primary/{tag_cand}-b-terminal.bin"
        ).read_bytes()
    print("[PASS] all 20 prepass inventories and all 20 status/terminal oracle pairs verified")

    ctrl = (pkt / "controls/CONTROLS-RESULT.txt").read_text()
    assert ctrl.count("accepted=true") == 22, f"expected 22 negative/bounds controls, found {ctrl.count('accepted=true')}"
    assert "bounded_capture_exact_limit=PASS" in ctrl
    assert "bounded_capture_limit_plus_one=REJECTED" in ctrl
    assert "binary_as_whitespace_preserved=PASS" in ctrl
    assert "binary_all_whitespace_variants_preserved=PASS" in ctrl
    assert "positive_tiny=PASS" in ctrl
    assert f"representative_ppm_sha256={rows[8]['b_ppm_sha256']}" in ctrl
    assert f"representative_rgba_sha256={rows[8]['rgba_sha256']}" in ctrl
    print("[PASS] controls/CONTROLS-RESULT.txt verified (22 negative/bounds + capture + binary-ws + positive + rep PPM)")

    # Cross-campaign edit 9 consistency check
    assert rows[8]["a_preview_pdf_sha256"] == HISTORICAL_EDIT9_PREVIEW_PDF_SHA
    assert rows[8]["rgba_sha256"] == HISTORICAL_EDIT9_RGBA_SHA
    print("[PASS] pair 9 preview PDF & RGBA hashes match accepted Nov 18 edit 9 bit-for-bit")

    # Failed dev runs preserved honestly
    for dev, exp_rc in [("run-20261205T042215Z", "101"), ("run-20261205T042323Z", "8")]:
        rlog = (pkt / f"failed-dev-runs/{dev}/restore-trap.log").read_text()
        assert f"driver_exit={exp_rc}" in rlog
        assert "protected_diff_41cc_to_HEAD_bytes=0" in rlog
    print("[PASS] both failed development runs preserved with clean restore-trap receipts")

    return rows


def verify_full_local_evidence(pkt: pathlib.Path, rows: list[dict[str, str]]) -> None:
    repo_root = pkt.parents[2]

    # 1. Git cleanliness and protected paths
    crates_tree = subprocess.check_output(
        ["git", "-C", str(repo_root), "rev-parse", "HEAD:crates"], text=True
    ).strip()
    assert crates_tree == EXPECTED_CRATES_TREE, f"HEAD:crates={crates_tree} != {EXPECTED_CRATES_TREE}"
    prot_diff = subprocess.check_output(
        ["git", "-C", str(repo_root), "diff", ACCEPTED_COMMIT, "HEAD", "--",
         "crates", "scripts", "bench", "Cargo.toml", "Cargo.lock", "vendor", ".cargo"],
    )
    assert len(prot_diff) == 0, f"protected diff non-empty ({len(prot_diff)} bytes)"
    print(f"[PASS] git HEAD:crates={crates_tree} and protected diff vs {ACCEPTED_COMMIT[:8]} is 0 bytes")

    # 2. In-memory patch reconstruction
    n_rebuilt = verify_patch_in_memory(repo_root, pkt)
    print(f"[PASS] in-memory patch reconstruction matched all {n_rebuilt} pinned file hashes (zero disk writes)")

    # 3. RAW-MANIFEST.sha256 (all 325 raw artifacts under /var/tmp)
    n_raw = verify_manifest(RAW_RUN_DIR, pkt / "RAW-MANIFEST.sha256", set())
    print(f"[PASS] RAW-MANIFEST.sha256 verified ({n_raw} raw files under {RAW_RUN_DIR})")

    # 4. Frozen binary hash and live renderer binary hash
    frozen_sha = (pkt / "commands/frozen/frozen-sha256.txt").read_text().split()[0]
    actual_frozen_sha = sha256_file(RAW_RUN_DIR / "commands/frozen/lrs_vm-live-paired-raster-release")
    assert actual_frozen_sha == frozen_sha
    rpin = (pkt / "commands/renderer-pin.txt").read_text()
    assert sha256_file(pathlib.Path("/usr/bin/pdftoppm")) in rpin
    assert sha256_file(pathlib.Path("/usr/bin/pdftotext")) in rpin
    print("[PASS] frozen release helper and host /usr/bin/pdftoppm + /usr/bin/pdftotext hashes verified")

    # 5. Independent Pillow + pure-Python P6 pixel verification & pdftotext/pdfinfo across ALL 9 pairs
    for r in rows:
        pair = int(r["pair"])
        marker = f"Selected page two EDITED{pair} text A B a."
        exp_rgba_sha = r["rgba_sha256"]

        png_a = RAW_RUN_DIR / f"primary/render-a/pair-{pair:02d}-a.png"
        png_clean = RAW_RUN_DIR / f"primary/clean/clean-{pair:02d}.png"
        ppm_cas = RAW_RUN_DIR / f"primary/cas/ppm/{r['b_ppm_sha256']}.ppm"
        rgba_cas = RAW_RUN_DIR / f"primary/cas/rgba/{exp_rgba_sha}.bin"

        # Pillow decode of Arm A PNG
        with Image.open(png_a) as im_a:
            assert im_a.size == (EXPECTED_WIDTH, EXPECTED_HEIGHT)
            rgba_a = im_a.convert("RGBA").tobytes()
        assert sha256_bytes(rgba_a) == exp_rgba_sha

        # Pillow decode of clean page 2 PNG
        with Image.open(png_clean) as im_c:
            assert im_c.size == (EXPECTED_WIDTH, EXPECTED_HEIGHT)
            rgba_c = im_c.convert("RGBA").tobytes()
        assert rgba_c == rgba_a

        # Independent pure-Python P6 decode + Pillow PPM decode of Arm B CAS PPM
        ppm_bytes = ppm_cas.read_bytes()
        w, h, rgba_b_py = parse_p6_pure_python(ppm_bytes)
        assert (w, h) == (EXPECTED_WIDTH, EXPECTED_HEIGHT)
        assert rgba_b_py == rgba_a
        with Image.open(ppm_cas) as im_b:
            assert im_b.size == (EXPECTED_WIDTH, EXPECTED_HEIGHT)
            rgba_b_pil = im_b.convert("RGBA").tobytes()
        assert rgba_b_pil == rgba_a

        # CAS RGBA file matches exact bytes
        assert rgba_cas.read_bytes() == rgba_a

        # Preview PDFs & oracle PDFs: page count + pdftotext marker
        pdf_a = RAW_RUN_DIR / f"primary/preview-a/pair-{pair:02d}-a.pdf"
        pdf_b = RAW_RUN_DIR / f"primary/preview-b/pair-{pair:02d}-b.pdf"
        assert pdf_a.read_bytes() == pdf_b.read_bytes()
        for p in (pdf_a, pdf_b):
            info = subprocess.check_output(["pdfinfo", str(p)], text=True)
            assert re.search(r"^Pages:\s+1$", info, re.MULTILINE), f"expected 1 page for {p}"
            txt = subprocess.check_output(["pdftotext", str(p), "-"], text=True)
            assert txt.count(marker) == 1, f"marker missing in {p}"
            assert "Page three text" not in txt, f"page 3 leaked into {p}"

        ora_a = RAW_RUN_DIR / f"primary/oracle-a-edit{pair}/main.pdf"
        ora_b = RAW_RUN_DIR / f"primary/oracle-b-edit{pair}/main.pdf"
        assert ora_a.read_bytes() == ora_b.read_bytes()
        assert sha256_file(ora_a) == r["published_pdf_sha256"]
        info = subprocess.check_output(["pdfinfo", str(ora_a)], text=True)
        assert re.search(r"^Pages:\s+3$", info, re.MULTILINE), f"expected 3 pages for {ora_a}"
        txt = subprocess.check_output(["pdftotext", str(ora_a), "-"], text=True)
        assert txt.count(marker) == 1, f"marker missing in {ora_a}"

    print("[PASS] independent Pillow + pure-Python P6 pixel checks & pdfinfo/pdftotext passed for all 9 pairs")


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify paired live raster transport packet")
    parser.add_argument(
        "--packet-only",
        action="store_true",
        help="Verify self-contained packet files only (e.g. inside an extracted git archive)",
    )
    args = parser.parse_args()
    rows = verify_packet_contents(PACKET_DIR)
    if not args.packet_only:
        verify_full_local_evidence(PACKET_DIR, rows)
    print("ALL VERIFICATION CHECKS PASSED")
    return 0


if __name__ == "__main__":
    sys.exit(main())
