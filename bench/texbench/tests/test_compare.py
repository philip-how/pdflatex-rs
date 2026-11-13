import json
from pathlib import Path
import tempfile
import unittest
import zlib

from functools import lru_cache

import pikepdf
import pymupdf as fitz
from PIL import Image, ImageChops

from texbench.compare import (canonical_content, compare_pdfs, first_byte_difference,
                              inspect_page, raster_diff, render)


# A small deterministic page with three large /Indexed RGB images.  The 2nd is
# native-sized enough that MuPDF's per-document image cache is exercised: a
# semantic inspection of the same document handle changes its later raster.
STATE_IMAGES = [
    ((8802, 5365), (54.425, 544.698), 0.2723),
    ((12653, 10440), (352.118, 544.894), 0.01634),
    ((12980, 3801), (315.213, 406.66), 0.01877),
]
STATE_SCALES = (0.5, 0.75, 0.5)


def state_palette() -> bytes:
    return bytes(v for i in range(61)
                 for v in ((i * 4) % 256, (i * 7 + 3) % 256, (i * 11 + 5) % 256))


def state_image(w: int, h: int, mutate: bool) -> bytes:
    row = bytes((x * 37 + (x // 7) * 11) % 61 for x in range(w))
    data = bytearray(row * h)
    if mutate:
        band = bytes([60]) * w
        for y in range(h // 3, h // 3 + max(64, h // 8)):
            data[y * w:(y + 1) * w] = band
    return bytes(data)


@lru_cache(maxsize=None)
def state_image_cached(w: int, h: int, mutate: bool) -> bytes:
    return state_image(w, h, mutate)


def state_pdf(root: Path, name: str, *, level: int = 9, mutate: bool = False) -> Path:
    """Deterministic self-contained fixture for inspection/render cache state."""
    pdf = pikepdf.Pdf.new()
    page = pdf.add_blank_page(page_size=(612, 792))
    pal = state_palette()
    pal_stream = pdf.make_stream(zlib.compress(pal, 9))
    pal_stream.Filter = pikepdf.Name.FlateDecode
    content = b"0 g 0 G\n"
    xobjects = {}
    for index, (((w0, h0), (tx, ty), scale), factor) in enumerate(
            zip(STATE_IMAGES, STATE_SCALES)):
        w, h = max(8, round(w0 * factor)), max(8, round(h0 * factor))
        stream = pdf.make_stream(zlib.compress(
            state_image_cached(w, h, mutate and index == 1), level))
        stream.Type = pikepdf.Name.XObject
        stream.Subtype = pikepdf.Name.Image
        stream.Width = w
        stream.Height = h
        stream.ColorSpace = pikepdf.Array([pikepdf.Name.Indexed,
                                           pikepdf.Name.DeviceRGB, 60, pal_stream])
        stream.BitsPerComponent = 8
        stream.Filter = pikepdf.Name.FlateDecode
        xobjects[f"/Im{index + 2}"] = stream
        content += (f"1 0 0 1 {tx} {ty} cm\nq\n{scale} 0 0 {scale} 0 0 cm\nq\n"
                    f"{w} 0 0 {h} 0 0 cm\n/Im{index + 2} Do\nQ\nQ\n"
                    f"0 g 0 G\n1 0 0 1 {-tx} {-ty} cm\n").encode()
    page.Contents = pdf.make_stream(content)
    page.Resources = pikepdf.Dictionary(XObject=pikepdf.Dictionary(xobjects))
    path = root / name
    pdf.save(path, compress_streams=True,
             object_stream_mode=pikepdf.ObjectStreamMode.disable)
    pdf.close()
    return path


class ComparisonTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def pdf(self, name, *, text="Office AV math x=1", x=30, y=40, fontsize=12,
            color=(0, 0, 0), pages=1, width=240, height=140, metadata=None,
            rule=False, uri=None, blank=False, fontname="helv", rotation=0,
            toc=None):
        doc = fitz.open()
        for _ in range(pages):
            page = doc.new_page(width=width, height=height)
            if not blank:
                page.insert_text((x, y), text, fontsize=fontsize, color=color, fontname=fontname)
            if rule:
                page.draw_line((20, 80), (180, 80), width=0.1)
            if uri:
                page.insert_link({"kind": fitz.LINK_URI, "from": fitz.Rect(20, 20, 180, 50), "uri": uri})
            page.set_rotation(rotation)
        if metadata:
            doc.set_metadata(metadata)
        if toc:
            doc.set_toc(toc)
        path = self.root / name
        doc.save(path, no_new_id=True)
        doc.close()
        return path

    def compare(self, a, b, **kwargs):
        return compare_pdfs(a, b, self.root / "diff", **kwargs)

    def test_identical_valid_pdf_passes_both_levels(self):
        a = self.pdf("a.pdf")
        result = self.compare(a, a)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])
        self.assertTrue(result["near_passed"])
        self.assertTrue(result["byte_equal"])
        self.assertTrue(result["visual_exact"])
        self.assertTrue(result["structure_exact"])
        self.assertIsNone(result["first_different_byte"])

    def test_one_output_quantum_is_allowed_but_larger_shift_fails(self):
        # pdfTeX's default \pdfdecimaldigits is 3: one quantum is 0.001 bp.
        allowed = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", x=30.0004))
        self.assertTrue(allowed["gate_passed"])
        rejected = self.compare(self.pdf("a.pdf"), self.pdf("c.pdf", x=30.01))
        self.assertFalse(rejected["gate_passed"])
        self.assertGreater(rejected["pages"][0]["counts"]["glyph_position"], 0)
        self.assertAlmostEqual(rejected["pages"][0]["details"][0]["displacement_points"][0], 0.01, places=3)

    def test_small_shift_has_coordinates_and_artifacts(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", x=30.5))
        self.assertFalse(result["gate_passed"])
        page = result["pages"][0]
        self.assertGreater(page["counts"]["glyph_position"], 0)
        self.assertTrue(page["raster"]["bbox_points"])
        for path in page["raster"]["artifacts"].values():
            self.assertTrue(Path(path).is_file())

    def test_changed_glyph_is_identified(self):
        result = self.compare(self.pdf("a.pdf", text="x+y"), self.pdf("b.pdf", text="x-y"))
        detail = next(d for d in result["pages"][0]["details"] if d["kind"] == "text")
        self.assertEqual((detail["reference"], detail["candidate"]), ("+", "-"))
        self.assertFalse(result["target_passed"])

    def test_font_substitution_detected(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", fontname="cour"))
        self.assertGreater(result["pages"][0]["counts"]["fonts"], 0)
        self.assertGreater(result["pages"][0]["counts"]["glyph_style"], 0)
        self.assertFalse(result["gate_passed"])

    def test_color_change_detected(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", color=(0, 0, 1 / 255)))
        self.assertFalse(result["gate_passed"])
        self.assertGreater(result["pages"][0]["counts"]["glyph_style"], 0)

    def test_font_size_change_detected(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", fontsize=12.01))
        self.assertGreater(result["pages"][0]["counts"]["glyph_style"], 0)

    def test_missing_and_extra_pages_fail(self):
        a, b = self.pdf("a.pdf"), self.pdf("b.pdf", pages=2)
        for reference, candidate, side in [(a, b, "reference"), (b, a, "candidate")]:
            result = self.compare(reference, candidate)
            self.assertFalse(result["gate_passed"])
            self.assertEqual(result["pages"][1]["missing_from"], side)

    def test_missing_page_size_even_when_blank_fails(self):
        result = self.compare(self.pdf("a.pdf", blank=True), self.pdf("b.pdf", blank=True, width=241))
        self.assertFalse(result["gate_passed"])
        self.assertIn("geometry", result["pages"][0]["counts"])

    def test_rotation_is_diagnosed(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", rotation=90))
        self.assertIn("geometry", result["pages"][0]["counts"])

    def test_meaningful_metadata_is_gated(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", metadata={"title": "Changed"}))
        self.assertTrue(result["visual_exact"])
        self.assertFalse(result["gate_passed"])
        self.assertIn("document_semantics", [i["kind"] for i in result["issues"]])

    def test_producer_creator_and_ptex_banner_are_informational(self):
        candidate = self.pdf("b.pdf", metadata={"producer": "Rust Engine", "creator": "Other"})
        result = self.compare(self.pdf("a.pdf"), candidate)
        self.assertFalse(result["byte_equal"])
        self.assertTrue(result["gate_passed"])
        with pikepdf.open(self.pdf("c.pdf")) as doc:
            doc.docinfo["/PTEX.Fullbanner"] = "different banner"
            doc.save(self.root / "banner.pdf")
        banner = self.compare(self.pdf("a.pdf"), self.root / "banner.pdf")
        self.assertTrue(banner["gate_passed"])

    def test_creation_date_is_gated(self):
        result = self.compare(self.pdf("a.pdf", metadata={"creationDate": "D:20260101000000Z"}),
                              self.pdf("b.pdf", metadata={"creationDate": "D:20260202000000Z"}))
        self.assertFalse(result["gate_passed"])

    def test_invisible_link_change_fails(self):
        result = self.compare(self.pdf("a.pdf", uri="https://example.com/a"),
                              self.pdf("b.pdf", uri="https://example.com/b"))
        self.assertTrue(result["visual_exact"])
        self.assertIn("links", result["pages"][0]["counts"])
        self.assertFalse(result["gate_passed"])
        # Links are annotations, not page content.
        self.assertTrue(result["target_passed"])

    def test_annotation_change_fails(self):
        a = self.pdf("a.pdf")
        b = self.pdf("b.pdf")
        with fitz.open(b) as doc:
            doc[0].add_text_annot((20, 60), "note")
            doc.save(self.root / "annotated.pdf", no_new_id=True)
        result = self.compare(a, self.root / "annotated.pdf")
        self.assertFalse(result["gate_passed"])
        self.assertGreater(result["pages"][0]["counts"]["annotations"] + result["pages"][0]["counts"]["pdf_envelope"], 0)

    def test_outline_is_gated_but_not_page_content(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", toc=[[1, "Section", 1]]))
        self.assertFalse(result["gate_passed"])
        self.assertTrue(result["target_passed"])
        self.assertIn("document_semantics", [i["kind"] for i in result["issues"]])

    def test_vector_rule_is_identified(self):
        result = self.compare(self.pdf("a.pdf"), self.pdf("b.pdf", rule=True))
        self.assertIn("paths", result["pages"][0]["counts"])
        self.assertIn("raster", result["pages"][0]["counts"])

    def test_one_channel_one_level_one_pixel_fails_gate_but_is_near(self):
        paths = []
        for name, pixel in [("a.pdf", (255, 255, 255)), ("b.pdf", (255, 255, 254))]:
            image = Image.new("RGB", (10, 10), "white")
            image.putpixel((5, 5), pixel)
            image_path = self.root / (name + ".png")
            image.save(image_path)
            doc = fitz.open()
            page = doc.new_page(width=10, height=10)
            page.insert_image(page.rect, filename=str(image_path))
            path = self.root / name
            doc.save(path, no_new_id=True)
            doc.close()
            paths.append(path)
        result = self.compare(*paths, dpi=144)
        self.assertFalse(result["gate_passed"])
        self.assertTrue(result["pages"][0]["raster"]["near"])
        self.assertGreater(result["pages"][0]["raster"]["changed_pixels"], 0)
        self.assertIn("images", result["pages"][0]["counts"])

    def test_image_compression_only_difference_passes_gate_and_target(self):
        pixels = bytes(i % 256 for i in range(256 * 256 * 3))
        doc = fitz.open()
        page = doc.new_page(width=256, height=256)
        page.insert_image(page.rect, pixmap=fitz.Pixmap(fitz.csRGB, 256, 256, pixels, False))
        base = self.root / "base.pdf"
        doc.save(base)
        doc.close()
        paths = []
        sizes = []
        for level in (0, 9):
            path = self.root / f"compressed-{level}.pdf"
            with pikepdf.open(base) as pdf:
                image = next(value for _, value in pdf.pages[0].Resources.XObject.items())
                image.write(zlib.compress(pixels, level), filter=pikepdf.Name.FlateDecode)
                pdf.save(path, compress_streams=True, recompress_flate=False)
            with fitz.open(path) as pdf:
                sizes.append(pdf[0].get_image_info(hashes=True)[0]["size"])
            paths.append(path)
        self.assertNotEqual(sizes[0], sizes[1], "control must change stored image size")
        result = self.compare(*paths)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])
        self.assertTrue(result["visual_exact"])

    def test_raster_is_independent_of_inspection_cache_and_order(self):
        a = state_pdf(self.root, "state-a.pdf", level=6)
        b = state_pdf(self.root, "state-b.pdf", level=9)
        # Baseline false failure: inspecting this document's own handle changes
        # the next render of the same bytes (the 14425 mechanism).
        with fitz.open(a) as doc:
            before = render(doc[0], 144)
            inspect_page(doc, doc[0])
            after = render(doc[0], 144)
        changed = ImageChops.difference(before, after).convert("L")
        self.assertIsNotNone(changed.getbbox())
        self.assertGreater(changed.point(lambda x: 255 if x else 0).histogram()[255], 0)

        # Fixed comparer: fresh uninspected render handles, so self, packaging,
        # reference/candidate swap and repeated comparisons stay pixel-exact,
        # even with a separately inspected document handle still open.
        for reference, candidate in ((a, a), (a, b), (b, a), (a, b)):
            with fitz.open(a) as polluted:
                polluted[0].get_image_info(hashes=True)
                result = self.compare(reference, candidate)
            self.assertTrue(result["gate_passed"])
            self.assertTrue(result["target_passed"])
            self.assertTrue(result["visual_exact"])
            self.assertTrue(result["pages"][0]["raster"]["exact"])
            self.assertEqual(result["pages"][0]["raster"]["changed_pixels"], 0)

    def test_raster_isolation_keeps_real_image_changes_failing(self):
        base = state_pdf(self.root, "state-base.pdf")
        changed = state_pdf(self.root, "state-changed.pdf", mutate=True)
        result = self.compare(base, changed)
        self.assertFalse(result["gate_passed"])
        self.assertFalse(result["pages"][0]["raster"]["exact"])
        self.assertGreater(result["pages"][0]["raster"]["changed_pixels"], 0)
        self.assertGreater(result["pages"][0]["counts"].get("images", 0), 0)

        # A non-pixel image property must still fail the semantic envelope.
        property_path = self.root / "state-interpolate.pdf"
        with pikepdf.open(base) as pdf:
            for _, image in pdf.pages[0].Resources.XObject.items():
                image.Interpolate = True
                break
            pdf.save(property_path, compress_streams=True)
        property_result = self.compare(base, property_path)
        self.assertFalse(property_result["gate_passed"])
        self.assertGreater(sum(property_result["pages"][0]["counts"].values()), 0)

    def test_serialization_only_difference_passes_gate_and_target(self):
        a = self.pdf("a.pdf")
        b = self.root / "b.pdf"
        b.write_bytes(a.read_bytes() + b"\n% harmless trailing comment\n")
        result = self.compare(a, b)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])
        self.assertFalse(result["byte_equal"])

    def test_content_stream_whitespace_is_normalised_for_target(self):
        a = self.pdf("a.pdf")
        b = self.root / "b.pdf"
        with fitz.open(a) as doc:
            page = doc[0]
            stream = doc.xref_stream(page.get_contents()[0])
            doc.update_stream(page.get_contents()[0], b"  \n\t" + stream.replace(b" ", b"   ") + b" \n")
            doc.save(b, no_new_id=True)
        result = self.compare(a, b)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])
        self.assertFalse(result["byte_equal"])

    def test_changed_content_stream_fails_target(self):
        a = self.pdf("a.pdf")
        b = self.root / "b.pdf"
        with fitz.open(a) as doc:
            page = doc[0]
            xref = page.get_contents()[0]
            stream = doc.xref_stream(xref)
            self.assertIn(b"30 100 Tm", stream.replace(b"\n", b" "))
            doc.update_stream(xref, stream.replace(b"30 100 Tm", b"30 100.0001 Tm"))
            doc.save(b, no_new_id=True)
        result = self.compare(a, b)
        self.assertTrue(result["gate_passed"])
        self.assertFalse(result["target_passed"])

    def test_canonical_content_preserves_strings_and_normalises_spacing(self):
        self.assertEqual(canonical_content(b"BT\n /F1  12 Tf\n(a  b) Tj\nET"),
                         canonical_content(b"BT /F1 12 Tf (a  b) Tj ET"))
        self.assertNotEqual(canonical_content(b"(a b) Tj"), canonical_content(b"(a  b) Tj"))
        self.assertEqual(canonical_content(b"% comment\n(a) Tj"), canonical_content(b"(a) Tj"))

    def test_malformed_identical_input_cannot_pass(self):
        path = self.root / "broken.pdf"
        path.write_bytes(b"not a pdf")
        with self.assertRaises(Exception):
            self.compare(path, path)

    def test_encrypted_pdf_cannot_pass(self):
        a = self.pdf("a.pdf")
        encrypted = self.root / "encrypted.pdf"
        with fitz.open(a) as doc:
            doc.save(encrypted, encryption=fitz.PDF_ENCRYPT_AES_256, user_pw="secret")
        with self.assertRaisesRegex(ValueError, "encrypted"):
            self.compare(encrypted, encrypted)

    def test_resource_guard_and_invalid_dpi(self):
        path = self.pdf("a.pdf", width=10000, height=10000, blank=True)
        with self.assertRaisesRegex(ValueError, "pixels"):
            self.compare(path, path)
        with self.assertRaisesRegex(ValueError, "DPI"):
            self.compare(path, path, dpi=0)

    def test_first_byte_offset_at_chunk_boundary_and_prefix(self):
        a = b"a" * 70000
        self.assertEqual(first_byte_difference(a, a[:65536] + b"b" + a[65537:]), 65536)
        self.assertEqual(first_byte_difference(a, a + b"b"), 70000)
        self.assertIsNone(first_byte_difference(a, a))


if __name__ == "__main__":
    unittest.main()
