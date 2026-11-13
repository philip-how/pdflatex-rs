#!/usr/bin/env python3
"""Read-only diagnostic for the texbench semantic-graph inspection budget.

This is NOT part of the comparison harness and produces no gate/target verdict.
It subclasses the unmodified ``texbench.semantics.Envelope`` and repeats its
traversal with counters.  The original 500,000-node threshold, depth limits,
and exact ``PDF semantic graph exceeds inspection budget`` error are preserved.
Nothing is written into the PDFs or the harness source.

The counters answer: which page/object/key consumes nodes, how many distinct
indirect objects are involved, and whether a page is legitimately large or is
re-walking the same shared subgraph (for example inherited form resources).
"""

from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from decimal import Decimal
import hashlib
import json
from pathlib import Path
import sys

import pikepdf

from texbench.semantics import Envelope

BUDGET = 500_000
BUDGET_ERROR = "PDF semantic graph exceeds inspection budget"


def _site(where: str) -> str:
    """Collapse a traversal path to its first few components."""
    parts = where.split("/")
    return "/".join(parts[:5])


class Probe(Envelope):
    TRACK_DIRECT_RESOURCES = False

    def __init__(self, path):
        super().__init__(path)
        self._path = path
        self.nodes = 0
        self.phase = "document"
        self.page_index = None
        self.page_start = 0
        self.phase_nodes = Counter()
        self.page_stats = []
        self.ref_calls = Counter()
        self.ref_pages = defaultdict(Counter)
        self.distinct_refs = set()
        self.page_distinct_refs = set()
        self.form_entries = Counter()
        self.form_backrefs = Counter()
        self.stack_depth_nodes = Counter()
        self.context_nodes = Counter()
        self.context_refs = defaultdict(set)
        self.site_nodes = Counter()
        self.check_form_nodes = 0
        self._in_check_form = False
        self.top_resources_nodes = 0
        self.page_top_resources_nodes = 0
        self._direct_keepalive = {}
        self.document_sha256 = None
        self.page_sha256 = []
        self.failure = None

    def _node(self, stack, context, where):
        self.nodes += 1
        self.phase_nodes[self.phase] += 1
        self.stack_depth_nodes[len(stack)] += 1
        if context is not None:
            self.context_nodes[context] += 1
        self.site_nodes[_site(where)] += 1
        if self.nodes > BUDGET or len(stack) > 100:
            raise ValueError(BUDGET_ERROR)

    def canonical(self, obj, stack=(), *, omit=frozenset(), where="$", context=None):
        self._node(stack, context, where)
        if obj is None or isinstance(obj, (bool, int, float, Decimal)):
            return {"number": str(obj)} if not isinstance(obj, (bool, type(None))) else obj
        if isinstance(obj, pikepdf.Object) and obj.is_indirect:
            identity = obj.objgen
            self.ref_calls[identity] += 1
            self.distinct_refs.add(identity)
            if self.page_index is not None:
                self.ref_pages[identity][self.page_index] += 1
                self.page_distinct_refs.add(identity)
            if context is not None:
                self.context_refs[context].add(identity)
            if identity in self.pages:
                return {"page": self.pages[identity]}
            if identity in stack:
                return {"cycle_to_ancestor": len(stack) - stack.index(identity)}
            stack = (*stack, identity)
        if isinstance(obj, pikepdf.Stream):
            data = obj.read_bytes()
            return {"stream_sha256": hashlib.sha256(data).hexdigest(),
                    "dictionary": self.canonical(obj.stream_dict, stack,
                                                 omit={"/Length", "/Filter", "/DecodeParms"},
                                                 where=where + ".stream_dict", context=context)}
        if isinstance(obj, pikepdf.Dictionary):
            return {str(k): self.canonical(v, stack, where=where + "/" + str(k), context=context)
                    for k, v in sorted(obj.items()) if str(k) not in omit}
        if isinstance(obj, pikepdf.Array):
            return [self.canonical(v, stack, where=where + f"[{i}]", context=context)
                    for i, v in enumerate(obj)]
        if isinstance(obj, pikepdf.Name):
            return {"name": str(obj)}
        if isinstance(obj, pikepdf.String):
            return {"string_hex": bytes(obj).hex()}
        raise ValueError(f"Uninspected PDF object type: {type(obj).__name__}")

    def _direct_identity(self, resources):
        identity = ("direct", id(resources))
        self._direct_keepalive[id(resources)] = resources
        return identity

    def resources(self, resources, stack=(), resource_stack=(), *, where="$resources",
                  context=None, resource_identity=None):
        if len(stack) == 0 and context is None:
            before = self.nodes
            try:
                return self._resources(resources, stack, resource_stack,
                                       where=where, context=context,
                                       resource_identity=resource_identity)
            finally:
                self.page_top_resources_nodes += self.nodes - before
        return self._resources(resources, stack, resource_stack,
                               where=where, context=context,
                               resource_identity=resource_identity)

    def _resources(self, resources, stack=(), resource_stack=(), *, where="$resources",
                   context=None, resource_identity=None):
        if len(stack) > 50:
            raise ValueError("Nested PDF forms exceed inspection budget")
        identity = resource_identity
        if identity is None:
            identity = resources.objgen if isinstance(resources, pikepdf.Object) else (0, 0)
            if identity == (0, 0) and self.TRACK_DIRECT_RESOURCES:
                identity = self._direct_identity(resources)
        if identity != (0, 0):
            if identity in resource_stack:
                return {"resource_dictionary_back_reference":
                        len(resource_stack) - resource_stack.index(identity)}
            resource_stack = (*resource_stack, identity)
        result = {"other": self.canonical(
                      pikepdf.Dictionary({k: v for k, v in resources.items()
                                          if k not in {"/Font", "/XObject", "/ProcSet"}}),
                      where=where + ".other", context=context),
                  "forms": [], "images": [], "type3_fonts": []}
        for _, font in resources.get("/Font", {}).items():
            if font.get("/Subtype") == pikepdf.Name.Type3:
                result["type3_fonts"].append(
                    self.canonical(font, where=where + ".type3", context=context))
        for _, obj in resources.get("/XObject", {}).items():
            if obj.get("/Subtype") == pikepdf.Name.Form:
                self.form_entries[obj.objgen] += 1
                if obj.objgen in stack:
                    self.form_backrefs[obj.objgen] += 1
                    result["forms"].append({"resource_back_reference":
                                            len(stack) - stack.index(obj.objgen)})
                    continue
                child_context = context if context is not None else obj.objgen
                nested = obj.get("/Resources", resources)
                if nested is resources:
                    nested_identity = identity
                elif self.TRACK_DIRECT_RESOURCES:
                    if isinstance(nested, pikepdf.Object) and nested.is_indirect:
                        nested_identity = nested.objgen
                    else:
                        nested_identity = self._direct_identity(nested)
                else:
                    nested_identity = None
                result["forms"].append({
                    "properties": self.canonical(
                        obj.stream_dict,
                        omit={"/Length", "/Filter", "/DecodeParms", "/Resources",
                              "/BBox", "/Matrix", "/Type", "/Subtype", "/FormType"},
                        where=where + ".properties", context=child_context),
                    "resources": self.resources(
                        nested, (*stack, obj.objgen),
                        resource_stack, where=where + ".resources",
                        context=child_context, resource_identity=nested_identity)})
            elif obj.get("/Subtype") == pikepdf.Name.Image:
                result["images"].append(self.canonical(
                    obj.stream_dict, omit={"/Length", "/Filter", "/DecodeParms"},
                    where=where + ".image", context=context))
            else:
                result.setdefault("unknown_xobjects", []).append(
                    self.canonical(obj, where=where + ".unknown", context=context))
        for key in result:
            if isinstance(result[key], list):
                result[key].sort(key=lambda v: json.dumps(v, sort_keys=True))
        return result

    def check_form_calls(self, stream, resources, stack=(), checked=None):
        if self._in_check_form:
            return super().check_form_calls(stream, resources, stack, checked)
        before = self.nodes
        self._in_check_form = True
        try:
            super().check_form_calls(stream, resources, stack, checked)
        finally:
            self._in_check_form = False
        self.check_form_nodes += self.nodes - before

    def page(self, index):
        self.phase = f"page:{index + 1}"
        self.page_index = index + 1
        self.page_distinct_refs = set()
        before = self.nodes
        before_check = self.check_form_nodes
        before_resources = self.page_top_resources_nodes
        try:
            return super().page(index)
        finally:
            self.page_stats.append({
                "page": index + 1,
                "nodes": self.nodes - before,
                "check_form_calls_nodes": self.check_form_nodes - before_check,
                "top_level_resources_nodes": self.page_top_resources_nodes - before_resources,
                "distinct_indirect_objects": len(self.page_distinct_refs),
            })

    def run(self):
        status = "completed"
        try:
            self.phase = "document"
            document = self.document()
            self.document_sha256 = hashlib.sha256(
                json.dumps(document, sort_keys=True).encode()).hexdigest()
            for index in range(len(self.pdf.pages)):
                page = self.page(index)
                self.page_sha256.append(hashlib.sha256(
                    json.dumps(page, sort_keys=True).encode()).hexdigest())
        except ValueError as exc:
            status = "budget_error" if str(exc) == BUDGET_ERROR else "error"
            self.failure = {"type": type(exc).__name__, "message": str(exc),
                            "nodes": self.nodes, "page": self.page_index}
        summary = {
            "path": str(self._path),
            "sha256": hashlib.sha256(Path(self._path).read_bytes()).hexdigest(),
            "bytes": Path(self._path).stat().st_size,
            "pages": len(self.pdf.pages),
            "status": status,
            "budget": BUDGET,
            "failure": self.failure,
            "total_nodes": self.nodes,
            "document_nodes": self.phase_nodes.get("document", 0),
            "document_sha256": self.document_sha256,
            "page_sha256": self.page_sha256,
            "distinct_indirect_objects": len(self.distinct_refs),
            "indirect_reference_calls": sum(self.ref_calls.values()),
            "check_form_calls_nodes": self.check_form_nodes,
            "page_stats": self.page_stats,
            "top_ref_calls": [
                {"objgen": list(k), "calls": v, "pages": len(self.ref_pages[k])}
                for k, v in self.ref_calls.most_common(20)],
            "top_context_nodes": [
                {"objgen": list(k), "nodes": v, "distinct_refs": len(self.context_refs[k])}
                for k, v in self.context_nodes.most_common(20)],
            "top_form_entries": [
                {"objgen": list(k), "entries": v, "backrefs": self.form_backrefs[k]}
                for k, v in self.form_entries.most_common(20)],
            "top_sites": [{"site": k, "nodes": v}
                          for k, v in self.site_nodes.most_common(20)],
            "nodes_by_stack_depth": dict(sorted(self.stack_depth_nodes.items())),
        }
        return summary


class FixedProbe(Probe):
    """Diagnostic prototype only: track direct resource dictionaries too.

    This is not the production comparer and produces no verdict.  It exists to
    measure whether the proposed identity fix removes the factorial re-walk.
    """

    TRACK_DIRECT_RESOURCES = True


def census_page(pdf: pikepdf.Pdf, index: int) -> dict:
    """Count inherited-form resource paths without building canonical values.

    Diagnostic only: this is a census of the traversal shape, not a comparison
    and not a gate/target result.
    """
    page = pdf.pages[index]
    counters = Counter()

    def walk(resources, stack, resource_stack):
        counters["resource_calls"] += 1
        identity = resources.objgen if isinstance(resources, pikepdf.Object) else (0, 0)
        if identity != (0, 0):
            if identity in resource_stack:
                counters["resource_backrefs"] += 1
                return
            resource_stack = (*resource_stack, identity)
        for _, obj in resources.get("/XObject", {}).items():
            if obj.get("/Subtype") != pikepdf.Name.Form:
                continue
            counters["form_entries"] += 1
            counters["max_depth"] = max(counters["max_depth"], len(stack) + 1)
            if obj.objgen in stack:
                counters["form_backrefs"] += 1
                continue
            walk(obj.get("/Resources", resources), (*stack, obj.objgen), resource_stack)

    walk(page.Resources, (), ())
    return {"page": index + 1, **counters}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("pdf", nargs="+")
    parser.add_argument("--census-pages", default="", help="comma-separated 1-based pages")
    parser.add_argument("--fixed", action="store_true",
                        help="diagnostic prototype: track direct resource dictionaries")
    parser.add_argument("--json-out", default="")
    args = parser.parse_args()
    probe_class = FixedProbe if args.fixed else Probe
    summaries = []
    for path in args.pdf:
        with probe_class(path) as probe:
            summaries.append(probe.run())
        if args.census_pages:
            with pikepdf.open(path) as pdf:
                summaries[-1]["census"] = [
                    census_page(pdf, int(p) - 1)
                    for p in args.census_pages.split(",") if p]
    text = json.dumps(summaries, indent=2) + "\n"
    if args.json_out:
        Path(args.json_out).write_text(text)
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
