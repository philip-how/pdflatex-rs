import tempfile
import unittest
from pathlib import Path

import pikepdf

from texbench.compare import compare_pdfs
from texbench.semantics import Envelope


class EnvelopeResourceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def pdf(self, name, *, nforms=9, value=0.5, page_indirect=False,
            pool_indirect=False, content_streams=1, image_bytes=b"image-a",
            change=None):
        """Page -> /Im7 form -> direct pool -> nforms sibling forms.

        The sibling forms omit /Resources and inherit the form's pool, the
        shape that used to enumerate ordered subsets of the siblings.
        """
        path = self.root / name
        pdf = pikepdf.new()
        page = pdf.add_blank_page(page_size=(200, 200))
        contents = [pdf.make_stream(b"") for _ in range(content_streams)]
        page.obj["/Contents"] = (contents[0] if len(contents) == 1
                                 else pdf.make_indirect(pikepdf.Array(contents)))
        siblings = {}
        for index in range(nforms):
            form = pdf.make_stream(b"")
            form.Type = pikepdf.Name.XObject
            form.Subtype = pikepdf.Name.Form
            form.BBox = [0, 0, 10, 10]
            siblings[f"/M{index}"] = form
        image = pdf.make_stream(image_bytes)
        image.Type = pikepdf.Name.XObject
        image.Subtype = pikepdf.Name.Image
        image.Width, image.Height = 1, 1
        image.ColorSpace = pikepdf.Name.DeviceGray
        image.BitsPerComponent = 8
        pool = pikepdf.Dictionary({
            "/XObject": pikepdf.Dictionary({**siblings, "/I1": image}),
            "/ExtGState": pikepdf.Dictionary({
                "/A1": pikepdf.Dictionary({"/Type": pikepdf.Name.ExtGState, "/ca": value})}),
            "/ColorSpace": pikepdf.Dictionary({"/CS1": pikepdf.Name.DeviceRGB}),
        })
        if change:
            change(pool, pdf)
        if pool_indirect:
            pool = pdf.make_indirect(pool)
        outer = pdf.make_stream(b"")
        outer.Type = pikepdf.Name.XObject
        outer.Subtype = pikepdf.Name.Form
        outer.BBox = [0, 0, 10, 10]
        outer.Resources = pool
        resources = pikepdf.Dictionary({"/XObject": pikepdf.Dictionary({"/Im7": outer})})
        if page_indirect:
            resources = pdf.make_indirect(resources)
        page.obj["/Resources"] = resources
        pdf.save(path)
        pdf.close()
        return path

    def compare(self, reference, candidate):
        return compare_pdfs(reference, candidate, self.root / "diff")

    def page(self, path):
        with Envelope(path) as envelope:
            return envelope.page(0), envelope.nodes

    def test_sibling_forms_inheriting_direct_pool_do_not_reenumerate(self):
        path = self.pdf("pool.pdf")
        page, nodes = self.page(path)
        self.assertLess(nodes, 100)
        self.assertEqual(sum("resource_dictionary_back_reference" in form["resources"]
                             for form in page["render_resources"]["forms"][0]["resources"]["forms"]),
                         9)
        result = self.compare(path, path)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])

    def test_direct_and_indirect_resource_packaging_compare_equal(self):
        direct = self.pdf("direct.pdf")
        indirect = self.pdf("indirect.pdf", page_indirect=True, pool_indirect=True)
        with pikepdf.open(direct) as pdf:
            self.assertFalse(pdf.pages[0].Resources.is_indirect)
        with pikepdf.open(indirect) as pdf:
            self.assertTrue(pdf.pages[0].Resources.is_indirect)
        self.assertEqual(self.page(direct)[0], self.page(indirect)[0])
        result = self.compare(direct, indirect)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])

    def test_renumbered_forms_compare_equal(self):
        reference = self.pdf("reference.pdf")
        candidate = self.pdf("candidate.pdf", content_streams=2)
        with pikepdf.open(reference) as pdf:
            reference_gen = pdf.pages[0].Resources.XObject["/Im7"].Resources.XObject["/M0"].objgen
        with pikepdf.open(candidate) as pdf:
            candidate_gen = pdf.pages[0].Resources.XObject["/Im7"].Resources.XObject["/M0"].objgen
        self.assertNotEqual(reference_gen, candidate_gen)
        self.assertEqual(self.page(reference)[0], self.page(candidate)[0])
        result = self.compare(reference, candidate)
        self.assertTrue(result["gate_passed"])
        self.assertTrue(result["target_passed"])

    def test_changed_inherited_resources_are_detected(self):
        def type3(pool, _pdf):
            pool["/Font"] = pikepdf.Dictionary({
                "/F1": pikepdf.Dictionary({
                    "/Type": pikepdf.Name.Font, "/Subtype": pikepdf.Name.Type3,
                    "/FontBBox": [0, 0, 1, 1], "/FontMatrix": [1, 0, 0, 1, 0, 0],
                    "/CharProcs": pikepdf.Dictionary({}),
                    "/Encoding": pikepdf.Dictionary({"/Type": pikepdf.Name.Encoding,
                                                     "/Differences": []}),
                    "/FirstChar": 0, "/LastChar": 0, "/Widths": []})})

        def form_property(pool, _pdf):
            pool["/XObject"]["/M0"]["/Name"] = pikepdf.String("changed")

        changes = {
            "custom resource property": lambda pool, _pdf: pool["/ExtGState"]["/A1"].__setitem__("/ca", 0.6),
            "type3 font": type3,
            "image property": lambda pool, _pdf: pool["/XObject"]["/I1"].__setitem__("/Width", 2),
            "form property": form_property,
        }
        reference = self.page(self.pdf("base.pdf"))[0]
        for name, change in changes.items():
            with self.subTest(name):
                candidate = self.page(self.pdf(f"{name.replace(' ', '-')}.pdf", change=change))[0]
                self.assertNotEqual(reference, candidate)

    def test_executed_recursive_and_missing_forms_are_rejected(self):
        pdf = pikepdf.new()
        page = pdf.add_blank_page(page_size=(200, 200))
        form = pdf.make_stream(b"/M0 Do")
        form.Type, form.Subtype = pikepdf.Name.XObject, pikepdf.Name.Form
        form.BBox = [0, 0, 10, 10]
        page.obj["/Resources"] = pikepdf.Dictionary({
            "/XObject": pikepdf.Dictionary({"/M0": form})})
        page.obj["/Contents"] = pdf.make_stream(b"/M0 Do")
        recursive = self.root / "recursive.pdf"
        pdf.save(recursive)
        pdf.close()
        with Envelope(recursive) as envelope, self.assertRaisesRegex(ValueError, "Recursive form invocation"):
            envelope.page(0)

        pdf = pikepdf.new()
        page = pdf.add_blank_page(page_size=(200, 200))
        page.obj["/Contents"] = pdf.make_stream(b"/Nope Do")
        missing = self.root / "missing.pdf"
        pdf.save(missing)
        pdf.close()
        with Envelope(missing) as envelope, self.assertRaisesRegex(ValueError, "Missing invoked PDF XObject"):
            envelope.page(0)

    def test_instruction_heavy_form_is_fully_counted(self):
        pdf = pikepdf.new()
        page = pdf.add_blank_page(page_size=(200, 200))
        form = pdf.make_stream(b"q\nQ\n" * 1000)
        form.Type, form.Subtype = pikepdf.Name.XObject, pikepdf.Name.Form
        form.BBox = [0, 0, 10, 10]
        resources = pikepdf.Dictionary({"/XObject": pikepdf.Dictionary({"/M0": form})})
        page.obj["/Resources"] = resources
        page.obj["/Contents"] = pdf.make_stream(b"/M0 Do")
        path = self.root / "instructions.pdf"
        pdf.save(path)
        pdf.close()
        with Envelope(path) as envelope:
            envelope.check_form_calls(page, resources)
            self.assertEqual(envelope.nodes, 2001)

    def test_budgets_and_depth_guards_are_unchanged(self):
        path = self.pdf("budget.pdf")
        with Envelope(path) as envelope:
            envelope.nodes = 500_000
            with self.assertRaisesRegex(ValueError, "PDF semantic graph exceeds inspection budget"):
                envelope.canonical(None)
            with pikepdf.open(path) as pdf:
                with self.assertRaisesRegex(ValueError, "Nested PDF forms exceed inspection budget"):
                    envelope.resources(pdf.pages[0].Resources, stack=tuple(range(51)),
                                       owner=("page", (1, 0)))


if __name__ == "__main__":
    unittest.main()
