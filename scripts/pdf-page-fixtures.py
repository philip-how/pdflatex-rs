#!/usr/bin/env python3
"""Generate the mechanical PDF-page inclusion fixtures.

`pdf-inherited.pdf` is written byte-by-byte below.  It pins the page-tree
attributes that native inclusion must inherit (MediaBox, CropBox, Resources,
Rotate), a negative page-box origin, a named destination, a nested Form
XObject, an ExtGState transparency resource and a page Group.

`pdf-text.pdf` is generated once by the test-only pinned pdfLaTeX from
`pdf-text.tex`; it uses xref/object streams and embeds real Type1 fonts with
their CMaps.  Neither script is a production renderer.
"""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates/lrs-vm/tests/pdf/assets"


def stream(body: bytes, extra: bytes = b"") -> bytes:
    return (
        b"<< /Length "
        + str(len(body)).encode()
        + (b" " + extra if extra else b"")
        + b" >>\nstream\n"
        + body
        + b"\nendstream"
    )


def build_inherited() -> bytes:
    page1 = b"q /GS1 gs 0 0 40 20 re f Q q 1 0 0 1 50 10 cm /Fm1 Do Q BT /F1 12 Tf 0 40 Td (Inherited one) Tj ET"
    page2a = b"BT /F1 12 Tf 10 10 Td (Page two) Tj ET"
    page2b = b"0 0 8 8 re f"
    form = b"0 0 10 10 re f BT /F1 6 Tf 0 12 Td (Fm) Tj ET"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R /Names << /Dests 13 0 R >> /Dests 12 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 "
        b"/MediaBox [-20 -30 180 70] /CropBox [-10 -20 170 60] "
        b"/Resources << /Font << /F1 6 0 R >> /XObject << /Fm1 7 0 R >> "
        b"/ExtGState << /GS1 8 0 R >> >> /Rotate 90 >>",
        b"<< /Type /Page /Parent 2 0 R /Contents 9 0 R "
        b"/Group << /S /Transparency /CS /DeviceRGB /I true >> >>",
        b"<< /Type /Page /Parent 2 0 R /Contents [10 0 R 11 0 R] /Rotate 270 /UserUnit 2 >>",
        b"<< /Unused true >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        b"<< /Type /XObject /Subtype /Form /FormType 1 /BBox [0 0 20 20] "
        b"/Resources << /Font << /F1 6 0 R >> >> /Length "
        + str(len(form)).encode()
        + b" >>\nstream\n"
        + form
        + b"\nendstream",
        b"<< /Type /ExtGState /ca 0.5 /CA 0.5 >>",
        stream(page1),
        stream(page2a),
        stream(page2b),
        b"<< /Second [4 0 R /Fit] >>",
        b"<< /Names [(Second) [4 0 R /Fit]] >>",
    ]
    out = bytearray(b"%PDF-1.6\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += (
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\n"
        f"startxref\n{xref}\n%%EOF\n"
    ).encode()
    return bytes(out)


def build_rotations() -> bytes:
    content = b"q 1 0 0 1 10 20 cm 0 0 10 10 re f Q"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 "
        b"/MediaBox [-30 -40 170 60] >>",
    ]
    for page, rotate in enumerate([0, 90, 180, 270], 1):
        objects.append(
            b"<< /Type /Page /Parent 2 0 R /Contents "
            + str(6 + page).encode()
            + b" 0 R /Rotate "
            + str(rotate).encode()
            + b" >>"
        )
    for _ in range(4):
        objects.append(stream(content))
    out = bytearray(b"%PDF-1.6\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += (
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\n"
        f"startxref\n{xref}\n%%EOF\n"
    ).encode()
    return bytes(out)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "pdf-inherited.pdf").write_bytes(build_inherited())
    (OUT / "pdf-rotations.pdf").write_bytes(build_rotations())
    print("wrote pdf-inherited.pdf and pdf-rotations.pdf")
    print("pdf-text.pdf is generated once from pdf-text.tex with pinned pdfLaTeX")


if __name__ == "__main__":
    main()
