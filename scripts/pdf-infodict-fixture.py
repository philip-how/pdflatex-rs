#!/usr/bin/env python3
"""Generate the small imported-PDF metadata fixture.

The fixture deliberately mirrors the DenseNet figure's incremental
structure: a stale Info dictionary is stored in an object stream in the
first revision, and a later revision replaces the same object number in a
second object stream.  The final cross-reference stream selects the second
container.  The latest Info dictionary keeps distinct CreationDate/ModDate
values, one direct and one indirect string, plus raw non-ASCII bytes and a
NUL-containing hex string.  No pdfTeX/poppler code is involved.

Usage: scripts/pdf-infodict-fixture.py > /dev/null
"""
from __future__ import annotations

from pathlib import Path


def build() -> bytes:
    out = bytearray(b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n")
    offsets: dict[int, int] = {}

    def start(number: int, body: bytes) -> None:
        offsets[number] = len(out)
        out.extend(f"{number} 0 obj\n".encode())
        out.extend(body)
        out.extend(b"\nendobj\n")

    def stream(number: int, dictionary: bytes, data: bytes) -> None:
        start(number, b"<<" + dictionary + f" /Length {len(data)}>>\nstream\n".encode() + data + b"\nendstream")

    start(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    start(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    start(
        3,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] "
        b"/Resources << >> /Contents 4 0 R >>",
    )
    stream(4, b"", b"q 0 0 1 RG 10 10 80 80 re S Q\n")

    def obj_stm(objects: list[tuple[int, bytes]]) -> bytes:
        body = bytearray()
        index = bytearray()
        for number, data in objects:
            index.extend(f"{number} {len(body)} ".encode())
            body.extend(data)
            body.extend(b" ")
        content = bytes(index) + bytes(body)
        return (
            b"<< /Type /ObjStm /N "
            + str(len(objects)).encode()
            + b" /First "
            + str(len(index)).encode()
            + b" /Length "
            + str(len(content)).encode()
            + b">>\nstream\n"
            + content
            + b"\nendstream"
        )

    stale_info = (
        b"<< /CreationDate (D:20010101000000Z) /ModDate 10 0 R "
        b"/Title (stale revision) >>"
    )
    current_info = (
        b"<< /Author (Philip Howard) "
        b"/CreationDate (D:20010101000000Z) "
        b"/ModDate 10 0 R "
        b"/Subject (caf\\351 direct) "
        b"/Keywords <00ff007f40> "
        b"/Title (Direct \\(paren\\) \\\\ slash) >>"
    )
    start(6, obj_stm([(5, stale_info), (10, b"(D:20010101000000Z)")]))

    def xref(
        entries: dict[int, tuple[int, int, int]],
        prev: int | None,
        number: int,
        numbers: list[int],
    ) -> None:
        width = [1, 4, 2]
        chunks = bytearray()
        for object_number in numbers:
            kind, field2, field3 = entries[object_number]
            chunks.extend(kind.to_bytes(width[0], "big"))
            chunks.extend(field2.to_bytes(width[1], "big"))
            chunks.extend(field3.to_bytes(width[2], "big"))
        ranges: list[tuple[int, int]] = []
        for object_number in numbers:
            if ranges and object_number == ranges[-1][0] + ranges[-1][1]:
                ranges[-1] = (ranges[-1][0], ranges[-1][1] + 1)
            else:
                ranges.append((object_number, 1))
        index = b" ".join(
            f"{start} {count}".encode() for start, count in ranges
        )
        dictionary = (
            b"/Type /XRef /Size "
            + str(max(entries) + 1).encode()
            + b" /Index ["
            + index
            + b"] /W [1 4 2] /Root 1 0 R /Info 5 0 R"
        )
        if prev is not None:
            dictionary += b" /Prev " + str(prev).encode()
        stream(number, dictionary, bytes(chunks))

    first_entries: dict[int, tuple[int, int, int]] = {
        0: (0, 0, 65535),
        1: (1, offsets[1], 0),
        2: (1, offsets[2], 0),
        3: (1, offsets[3], 0),
        4: (1, offsets[4], 0),
        5: (2, 6, 0),
        6: (1, offsets[6], 0),
        7: (1, len(out), 0),
        8: (0, 0, 0),
        9: (0, 0, 0),
        10: (2, 6, 1),
    }
    first_xref_offset = len(out)
    first_entries[7] = (1, first_xref_offset, 0)
    xref(first_entries, None, 7, list(range(11)))
    out.extend(f"startxref\n{first_xref_offset}\n%%EOF\n".encode())

    start(8, obj_stm([(5, current_info), (10, b"(D:20020202000000Z)")]))
    second_entries: dict[int, tuple[int, int, int]] = {
        5: (2, 8, 0),
        8: (1, offsets[8], 0),
        9: (1, len(out), 0),
        10: (2, 8, 1),
    }
    second_xref_offset = len(out)
    second_entries[9] = (1, second_xref_offset, 0)
    xref(second_entries, first_xref_offset, 9, [5, 8, 9, 10])
    out.extend(f"startxref\n{second_xref_offset}\n%%EOF\n".encode())
    return bytes(out)


if __name__ == "__main__":
    path = Path(__file__).resolve().parents[1] / "crates/pdflatex-rs/tests/pdf/assets/pdf-infodict.pdf"
    path.write_bytes(build())
    print(path)
