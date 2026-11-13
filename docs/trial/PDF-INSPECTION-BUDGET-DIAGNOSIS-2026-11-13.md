# PDF semantic-graph inspection budget: 80-page 2611.14517

Status: **read-only comparer diagnosis complete. The original 80-page case
remains blocked and has no gate/target verdict.**  No production engine or
harness source was changed.  No gate was weakened, no inspection budget was
raised, and no PDF key, alias, metadata, font or resource was suppressed.

Actual UTC at start of diagnosis: `2026-11-13T04:56:38Z`; this report written
about `2026-11-13T05:20Z`.  Checkout:
`/home/philip/.t3/worktrees/latex-rs/t3-a9632264`, branch
`t3/diagnose-pdf-inspection-budget`, head
`8eb95e6bda13bb65af3efc0260f08210a6223fa1` (main `8eb95e6`).

## Answer

The public comparer does **not** fail because the native candidate PDF is too
large, invalid, or different.  The **pristine reference PDF alone** raises the
same error:

```
ValueError: PDF semantic graph exceeds inspection budget
```

`compare_pdfs(reference, reference)` fails at `texbench/compare.py:438` while
building the **reference** page envelopes, before any candidate page envelope
is inspected.  The retained candidate has 80 valid pages and its 3/3 auxiliary
passes; those facts are unaffected by this diagnosis.

The exact cause is a **factorial re-walk of a shared form-resource
dictionary**, not 500,000 distinct semantic values:

- Reference page 27 (`/Pages` page object `1000 0`) has `/Resources 999 0`
  with `/XObject /Im7 979 0`.
- `/Im7` is a form XObject whose `/Resources` is a **direct** dictionary
  (`objgen (0, 0)`) containing nine form XObjects `/M0` ... `/M8`
  (reference objgens `1011 0` ... `1019 0`; candidate `989 0` ... `997 0`).
- Each `/M0` ... `/M8` omits `/Resources`.  `Envelope.resources()` therefore
  inherits the same direct `/Im7` resource dictionary via
  `obj.get("/Resources", resources)`.
- `resources()` tracks only **indirect** resource-dictionary identities
  (`semantics.py:153-160`).  A direct dictionary has identity `(0, 0)` and is
  never pushed on `resource_stack`.  The form `stack` prevents revisiting the
  same form, but all nine sibling forms are distinct, so the walk enumerates
  every ordered subset/permutation of the nine forms.
- The census counts **986,411 resource calls**, **8,877,691 form entries**,
  **7,891,281 form back-references**, and maximum depth 11 on page 27.  This
  is algorithmic repeated work, not legitimate large content.
- The 500,000-node guard is exhausted after **354,630 nodes** under the
  `/Im7` context and **359,529 nodes** on page 27.  The graph has only **1,088
  distinct indirect objects** and **1,571 indirect-reference calls** up to the
  failure, so the unique graph is small.

The separate 97,321-node cost on page 4 **is** legitimate large content: 97,105
of those nodes are actual content-stream instructions from a vector figure
(`/Im2`, 94,998 instructions; `/Im3`, 1,854; page stream, 253).  That cost must
be preserved, not suppressed.

## Inputs and provenance

| role | path | bytes | pages | SHA-256 |
|---|---|---:|---:|---|
| reference | `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/reference-work/arxiv-2611.14517/work/main.pdf` | 1,840,228 | 80 | `00f4aa3909e86300ee64a297a2df5932cfe8157faa1d026fa40bc152899eaee9` |
| candidate | `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/cases/arxiv-2611.14517/candidate/main.pdf` | 2,132,996 | 80 | `9e0ef31e58196ebee76f4fa67fe050134029e767f3742e6a0f3c386e09c4af86` |

The candidate is the retained stage-2 native-pilot PDF produced by the old
pilot engine `76fd59affe5dec18b4ab9b869dedb52084391b18dee8f3604c866353cc09a01a`
(reader before ObjStm).  It is **not** a current-main verdict.  The reference
is the immutable stage-2 pdfLaTeX artifact.  No reference rerun was performed
for this diagnosis.

Pilot context from `docs/trial/CORPUS-STAGE2-NATIVE-PILOT-2026-11-13.md`:
candidate engine exit 0, valid 80-page PDF, every-pass auxiliary 3/3 pass, then
the public comparer raised the budget error before returning gate/target.  That
is consistent with the measurements here.

## Reproduction

Committed diagnostic scripts are in
`docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/`.  Raw output is under
`/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13/`
(outside git).

```sh
cd /home/philip/.t3/worktrees/latex-rs/t3-a9632264
docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/commands.sh
```

The three steps are:

1. **Public control:** `ref_self_control.py` calls the unmodified
   `texbench.compare.compare_pdfs(reference, reference, ...)`.  It raises the
   exact `ValueError` and prints the traceback.  Log:
   `raw/ref-self-control.txt`.
2. **Original traversal:** `diagnose_inspection_budget.py` subclasses the
   unmodified `Envelope`, preserves the original 500,000-node threshold and
   exact error, and counts nodes, pages, object identities, form entries and
   paths.  Output: `raw/probe.json`.
3. **Diagnostic prototype only:** the same script with `--fixed` tracks direct
   resource dictionaries by identity to measure the proposed fix.  Output:
   `raw/probe-fixed.json`.  This is not the production comparer and produces no
   gate/target verdict.

The public error stack is:

```
compare.py:438  envelope_pages_a = [envelope_a.page(i) for i in range(len(a))]
semantics.py:227 page -> self.resources(resources)
semantics.py:176 form -> self.resources(obj.get("/Resources", resources), ...)
semantics.py:174 canonical(form.stream_dict)
semantics.py:106 raise ValueError("PDF semantic graph exceeds inspection budget")
```

`compare.py:437` computes both document envelopes first; `compare.py:438` then
walks the **reference** pages before the candidate page loop.  The failure is
therefore in the reference envelope, not in a candidate comparison.

## Measurements

### Original traversal (reference and candidate identical)

| quantity | value |
|---|---:|
| budget | 500,000 nodes |
| total nodes at failure | 500,001 |
| failure page | 27 |
| document nodes | 4,706 |
| pages 1-26 nodes | 135,766 |
| page 27 nodes | 359,529 |
| page 27 `check_form_calls` nodes | 4,791 |
| page 27 top-level `resources` nodes | 354,637 |
| page 27 other nodes | 101 |
| page 27 `/Im7` context nodes | 354,630 |
| distinct indirect objects seen | 1,088 |
| indirect-reference calls | 1,571 |

The reference and candidate `page_stats` are identical through page 27,
including page 4, 24, 25, 26 and 27 deltas.  This is evidence that the failure
is a property of the shared PDF structure and the comparer traversal, not a
candidate-only expansion.  It is not a claim that the PDFs are semantically
equal.

### Page 27 path and census

Page 27 resource path (reference object numbers; candidate numbers differ only
by object numbering):

```
page 27 (1000 0)
  /Resources (999 0)
    /XObject /Im7 (979 0)                 form
      /Resources direct (0 0)
        /XObject /M0 .. /M8 (1011 0 .. 1019 0)  forms, no own /Resources
          -> inherit the same direct (0 0) dictionary
```

Census of the original traversal shape on page 27:

| counter | value |
|---|---:|
| resource calls | 986,411 |
| form entries | 8,877,691 |
| form back-references | 7,891,281 |
| maximum form depth | 11 |

For comparison, page 4's census is 3 resource calls, 2 form entries, depth 1.
The 986,411 page-27 resource calls are exactly the sum of ordered subsets of
the nine sibling forms (`9 + 9·8 + ... + 9! = 986,409`) plus the page and
`/Im7` dictionary calls.  The 8,877,691 form entries are the repeated sibling
enumeration (`9 × 986,409 + 10`).  The top repeated sites in the instrumented
walk are `/ExtGState` `/A1` ... `/A5` at 20,864 nodes each, with `resources`
nested 9-10 levels deep.  This is the signature of repeated shared-subgraph
enumeration, not a cycle: the form `stack` does eventually stop revisiting the
same form identity, but only after exploring every ordering of the other eight
forms.

### Why the direct dictionary escapes the existing guards

Source, `bench/texbench/texbench/semantics.py`:

- `103-106`: `self.nodes += 1`; `if self.nodes > 500_000 or len(stack) > 100:
  raise ValueError("PDF semantic graph exceeds inspection budget")`.
- `153-160`: `identity = resources.objgen ... else (0, 0)`; only
  `identity != (0, 0)` is checked against `resource_stack` and pushed.
- `164-176`: forms are guarded by `if obj.objgen in stack`; otherwise the
  recursive call is
  `self.resources(obj.get("/Resources", resources), (*stack, obj.objgen),
  resource_stack)`.
- `186-212`: `check_form_calls()` separately parses content streams and
  rejects actual recursive `Do` execution with its own `checked` set.  The
  resource-inventory recursion is therefore not needed to prove that executed
  form calls terminate.

A direct resource dictionary has `objgen == (0, 0)`.  The code's comment at
`169-172` correctly says shared resource dictionaries are legal and do not
execute a recursive `Do`; the implementation only makes that true for indirect
dictionaries.  Nine forms inheriting one direct dictionary produce a
permutation walk, not a cycle in `stack`.

### Legitimate content versus repeated work

| page | nodes | check-form instructions | resource nodes | classification |
|---:|---:|---:|---:|---|
| 4 | 97,321 | 97,105 | 55 | legitimate large vector form content |
| 27 | 359,529 | 4,791 | 354,637 | repeated shared-resource walk |

Page 4 detail: `/Im2` (`296 0`) is 497,845 bytes / 94,998 instructions;
`/Im3` (`315 0`) is 3,645 bytes / 1,854 instructions; the page stream has 253
instructions.  `253 + 94,998 + 1,854 = 97,105`.  These are actual instructions
that the strict comparer must inspect.  A fix must not cap or suppress them.

## Minimal architectural fix proposal

### 1. Track direct resource dictionaries by stable identity (required)

`resources()` already has the right mechanism (`resource_stack` and
`resource_dictionary_back_reference`) but applies it only to indirect
dictionaries.  Give every resource dictionary a stable identity, including
direct ones, and reuse the parent identity when a form inherits the same
dictionary:

```python
def resource_identity(resources, owner):
    if isinstance(resources, pikepdf.Object) and resources.is_indirect:
        return ("indirect", resources.objgen)
    # Direct dictionary: identity from its owning indirect object and key.
    return ("direct", owner, "/Resources")

def resources(self, resources, stack=(), resource_stack=(),
              *, identity=None, owner=None):
    if identity is None:
        identity = resource_identity(resources, owner)
    if identity in resource_stack:
        return {"resource_dictionary_back_reference":
                len(resource_stack) - resource_stack.index(identity)}
    resource_stack = (*resource_stack, identity)
    # ... existing other/forms/images/type3 enumeration ...
    for _, obj in resources.get("/XObject", {}).items():
        if obj.get("/Subtype") == pikepdf.Name.Form:
            if obj.objgen in stack:
                result["forms"].append({"resource_back_reference":
                                        len(stack) - stack.index(obj.objgen)})
                continue
            nested = obj.get("/Resources", resources)
            nested_identity = (identity if nested is resources
                               else resource_identity(nested, obj.objgen))
            result["forms"].append({
                "properties": self.canonical(obj.stream_dict, ...),
                "resources": self.resources(
                    nested, (*stack, obj.objgen), resource_stack,
                    identity=nested_identity, owner=obj.objgen),
            })
```

Callers pass `owner=page.obj.objgen` for a page resource dictionary and
`owner=obj.objgen` for a form's own `/Resources`.  The exact production form
of the identity helper should use the owning object number and key, not
Python `id()`.

Why this preserves the strict comparison:

- Every **distinct** resource dictionary is still enumerated once under the
  existing rules: the `other` keys are canonicalized, Type3 fonts are
  canonicalized, image and form stream dictionaries are canonicalized, form
  properties are canonicalized, and the forms/images/type3 lists are
  compared.  Non-Type3 font programs remain covered by the existing
  `font_inventory` path; this fix does not touch it.
- A form that inherits the same dictionary now produces the existing
  `resource_dictionary_back_reference` marker instead of re-enumerating the
  same ancestor dictionary.  The marker is a checked value: reference and
  candidate must agree on the inheritance relation.  If a form has its own
  distinct `/Resources`, it is not `nested is resources`; it is recursed and
  compared normally.
- `stack` still detects form cycles, `resource_stack` still detects resource
  cycles, `check_form_calls()` still rejects recursive executed `Do`, and the
  500,000-node threshold and exact error remain unchanged.
- The fix does not omit any value the current envelope checks; non-Type3 font
  programs remain checked by the existing `font_inventory` path, and metadata,
  outlines and custom info are untouched.  This is not an alias, a compression
  exemption or a gate relaxation.

This is the minimal fix indicated by the source.  It makes direct and indirect
shared pools behave consistently.

### 2. Optional cycle-aware memoization (not required for this case)

If larger ordinary documents still approach the unchanged 500,000-node guard,
memoize `canonical()` results for **acyclic** indirect objects by `objgen`.
Only cache a completed value if its subtree produced no `cycle_to_ancestor`
marker; a cached value is then stack-independent and exactly the value the
current walk would produce.  Do not cache values that contain stack-dependent
cycle markers.  This reduces repeated shared font/image/resource walks across
pages without changing any checked value.

`check_form_calls()` could likewise cache parsed instruction lists by stream
identity, keeping its existing `checked` recursion guard.  Page 4's 97,105
instructions are legitimate large form content, not repeated work; this
memoization is optional and should not be used to cap it.

### 3. Resource bounds

Keep the existing guards exactly: 500,000 nodes, `len(stack) > 100` in
`canonical`, `len(stack) > 50` in `resources`, outline depth 100 and 10,000
outline entries.  With direct resource identities, `resource_stack` grows only
with ancestor resource dictionaries, and a repeated identity is cut
immediately; the unchanged 500,000-node guard remains the bound for any
remaining legitimate graph.  Do not raise the budget, and do not add a
page-range or object-number shortcut.

### Diagnostic prototype result (not a verdict)

The `--fixed` diagnostic prototype (process-local direct-dictionary identity,
not production code) completes both 80-page PDFs:

| quantity | original | fixed prototype |
|---|---:|---:|
| status | budget error at page 27 | completed |
| total nodes | 500,001 (stopped) | 271,688 |
| headroom to 500,000 | 0 | 228,312 |
| page 27 nodes | 359,529 (partial) | 4,937 |
| page 4 nodes | 97,321 | 97,321 |
| page 39 nodes | not reached | 6,975 |
| document envelope SHA-256 equal | n/a | true |
| all 80 page-envelope SHA-256 equal | n/a | true |

The equality is only for the diagnostic envelope prototype (catalog, custom
info, outlines, page extras, resources, annotations).  It is **not** a
gate/target result, and glyphs, paths, images, fonts, links, rasters and target
content streams were not compared in this diagnosis.  The original public
comparer remains blocked until a production fix is implemented and a real
strict inspection passes.

## Not claimed

- No production engine, harness, Cargo, vendor, schema, format, normalizer,
  golden, PLAN, MANAGER-NOTES, package or paper change.
- No Rust build, full suite, benchmark or corpus campaign.
- No gate relaxation, budget increase, alias/key suppression, metadata/font/
  resource omission, fake pass, or engine blame without proof.
- No gate/target verdict for 2611.14517; it remains a comparer inspection
  block, not a pass and not a native error.
- The candidate is from old pilot engine `76fd59...` (reader before ObjStm),
  not current main.  No current-main verdict is claimed.
- No reference rerun beyond the reference-against-itself control; retained
  reference PDFs were used.
- No 100-document, acceptance, TRIP/e-TRIP, whole-PDF identity or general
  font/TTF/object-stream claim.
- No work on the held ligature candidate and no merge.

## Artifacts

Committed feature files:

- `docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/diagnose_inspection_budget.py`
- `docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/ref_self_control.py`
- `docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/commands.sh`
- `docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/counts.json`
- `docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/inputs.sha256`
- `docs/trial/pdf-inspection-budget-diagnosis-2026-11-13/SHA256SUMS`

Raw evidence (outside git):

- `/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13/raw/probe.json`
- `/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13/raw/probe-fixed.json`
- `/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13/raw/ref-self-control.txt`
- `/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13/raw/commands.stdout.txt`
- `/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13/raw/ref-self/`

Input hashes are in `inputs.sha256`; committed-file hashes are in
`SHA256SUMS`.  Raw PDFs and full logs are not added to git.
