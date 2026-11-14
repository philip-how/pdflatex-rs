# V10 pending PDF owner validation repairs

Status: **tested repair, unmerged, independent focused HIGH recheck required**.
Source/test commit `209cc8acf07e0d132855185fad1e225323ef04e0` repairs the
HOLD on exact `c6f24c85`. Only `checkpoint/loaded_pdf.rs` and its tests change.
The original report is retained as `original-HOLD-review.md` with actual
independent counterexample paths. No source approval is inferred from tests.

## Findings and corrections

F1: the original catalog token check missed State-owned pending PDF token lists.
The shared State/runtime validator now audits **all live PDF nodes** through
their existing typed snapshot capture seam, plus all object-table token owners
through `capture_table`. Every resulting token list is checked against the
actual State eqtb. This includes actions, optional attributes/files, annotations,
destination names and raw-object definitions; it avoids another partial manual
list of action variants. The separate catalog-table check remains. The audit
runs at capture and after restoring actual State, before append/publication.

F2: pending Link/Annot writers cannot claim the active object-stream container.
A shared writer-role check also refuses two pending nodes claiming the same
object. It runs jointly with the existing persistent/runtime membership checks.
The original independently recorded container counterexample wrote a damaged
PDF while returning success; both pending node kinds now have framed refusal
regressions, including updated last-link/digest association as appropriate.

F3: this narrow profile now **explicitly refuses any live PDF node outside the
unshipped page list**. The bounded page traversal records its node set; an arena
scan detects retained boxes/other roots outside it. Ordinary boxes without PDF
nodes are unaffected. This conservatively closes the declared refusal boundary;
it does not implement general boxed-PDF continuation. A genuine legal fixture
stores a literal in box0 and uses it after the marker: native compilation works,
checkpoint capture refuses with the intended non-page-root reason and no capsule
or PDF. All non-page token owners are still audited by F1.

## Proof and validation

Five new framed token-owner controls cover Link action, Link attribute, Annot
data, Dest name and raw-object data. Two controls cover Link and Annot claiming
the active container. One covers duplicate pending writers; one covers an
outside-page PDF node. All nine reach their intended semantic refusal, leave
captured log/aux unchanged and create no PDF. The existing 23 cases remain:
**32 framed semantic cases**. The genuine boxed-literal capture refusal is
additional. Digest/frame validity does not replace these semantic checks.

Focused: **3 units, 1 negative/retry/rollback process test, 1 independent-process
positive test**, all pass. A new non-ignored unit checks actual non-page PDF
nodes and raw token owners. The existing same-VM append-failure retry and late
lookup rollback still pass. Full native suite: **577 passed / 0 failed /
62 ignored**, 24 result sections (held576/0/62 plus one unit), one final run.

Complete actual native and prepared-format fresh-resume log/PDF/aux bytes were
independently reread and compare equal; both sets are committed under `primary/`.
The resumed PDF is 18,662 bytes, SHA-256
`91eb41adf2cb4c4870ea9db89c0e4e3b69a7d91624293bfbb4674cf41101b8da`.
MuPDF confirms a real URI OpenAction dictionary and URI Link annotation.
The full-load route equality is also asserted by the positive driver before it
resets prefixes and executes the prepared-format route. Normal test stack;
RUST_MIN_STACK is unset. No timing/format/reference/full108 campaign occurred.

`summary.json` records exact helper, retained helper/format, output and raw
manifest identities. Raw evidence remains in
`/var/tmp/v10-review-repair-2026-11-14/`; its manifest excludes itself. The
retained original V10 helper and genuine schema33 format are unchanged.

## Scope

Private V10 unchanged-source, stable positive VMODE, created-new oneaux,
pre-first-shipout subset only. No default/older profile/backend/schema changes,
new public API, second pass, suffix edit, second output/hyperref, performance,
corpus or filesystem/PDF transaction claim. Existing capture-side post-openout
limitation remains. Integrity checks detect accidental corruption, not hostile
authentication. Corpus remains106 verified passes plus two accepted limitations;
font-six deferral remains confined to font-six.
