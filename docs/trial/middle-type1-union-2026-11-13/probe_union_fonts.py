#!/usr/bin/env python3
"""Read-only union font-inventory probe.

Compares the embedded CMEX10/CMSY10 Type 1 subset charsets and the per-page
text-code usage of the union candidate PDF against the immutable reference
PDF for arXiv:2401.02010, and checks the XYATIP `d124` CharString (decrypted
with the font's own lenIV) of the union 01700 candidate against its reference.
No PDF is modified.
"""
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

import pikepdf

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "stage7-font-residual-diagnosis-2026-11-13/probes"))
from rust_parser_mimic import decrypt, parse_cs_section, scan_len_iv  # noqa: E402


def embedded_private(data: bytes):
    i = data.find(b"currentfile eexec")
    if i < 0:
        raise ValueError("no currentfile eexec")
    j = data.find(b"\n", i)
    return decrypt(data[j + 1:], 55665)[4:]


def font_entries(pdf_path: Path):
    pdf = pikepdf.open(pdf_path)
    entries = {}
    for obj in pdf.objects:
        if not isinstance(obj, pikepdf.Dictionary) or str(obj.get("/Type", "")) != "/Font":
            continue
        base = str(obj.get("/BaseFont", ""))
        name = base.split("+", 1)[-1]
        desc = obj.get("/FontDescriptor")
        ff = desc.get("/FontFile") if isinstance(desc, pikepdf.Dictionary) else None
        if ff is None:
            continue
        data = bytes(ff.read_bytes())
        try:
            private = embedded_private(data)
            cs = parse_cs_section(private, b"/CharStrings", False)
            len_iv = scan_len_iv(private)
            iv = len_iv if len_iv is not None else 4
            glyphs = {e["name"].decode("latin1"): decrypt(e["data"], 4330)[iv:]
                      for e in cs if e is not None}
        except Exception:
            glyphs = {}
        entries[name] = {"basefont": base, "charset": sorted(glyphs),
                         "glyphs": glyphs,
                         "fontfile_sha256": hashlib.sha256(data).hexdigest()}
    usage = {}
    for page in pdf.pages:
        resources = page.get("/Resources")
        if resources is None or "/Font" not in resources:
            continue
        fonts = {str(k): str(v.get("/BaseFont", "")).split("+", 1)[-1]
                 for k, v in resources["/Font"].items()}
        current = None
        for inst in pikepdf.parse_content_stream(page):
            op = str(inst.operator)
            operands = inst.operands
            if op == "Tf" and len(operands) >= 2:
                current = str(operands[0])
            elif op in ("Tj", "'", '"') and current is not None:
                value = operands[-1]
                if isinstance(value, pikepdf.String):
                    for byte in bytes(value):
                        usage.setdefault(fonts.get(current, "?"), Counter())[byte] += 1
            elif op == "TJ" and current is not None:
                for element in operands[0]:
                    if isinstance(element, pikepdf.String):
                        for byte in bytes(element):
                            usage.setdefault(fonts.get(current, "?"), Counter())[byte] += 1
    return entries, usage


def scan(path: Path):
    entries, usage = font_entries(path)
    result = {}
    for name in ("CMEX10", "CMSY10", "XYATIP-Medium"):
        matches = [value for key, value in entries.items() if key == name]
        if not matches:
            result[name] = None
            continue
        entry = matches[0]
        counts = usage.get(name, Counter())
        result[name] = {
            "basefont": entry["basefont"],
            "charset": entry["charset"],
            "charset_sha256": hashlib.sha256(
                "\n".join(entry["charset"]).encode()).hexdigest(),
            "fontfile_sha256": entry["fontfile_sha256"],
            "usage": {int(code): count for code, count in sorted(counts.items())},
        }
        if name == "XYATIP-Medium" and "d124" in entry["glyphs"]:
            result[name]["d124_decrypted_sha256"] = hashlib.sha256(
                entry["glyphs"]["d124"]).hexdigest()
            result[name]["d124_decrypted_bytes"] = len(entry["glyphs"]["d124"])
    return result


def main() -> int:
    twenty_ref, twenty_cand, seventeen_ref, seventeen_cand = map(Path, sys.argv[1:5])
    report = {
        "arxiv-2401.02010": {"reference": scan(twenty_ref),
                             "candidate": scan(twenty_cand)},
        "arxiv-2401.01700": {"reference": scan(seventeen_ref),
                             "candidate": scan(seventeen_cand)},
    }
    checks = {}
    for doc in report:
        for name in ("CMEX10", "CMSY10", "XYATIP-Medium"):
            ref = report[doc]["reference"].get(name)
            cand = report[doc]["candidate"].get(name)
            if ref is None and cand is None:
                continue
            if ref is None or cand is None:
                checks[f"{doc}:{name}"] = False
                continue
            same = (ref["charset_sha256"] == cand["charset_sha256"]
                    and ref["usage"] == cand["usage"])
            if name == "XYATIP-Medium":
                same = same and (ref.get("d124_decrypted_sha256")
                                 == cand.get("d124_decrypted_sha256"))
            checks[f"{doc}:{name}"] = same
    report["checks"] = checks
    report["passed"] = all(checks.values())
    print(json.dumps(report, indent=1))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
