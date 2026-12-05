#!/usr/bin/env python3
"""Independent, zero-write reproducible verifier for the matched interactive
edit-to-bitmap benchmark packet: latex-rs vs. pinned pdfTeX (2026-12-05).

Modes:
  --packet-only  Self-contained verification inside an extracted fresh Git
                 archive of this packet directory.
                 External dependencies: Python 3.10+ standard library ONLY.
  (default)      Full host + raw evidence + pixel + strict-gate verification.
                 External dependencies:
                   - Python 3.10+ standard library
                   - Pillow (PIL) for independent PNG decoding
                   - PyMuPDF (fitz) for independent strict 144-DPI / stream gate
                   - /usr/bin/pdfinfo and /usr/bin/pdftotext (Poppler)
                   - git (read-only) in repository checkout
                   - Host-local raw run directory and pinned read-only formats/bins

Never executes the Rust test helper, pdftex, or pdftoppm; performs zero disk writes.
"""

from __future__ import annotations

import argparse
import hashlib
import math
import pathlib
import re
import subprocess
import sys

PACKET_DIR = pathlib.Path(__file__).resolve().parent
RAW_RUN_DIR = pathlib.Path(
    "/var/tmp/lrs-paired-pdftex-benchmark-2026-12-05/run-20261205T081829Z"
)
ACCEPTED_COMMIT = "41cc4554d22dbd793dc1fecab4f939ceb37da9df"
BASE_COMMIT = "ea42b346eb93b8891ae681496e879fcd03c9993b"
EXPECTED_CRATES_TREE = "475c6a7c95fa465717e14f961f71ddf933defe3e"

FIRST_BUILD_FLOOR = 5368709120
LATER_STAGE_FLOOR = 3745513472
HARD_STOP_FLOOR = 1610612736

EXPECTED_WIDTH = 1241
EXPECTED_HEIGHT = 1754
EXPECTED_RGB_BYTES = EXPECTED_WIDTH * EXPECTED_HEIGHT * 3
EXPECTED_RGBA_BYTES = EXPECTED_WIDTH * EXPECTED_HEIGHT * 4
EXPECTED_WARM_AUX_SHA = (
    "a01076693f4c1baade7bca37f872169f7d94d0d156e5ef118ce4eeb4655fff0a"
)
EXPECTED_CAPTURE_FP = "fe3d1df92895c54f"
HISTORICAL_EDIT9_PREVIEW_PDF_SHA = (
    "7eeee7d5fd631601019aabe708948d3a9880692ddb6ae9bf533583450b528ff3"
)
HISTORICAL_EDIT9_RGBA_SHA = (
    "03c57b1e27255f606912cf13b02bdae430eff7c558a6f7f4004b5d59ca5b26bc"
)

PINNED_HOST_FILES = {
    "lrs_format": (
        pathlib.Path(
            "/home/philip/.cache/latex-rs-build-tmp/"
            "etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
        ),
        "a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea",
    ),
    "pdftex_bin": (
        pathlib.Path("/home/philip/.TinyTeX/bin/x86_64-linux/pdftex"),
        "1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b",
    ),
    "pdftex_fmt": (
        pathlib.Path("/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt"),
        "4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946",
    ),
    "pdftoppm": (
        pathlib.Path("/usr/bin/pdftoppm"),
        "6c315e59db2a0829ecdfb6c791ad3f56bc9bd508266d20adc22238df447a74a3",
    ),
    "pdftotext": (
        pathlib.Path("/usr/bin/pdftotext"),
        "451784e28a4593637573e534d9be4c4487a3cccffae22a71e93162faa84de23c",
    ),
    "pdfinfo": (
        pathlib.Path("/usr/bin/pdfinfo"),
        "5ca99a665d4655d10ba414bb48c76cf7a23335e5a8e2421104cd07069494580b",
    ),
}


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


def verify_manifest(
    root: pathlib.Path, manifest_path: pathlib.Path, exclude_names: set[str]
) -> int:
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
        assert (
            actual_sha == expected_sha
        ), f"sha256 mismatch for {root / rel}: {actual_sha} != {expected_sha}"
    return len(entries)


def apply_unified_patch_in_memory(
    base_text: str | None, patch_lines: list[str]
) -> str:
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
        assert consumed_old == old_count, f"consumed {consumed_old} != {old_count}"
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

    assert len(file_chunks) == len(expected_hashes) == 4, "expected 4 patched files"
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
            added = "".join(
                l[1:] for l in lines if l.startswith("+") and not l.startswith("+++ ")
            )
            assert "#[cfg(test)]" in added, f"modified file {rel} missing #[cfg(test)]"
        rebuilt = apply_unified_patch_in_memory(base_text, lines)
        digest = sha256_bytes(rebuilt.encode("utf-8"))
        assert (
            digest == expected_hashes[rel]
        ), f"in-memory patch hash mismatch for {rel}: {digest} != {expected_hashes[rel]}"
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
    n_manifest = verify_manifest(
        pkt, pkt / "MANIFEST.sha256", {"MANIFEST.sha256"}
    )
    print(f"[PASS] MANIFEST.sha256 verified ({n_manifest} files, exact set)")

    # 2. Storage stage gates
    gates_lines = (pkt / "commands/storage-stage-gates.tsv").read_text().splitlines()
    assert len(gates_lines) == 8, f"expected 7 storage gates + header, got {len(gates_lines)}"
    for line in gates_lines[1:]:
        utc, stage, free_s, floor_s, hard_s, margin_s, allow, result = line.split("\t")
        free_b, floor_b, hard_b, margin_b = (
            int(free_s),
            int(floor_s),
            int(hard_s),
            int(margin_s),
        )
        assert result == "PASS", f"storage gate {stage} did not PASS: {result}"
        assert hard_b == HARD_STOP_FLOOR
        assert free_b >= floor_b and free_b >= hard_b
        assert margin_b == free_b - floor_b
        if stage in ("pre_mutation", "release_build"):
            assert floor_b == FIRST_BUILD_FLOOR
        else:
            assert floor_b == LATER_STAGE_FLOOR
    print("[PASS] storage-stage-gates.tsv verified (all 7 gates PASS, exact floors)")

    # 3. Pre-mutation check and hardened restore trap log
    pre = (pkt / "commands/pre-mutation-check.txt").read_text()
    assert f"head={BASE_COMMIT}" in pre
    assert f"crates_tree={EXPECTED_CRATES_TREE}" in pre
    assert "protected_diff_41cc_to_HEAD_bytes=0" in pre
    assert "NONE" in pre
    restore = (pkt / "commands/restore-trap.log").read_text()
    assert f"AFTER verified CLEAN_EXACT HEAD={BASE_COMMIT} and BEFORE git apply" in restore
    assert "driver_exit=0" in restore
    assert f"head_after={BASE_COMMIT}" in restore
    assert f"crates_after={EXPECTED_CRATES_TREE}" in restore
    assert "protected_diff_41cc_to_HEAD_bytes=0" in restore
    assert "RESTORE_VERIFICATION=CLEAN_EXACT" in restore
    print("[PASS] pre-mutation check and hardened restore-trap log verified")

    # 4. Frozen helper pins, build log, and test execution log
    frozen_sha = (pkt / "commands/frozen/frozen-sha256.txt").read_text().strip().split()[0]
    test_list = (pkt / "commands/frozen/test-list.txt").read_text().splitlines()
    test_names = [l for l in test_list if l.endswith(": test")]
    assert len(test_names) == 542, f"expected 542 tests in list, got {len(test_names)}"
    assert any("live_paired_pdftex_primary_campaign: test" in l for l in test_names)
    assert any("live_paired_pdftex_controls: test" in l for l in test_names)
    exec_log = (pkt / "commands/test-execution.log").read_text()
    assert exec_log.count(f"pre_exec_frozen_sha256={frozen_sha}") == 2
    assert "live_paired_pdftex_primary_campaign_exit=0" in exec_log
    assert "live_paired_pdftex_controls_exit=0" in exec_log
    print(f"[PASS] frozen helper ({frozen_sha[:12]}..., 542 tests) and both exit-0 runs verified")

    # 5. Engine, format, and renderer pins record
    pins = (pkt / "commands/renderer-and-engine-pins.txt").read_text()
    for _, expected_sha in PINNED_HOST_FILES.values():
        assert expected_sha in pins, f"pin {expected_sha} missing from renderer-and-engine-pins.txt"
    assert "pdfTeX 3.141592653-2.6-1.40.29" in pins
    assert "pdftoppm version 25.03.0" in pins
    print("[PASS] renderer-and-engine-pins.txt verified (both formats + all 4 executables)")

    # 6. Timing rows, phase sums, residuals, and summary reconciliation
    row_lines = (pkt / "primary/rows.tsv").read_text().splitlines()
    headers = row_lines[0].split("\t")
    rows = [dict(zip(headers, l.split("\t"))) for l in row_lines[1:]]
    assert len(rows) == 9, f"expected 9 pairs, got {len(rows)}"
    raw_lines = (pkt / "primary/rows-raw-append.log").read_text().splitlines()
    assert len(raw_lines) == 9

    a_phase_cols = [
        "a_write_ns", "a_request_ns", "a_admission_ns", "a_instantiate_ns",
        "a_continue_ns", "a_staged_capture_ns", "a_extra_clone_ns", "a_export_pdf_ns",
        "a_render_capture_ns", "a_parse_convert_ns",
    ]
    b_phase_cols = [
        "b_write_ns", "b_pdftex_compile_ns", "b_render_capture_ns", "b_parse_convert_ns",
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
        assert int(r["b_minus_a_wall_ns"]) == int(r["b_wall_ns"]) - int(r["a_wall_ns"])
        assert int(r["width"]) == EXPECTED_WIDTH and int(r["height"]) == EXPECTED_HEIGHT
        assert int(r["a_rgba_len"]) == EXPECTED_RGBA_BYTES
        assert int(r["b_rgba_len"]) == EXPECTED_RGBA_BYTES
        assert int(r["a_ppm_len"]) == EXPECTED_RGB_BYTES + 17
        assert int(r["b_ppm_len"]) == EXPECTED_RGB_BYTES + 17
        assert r["equal_a_clean_rgba"] == "true"
        assert r["equal_a_b_rgba"] == "true"
        assert r["equal_a_b_ppm"] == "true"
        assert int(r["diff_pixels_a_b"]) == 0
        assert int(r["max_channel_diff_a_b"]) == 0
        assert r["alpha255"] == "true"
        assert int(r["pdftex_exit_code"]) == 0
        assert int(r["pdftex_bang_lines"]) == 0
        assert int(r["pdftex_warning_lines"]) == 0
        assert int(r["pdftex_pages"]) == 3
        assert r["a_aux_sha256"] == EXPECTED_WARM_AUX_SHA
        assert r["b_aux_sha256"] == EXPECTED_WARM_AUX_SHA
        assert f"a_wall_ns={r['a_wall_ns']}" in raw
        assert f"b_wall_ns={r['b_wall_ns']}" in raw
        assert f"b_minus_a_wall_ns={r['b_minus_a_wall_ns']}" in raw

    assert rows[8]["a_preview_pdf_sha256"] == HISTORICAL_EDIT9_PREVIEW_PDF_SHA
    assert rows[8]["a_rgba_sha256"] == HISTORICAL_EDIT9_RGBA_SHA
    assert rows[8]["b_rgba_sha256"] == HISTORICAL_EDIT9_RGBA_SHA

    measured = [r for r in rows if r["measured"] == "true"]
    assert len(measured) == 7
    a_walls = [int(r["a_wall_ns"]) for r in measured]
    b_walls = [int(r["b_wall_ns"]) for r in measured]
    b_minus_a = [int(r["b_minus_a_wall_ns"]) for r in measured]
    b_compiles = [int(r["b_pdftex_compile_ns"]) for r in measured]
    ratios = [int(r["b_wall_ns"]) / int(r["a_wall_ns"]) for r in measured]

    summary_kv: dict[str, str] = {}
    for line in (pkt / "primary/summary.txt").read_text().splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            summary_kv[k] = v

    assert summary_kv["a_lrs_wall_ms_median"] == ms(median_int(a_walls))
    assert summary_kv["b_pdftex_wall_ms_median"] == ms(median_int(b_walls))
    assert summary_kv["b_minus_a_wall_ms_median"] == signed_ms(median_int(b_minus_a))
    assert summary_kv["b_pdftex_compile_only_ms_median"] == ms(median_int(b_compiles))
    assert summary_kv["b_over_a_ratio_median"] == f"{median_float(ratios):.3f}"
    print(
        f"[PASS] timing math & summary verified: A median={ms(median_int(a_walls))} ms, "
        f"B median={ms(median_int(b_walls))} ms (compile={ms(median_int(b_compiles))} ms), "
        f"B-A median=+{signed_ms(median_int(b_minus_a))} ms, B/A median={median_float(ratios):.3f}x"
    )

    # 7. CPU3 affinity, load, and zero-interference telemetry
    aff_lines = (pkt / "primary/affinity-load.tsv").read_text().splitlines()
    assert len(aff_lines) == 21, f"expected 20 telemetry rows + header, got {len(aff_lines)}"
    for line in aff_lines[1:]:
        stage, cpus, rcpu, allowed, rss, hwm, loadavg, load1_s, procs = line.split("\t")
        assert cpus == "[3]" and rcpu == "3" and allowed == "3", f"affinity drift at {stage}"
        assert float(load1_s) <= 2.0, f"load1 > 2.0 at {stage}"
        assert procs == "NONE", f"competing procs at {stage}: {procs}"
    print("[PASS] affinity-load.tsv verified (20/20 checkpoints CPU3, load1<=2.0, 0 competing procs)")

    # 8. Controls & checked failure-retention receipts
    ctrl = (pkt / "controls/CONTROLS-RESULT.txt").read_text()
    assert ctrl.count("accepted=true") == 22, "expected 22 P6 parser negative control rejections"
    for needle in [
        "binary_as_whitespace_preserved=PASS",
        "binary_all_whitespace_variants_preserved=PASS",
        "positive_tiny=PASS",
        "bounded_capture_exact_limit=PASS",
        "failure_retention_overlimit_truncated_prefix_verified=PASS",
        "failure_retention_malformed_complete_verified=PASS",
        "subprocess_concurrent_stderr_flood_bounded_no_deadlock=PASS",
        "subprocess_deadline_enforced=PASS",
        "rep_a_b_rgba_equal=true",
    ]:
        assert needle in ctrl, f"missing control pass marker: {needle}"
    over_rec = (
        pkt / "controls/control-overlimit-retention/REFUSAL-capture-or-parse.txt"
    ).read_text()
    assert "capture_completeness=TRUNCATED_PREFIX_AT_BOUND" in over_rec
    assert "saved_bytes_readback_verified=true" in over_rec
    mal_rec = (
        pkt / "controls/control-malformed-retention/REFUSAL-capture-or-parse.txt"
    ).read_text()
    assert "capture_completeness=COMPLETE" in mal_rec
    assert "saved_bytes_readback_verified=true" in mal_rec
    print("[PASS] controls & failure-retention receipts verified (22 negative + 9 runtime controls)")

    # 9. Arm A candidate/oracle terminal & status pairs + Arm B pdftex receipts + prepass inventories
    for tag in ["p0"] + [f"edit{i}" for i in range(1, 10)]:
        cand_st = (pkt / f"primary/{tag}-a-status.txt").read_text()
        ora_tag = "oracle0" if tag == "p0" else f"oracle{tag[4:]}"
        ora_st = (pkt / f"primary/{ora_tag}-a-status.txt").read_text()
        assert cand_st == ora_st and "exit_failure=false" in cand_st and "pages=3" in cand_st
        cand_term = (pkt / f"primary/{tag}-a-terminal.bin").read_bytes()
        ora_term = (pkt / f"primary/{ora_tag}-a-terminal.bin").read_bytes()
        assert cand_term == ora_term
        inv_a = (pkt / f"primary/prepass-a-{tag}-inventory.tsv").read_text().splitlines()[1:]
        inv_b = (pkt / f"primary/prepass-b-{tag}-inventory.tsv").read_text().splitlines()[1:]
        map_a = {l.split("\t")[0]: l.split("\t") for l in inv_a}
        map_b = {l.split("\t")[0]: l.split("\t") for l in inv_b}
        for name in ("main.tex", "loom.png", "embedded.pdf"):
            assert map_a[name][1] == map_b[name][1] and map_a[name][5] == map_b[name][5]
            assert map_a[name][3] != map_b[name][3], f"shared inode for {name} at {tag}"

    for p in range(1, 10):
        pp = f"{p:02d}"
        st = (pkt / f"primary/pdftex-outputs/pair-{pp}-status.txt").read_text()
        assert "exit_code=0" in st and "pages=3" in st and "bang_lines=0" in st and "warning_lines=0" in st
        assert f"aux_sha256={EXPECTED_WARM_AUX_SHA}" in st
    strict_txt = (pkt / "primary/strict-gate-pdf-verify.txt").read_text()
    assert "P0_rc=0" in strict_txt
    for p in range(1, 10):
        assert f"pair_{p:02d}_rc=0" in strict_txt
    print("[PASS] 10 Arm A oracle pairs, 20 prepass inventories, 9 Arm B pdftex & 10 strict-gate receipts verified")
    return rows


def strict_pdf_verify_fitz(fitz_mod, ours_path: pathlib.Path, oracle_path: pathlib.Path) -> None:
    """Independent PyMuPDF strict gate matching scripts/pdf-verify.py."""
    ours = fitz_mod.open(str(ours_path))
    oracle = fitz_mod.open(str(oracle_path))
    assert ours.page_count == oracle.page_count == 3, (
        f"page count mismatch: {ours.page_count} vs {oracle.page_count}"
    )
    for idx in range(3):
        op, rp = ours[idx], oracle[idx]
        for field in ("x0", "y0", "x1", "y1"):
            a, b = getattr(op.mediabox, field), getattr(rp.mediabox, field)
            assert math.isfinite(a) and math.isfinite(b) and abs(a - b) <= 1e-6
        os_norm = " ".join(op.read_contents().decode("latin1").split())
        rs_norm = " ".join(rp.read_contents().decode("latin1").split())
        assert os_norm == rs_norm, f"page {idx} normalized stream differs"
        po = op.get_pixmap(dpi=144, colorspace=fitz_mod.csRGB, alpha=False)
        pr = rp.get_pixmap(dpi=144, colorspace=fitz_mod.csRGB, alpha=False)
        assert (po.width, po.height) == (pr.width, pr.height)
        assert po.samples == pr.samples, f"page {idx} 144-DPI raster differs"


def verify_full_host_and_raw(
    pkt: pathlib.Path, rows: list[dict[str, str]], raw_dir: pathlib.Path
) -> None:
    # Lazy-import external dependencies ONLY in full mode and report versions explicitly.
    try:
        from PIL import Image
        import PIL
    except ImportError as exc:
        raise SystemExit(f"Full mode requires Pillow: {exc}")
    try:
        import fitz
    except ImportError as exc:
        raise SystemExit(f"Full mode requires PyMuPDF (fitz): {exc}")
    print(
        f"[DEPS] Python={sys.version.split()[0]}, Pillow={PIL.__version__}, "
        f"PyMuPDF={fitz.__doc__.splitlines()[0]}"
    )

    repo_root = pkt.parents[2]

    # 1. Committed protected tree identity vs accepted 41cc4554
    head = subprocess.run(
        ["git", "-C", str(repo_root), "rev-parse", "HEAD"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
    crates_tree = subprocess.run(
        ["git", "-C", str(repo_root), "rev-parse", "HEAD:crates"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
    assert crates_tree == EXPECTED_CRATES_TREE, f"HEAD:crates {crates_tree} != {EXPECTED_CRATES_TREE}"
    prot_diff = subprocess.run(
        [
            "git", "-C", str(repo_root), "diff", ACCEPTED_COMMIT, "HEAD", "--",
            "crates", "scripts", "bench", "Cargo.toml", "Cargo.lock", "vendor", ".cargo",
        ],
        capture_output=True, check=True,
    ).stdout
    assert len(prot_diff) == 0, f"non-empty protected diff vs {ACCEPTED_COMMIT}"
    print(f"[PASS] git HEAD={head[:12]} crates={crates_tree[:12]} protected_diff_vs_41cc=0B")

    # 2. In-memory 4-file patch reconstruction (zero disk writes)
    n_rebuilt = verify_patch_in_memory(repo_root, pkt)
    print(f"[PASS] in-memory unified patch reconstruction verified ({n_rebuilt} files, exact postimage SHA-256)")

    # 3. Live host pins (both formats + all 4 executables + frozen helper)
    for label, (path, expected_sha) in PINNED_HOST_FILES.items():
        actual = sha256_file(path)
        assert actual == expected_sha, f"live host pin mismatch for {label}: {actual} != {expected_sha}"
    frozen_sha_expected = (pkt / "commands/frozen/frozen-sha256.txt").read_text().strip().split()[0]
    frozen_actual = sha256_file(raw_dir / "commands/frozen/lrs_vm-paired-pdftex-release")
    assert frozen_actual == frozen_sha_expected
    print("[PASS] live host pins verified (both formats, 4 executables, frozen release helper)")

    # 4. Complete RAW-MANIFEST.sha256 verification
    n_raw = verify_manifest(raw_dir, pkt / "RAW-MANIFEST.sha256", set())
    print(f"[PASS] RAW-MANIFEST.sha256 verified ({n_raw} raw files in {raw_dir})")

    fixture_pins = (
        ("article_source_sha256", "source_sha256", "article.tex"),
        ("loom_png_sha256", "image_sha256", "loom.png"),
        ("embedded_pdf_sha256", "embedded_sha256", "embedded.pdf"),
    )
    summary_pins = dict(re.findall(r"^([a-z_]+_sha256)=([0-9a-f]{64})$",
                                  (pkt / "SOURCE-PINS.txt").read_text(), re.M))
    declared_pins = dict(re.findall(r"^([a-z_]+_sha256)=([0-9a-f]{64})$",
                                   (pkt / "primary/PREDECLARED.txt").read_text(), re.M))
    for summary_key, declared_key, name in fixture_pins:
        actual = sha256_file(raw_dir / "primary/template" / name)
        assert actual == summary_pins[summary_key] == declared_pins[declared_key], (
            f"fixture SHA-256 mismatch for {name}"
        )
    print("[PASS] all three fixture digests match source pins, predeclaration and actual bytes")

    def cas_path(recorded: str, digest: str, kind: str) -> pathlib.Path:
        assert re.fullmatch(r"[0-9a-f]{64}", digest), f"invalid CAS digest: {digest}"
        extension = {"ppm": "ppm", "rgba": "bin"}[kind]
        suffix = pathlib.Path("primary/cas") / kind / f"{digest}.{extension}"
        assert pathlib.Path(recorded) == RAW_RUN_DIR / suffix, f"unexpected CAS path: {recorded}"
        return raw_dir / suffix

    # 5. Independent pixel verification (pure-Python P6 + Pillow PNG) across ALL 9 pairs
    cas_lines = (pkt / "primary/content-address.tsv").read_text().splitlines()[1:]
    assert len(cas_lines) == 9
    seen_rgba: set[str] = set()
    for idx, (row, cline) in enumerate(zip(rows, cas_lines), start=1):
        cols = cline.split("\t")
        a_ppm_path = cas_path(cols[3], cols[2], "ppm")
        b_ppm_path = cas_path(cols[5], cols[4], "ppm")
        a_rgba_path = cas_path(cols[7], cols[6], "rgba")
        b_rgba_path = cas_path(cols[9], cols[8], "rgba")
        clean_png_path = raw_dir / f"primary/clean/pair-{idx:02d}-clean-page2.png"

        wa, ha, rgba_a = parse_p6_pure_python(a_ppm_path.read_bytes())
        wb, hb, rgba_b = parse_p6_pure_python(b_ppm_path.read_bytes())
        assert (wa, ha) == (wb, hb) == (EXPECTED_WIDTH, EXPECTED_HEIGHT)
        assert rgba_a == rgba_b
        assert rgba_a == a_rgba_path.read_bytes() == b_rgba_path.read_bytes()

        with Image.open(clean_png_path) as im:
            assert im.size == (EXPECTED_WIDTH, EXPECTED_HEIGHT)
            clean_rgba = im.convert("RGBA").tobytes()
        assert rgba_a == clean_rgba
        digest = sha256_bytes(rgba_a)
        assert digest == row["a_rgba_sha256"] == row["b_rgba_sha256"]
        seen_rgba.add(digest)
    assert len(seen_rgba) == 9, "all 9 edits must produce distinct page-2 RGBA bitmaps"
    print("[PASS] independent P6 + Pillow PNG pixel verification passed (9/9 pairs exact, 9 distinct bitmaps)")

    # 6. Independent pdfinfo + pdftotext + PyMuPDF strict gate (P0 + all 9 pairs)
    strict_pdf_verify_fitz(
        fitz,
        raw_dir / "primary/oracle0-a/main.pdf",
        raw_dir / "primary/p0-b-main.pdf",
    )
    for idx in range(1, 10):
        pp = f"{idx:02d}"
        marker = f"Selected page two EDITED{idx} text A B a."
        prev_a = raw_dir / f"primary/preview-a/pair-{pp}-a.pdf"
        ora_a = raw_dir / f"primary/oracle-a-edit{idx}/main.pdf"
        b_pdf = raw_dir / f"primary/pdftex-outputs/pair-{pp}-main.pdf"

        info_prev = subprocess.run(
            ["/usr/bin/pdfinfo", str(prev_a)], capture_output=True, text=True, check=True
        ).stdout
        assert re.search(r"^Pages:\s+1$", info_prev, re.M)
        txt_prev = subprocess.run(
            ["/usr/bin/pdftotext", str(prev_a), "-"], capture_output=True, text=True, check=True
        ).stdout
        assert marker in txt_prev and "Ref 1" in txt_prev
        assert "Page one text" not in txt_prev and "Page three text" not in txt_prev

        for full_pdf in (ora_a, b_pdf):
            info_full = subprocess.run(
                ["/usr/bin/pdfinfo", str(full_pdf)], capture_output=True, text=True, check=True
            ).stdout
            assert re.search(r"^Pages:\s+3$", info_full, re.M)
            txt_p2 = subprocess.run(
                ["/usr/bin/pdftotext", "-f", "2", "-l", "2", str(full_pdf), "-"],
                capture_output=True, text=True, check=True,
            ).stdout
            assert marker in txt_p2 and "Ref 1" in txt_p2

        strict_pdf_verify_fitz(fitz, ora_a, b_pdf)
    print("[PASS] independent pdfinfo/pdftotext (27 PDFs) + PyMuPDF strict gate (10/10 pairs) verified")


def main() -> int:
    ap = argparse.ArgumentParser(description="Verify paired latex-rs vs pdfTeX benchmark packet")
    ap.add_argument(
        "--packet-only",
        action="store_true",
        help="Verify self-contained packet contents only (Python stdlib only)",
    )
    ap.add_argument(
        "--raw-dir",
        type=pathlib.Path,
        default=RAW_RUN_DIR,
        help="Path to preserved host-local raw run directory",
    )
    args = ap.parse_args()

    print(f"Verifying packet: {PACKET_DIR} (mode={'packet-only' if args.packet_only else 'full'})")
    rows = verify_packet_contents(PACKET_DIR)
    if not args.packet_only:
        verify_full_host_and_raw(PACKET_DIR, rows, args.raw_dir)
    print("ALL VERIFICATION CHECKS PASSED.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
