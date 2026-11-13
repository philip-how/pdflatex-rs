#!/usr/bin/env python3
"""Write the 435-byte diagnostic PDF with MediaBox [0 0 237.6 158.4].

The media box is the same as the corpus fig/math_ratio.pdf.  The PDF has no
content; only the page box participates in the read_pdf_info path under test.
"""
import sys

objects = [
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 237.6 158.4] "
    b"/Resources << >> /Contents 4 0 R >>",
    b"<< /Length 0 >>\nstream\n\nendstream",
]
out = b"%PDF-1.4\n"
offsets = []
for number, body in enumerate(objects, 1):
    offsets.append(len(out))
    out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
xref = len(out)
out += b"xref\n0 5\n0000000000 65535 f \n"
for offset in offsets:
    out += f"{offset:010d} 00000 n \n".encode()
out += b"trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n"
out += str(xref).encode() + b"\n%%EOF\n"
with open(sys.argv[1], "wb") as handle:
    handle.write(out)
