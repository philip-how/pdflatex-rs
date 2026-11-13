"""Conservative PDF semantics independent of object numbers and compression.

We compare interpreted page content elsewhere. This module closes the envelope:
printing boxes, full destinations, actions, attachments, forms, optional content,
and other reachable catalog/page properties. Unknown structures are compared,
not silently discarded. Parser repairs, excessive graphs and decoding errors fail.
"""

from __future__ import annotations

from decimal import Decimal
from fractions import Fraction
from functools import lru_cache
import hashlib
import io
import json
import re
import xml.etree.ElementTree as ET

from fontTools.cffLib import CFFFontSet
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.t1Lib import T1Font
from fontTools.ttLib import TTFont
import pikepdf

# The plan exempts only technical provenance, not user-visible dates.  The
# harness fixes SOURCE_DATE_EPOCH, so CreationDate/ModDate must still agree.
IGNORED_METADATA = frozenset({"producer", "creator", "format"})


def font_name(name: str) -> str:
    return re.sub(r"^[A-Z]{6}\+", "", name)


def metadata(data: dict) -> dict:
    return {k: v for k, v in data.items() if k not in IGNORED_METADATA and v not in {None, ""}}


def xml_metadata(text: str) -> str:
    if not text.strip():
        return ""
    root = ET.fromstring(text)
    ignored = {
        "{http://ns.adobe.com/pdf/1.3/}Producer",
        "{http://ns.adobe.com/xap/1.0/}CreatorTool",
        "{http://ns.adobe.com/xap/1.0/}CreateDate",
        "{http://ns.adobe.com/xap/1.0/}ModifyDate",
        "{http://ns.adobe.com/xap/1.0/}MetadataDate",
        "{http://ns.adobe.com/xap/1.0/mm/}DocumentID",
        "{http://ns.adobe.com/xap/1.0/mm/}InstanceID",
    }
    for element in root.iter():
        for child in list(element):
            if child.tag in ignored:
                element.remove(child)
        for key in list(element.attrib):
            if key in ignored:
                del element.attrib[key]
        about = "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}about"
        if element.attrib.get(about) == "":
            del element.attrib[about]
    containers = {"{http://www.w3.org/1999/02/22-rdf-syntax-ns#}RDF",
                  "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}Description",
                  "{adobe:ns:meta/}xmpmeta"}
    for element in reversed(list(root.iter())):
        for child in list(element):
            if child.tag in containers and not list(child) and not child.attrib and not (child.text or "").strip():
                element.remove(child)
    if root.tag in containers and not list(root) and not root.attrib and not (root.text or "").strip():
        return ""
    return ET.canonicalize(ET.tostring(root, encoding="unicode"), strip_text=True, rewrite_prefixes=True)


def _number(value) -> str:
    number = Decimal(str(value))
    if not number.is_finite():
        raise ValueError("Nonfinite PDF number")
    return str(number.normalize()) if number else "0"


def _resource_identity(resources, owner, key="/Resources"):
    """Stable traversal identity for one resource dictionary.

    Indirect dictionaries use their source object identity. A direct dictionary
    has no source object number, so the owning indirect object and key identify
    it. These tuples only guard traversal within one inspection; they are never
    returned in the compared envelope.
    """
    if isinstance(resources, pikepdf.Object) and resources.is_indirect:
        return ("indirect", resources.objgen)
    if owner is None:
        raise ValueError("Direct PDF resource dictionary has no owner")
    return ("direct", owner, key)


class Envelope:
    def __init__(self, path):
        self.pdf = pikepdf.open(path, attempt_recovery=False)
        self.pages = {page.obj.objgen: i for i, page in enumerate(self.pdf.pages)}
        self.nodes = 0
        warnings = [
            w for w in self.pdf.check_pdf_syntax()
            if "duplicated key /Group" not in w
        ]
        if warnings:
            self.pdf.close()
            raise ValueError("PDF syntax warnings: " + "; ".join(warnings[:5]))

    def close(self):
        self.pdf.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def canonical(self, obj, stack=(), *, omit=frozenset()):
        self.nodes += 1
        if self.nodes > 500_000 or len(stack) > 100:
            raise ValueError("PDF semantic graph exceeds inspection budget")
        if obj is None or isinstance(obj, (bool, int, float, Decimal)):
            return {"number": _number(obj)} if not isinstance(obj, (bool, type(None))) else obj
        if isinstance(obj, pikepdf.Object) and obj.is_indirect:
            identity = obj.objgen
            if identity in self.pages:
                return {"page": self.pages[identity]}
            if identity in stack:
                return {"cycle_to_ancestor": len(stack) - stack.index(identity)}
            stack = (*stack, identity)
        if isinstance(obj, pikepdf.Stream):
            # Decode compression/filter differences, but preserve all semantics.
            data = obj.read_bytes()
            return {"stream_sha256": hashlib.sha256(data).hexdigest(),
                    "dictionary": self.canonical(obj.stream_dict, stack,
                                                 omit={"/Length", "/Filter", "/DecodeParms"})}
        if isinstance(obj, pikepdf.Dictionary):
            return {str(k): self.canonical(v, stack) for k, v in sorted(obj.items()) if str(k) not in omit}
        if isinstance(obj, pikepdf.Array):
            return [self.canonical(v, stack) for v in obj]
        if isinstance(obj, pikepdf.Name):
            return {"name": str(obj)}
        if isinstance(obj, pikepdf.String):
            return {"string_hex": bytes(obj).hex()}
        raise ValueError(f"Uninspected PDF object type: {type(obj).__name__}")

    def document(self):
        catalog = self.canonical(self.pdf.Root, omit={"/Pages", "/Metadata", "/Outlines", "/PageLabels"})
        # Info custom keys remain meaningful.  PLAN exempts only Producer,
        # Creator, trailer /ID (not an Info key) and the PTEX.* banner keys.
        info = {key: value for key, value in self.canonical(self.pdf.docinfo).items()
                if key not in {"/Producer", "/Creator", "/ID"} and not key.startswith("/PTEX.")}
        def siblings(node, depth=0):
            if depth > 100:
                raise ValueError("Outline nesting exceeds inspection budget")
            result, seen = [], set()
            while node is not None:
                if node.objgen in seen or len(result) > 10_000:
                    raise ValueError("Cyclic or oversized outline tree")
                seen.add(node.objgen)
                result.append({"entry": self.canonical(node, omit={"/Parent", "/Prev", "/Next", "/First", "/Last"}),
                               "children": siblings(node.get("/First"), depth + 1)})
                node = node.get("/Next")
            return result
        outline = self.pdf.Root.get("/Outlines", {})
        return {"catalog": catalog, "custom_info": info, "outline_tree": siblings(outline.get("/First"))}

    def resources(self, resources, stack=(), resource_stack=(), *, identity=None, owner):
        if len(stack) > 50:
            raise ValueError("Nested PDF forms exceed inspection budget")
        if identity is None:
            identity = _resource_identity(resources, owner)
        if identity in resource_stack:
            return {"resource_dictionary_back_reference": len(resource_stack) - resource_stack.index(identity)}
        resource_stack = (*resource_stack, identity)
        result = {"other": self.canonical(pikepdf.Dictionary({k: v for k, v in resources.items()
                                                             if k not in {"/Font", "/XObject", "/ProcSet"}})),
                  "forms": [], "images": [], "type3_fonts": []}
        for _, font in resources.get("/Font", {}).items():
            if font.get("/Subtype") == pikepdf.Name.Type3:
                result["type3_fonts"].append(self.canonical(font))
        for _, obj in resources.get("/XObject", {}).items():
            if obj.get("/Subtype") == pikepdf.Name.Form:
                if obj.objgen in stack:
                    # Resource dictionaries may legally refer to themselves or
                    # share a common pool. That does not execute a recursive Do.
                    result["forms"].append({"resource_back_reference": len(stack) - stack.index(obj.objgen)})
                    continue
                if "/Resources" in obj:
                    nested = obj.get("/Resources")
                    nested_identity = None
                else:
                    # A form without its own /Resources inherits the exact
                    # dictionary being inspected; reuse its identity so sibling
                    # forms cannot enumerate the same pool as a permutation.
                    nested = resources
                    nested_identity = identity
                result["forms"].append({"properties": self.canonical(obj.stream_dict,
                    omit={"/Length", "/Filter", "/DecodeParms", "/Resources", "/BBox", "/Matrix", "/Type", "/Subtype", "/FormType"}),
                    "resources": self.resources(nested, (*stack, obj.objgen), resource_stack,
                                                identity=nested_identity, owner=("form", obj.objgen))})
            elif obj.get("/Subtype") == pikepdf.Name.Image:
                result["images"].append(self.canonical(obj.stream_dict, omit={"/Length", "/Filter", "/DecodeParms"}))
            else:
                result.setdefault("unknown_xobjects", []).append(self.canonical(obj))
        for key in result:
            if isinstance(result[key], list):
                result[key].sort(key=lambda v: json.dumps(v, sort_keys=True))
        return result

    def check_form_calls(self, stream, resources, stack=(), checked=None):
        """Reject executed recursion, while allowing cyclic resource inventories."""
        if checked is None:
            checked = set()
        instructions = pikepdf.parse_content_stream(stream)
        self.nodes += len(instructions)
        if self.nodes > 500_000 or len(stack) > 50:
            raise ValueError("PDF form calls exceed inspection budget")
        for instruction in instructions:
            if str(getattr(instruction, "operator", "")) != "Do":
                continue
            operands = instruction.operands
            if len(operands) != 1:
                raise ValueError("Invalid PDF Do operands")
            target = resources.get("/XObject", {}).get(str(operands[0]))
            if target is None:
                raise ValueError("Missing invoked PDF XObject")
            if target.get("/Subtype") == pikepdf.Name.Form:
                identity = target.objgen
                if identity in stack:
                    raise ValueError("Recursive form invocation")
                nested = target.get("/Resources", resources)
                key = (identity, nested.objgen)
                if key not in checked:
                    self.check_form_calls(target, nested, (*stack, identity), checked)
                    if nested.objgen != (0, 0):
                        checked.add(key)

    def page(self, index):
        page = self.pdf.pages[index]
        obj = page.obj
        known = {"/Type", "/Parent", "/Contents", "/Resources", "/Annots", "/MediaBox", "/CropBox",
                 "/BleedBox", "/TrimBox", "/ArtBox", "/Rotate"}
        # A direct dict copy avoids replacing the page itself with a page index.
        extra = self.canonical(pikepdf.Dictionary({k: v for k, v in obj.items() if k not in known}))
        resources = page.Resources
        owner = ("page", obj.objgen)
        self.check_form_calls(page, resources)
        annotations = []
        for annot in obj.get("/Annots", []):
            # /P points back to this page. /NM and /M are technical identity/date.
            annotations.append(self.canonical(annot, omit={"/P", "/NM", "/M"}))
        return {"extra": extra, "render_resources": self.resources(resources, owner=owner), "annotation_objects": annotations}


@lru_cache(maxsize=512)
def font_outline_fingerprint(data: bytes, extension: str) -> str:
    """Ignore font packaging/subroutine ordering; preserve outline geometry.

    Inventories include embedded unused glyphs, deliberately conservatively.
    Unsupported font formats retain a raw program hash, never a silent pass.
    """
    try:
        if extension in {"pfa", "pfb"}:
            font = T1Font.__new__(T1Font)
            font.data, font.encoding = data, "ascii"
            glyphs = font.getGlyphSet()
            matrix = font["FontMatrix"]
            scale = Fraction(str(matrix[0]))
            if matrix != [float(scale), 0, 0, float(scale), 0, 0]:
                return "unhandled-matrix:" + hashlib.sha256(data).hexdigest()
        elif extension in {"ttf", "otf"}:
            font = TTFont(io.BytesIO(data))
            glyphs = font.getGlyphSet()
            scale = Fraction(1, font["head"].unitsPerEm)
        elif extension == "cff":
            font = CFFFontSet()
            font.decompile(io.BytesIO(data), None)
            top = font.topDictIndex[0]
            glyphs = top.CharStrings
            scale = Fraction(str(top.FontMatrix[0]))
        else:
            return "unparsed-program:" + hashlib.sha256(data).hexdigest()
        outlines = []
        for name in glyphs.keys():
            glyph = glyphs[name]
            pen = DecomposingRecordingPen(glyphs)
            glyph.draw(pen)
            ops = [(op, [[str(Fraction(str(v)) * scale) for v in point] for point in points if point is not None])
                   for op, points in pen.value]
            outlines.append({"width": str(Fraction(str(glyph.width)) * scale), "outline": ops})
        return "outlines:" + hashlib.sha256(json.dumps(sorted(outlines, key=lambda v: json.dumps(v, sort_keys=True)), sort_keys=True).encode()).hexdigest()
    except Exception:
        # Conservative fallback for unusual font programs; evidence remains exact.
        return "unparsed-program:" + hashlib.sha256(data).hexdigest()
