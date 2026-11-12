#!/usr/bin/env python3
"""Explain Beamer/PGF mask-name differences as semantic aliases.

Compares two PDFs page by page:

* every ExtGState soft mask is identified by its decoded `/SMask /G` stream
  bytes and BBox, independent of its `/pgfsmask<number>` key;
* content streams are compared after replacing each mask key with that
  semantic identity;
* the object-stream containers in the reference are listed so the caller can
  check that a mask-number offset equals their count below the mask object.

Usage: verify_alias.py REFERENCE.pdf CANDIDATE.pdf
"""

from __future__ import annotations

import hashlib
import re
import sys
from collections import Counter

import pikepdf


def stream_bytes(page) -> bytes:
    contents = page.Contents
    if isinstance(contents, pikepdf.Array):
        return b"\n".join(item.read_bytes() for item in contents)
    return contents.read_bytes()


def mask_identity(mask) -> str:
    group = mask.get("/SMask", {}).get("/G")
    if group is None:
        return ""
    bbox = tuple(str(value) for value in group.get("/BBox", []))
    digest = hashlib.sha256(group.read_bytes()).hexdigest()[:16]
    return f"{digest}:{','.join(bbox)}"


def masks(page) -> dict[str, str]:
    result = {}
    for key, value in page.Resources.get("/ExtGState", {}).items():
        identity = mask_identity(value)
        if identity:
            result[str(key)] = identity
    return result


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: verify_alias.py REFERENCE.pdf CANDIDATE.pdf", file=sys.stderr)
        return 2
    reference = pikepdf.open(sys.argv[1], attempt_recovery=False)
    candidate = pikepdf.open(sys.argv[2], attempt_recovery=False)
    if len(reference.pages) != len(candidate.pages):
        print("page count differs", file=sys.stderr)
        return 1
    failed = 0
    for number, (ref_page, cand_page) in enumerate(
        zip(reference.pages, candidate.pages), 1
    ):
        ref_masks = masks(ref_page)
        cand_masks = masks(cand_page)
        same_set = Counter(ref_masks.values()) == Counter(cand_masks.values())
        ref_content = stream_bytes(ref_page)
        cand_content = stream_bytes(cand_page)
        for key, identity in ref_masks.items():
            ref_content = re.sub(
                re.escape(key.encode()) + rb"\b",
                b"/MASK@" + identity.encode(),
                ref_content,
            )
        for key, identity in cand_masks.items():
            cand_content = re.sub(
                re.escape(key.encode()) + rb"\b",
                b"/MASK@" + identity.encode(),
                cand_content,
            )
        same_content = b" ".join(ref_content.split()) == b" ".join(cand_content.split())
        print(
            f"page {number}: masks ref={len(ref_masks)} cand={len(cand_masks)} "
            f"same_semantics={same_set} same_content_after_alias={same_content}"
        )
        failed += not (same_set and same_content)
    object_streams = sorted(
        obj.objgen[0]
        for obj in reference.objects
        if isinstance(obj, pikepdf.Stream) and obj.get("/Type") == pikepdf.Name.ObjStm
    )
    candidate_streams = sum(
        1
        for obj in candidate.objects
        if isinstance(obj, pikepdf.Stream) and obj.get("/Type") == pikepdf.Name.ObjStm
    )
    print(f"reference ObjStm objects: {object_streams}")
    print(f"candidate ObjStm objects: {candidate_streams}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
