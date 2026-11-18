import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

import fitz
from PIL import Image, ImageChops

EVID = Path("/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012")
ROOT = EVID / "primary"
PREVIEW = ROOT / "preview/preview-a.pdf"
CLEAN = ROOT / "oracle1/main.pdf"
CANDIDATE = ROOT / "run/main.pdf"
RENDER = EVID / "render"
FACTS = ROOT / "edited-facts.txt"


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
        "preview_exit": int((RENDER / f"preview-{dpi}.exit").read_text().strip()),
        "clean_exit": int((RENDER / f"clean-p2-{dpi}.exit").read_text().strip()),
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
    global EVID, ROOT, PREVIEW, CLEAN, CANDIDATE, RENDER, FACTS
    parser = argparse.ArgumentParser()
    parser.add_argument('--evidence-root', type=Path, default=EVID)
    parser.add_argument('--render-dir', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists():
        parser.error('output already exists; preserve the prior result')
    EVID = args.evidence_root
    ROOT = EVID / 'primary'
    PREVIEW = ROOT / 'preview/preview-a.pdf'
    CLEAN = ROOT / 'oracle1/main.pdf'
    CANDIDATE = ROOT / 'run/main.pdf'
    FACTS = ROOT / 'edited-facts.txt'
    RENDER = args.render_dir
    facts = {}
    for line in FACTS.read_text().splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            facts[k] = v
    selected_index = int(facts["selected_index"])
    embedded_base = facts["embedded_base"]
    edited_marker = facts["edited_marker"]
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
            "bpc": row[4],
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
            m = re.search(r"/PTEX\.FileName\s*\(([^)]*)\)", obj)
            forms[xref] = {
                "name": row[1],
                "object": obj.replace("\n", " "),
                "parsed_ptex_filename": m.group(1) if m else None,
                "parsed_filename_matches_fixture": bool(m)
                and Path(m.group(1)).name == embedded_base,
                "page_number_1": "/PTEX.PageNumber 1" in obj,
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
    tounicode_all = all(f["to_unicode"] for f in type1)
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
    preview_text = p1.get_text()
    clean_text = cp.get_text()
    edited_word = re.search(r"EDITED", edited_marker).group(0)
    text_facts = {
        "edited_word": edited_word,
        "preview_page_contains_edited_word": edited_word in preview_text,
        "clean_page_contains_edited_word": edited_word in clean_text,
        "preview_page_contains_full_marker": edited_marker in preview_text,
        "clean_page_contains_full_marker": edited_marker in clean_text,
    }
    # Preview subset tags / FontFile bytes legitimately differ from the full
    # final document; only exact selected-page pixels/content/resources and
    # the same-owner full publication equality are required.
    result = {
        "selected_index": selected_index,
        "embedded_base": embedded_base,
        "edited_marker": edited_marker,
        "preview_pages": preview.page_count,
        "clean_pages": clean.page_count,
        "preview_sha256": sha256(PREVIEW),
        "clean_sha256": sha256(CLEAN),
        "candidate_sha256": sha256(CANDIDATE),
        "candidate_equals_clean_pdf": sha256(CANDIDATE) == sha256(CLEAN),
        "fonts": fonts,
        "images": images,
        "forms": forms,
        "unreachable_prefix_objects": unreachable,
        "content_equal": content_equal,
        "page_dict_equal": page_dict_equal,
        "resources_equal": resources_equal,
        "parent_ok": parent_ok,
        "catalog_clean": catalog_clean,
        "type1_count": len(type1),
        "tounicode_all": tounicode_all,
        "encoding_objects": encoding_objects,
        "tounicode_objects": tounicode_objects,
        "text_facts": text_facts,
        "pixels": pixels,
    }
    structural_ok = (
        preview.page_count == 1
        and clean.page_count == 3
        and parent_ok
        and catalog_clean
        and content_equal
        and page_dict_equal
        and resources_equal
        and len(type1) == 5
        and tounicode_all
        and len(encoding_objects) == 3
        and all(e["has_differences"] for e in encoding_objects)
        and len(tounicode_objects) == len(fonts)
        and all(t["stream_bytes"] > 0 for t in tounicode_objects)
        and len(images) == 1
        and all(
            img["subtype_image"]
            and img["width"] == 480
            and img["height"] == 260
            and img["bpc"] == 8
            and "DeviceRGB" in img["colorspace"]
            and "FlateDecode" in img["filter"]
            for img in images.values()
        )
        and len(forms) == 1
        and all(
            f["parsed_ptex_filename"] is not None
            and f["parsed_filename_matches_fixture"]
            and f["page_number_1"]
            and f["has_resources"]
            for f in forms.values()
        )
        and text_facts["preview_page_contains_edited_word"]
        and text_facts["clean_page_contains_edited_word"]
        and text_facts["preview_page_contains_full_marker"]
        and text_facts["clean_page_contains_full_marker"]
    )
    render_ok = all(
        p["preview_exit"] == 0
        and p["clean_exit"] == 0
        and p["dimensions_equal"]
        and p["equal_decoded_rgba"]
        for p in pixels
    )
    result["structural_ok"] = structural_ok
    result["render_ok"] = render_ok
    result["overall"] = structural_ok and render_ok and result["candidate_equals_clean_pdf"]
    with args.output.open("x") as output:
        output.write(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"overall": result["overall"], "structural_ok": structural_ok, "render_ok": render_ok}, indent=2))
    sys.exit(0 if result["overall"] else 1)


if __name__ == "__main__":
    main()
