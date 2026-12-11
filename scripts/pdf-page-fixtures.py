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
OUT = ROOT / "crates/pdflatex-rs/tests/pdf/assets"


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


def ascii_hex(data: bytes) -> bytes:
    return data.hex().encode() + b">"


def ascii85(data: bytes) -> bytes:
    out = bytearray()
    for start in range(0, len(data), 4):
        chunk = data[start:start + 4]
        count = len(chunk)
        chunk = chunk + b"\0" * (4 - count)
        value = int.from_bytes(chunk, "big")
        if value == 0 and count == 4:
            out += b"z"
            continue
        digits = []
        for _ in range(5):
            digits.append(value % 85)
            value //= 85
        digits.reverse()
        for digit in digits[:count + 1]:
            out.append(digit + 33)
    return bytes(out) + b"~>"


def ascii_hex_odd_whitespace(data: bytes) -> bytes:
    # The final byte is a space (0x20), so dropping the low nibble exercises
    # the source odd-nibble padding; line breaks/spaces exercise whitespace.
    encoded = ascii_hex(data)
    assert encoded.endswith(b"20>")
    encoded = encoded[:-2] + b">"
    return b"\n".join(encoded[i:i + 9] for i in range(0, len(encoded), 9))


def run_length(data: bytes) -> bytes:
    out = bytearray()
    index = 0
    while index < len(data):
        repeat = 1
        while (
            index + repeat < len(data)
            and data[index + repeat] == data[index]
            and repeat < 128
        ):
            repeat += 1
        if repeat >= 3:
            out.append(0x101 - repeat)
            out.append(data[index])
            index += repeat
            continue
        start = index
        while index < len(data):
            repeat = 1
            while (
                index + repeat < len(data)
                and data[index + repeat] == data[index]
                and repeat < 128
            ):
                repeat += 1
            if repeat >= 3 or index - start == 128:
                break
            index += 1
        chunk = data[start:index]
        out.append(len(chunk) - 1)
        out += chunk
    out.append(0x80)
    return bytes(out)


def flate(data: bytes) -> bytes:
    import zlib
    return zlib.compress(data)


def build_objects(objects: list[bytes], version: bytes = b"1.6") -> bytes:
    out = bytearray(b"%PDF-" + version + b"\n%\xe2\xe3\xcf\xd3\n")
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


def build_filters() -> bytes:
    hex_body = b"q 1 0 0 rg 10 10 40 30 re f Q "
    rle_body = b"q 0 1 0 rg 55 10 30 20 re f Q" + b" " * 20
    chain_body = b"q 0 0 1 rg 55 40 30 30 re f Q"
    single_body = b"q 1 0 0 rg 10 45 30 20 re f Q"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 100 80] >>",
        b"<< /Type /Page /Parent 2 0 R /Contents [5 0 R 6 0 R 7 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /Contents 8 0 R >>",
        stream(ascii_hex_odd_whitespace(hex_body), b"/Filter /ASCIIHexDecode"),
        stream(run_length(rle_body), b"/Filter /RunLengthDecode"),
        stream(ascii85(flate(chain_body)), b"/Filter [/ASCII85Decode /FlateDecode] /DecodeParms [null null]"),
        stream(ascii_hex(single_body), b"/Filter /ASCIIHexDecode"),
    ]
    return build_objects(objects)


def build_boxes() -> bytes:
    content = b"q 1 0 0 rg 10 10 40 30 re f Q"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 80] "
        b"/CropBox [-10 -10 120 90] /Contents 7 0 R >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 80] "
        b"/CropBox [-10 10 50 90] /Contents 7 0 R >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [-20 -30 180 70] "
        b"/CropBox [10 10 60 40] /TrimBox [0 0 70 50] "
        b"/ArtBox [-100 -100 50 50] /Contents 7 0 R >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 80] "
        b"/TrimBox [10 10 90 70] /Contents 7 0 R >>",
        stream(content),
    ]
    return build_objects(objects)


def build_negrot() -> bytes:
    content = b"q 1 0 0 rg 10 10 40 30 re f Q"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 "
        b"/MediaBox [0 0 100 80] >>",
        b"<< /Type /Page /Parent 2 0 R /Rotate -90 /Contents 6 0 R >>",
        b"<< /Type /Page /Parent 2 0 R /Rotate 630 /Contents 7 0 R >>",
        b"<< /Type /Page /Parent 2 0 R /Rotate 270 /Contents 8 0 R >>",
        stream(content),
        stream(content),
        stream(content),
    ]
    return build_objects(objects)


def build_pagebox_float() -> bytes:
    """Fractional page boxes for the pdfTeX `float epdf_*` precision port.

    Pages 1/2 share the 237.6 x 158.4 bp box with zero and negative fractional
    origins; 3/4 are the same negative-origin box with equivalent 90/450
    rotations; 5/6 exercise partially and fully clamped fractional CropBoxes;
    7/8 are exactly representable integer/fractional boxes that the narrowing
    must leave unchanged.
    """
    content = b"q 1 0 0 rg 0 0 10 10 re f Q"
    pages = [
        (b"/MediaBox [0 0 237.6 158.4]", b""),
        (b"/MediaBox [-12.3 -4.7 225.3 153.7]", b""),
        (b"/MediaBox [-12.3 -4.7 225.3 153.7] /Rotate 90", b""),
        (b"/MediaBox [-12.3 -4.7 225.3 153.7] /Rotate 450", b""),
        (
            b"/MediaBox [0 0 237.6 158.4] "
            b"/CropBox [-12.3 -4.7 100.1 120.7]",
            b"",
        ),
        (
            b"/MediaBox [0 0 237.6 158.4] "
            b"/CropBox [-50 -50 250 200]",
            b"",
        ),
        (b"/MediaBox [0 0 100 80]", b""),
        (b"/MediaBox [12.5 7.25 112.5 87.25]", b""),
    ]
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] /Count 8 >>",
    ]
    for page, (box, kind) in enumerate(pages):
        objects.append(
            b"<< /Type /Page /Parent 2 0 R /Contents "
            + str(11 + page).encode()
            + b" 0 R "
            + box
            + kind
            + b" >>"
        )
    for _ in pages:
        objects.append(stream(content))
    return build_objects(objects)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "pdf-inherited.pdf").write_bytes(build_inherited())
    (OUT / "pdf-rotations.pdf").write_bytes(build_rotations())
    (OUT / "pdf-filters.pdf").write_bytes(build_filters())
    (OUT / "pdf-boxes.pdf").write_bytes(build_boxes())
    (OUT / "pdf-negrot.pdf").write_bytes(build_negrot())
    (OUT / "pdf-pagebox-float.pdf").write_bytes(build_pagebox_float())
    print("wrote pdf-inherited.pdf, pdf-rotations.pdf, pdf-filters.pdf, pdf-boxes.pdf, pdf-negrot.pdf,")
    print("pdf-pagebox-float.pdf")
    print("pdf-text.pdf is generated once from pdf-text.tex with pinned pdfLaTeX")


if __name__ == "__main__":
    main()
