#!/usr/bin/env python3
"""Regenerate the committed same-FontName Type 1 test asset.

`crates/pdflatex-rs/tests/pdf/assets/boldalias.pfb` is the installed cmbx10.pfb
with only the clear-segment `/FontName /CMBX10` changed to `/FontName /CMR10`
and that PFB segment length updated.  The encrypted program, metrics, widths
and outlines are untouched.  This is test data for the source `fd_tree`
identity gate: two different files may legitimately carry the same
PostScript name.  Tests never run this script and no source PDF is generated
with a patched map.

Usage: scripts/pdf-font-alias-asset.py [cmbx10.pfb]
"""

import pathlib
import shutil
import struct
import subprocess
import sys


def main() -> None:
    if len(sys.argv) > 1:
        source = pathlib.Path(sys.argv[1])
    else:
        kpsewhich = shutil.which("kpsewhich")
        if kpsewhich is None:
            raise SystemExit("pass the cmbx10.pfb path or put kpsewhich on PATH")
        source = pathlib.Path(
            subprocess.check_output([kpsewhich, "cmbx10.pfb"], text=True).strip()
        )
    data = source.read_bytes()
    if data[:2] != b"\x80\x01":
        raise SystemExit(f"{source}: expected a PFB clear segment")
    length = struct.unpack("<I", data[2:6])[0]
    clear = data[6 : 6 + length]
    renamed = clear.replace(b"/FontName /CMBX10", b"/FontName /CMR10")
    if renamed == clear:
        raise SystemExit(f"{source}: /FontName /CMBX10 not found in clear segment")
    target = (
        pathlib.Path(__file__).resolve().parent.parent
        / "crates/pdflatex-rs/tests/pdf/assets/boldalias.pfb"
    )
    target.write_bytes(data[:2] + struct.pack("<I", len(renamed)) + renamed + data[6 + length :])
    print(f"wrote {target} ({target.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
