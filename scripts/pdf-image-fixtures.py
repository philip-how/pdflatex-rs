#!/usr/bin/env python3
"""Generate the tiny mechanical PNG/JPEG fixtures used by the image gates.

No external image is downloaded and no AI image is generated: every pixel is
listed below.  PNG files are written byte-by-byte (including optional Adam7
interlacing) so the committed fixtures are reproducible; the JPEG files use
Pillow's deterministic encoder only as a one-time fixture generator.
"""

import struct
import zlib
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates/pdflatex-rs/tests/pdf/assets"


def chunk(kind: bytes, body: bytes) -> bytes:
    return (
        struct.pack(">I", len(body))
        + kind
        + body
        + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
    )


def pack_row(samples, bit_depth):
    if bit_depth == 8:
        return bytes(samples)
    if bit_depth == 16:
        out = bytearray()
        for s in samples:
            out += struct.pack(">H", s)
        return bytes(out)
    out = bytearray()
    acc = 0
    bits = 0
    for s in samples:
        acc = (acc << bit_depth) | s
        bits += bit_depth
        if bits == 8:
            out.append(acc)
            acc = 0
            bits = 0
    if bits:
        out.append(acc << (8 - bits))
    return bytes(out)


ADAM7 = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
]


def png(
    name,
    width,
    height,
    bit_depth,
    color_type,
    rows,
    *,
    palette=None,
    trns=None,
    gamma=None,
    phys=None,
    interlace=False,
):
    """rows[y][x] is a tuple of channels (palette is the index)."""
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color_type]
    assert all(len(p) == channels for row in rows for p in row)
    raw = bytearray()
    if not interlace:
        for row in rows:
            flat = [v for px in row for v in px]
            raw.append(0)
            raw += pack_row(flat, bit_depth)
    else:
        for x0, y0, dx, dy in ADAM7:
            pass_rows = []
            for y in range(y0, height, dy):
                pass_rows.append([rows[y][x] for x in range(x0, width, dx)])
            for row in pass_rows:
                if not row:
                    continue
                flat = [v for px in row for v in px]
                raw.append(0)
                raw += pack_row(flat, bit_depth)
    ihdr = struct.pack(
        ">IIBBBBB", width, height, bit_depth, color_type, 0, 0, 1 if interlace else 0
    )
    data = bytearray(b"\x89PNG\r\n\x1A\n")
    data += chunk(b"IHDR", ihdr)
    if gamma is not None:
        data += chunk(b"gAMA", struct.pack(">I", gamma))
    if phys is not None:
        x, y, unit = phys
        data += chunk(b"pHYs", struct.pack(">IIB", x, y, unit))
    if palette is not None:
        data += chunk(b"PLTE", b"".join(bytes(c) for c in palette))
    if trns is not None:
        data += chunk(b"tRNS", bytes(trns))
    data += chunk(b"IDAT", zlib.compress(bytes(raw), 9))
    data += chunk(b"IEND", b"")
    (OUT / name).write_bytes(bytes(data))


def jpeg(name, mode, size, pixels=None, dpi=None, progressive=False):
    im = Image.new(mode, size)
    if pixels is not None:
        im.putdata(pixels)
    kwargs = {"quality": 90}
    if dpi is not None:
        kwargs["dpi"] = dpi
    if progressive:
        kwargs["progressive"] = True
    im.save(OUT / name, **kwargs)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    # Copy path: 8-bit grey, no colour metadata, non-interlaced.
    png(
        "gray8.png",
        2,
        2,
        8,
        0,
        [[(0,), (85,)], [(170,), (255,)]],
    )
    # Decode path: gAMA 0.45455 forces write_png away from copy_png.
    png(
        "rgb8.png",
        3,
        2,
        8,
        2,
        [
            [(255, 0, 0), (0, 255, 0), (0, 0, 255)],
            [(10, 20, 30), (40, 50, 60), (70, 80, 90)],
        ],
        gamma=45455,
    )
    png(
        "rgba8.png",
        2,
        2,
        8,
        6,
        [
            [(255, 0, 0, 0), (0, 255, 0, 85)],
            [(0, 0, 255, 170), (128, 64, 32, 255)],
        ],
    )
    png(
        "gray1.png",
        8,
        2,
        1,
        0,
        [[(1,), (0,), (1,), (1,), (0,), (0,), (1,), (0,)]
         for _ in range(2)],
    )
    png(
        "palette8.png",
        2,
        2,
        8,
        3,
        [[(0,), (1,)], [(2,), (3,)]],
        palette=[(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)],
    )
    png(
        "palette2.png",
        4,
        2,
        2,
        3,
        [
            [(0,), (1,), (2,), (3,)],
            [(3,), (2,), (1,), (0,)],
        ],
        palette=[(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)],
    )
    png(
        "palette_trns.png",
        2,
        2,
        8,
        3,
        [[(0,), (1,)], [(2,), (3,)]],
        palette=[(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)],
        trns=[0, 85, 170, 255],
    )
    png(
        "gray1_trns.png",
        4,
        2,
        1,
        0,
        [
            [(0,), (1,), (0,), (1,)],
            [(1,), (1,), (0,), (0,)],
        ],
        trns=struct.pack(">H", 1),
    )
    png(
        "rgb_trns.png",
        2,
        2,
        8,
        2,
        [
            [(255, 0, 0), (0, 255, 0)],
            [(0, 0, 255), (255, 255, 0)],
        ],
        trns=struct.pack(">HHH", 0, 255, 0),
    )
    png(
        "rgb16.png",
        2,
        2,
        16,
        2,
        [
            [(65535, 0, 0), (0, 65535, 0)],
            [(0, 0, 65535), (32768, 16384, 8192)],
        ],
    )
    png(
        "rgba16.png",
        2,
        2,
        16,
        6,
        [
            [(65535, 0, 0, 0), (0, 65535, 0, 21845)],
            [(0, 0, 65535, 43690), (32768, 16384, 8192, 65535)],
        ],
    )
    png(
        "interlaced_rgb8.png",
        5,
        5,
        8,
        2,
        [
            [((x * 40) % 256, (y * 50) % 256, (x * 20 + y * 10) % 256) for x in range(5)]
            for y in range(5)
        ],
        interlace=True,
    )
    png(
        "res72.png",
        4,
        2,
        8,
        2,
        [[(255, 0, 0)] * 4, [(0, 0, 255)] * 4],
        phys=(2835, 2835, 1),
    )
    png(
        "res_aniso.png",
        4,
        2,
        8,
        2,
        [[(255, 0, 0)] * 4, [(0, 0, 255)] * 4],
        phys=(2835, 5669, 1),
    )

    # JPEG fixtures.
    jpeg(
        "gray.jpg",
        "L",
        (8, 8),
        [(x * 31 + y * 17) % 256 for y in range(8) for x in range(8)],
    )
    jpeg(
        "rgb.jpg",
        "RGB",
        (8, 8),
        [((x * 31) % 256, (y * 31) % 256, ((x + y) * 15) % 256)
         for y in range(8) for x in range(8)],
    )
    jpeg(
        "cmyk.jpg",
        "CMYK",
        (8, 8),
        [((x * 30) % 256, (y * 30) % 256, ((x + y) * 15) % 256, 0)
         for y in range(8) for x in range(8)],
    )
    jpeg("res144.jpg", "RGB", (8, 8), dpi=(144, 144))
    jpeg("progressive.jpg", "RGB", (8, 8), progressive=True)

    # Exif APP1 (first marker) with 96x96 dpi resolution tags, wrapped around
    # the mechanically generated grey JPEG.  Built as little-endian TIFF.
    base = bytearray((OUT / "gray.jpg").read_bytes())
    tiff = bytearray(b"II\x2a\x00\x08\x00\x00\x00")
    tiff += struct.pack("<H", 3)
    tiff += struct.pack("<HHII", 0x011A, 5, 1, 50)
    tiff += struct.pack("<HHII", 0x011B, 5, 1, 58)
    tiff += struct.pack("<HHII", 0x0128, 3, 1, 2)
    tiff += struct.pack("<I", 0)
    tiff += struct.pack("<II", 96, 1)
    tiff += struct.pack("<II", 96, 1)
    payload = b"Exif\x00\x00" + bytes(tiff)
    app1 = b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload
    (OUT / "exif96.jpg").write_bytes(bytes(base[:2]) + app1 + bytes(base[2:]))

    # Negative fixtures: an unsupported PDF header, an unsupported JBIG2
    # magic, a sub-header PNG and a truncated JPEG.
    (OUT / "page.pdf").write_bytes(b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n")
    (OUT / "jbig2.jb2").write_bytes(b"\x97\x4A\x42\x32\x0D\x0A\x1A\x0A")
    (OUT / "corrupt.png").write_bytes(b"\x89PNG")
    (OUT / "truncated.jpg").write_bytes((OUT / "rgb.jpg").read_bytes()[:16])
    bad_crc = bytearray((OUT / "gray8.png").read_bytes())
    bad_crc[29] ^= 0xFF  # first byte of the IHDR CRC
    (OUT / "crcbad.png").write_bytes(bytes(bad_crc))


if __name__ == "__main__":
    main()
