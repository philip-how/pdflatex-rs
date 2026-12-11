"""Two-level PDF equality for the pdflatex-rs compatibility profile.

Gate level (PLAN "Compatibility profile", item 1): same page count and media
boxes; same glyphs from the same fonts at the same positions; same paths,
images, links, annotations, outlines and document info except
Producer/Creator/ID/PTEX.*; identical RGB raster at 144 dpi.

Target level (item 2): page content streams identical after decompression and
whitespace normalization.  This is stricter than the gate, so it is reported
separately and never weakens the gate.

Byte equality is informational only: object order, compression, subset tags,
trailer IDs and producer strings are not part of either level.

Position tolerance.  The pinned pdfTeX (3.141592653-2.6-1.40.29) has default
``\\pdfdecimaldigits = 3`` (measured; see README).  Coordinates are written
truncated to 0.001 bp, so an implementation that keeps exact scaled points and
one that reproduces pdfTeX's decimal output can differ by less than one output
quantum in either axis.  We therefore allow one quantum (0.001 bp) per axis.
Nothing larger is hidden: 0.01 bp still fails.
"""

from __future__ import annotations

from collections import Counter
from difflib import SequenceMatcher
import hashlib
import json
import math
from pathlib import Path
from typing import Any

import pymupdf as fitz
from PIL import Image, ImageChops, ImageFilter, ImageStat

from .semantics import Envelope, font_name, font_outline_fingerprint


MAX_DETAILS = 80
MAX_PIXELS = 40_000_000
MAX_PDF_BYTES = 100 * 1024 * 1024

# pdfTeX writes coordinates with \pdfdecimaldigits decimal places.  Default is
# 3 on the pinned distribution (verify with \the\pdfdecimaldigits).
PDF_DECIMAL_DIGITS = 3
POSITION_TOLERANCE_BP = 10 ** -PDF_DECIMAL_DIGITS + 1e-9
FONT_SIZE_DECIMALS = 4
FONT_SIZE_TOLERANCE_BP = 10 ** -FONT_SIZE_DECIMALS + 1e-12

# Retained only as the reported "near" metric; never part of the gate.
NEAR_MEAN_CHANNEL_ERROR = 3.0
NEAR_CHANGED_FRACTION = 0.05

GATE_DPI = 144


def serial(value: Any) -> Any:
    if isinstance(value, bytes):
        return {"sha256": hashlib.sha256(value).hexdigest()}
    if isinstance(value, dict):
        return {str(k): serial(v) for k, v in value.items()}
    if isinstance(value, (list, tuple, fitz.Rect, fitz.Point, fitz.Quad)):
        return [serial(v) for v in value]
    return value


def _number(value: Any) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def close(reference: Any, candidate: Any, tolerance: float = 0.0) -> bool:
    if _number(reference) and _number(candidate):
        if math.isnan(float(reference)) or math.isnan(float(candidate)):
            return math.isnan(float(reference)) and math.isnan(float(candidate))
        return abs(float(reference) - float(candidate)) <= tolerance
    if isinstance(reference, dict) and isinstance(candidate, dict):
        return reference.keys() == candidate.keys() and all(
            close(reference[key], candidate[key], tolerance) for key in reference)
    if isinstance(reference, (list, tuple)) and isinstance(candidate, (list, tuple)):
        return len(reference) == len(candidate) and all(
            close(a, b, tolerance) for a, b in zip(reference, candidate))
    return reference == candidate


def differences(reference: Any, candidate: Any, tolerance: float = 0.0,
                path: str = "", limit: int = 8) -> list[dict]:
    """First structural differences, for actionable diagnostics."""
    found: list[dict] = []

    def walk(a: Any, b: Any, where: str) -> None:
        if len(found) >= limit:
            return
        if _number(a) and _number(b):
            if abs(float(a) - float(b)) > tolerance:
                found.append({"path": where, "reference": a, "candidate": b})
            return
        if isinstance(a, dict) and isinstance(b, dict):
            for key in sorted(set(a) | set(b)):
                if key not in a or key not in b:
                    found.append({"path": f"{where}/{key}", "reference": a.get(key, "<missing>"),
                                  "candidate": b.get(key, "<missing>")})
                else:
                    walk(a[key], b[key], f"{where}/{key}")
            return
        if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
            if len(a) != len(b):
                found.append({"path": f"{where}[length]", "reference": len(a), "candidate": len(b)})
            for index, (x, y) in enumerate(zip(a, b)):
                walk(x, y, f"{where}[{index}]")
            return
        if a != b:
            found.append({"path": where, "reference": a, "candidate": b})

    walk(reference, candidate, path)
    return found


def glyphs(page: fitz.Page) -> list[dict]:
    result = []
    for block in page.get_text("rawdict", sort=False)["blocks"]:
        for line in block.get("lines", []):
            for span in line["spans"]:
                for char in span["chars"]:
                    result.append({
                        "char": char["c"], "origin": list(char["origin"]),
                        "bbox": list(char["bbox"]), "font": font_name(span["font"]),
                        "size": span["size"], "flags": span["flags"],
                        "color": span["color"], "direction": list(line["dir"]),
                    })
    return result


def font_inventory(doc: fitz.Document, page: fitz.Page) -> list[dict]:
    result = []
    for font in page.get_fonts(full=True):
        name, extension, kind, content = doc.extract_font(font[0])
        result.append({"name": font_name(name or font[3]),
                       "type": kind, "extension": extension,
                       "outline_fingerprint": font_outline_fingerprint(content, extension) if content else "unembedded:" + kind})
    return sorted(result, key=lambda x: json.dumps(x, sort_keys=True))


def image_record(doc: fitz.Document, image: dict) -> dict:
    # MuPDF's `size` includes stored/compressed image bytes. Compression is
    # informational under PLAN; decoded digest, geometry and rasters gate it.
    record = {k: serial(v) for k, v in image.items()
              if k not in {"xref", "number", "bbox", "transform", "smask", "size"}}
    record["bbox"] = serial(image.get("bbox"))
    record["transform"] = serial(image.get("transform"))
    smask = image.get("smask")
    if isinstance(smask, int) and smask > 0:
        # The soft-mask xref is object numbering, not identity: hash its pixels.
        try:
            data = doc.extract_image(smask)
            record["smask_sha256"] = hashlib.sha256(data["image"]).hexdigest()
        except Exception:
            record["smask_xref"] = smask
    elif smask not in (None, 0):
        record["smask"] = serial(smask)
    return record


def inspect_page(doc: fitz.Document, page: fitz.Page) -> dict:
    annotations = []
    for annot in page.annots() or []:
        annotations.append(serial({"type": annot.type, "rect": annot.rect,
                                   "info": annot.info, "flags": annot.flags,
                                   "colors": annot.colors, "opacity": annot.opacity,
                                   "vertices": annot.vertices, "border": annot.border}))
    links = [{k: serial(v) for k, v in link.items() if k not in {"xref", "id"}}
             for link in page.get_links()]
    widgets = [{"name": w.field_name, "value": w.field_value, "type": w.field_type,
                "rect": serial(w.rect)} for w in page.widgets() or []]
    images = [image_record(doc, image) for image in page.get_image_info(hashes=True)]
    return {
        "geometry": {"media_box": serial(page.mediabox), "crop_box": serial(page.cropbox),
                     "rotation": page.rotation, "rect": serial(page.rect)},
        "fonts": font_inventory(doc, page),
        "paths": serial(page.get_drawings(extended=True)),
        "images": images,
        "links": links,
        "annotations": annotations,
        "widgets": widgets,
    }


def render(page: fitz.Page, dpi: int) -> Image.Image:
    width, height = page.rect.width * dpi / 72, page.rect.height * dpi / 72
    if width * height > MAX_PIXELS:
        raise ValueError(f"Page render exceeds {MAX_PIXELS} pixels; reduce --dpi")
    pix = page.get_pixmap(dpi=dpi, colorspace=fitz.csRGB, alpha=False, annots=True)
    return Image.frombytes("RGB", (pix.width, pix.height), pix.samples)


def raster_diff(reference: fitz.Page, candidate: fitz.Page, dpi: int, directory: Path) -> dict:
    a, b = render(reference, dpi), render(candidate, dpi)
    size = (max(a.width, b.width), max(a.height, b.height))
    ac, bc = Image.new("RGB", size, "white"), Image.new("RGB", size, "white")
    ac.paste(a, (0, 0))
    bc.paste(b, (0, 0))
    delta = ImageChops.difference(ac, bc)
    # Max over channels: even a one-level change in only blue must fail.
    r, g, blue = delta.split()
    mask = ImageChops.lighter(ImageChops.lighter(r, g), blue).point(lambda x: 255 if x else 0)
    changed = mask.histogram()[255]
    white = Image.new("RGB", size, "white")
    ink_a, ink_b = ImageChops.difference(ac, white), ImageChops.difference(bc, white)
    ink = ImageChops.lighter(ink_a, ink_b)
    ir, ig, ib = ink.split()
    ink_mask = ImageChops.lighter(ImageChops.lighter(ir, ig), ib).point(lambda x: 255 if x else 0)
    foreground = ink_mask.histogram()[255]
    same_size = a.size == b.size
    bbox = mask.getbbox()
    mean_error = sum(ImageStat.Stat(delta).mean) / 3
    changed_fraction = changed / (size[0] * size[1])
    exact = same_size and changed == 0
    near = (same_size and mean_error <= NEAR_MEAN_CHANNEL_ERROR
            and changed_fraction <= NEAR_CHANGED_FRACTION)
    result = {"exact": exact, "near": near, "dpi": dpi,
              "reference_size": list(a.size), "candidate_size": list(b.size),
              "changed_pixels": changed, "total_pixels": size[0] * size[1],
              "changed_fraction": changed_fraction,
              "foreground_union_pixels": foreground,
              "changed_fraction_foreground": changed / foreground if foreground else 0,
              "mean_channel_error": mean_error,
              "bbox_pixels": list(bbox) if bbox else None,
              "bbox_points": [v * 72 / dpi for v in bbox] if bbox else None}
    if not exact:
        directory.mkdir(parents=True, exist_ok=True)
        ac.save(directory / "reference.png")
        bc.save(directory / "candidate.png")
        Image.blend(ac, bc, 0.5).save(directory / "overlay.png")
        # Highlight tiny defects while keeping their page context.
        red = Image.new("RGB", size, (255, 0, 70))
        Image.composite(red, ac.convert("L").convert("RGB"), mask.filter(ImageFilter.MaxFilter(3))).save(directory / "difference.png")
        result["artifacts"] = {name: str(directory / f"{name}.png") for name in
                               ["reference", "candidate", "overlay", "difference"]}
    return result


def compare_glyphs(a: list[dict], b: list[dict]) -> tuple[Counter, list[dict]]:
    counts: Counter = Counter()
    details = []

    def issue(kind: str, **values: Any) -> None:
        counts[kind] += 1
        if len(details) < MAX_DETAILS:
            details.append({"kind": kind, **values})

    sa, sb = "".join(g["char"] for g in a), "".join(g["char"] for g in b)
    for tag, i, j, k, l in SequenceMatcher(None, sa, sb, autojunk=False).get_opcodes():
        if tag != "equal":
            issue("text", operation=tag, reference=sa[i:j][:200], candidate=sb[k:l][:200],
                  reference_index=i, candidate_index=k,
                  bbox=(a[i]["bbox"] if i < len(a) else b[k]["bbox"] if k < len(b) else None),
                  hint="Check missing/incorrect glyphs, macro expansion, ligatures, or text order.")
            continue
        for ga, gb in zip(a[i:j], b[k:l]):
            attrs = {}
            for name in ("font", "flags", "color", "direction"):
                if not close(ga[name], gb[name], 1e-9):
                    attrs[name] = {"reference": ga[name], "candidate": gb[name]}
            if abs(ga["size"] - gb["size"]) > FONT_SIZE_TOLERANCE_BP:
                attrs["size"] = {"reference": ga["size"], "candidate": gb["size"]}
            dx = gb["origin"][0] - ga["origin"][0]
            dy = gb["origin"][1] - ga["origin"][1]
            if abs(dx) > POSITION_TOLERANCE_BP or abs(dy) > POSITION_TOLERANCE_BP:
                attrs["origin"] = {"reference": ga["origin"], "candidate": gb["origin"]}
            if not attrs:
                continue
            if any(name in attrs for name in ("font", "size", "flags", "color", "direction")):
                kind, hint = "glyph_style", "Check font selection, font size, encoding, and color."
            else:
                kind, hint = "glyph_position", "Check glyph metrics, kerning, glue, line breaking, and baseline placement."
            issue(kind, char=ga["char"], bbox=ga["bbox"], differences=attrs,
                  displacement_points=[dx, dy], hint=hint)
    return counts, details


WHITESPACE = b"\x00\t\n\x0c\r "
DELIMITERS = b"()<>[]{}/%"


def _literal_end(data: bytes, start: int) -> int:
    depth, index = 1, start + 1
    while index < len(data):
        char = data[index]
        if char == 0x5C:  # backslash escapes the next byte
            index += 2
            continue
        if char == 0x28:
            depth += 1
        elif char == 0x29:
            depth -= 1
            if depth == 0:
                return index + 1
        index += 1
    return len(data)


def content_tokens(data: bytes) -> list[bytes]:
    """Tokenise a PDF content stream, normalising whitespace and comments.

    Literal/hex strings and inline-image data stay opaque.  Tokens are otherwise
    separated by exactly one space, so equivalent spacing and comments do not
    produce a target-level difference.
    """
    tokens: list[bytes] = []
    index, length = 0, len(data)
    inline = False
    while index < length:
        char = data[index]
        if char in WHITESPACE:
            index += 1
            continue
        if char == 0x25:  # % comment
            end = data.find(b"\n", index)
            index = length if end < 0 else end + 1
            continue
        if char == 0x28:  # ( literal string )
            end = _literal_end(data, index)
            tokens.append(data[index:end])
            index = end
            continue
        if char == 0x3C:  # < hex string > or << dictionary >>
            if index + 1 < length and data[index + 1] == 0x3C:
                tokens.append(b"<<")
                index += 2
                continue
            end = data.find(b">", index + 1)
            end = length if end < 0 else end + 1
            tokens.append(data[index:end])
            index = end
            continue
        if char == 0x3E and index + 1 < length and data[index + 1] == 0x3E:
            tokens.append(b">>")
            index += 2
            continue
        if char in b"[]{}":
            tokens.append(bytes([char]))
            index += 1
            continue
        if char == 0x2F:  # /Name
            end = index + 1
            while end < length and data[end] not in WHITESPACE and data[end] not in DELIMITERS:
                end += 1
            tokens.append(data[index:end])
            index = end
            continue
        end = index
        while end < length and data[end] not in WHITESPACE and data[end] not in DELIMITERS:
            end += 1
        token = data[index:end]
        index = end
        if not token:
            index += 1
            continue
        tokens.append(token)
        if token == b"BI":
            inline = True
        elif token == b"ID" and inline:
            # One whitespace byte follows ID; image data runs to a standalone EI.
            if index < length and data[index] in WHITESPACE:
                index += 1
            scan = index
            while True:
                scan = data.find(b"EI", scan)
                if scan < 0:
                    scan = length
                    break
                before = data[scan - 1] if scan else 0x20
                after = data[scan + 2] if scan + 2 < length else 0x20
                if before in WHITESPACE and after in WHITESPACE:
                    break
                scan += 2
            tokens.append(b"<inline-image:" + hashlib.sha256(data[index:scan]).hexdigest().encode() + b">")
            tokens.append(b"EI")
            index = min(length, scan + 2)
            inline = False
    return tokens


def canonical_content(data: bytes) -> bytes:
    return b" ".join(content_tokens(data))


def page_content(doc: fitz.Document, page: fitz.Page) -> bytes:
    parts = [doc.xref_stream(xref) or b"" for xref in page.get_contents()]
    return canonical_content(b"\n".join(parts))


def first_byte_difference(a: bytes, b: bytes) -> int | None:
    # Chunk the common prefix to avoid a Python loop over megabytes of image data.
    limit = min(len(a), len(b))
    for start in range(0, limit, 65536):
        if a[start:start + 65536] != b[start:start + 65536]:
            for offset in range(start, min(start + 65536, limit)):
                if a[offset] != b[offset]:
                    return offset
    return limit if len(a) != len(b) else None


def _clean_outline(doc: fitz.Document) -> list:
    result = []
    for item in doc.get_toc(simple=False):
        entry = {"level": item[0], "title": item[1], "page": item[2],
                 "destination": serial({k: v for k, v in item[3].items() if k != "xref"})}
        result.append(entry)
    return result


def compare_pdfs(reference: Path, candidate: Path, output: Path, *, dpi: int = GATE_DPI) -> dict:
    if dpi < 36 or dpi > 600:
        raise ValueError("DPI must be between 36 and 600")
    for path in (reference, candidate):
        if path.stat().st_size > MAX_PDF_BYTES:
            raise ValueError("PDF exceeds the 100 MiB inspection limit")
    output.mkdir(parents=True, exist_ok=True)
    a_bytes, b_bytes = reference.read_bytes(), candidate.read_bytes()
    byte_equal = a_bytes == b_bytes
    result = {
        "gate_passed": False, "target_passed": False, "near_passed": False,
        "byte_equal": byte_equal, "dpi": GATE_DPI, "requested_dpi": dpi,
        "position_tolerance_bp": POSITION_TOLERANCE_BP,
        "reference_sha256": hashlib.sha256(a_bytes).hexdigest(),
        "candidate_sha256": hashlib.sha256(b_bytes).hexdigest(),
        "reference_bytes": len(a_bytes), "candidate_bytes": len(b_bytes),
        "first_different_byte": first_byte_difference(a_bytes, b_bytes),
        "issues": [], "pages": [], "target_pages": [],
    }
    # MuPDF caches page/image decode state in the document handle.  Semantic
    # inspection (notably get_image_info(hashes=True), which decodes images for
    # digests) can therefore change a later get_pixmap on that same handle:
    # reproducible as a 16,420-pixel false raster difference on arxiv-2611.14425
    # page 4, independent of PDF bytes.  Keep the inspection handles untouched
    # for rendering: these dedicated handles are opened fresh per comparison and
    # are never passed to inspect_page, glyphs(), page_content() or Envelope.
    with (fitz.open(reference) as a, fitz.open(candidate) as b,
          fitz.open(reference) as render_a, fitz.open(candidate) as render_b):
        for name, doc in (("reference", a), ("candidate", b)):
            if not doc.is_pdf or doc.needs_pass or doc.is_repaired or not len(doc):
                raise ValueError(f"{name}: invalid, encrypted, repaired, or empty PDF")
        result["reference_pages"], result["candidate_pages"] = len(a), len(b)
        with Envelope(reference) as envelope_a, Envelope(candidate) as envelope_b:
            document_a, document_b = envelope_a.document(), envelope_b.document()
            envelope_pages_a = [envelope_a.page(i) for i in range(len(a))]
            envelope_pages_b = [envelope_b.page(i) for i in range(len(b))]
        if document_a != document_b:
            result["issues"].append({"kind": "document_semantics",
                                     "differences": differences(document_a, document_b, limit=6),
                                     "hint": "Check outline destinations/styles, catalog actions, named destinations, attachments, forms, layers, and custom Info (technical Producer/Creator/PTEX.* are exempt)."})
            (output / "reference-document.json").write_text(json.dumps(document_a, indent=2) + "\n")
            (output / "candidate-document.json").write_text(json.dumps(document_b, indent=2) + "\n")
        if len(a) != len(b):
            result["issues"].append({"kind": "page_count", "reference": len(a), "candidate": len(b),
                                     "hint": "Check pagination, floats, missing content, and forced page breaks."})
        # Page labels are descriptive structure, reported with the document.
        if a.get_page_labels() != b.get_page_labels():
            result["issues"].append({"kind": "page_labels", "reference": a.get_page_labels(),
                                     "candidate": b.get_page_labels()})
        for index in range(max(len(a), len(b))):
            number = index + 1
            directory = output / f"page-{number:04d}"
            if index >= min(len(a), len(b)):
                directory.mkdir(parents=True, exist_ok=True)
                side = "reference" if index < len(a) else "candidate"
                render((render_a if side == "reference" else render_b)[index], GATE_DPI).save(
                    directory / f"{side}.png")
                result["pages"].append({"page": number, "missing_from": "candidate" if side == "reference" else "reference"})
                result["target_pages"].append({"page": number, "identical": False, "missing_from": "candidate" if side == "reference" else "reference"})
                continue
            ap, bp = a[index], b[index]
            ag, bg = glyphs(ap), glyphs(bp)
            counts, details = compare_glyphs(ag, bg)
            ai, bi = inspect_page(a, ap), inspect_page(b, bp)
            ai["pdf_envelope"], bi["pdf_envelope"] = envelope_pages_a[index], envelope_pages_b[index]
            for key in ai:
                tolerance = 0.0 if key in {"fonts", "pdf_envelope"} else POSITION_TOLERANCE_BP
                if close(ai[key], bi[key], tolerance):
                    continue
                counts[key] += 1
                if len(details) < MAX_DETAILS:
                    details.append({"kind": key, "hint": {
                        "geometry": "Check paper size, crop boxes, margins, and rotation.",
                        "fonts": "Check embedded font programs, subset selection, and encodings.",
                        "paths": "Check rules, vector figures, strokes, fills, and transformations.",
                        "images": "Check image pixels, image transformations, resolution, and color spaces.",
                        "links": "Check hyperlink destinations and link rectangles.",
                        "annotations": "Check annotation type, contents, appearance, and flags.",
                        "widgets": "Check form-field names, values, types, and rectangles.",
                        "pdf_envelope": "Check page resources, forms, annotations, and non-rendering page keys.",
                    }.get(key, f"Check PDF {key}."),
                                    "reference": ai[key] if key in {"geometry", "fonts"} else "See object snapshots",
                                    "candidate": bi[key] if key in {"geometry", "fonts"} else "See object snapshots",
                                    "differences": differences(ai[key], bi[key], tolerance, limit=4)})
            reference_content, candidate_content = page_content(a, ap), page_content(b, bp)
            target_identical = reference_content == candidate_content
            target_page = {"page": number, "identical": target_identical,
                           "reference_tokens": len(reference_content.split()),
                           "candidate_tokens": len(candidate_content.split())}
            if not target_identical:
                target_page["first_different_byte"] = first_byte_difference(reference_content, candidate_content)
            result["target_pages"].append(target_page)
            raster = raster_diff(render_a[index], render_b[index], GATE_DPI, directory)
            if not raster["exact"]:
                counts["raster"] += 1
            if counts:
                directory.mkdir(parents=True, exist_ok=True)
                for name, data, page in (("reference", ai, ap), ("candidate", bi, bp)):
                    (directory / f"{name}-objects.json").write_text(
                        json.dumps({**data, "glyphs": ag if name == "reference" else bg}, indent=2) + "\n")
            result["pages"].append({"page": number, "counts": dict(counts), "details": details,
                                     "reference_glyphs": len(ag), "candidate_glyphs": len(bg),
                                     "details_truncated": sum(counts.values()) > len(details),
                                     "raster": raster})
        structure = not result["issues"] and all(
            not {k: v for k, v in page.get("counts", {}).items() if k != "raster"}
            for page in result["pages"])
        visual = len(a) == len(b) and all(page.get("raster", {}).get("exact", False)
                                          for page in result["pages"])
        near = len(a) == len(b) and all(page.get("raster", {}).get("near", False)
                                        for page in result["pages"])
        result["visual_exact"] = visual
        result["structure_exact"] = structure
        result["gate_passed"] = visual and structure and len(a) == len(b)
        result["target_passed"] = len(a) == len(b) and bool(result["target_pages"]) and all(
            page.get("identical", False) for page in result["target_pages"])
        result["near_passed"] = near
        result["passed"] = result["gate_passed"]
        if not result["gate_passed"]:
            directory = output / "summary"
            directory.mkdir(parents=True, exist_ok=True)
            (directory / "gate-issues.json").write_text(json.dumps(
                {"issues": result["issues"],
                 "pages": [{"page": p["page"], "counts": p.get("counts", {}),
                            "details": p.get("details", [])} for p in result["pages"]]},
                indent=2) + "\n")
    return result
