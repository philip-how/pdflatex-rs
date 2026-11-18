import hashlib
import json
import re
import sys
from pathlib import Path

import fitz
from PIL import Image, ImageChops


ROOT = Path("/var/tmp/lrs-page-preview-diagnostic-2026-11-18-0501d")
PREVIEW = ROOT / "preview/preview-a.pdf"
CLEAN = ROOT / "clean/main.pdf"
RENDER = ROOT / "render"


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def key_ref(doc, xref, key):
    kind, value = doc.xref_get_key(xref, key)
    if kind != "xref" or not value.endswith(" R"):
        return None
    return int(value.split()[0])


def refs_in(doc, xref):
    return sorted(
        set(int(m.group(1)) for m in re.finditer(r"(\d+)\s+0\s+R", doc.xref_object(xref)))
    )


def reachable(doc):
    seen = set()
    stack = [doc.pdf_catalog()]
    while stack:
        xref = stack.pop()
        if xref in seen or xref < 1 or xref >= doc.xref_length():
            continue
        seen.add(xref)
        stack.extend(refs_in(doc, xref))
    return seen


def pixel_compare(dpi):
    a = Image.open(RENDER / f"preview-{dpi}.png").convert("RGBA")
    b = Image.open(RENDER / f"clean-p2-{dpi}.png").convert("RGBA")
    record = {
        "dpi": dpi,
        "preview_dimensions": list(a.size),
        "clean_dimensions": list(b.size),
        "dimensions_equal": a.size == b.size,
        "preview_rgba_sha256": hashlib.sha256(a.tobytes()).hexdigest(),
        "clean_rgba_sha256": hashlib.sha256(b.tobytes()).hexdigest(),
        "png_sha256_equal": sha256(RENDER / f"preview-{dpi}.png")
        == sha256(RENDER / f"clean-p2-{dpi}.png"),
    }
    if a.size != b.size:
        record["equal_decoded_rgba"] = False
        record["error"] = "dimension mismatch"
        return record
    if a.tobytes() == b.tobytes():
        record["equal_decoded_rgba"] = True
        record["difference_pixels"] = 0
        record["difference_bbox"] = None
        return record
    diff = ImageChops.difference(a, b)
    bbox = diff.getbbox()
    count = 0
    for pixel in diff.getdata():
        if pixel != (0, 0, 0, 0):
            count += 1
    diff.save(RENDER / f"diff-{dpi}.png")
    record.update(
        equal_decoded_rgba=False,
        difference_pixels=count,
        difference_bbox=list(bbox) if bbox else None,
        diff_png=str(RENDER / f"diff-{dpi}.png"),
    )
    return record


def main():
    facts = {}
    for line in (ROOT / "spike-facts.txt").read_text().splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            facts[k] = v
    selected_index = int(facts["selected_index"])
    preview = fitz.open(PREVIEW)
    clean = fitz.open(CLEAN)
    p1 = preview[0]
    cp = clean[selected_index - 1]

    catalog = preview.xref_object(preview.pdf_catalog())
    parent_ref = key_ref(preview, p1.xref, "Parent")
    content_ref = key_ref(preview, p1.xref, "Contents")
    resources_ref = key_ref(preview, p1.xref, "Resources")
    clean_content_ref = key_ref(clean, cp.xref, "Contents")
    clean_resources_ref = key_ref(clean, cp.xref, "Resources")
    parent_obj = preview.xref_object(parent_ref)
    trailer = preview.pdf_trailer()
    fonts = {}
    for row in p1.get_fonts(full=True):
        xref = row[0]
        obj = preview.xref_object(xref)
        fonts[xref] = {
            "object": obj.replace("\n", " "),
            "subtype_type1": "/Subtype /Type1" in obj,
            "to_unicode": "/ToUnicode" in obj,
            "encoding": "/Encoding" in obj,
            "base_font": re.search(r"/BaseFont\s+/([^\s/]+)", obj).group(1)
            if re.search(r"/BaseFont\s+/([^\s/]+)", obj)
            else None,
        }
    images = {}
    for row in p1.get_images(full=True):
        xref = row[0]
        obj = preview.xref_object(xref)
        images[xref] = {
            "width": row[2],
            "height": row[3],
            "colorspace": row[5],
            "filter": row[8],
            "object": obj.replace("\n", " "),
            "subtype_image": "/Subtype /Image" in obj,
        }
    forms = {}
    for row in p1.get_xobjects():
        xref = row[0]
        obj = preview.xref_object(xref)
        if "/Subtype /Form" in obj:
            forms[xref] = {
                "name": row[1],
                "object": obj.replace("\n", " "),
                "pdf_name": "./embedded.pdf",
                "page_number": "/PTEX.PageNumber 1" in obj,
                "has_resources": "/Resources" in obj,
            }
    reach = reachable(preview)
    unreachable = [x for x in range(1, preview.xref_length()) if x not in reach]
    content_equal = preview.xref_stream(content_ref) == clean.xref_stream(clean_content_ref)
    page_dict_equal = preview.xref_object(p1.xref) == clean.xref_object(cp.xref)
    resources_equal = preview.xref_object(resources_ref) == clean.xref_object(clean_resources_ref)
    pixels = [pixel_compare(150), pixel_compare(300)]
    parent_ok = (
        parent_ref is not None
        and "/Type /Pages" in parent_obj
        and ("/Count 1" in parent_obj or "/Count  1" in parent_obj)
        and re.search(r"/Kids\s*\[\s*%d\s+0\s+R\s*\]" % p1.xref, parent_obj) is not None
        and ("/Pages %d 0 R" % parent_ref) in catalog
    )
    catalog_clean = (
        "/Type /Catalog" in catalog
        and "/Pages" in catalog
        and "/Outlines" not in catalog
        and "/Names" not in catalog
        and "/OpenAction" not in catalog
        and "/Info" not in trailer
        and "/ID" not in trailer
    )
    type1 = [f for f in fonts.values() if f["subtype_type1"]]
    tounicode_encoding = [
        f for f in type1 if f["to_unicode"] and f["encoding"]
    ]
    encoding_objects = []
    for xref, font in fonts.items():
        m = re.search(r"/Encoding\s+(\d+)\s+0\s+R", preview.xref_object(xref))
        if m:
            enc_xref = int(m.group(1))
            enc_obj = preview.xref_object(enc_xref)
            encoding_objects.append(
                {
                    "font_xref": xref,
                    "encoding_xref": enc_xref,
                    "has_differences": "/Differences" in enc_obj,
                    "object": enc_obj.replace("\n", " "),
                }
            )
    tounicode_objects = []
    for xref, font in fonts.items():
        m = re.search(r"/ToUnicode\s+(\d+)\s+0\s+R", preview.xref_object(xref))
        if m:
            tu_xref = int(m.group(1))
            tounicode_objects.append(
                {
                    "font_xref": xref,
                    "tounicode_xref": tu_xref,
                    "stream_bytes": len(preview.xref_stream(tu_xref)),
                }
            )
    structural_ok = (
        preview.page_count == 1
        and clean.page_count == 3
        and parent_ok
        and catalog_clean
        and content_equal
        and page_dict_equal
        and resources_equal
        and len(type1) >= 1
        and len(tounicode_encoding) >= 1
        and len(encoding_objects) >= 1
        and all(e["has_differences"] and e["encoding_xref"] > 0 for e in encoding_objects)
        and len(tounicode_objects) >= 1
        and all(t["stream_bytes"] > 0 for t in tounicode_objects)
        and len(images) >= 1
        and len(forms) >= 1
        and all(v["subtype_image"] for v in images.values())
        and all(v["pdf_name"] and v["has_resources"] for v in forms.values())
        and "Selected page two text" in p1.get_text()
        and len(unreachable) >= 1
    )
    render_ok = all(p["dimensions_equal"] and p["equal_decoded_rgba"] for p in pixels)
    report = {
        "status": "PASS" if structural_ok and render_ok else "FAIL",
        "selected_index": selected_index,
        "preview_pages": preview.page_count,
        "clean_pages": clean.page_count,
        "preview_page_xref": p1.xref,
        "clean_page_xref": cp.xref,
        "preview_page_dict": preview.xref_object(p1.xref),
        "clean_page_dict": clean.xref_object(cp.xref),
        "page_dict_equal": page_dict_equal,
        "content_stream_equal_decoded": content_equal,
        "resources_dict_equal": resources_equal,
        "preview_resources_xref": resources_ref,
        "clean_resources_xref": clean_resources_ref,
        "parent_xref": parent_ref,
        "parent_valid": parent_ok,
        "catalog": catalog,
        "trailer": trailer,
        "catalog_without_custom_metadata": catalog_clean,
        "fonts": fonts,
        "type1_font_count": len(type1),
        "type1_tounicode_total": len([f for f in type1 if f["to_unicode"]]),
        "type1_encoding_total": len([f for f in type1 if f["encoding"]]),
        "encoding_objects": encoding_objects,
        "tounicode_objects": tounicode_objects,
        "images": images,
        "forms": forms,
        "xref_length": preview.xref_length(),
        "reachable_object_count": len(reach),
        "unreachable_object_numbers": unreachable,
        "unreachable_object_count": len(unreachable),
        "preview_path_inside_attempt": str(PREVIEW.resolve()).startswith(
            str((ROOT / "attempt").resolve())
        ),
        "preview_sha256": sha256(PREVIEW),
        "preview_bytes": PREVIEW.stat().st_size,
        "clean_selected_page_content_sha256": hashlib.sha256(
            clean.xref_stream(clean_content_ref)
        ).hexdigest(),
        "preview_selected_page_content_sha256": hashlib.sha256(
            preview.xref_stream(content_ref)
        ).hexdigest(),
        "pixel_comparisons": pixels,
        "render_exits": {
            p.name: p.read_text().strip() for p in sorted(RENDER.glob("*.exit"))
        },
        "renderer_version": (RENDER / "pdftoppm-version.stderr").read_text(),
        "structural_ok": structural_ok,
        "render_ok": render_ok,
    }
    (RENDER / "verify.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
