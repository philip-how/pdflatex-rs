# Physical-word compatibility: source seams, minimal state, feasibility (2026-11-14)

Status: **research / design only.** No production engine, harness, schema, format,
golden, normalizer, budget, guard or source-document change. No new waiver.
14505 remains **RED**, 08149 remains **NOVERDICT**, the font-six deferral remains
**font-six only**. Current 108 checkpoint / 106 full-pass state is unchanged. No
acceptance, performance or full-parity claim.

Actual UTC at start **2026-11-14T00:55:44Z** (Saturday, paid window open), first
tool check **00:56:28Z**. `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md`
were read first. The one-time pause
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` is enabled, bound to
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, `nextRunAt=2026-11-16T00:55:00.000Z`.
Work stayed inside the 20–30 minute target, with a hard self-stop before 01:31Z. The report closed at 01:04Z, before
the stated 01:06Z checkpoint target; that future target was not a delivered
checkpoint. No polling, subagent, review, PR, new
worktree, main/trial/sibling push, corpus run, debug/reference build or raw-word
capture was done.

Inputs read: `FULL-PAPER-DESTINATION-MEASUREMENT-2026-11-14.md`,
`FONT6-ADJACENCY-BOUNDARY.md`, `FONT6-REFERENCE-DEBUG-2026-11-13.md`,
`NESTED-TRANSFORM-DESTINATION-2026-11-13.md`, and
`/var/tmp/nested-dest-audit-96d978c/AUDIT.md`. Their measurements are treated as
complete and are not repeated.

## Verdict

**Mechanics are feasible; the previously proposed “three-word shadow initialized
from actual backing bytes” is not implementable as written.** The existing typed
state does not contain the information, and Rust padding is not a source model.

The only source-faithful incremental route is a **parallel source low-memory
model** driven by the engine's own allocation/free/copy/mutation events, with its
initial state produced by the engine's own INITEX/format build and persisted with
the format. A destination-only field shadow cannot recover the height/depth words:
they are stale payload whose measured values vary with allocation history
(356, 459, 764, 842, 1520, 1566, 87,283, 131,072 observed), and no native typed
field stores them. A full engine/allocator rewrite is **not proved necessary**;
the parallel model is smaller, but it is still a cross-cutting subsystem.

The blocking unknown is not the raw-word mechanism (demonstrated below). It is
**event-stream equivalence**: whether the Rust engine performs the same
source-variable-size `get_node(s)`/`free_node(p,s)` sequence and the same source
word writes as INITEX and the document run. Without that, a physically consistent
shadow produces *a* history, not the reference history. Phase 0 below is the
smallest decisive test and must pass before production work.

## 1. Source producers → Rust seams

Pinned source: `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`
(the audit's pinned canonical file). Rust: `crates/lrs-vm/src/...` at `301fed5`.

### 1.1 Variable-size allocation / free / format state

| source producer | source lines | Rust seam | what is lost |
|---|---|---|---|
| `mem` layout and pointers `mem_bot`, `lo_mem_max`, `hi_mem_min`, `rover` | 3044–3064, 3190–3194, 3925 | no analogue; `NodeArena { slots: Vec<Option<NodeSlot>>, free: Vec<NodeId> }` at `nodes.rs:1380` | addresses, rover, coalesced ranges, boundary words |
| `get_node(s)`, first-fit/rover, merge, split, grow | 3207–3252 | `NodeArena::alloc` `nodes.rs:1453` | size `s`, physical address, free-ring writes; alloc is a LIFO `free.pop()` |
| `free_node(p,s)` header `node_size`, `link=empty_flag`, `llink/rlink` | 3290–3301 | `NodeArena::free_node` `nodes.rs:1465` | all header words; free turns the slot into `None` |
| `sort_avail`, merge then address-sort, `rlink(last)=max_halfword` during sort | 3310–3335 | none | sorted ring and terminator state; `live_count` is not this |
| format dump: `sort_avail`; dump free blocks, `lo_mem_max`, `rover`, high region, `avail` | 32945–33001 | `FormatNodeArena` capture `nodes.rs:1400`; `snapshot.rs:89,368`; restore `nodes.rs:1414`, `snapshot.rs:543` | free-block payload bytes, addresses, ring; format stores typed live slots and NodeIds |
| source node words: type/subtype/link packed in word 0, payload words | 3335 ff. | `Node` enum `nodes.rs:982` + links | word-level layout is reconstructed semantically, not stored |
| `copy_node_list(p)` copies every word, including stale dimensions | 4600–4623 | `NodeArena::copy_node_list` `nodes.rs:1615` | Rust copies semantic fields; for `Dest` it already carries `width/height/depth` (`nodes.rs:466`), so dimension copy is adequate *if the source seed exists* |
| one-word `get_avail` / `free_avail` high-memory AVAIL stack | 3108–3155 | `TokenList(pub Rc<[Token]>)` `ids.rs:29`; no arena | source high-memory pool is bypassed entirely; it is a separate region and normally does not share low free blocks |
| `\pdfdest` scan: only FITR writes `p+1..p+3`; other types leave words untouched | 35061–35143 | `pdfext.rs:1595–1683`, writes `NULL_FLAG` for non-FITR; `PdfWhatsit::Dest` at `nodes.rs:466` | the raw words are deliberately discarded and replaced by a sentinel |
| `do_dest`, matrix-active XYZ/FitH/FitV/FitBH/FitBV read `pdf_width/height/depth` by value | 36704–36758 | `shipout.rs:3998` `do_dest`, `dest_rect` `shipout.rs:3632` | `dest_rect` substitutes `(0,0,0)` for non-FITR (`shipout.rs:3654–3658`) |
| `set_rect_dimens` writes `pdf_left/top/right/bottom` = `p+1..p+4` | 36434–36462 | `shipout.rs:3574` returns a `PdfRect`; for `Dest` it does not write back to the node | future owners of the slot do not inherit the rectangle words |
| live mark words (`pdfannot`, `pdfstartlink`) | 34903–34945 | `PdfMarkGeometry` `pdf/link.rs:23–55`; fields `nodes.rs:448,460`; mutations `shipout.rs:3698–3986` | precedent: 4 raw words *are* modeled and copied; format reset reconstructs from dimensions |

The measured aliases are source properties, not Rust properties:
`pdf_width(#) == mem[#+1].sc`, `rlink(#) == link(#+1)`, `empty_flag ==
max_halfword`, and `free_node` writes the header while `get_node` clears only
word 0. In the debug build, `.sc` overlays the right half (`u.CINT` after the
`junk` half); this is why the free-list `rlink` can be observed as width.

### 1.2 What shares the source pool but bypasses `NodeArena`

- **Token lists**: source one-word nodes in the high-memory AVAIL region
  (`get_avail`, 3108–3155). Rust `TokenList` is `Rc<[Token]>`. This bypasses
  `NodeArena` but is a different source region; it matters for `hi_mem_min` and
  memory-exhaustion behavior, not normally for low-memory node adjacency.
- **String pool / eqtb / hash / font info / PDF objects / semantic nest**: not
  variable-size low-memory nodes; no raw-word source for this gap.
- **Char nodes**: source one-word high-memory records (`type` omitted). The Rust
  `Node::Char` lives in the same `NodeArena` as low-memory nodes, so NodeId order
  is *not* source address order. A shadow must route char nodes to the high
  region (or ignore them for low-memory queries) rather than assign them low
  addresses.
- **Boundary/sentinel words**: `lo_mem_max` and the format's head sentinels
  (`mem_top-…`) are not nodes and have no Rust object.
- **`UnsetNode` span lists**: represented as `Node::Span` in the same arena, but
  source span records are separate allocations; sizes and addresses must be
  mapped, not inferred from list order.

### 1.3 Needed source sizes and aliases

A shadow needs an exhaustive `Node -> source_word_size` mapping, not a subset:
box/unset 7, rule 4, ins 5, mark 2, adjust 2, ligature 2, disc 2,
whatsit subtype-dependent (`pdf_dest` 7), math 2, normal noad 4,
radical/accent noad 5, fraction noad 6, style 3, choice 3, glue NODE 2
plus separately shared glue SPEC 4, kern 2, margin-kern 3, penalty 2,
span record 2, char 1 (high region). The engine has no
such table today. It also needs word-layout writers for every mutation that can
later be inherited: box dimensions, glue spec, rule dimensions, mark/whatsit
payload, `copy_node_list`, scanner writes, and `set_rect_dimens`.

Bounds measured by the completed work, usable as validation targets only:

- Full paper `table.8`: `p=27570`, raw `p+1..p+3 =
  268435455/87283/268435455`, parent `27577`, matrix-active XYZ consumes them.
- Reduced twin: `p=2135`, `268435455/842/268435455`; reduced allocations also
  showed `459/131072`, `1520/…`, `1566/…`, `764/…`, and zero triplets.
- Font6: ligature at 995 (`w0=6,0`, `w1=6,14`), reentry reads word 997 of a live
  adjacent ligature; one perturbation moved it to 955/957 with the same class.

These are **targets/controls**, not seeds. No constant may be encoded.

## 2. Minimal reproducible initial state from native semantics

The correct source of initial state is **the engine's own INITEX/format build**,
not the oracle `.fmt` and not test outputs:

1. Start the shadow from the source initial memory shape (`mem_bot` and the
   single low free block; `rover`; boundary words).
2. Drive it from the engine's own `get_node`/`free_node` calls and word writes
   during format build. Token/high-memory events go to the high-region model and
   do not consume low blocks.
3. Before capture, run the source `sort_avail` equivalent (merge, address sort,
   temporary `max_halfword` terminator, final circular relink).
4. Persist the low words plus `mem_bot`, `lo_mem_max`, `rover`, `hi_mem_min`,
   `avail` in a **new versioned format section**; restore it before any document
   allocation.
5. During the document run, the same hooks update the shadow; queries are
   `raw_word(address, offset)` for `char_pw` reentry and `dest_rect` dimensions.

This is reproducible from native semantics *if and only if* the engine's
allocation order, sizes and writes match the reference's. That is the Phase 0
question.

Ordering/writes currently discarded:

- allocation order and `s` (LIFO NodeId reuse is not source first-fit/rover);
- free header words and coalescing/ring state;
- payload words of freed nodes (the direct source of destination height/depth);
- `sort_avail` terminator and format free-block payloads;
- `set_rect_dimens` writes to `p+1..p+4` for destinations;
- boundary/sentinel words and high/low region split.

Can existing typed state reconstruct them? **No.** `Dest { width, height, depth }`
holds only the scanner result (`NULL_FLAG` for non-FITR) and copies it; it does
not hold a prior owner's payload. `PdfMarkGeometry` shows that a *known* raw-word
window can be modeled and copied, but it is initialized from semantic dimensions,
not from physical history. No amount of reordering typed nodes yields the
discarded payload bytes. This is a proof of insufficiency, not a preference.

## 3. Standalone prototype: what it does and does not show

`lowmem_prototype.rs` (this directory, outside production paths) is a safe-Rust
model of the source variable-size allocator: two-half words with `.sc` over the
right half, `get_node`, `free_node`, merge/split, `sort_avail`, raw-word queries,
and a ligature-adjacency read. `prototype-output.txt` is its actual output.

It shows:

- width aliases the free-list `rlink`/`empty_flag` word; height/depth are
  inherited payload;
- two runs with identical typed destination identity and cursor but different
  discarded history produce different height/depth;
- a ligature's `p+2` returns the adjacent word class (live glue in the control).

It does **not** show engine integration, source event-stream equivalence, or
reproduction of the paper. The prior payload values are hand-fed synthetic
inputs to isolate mechanics. This is deliberately not evidence that matching
destination words can be produced by the current engine.

Repro: `rustc --edition 2021 -O lowmem_prototype.rs -o /tmp/lowmem && /tmp/lowmem`
(warnings about the unused `lo_mem_max` field are expected).

## 4. Reviewable scope recommendation

### Recommended: Phase 0 first, then a bounded parallel shadow (conditional)

**Phase 0 — event-stream equivalence (smallest next runnable experiment, no
engine change, no new build).** Using the retained pristine reference debug
binary and the reduced twin only:

- GDB-log every `zgetnode`/`zfreenode` call after format load: `s`, returned
  `p`, and whether the node is low or high memory.
- Add a temporary test-only observer around `NodeArena::alloc`/`free_node` in a
  scratch copy (or derive the stream from a standalone harness) and log
  `(kind, size, order)` for the same reduced twin.
- Compare streams up to the destination allocation and the ligature adjacency.

**Success criterion:** after removing high-memory/char events and mapping sizes
from the Node variants, the low-memory event sequence and the destination
allocation address/reuse match for the reduced twin; feeding that stream into the
prototype reproduces the measured reduced destination words and the font6
adjacent-word class. Then the shadow is a viable bounded route.

**Failure criterion:** the first divergence is identified with its source call
and Rust call. If divergence is in the document run, scope the missing event;
if it is in format build, Phase 0b must compare format-time events before any
format section is added. Stop; do not guess sizes or seed words.

**Phase 1 — parallel shadow (only if Phase 0 passes).** Add a
`SourceLowMem { words, mem_bot, lo_mem_max, rover, ... }` beside `NodeArena`,
keyed by NodeId for live low nodes. Hook `alloc`/`free_node`/`copy_node_list`,
the `\pdfdest` FITR writes, `set_rect_dimens` rectangle writes, and any other
word mutation that can be inherited. Read it only at the two source-consumer
sites (`char_pw` reentry and matrix-active destination dimensions). Persist it
in a versioned format section with `sort_avail` at capture.

Subsystems/format impact:

- `nodes.rs`: size table, NodeId↔address map, hooks; no change to typed node
  semantics.
- `pdfext.rs`/`shipout.rs`: write/read hooks at the exact source points; keep
  non-matrix and FITR behavior unchanged.
- `snapshot.rs`/format: new section and version gate; old formats must either
  reject with a clear version error or be regenerated (no silent fallback).
- Paragraph/font code: `char_pw` reentry reads the shadow word; controls must
  keep font7/font6plain/font6level1 behavior.

Risks: (a) event-stream drift, the main risk; (b) exhaustive word-write coverage
(any missed mutation silently changes future payload); (c) format schema/version
and old-format load policy; (d) memory/perf overhead (a few hundred KB and a
mapping, low relative to current runtime); (e) the paper's 87,283 may be
format-restored rather than run-generated, so Phase 0 must include format-time
state; (f) false confidence from a single document — validation must use the
reduced twin, the font6 controls, and multiple perturbations.

### Rejected for now

- **Destination-only three-word shadow seeded from Rust backing bytes**: not
  implementable; typed storage has no such bytes, and padding/unsafe reads are
  neither safe nor source-faithful.
- **Constants/sentinels/name-font-coordinate branches**: unauthorized and
  contradicted by the measured variation (p1/p2, perturbations).
- **Whole allocator rewrite**: not proved necessary. A raw `Vec<Word>` backing
  store would naturally provide the words, but replacing `NodeArena` is a larger
  change than the parallel model and should be considered only if Phase 1 shows
  the parallel mapping cannot be kept faithful.

### Proved / upper bound / unknown

- **Proved:** destination dimensions are raw source words; free headers alias
  width; copy preserves them; `set_rect_dimens` overwrites them; font6 reads the
  adjacent physical word; typed state lacks the payload.
- **Upper bound:** a source low-memory model including format-time free blocks
  and all word writes is sufficient to answer the queries; it may be larger than
  the minimum.
- **Unknown:** whether the Rust event/write stream equals the reference's;
  whether full-paper `p+2/p+3` values are format-restored or run-generated; the
  exact minimum write set; whether old-format compatibility is required.

## Evidence, immutability, hashes

- New path only: `docs/trial/physical-word-feasibility-2026-11-14/`.
- Original artifacts and prior reports untouched; `MANAGER-NOTES.md` and
  `PLAN.md` untouched.
- `SHA256SUMS` is self-excluding and covers this report, the prototype source,
  and its output.
- No production binary/format/golden/source changes; no gates run; no claims
  changed.

Gate outcome unchanged: **14505 RED / NOT ACCEPTED**, **08149 NOVERDICT**,
font-six deferral only font-six.

Actual UTC at close: **2026-11-14T01:04:00Z**, before the five-minute checkpoint
target and far before the 01:31Z cap.

## Manager qualifications before Phase 0

The list above is a starting map, not an exhaustive audited size table.
Particularly, glue nodes and glue specifications are distinct allocations:
WEB 3724/3736 uses `small_node_size=2` for a node, while `new_spec`
(WEB 3710) allocates `glue_spec_size=4` from the SAME low-memory pool.
Native `eqtb.rs:601` stores a copyable inline `GlueSpec`, including in glue
nodes and register/parameter values. These allocation/refcount/free events
therefore bypass NodeArena altogether and must be included in any event
comparison. Merely filtering character nodes from NodeArena events is not
enough to establish source event equivalence.

The prototype is synthetic aliasing illustration, NOT a source-exact
allocator port or differential proof. It uses `NULL=0` instead of the
reference's negative pointer null, changes the singleton exact-fit branch,
and manually installs the terminator after sorting. Its size/subtraction,
ring-order and growth behavior have not been certified against WEB. Do not
feed real traces to it as a trustworthy replay engine without correcting and
testing those differences. No production work is approved by this prototype.

A parallel low-memory history is one candidate route, not a proof of the
unique smallest solution. Phase 0 should first identify an actual allocation/
write mismatch and its responsible source/native call paths, including glue
specifications, before a format/schema or broad arena change is proposed.

## Superseding Phase 0 result

See `../physical-word-event-comparison-2026-11-14/REPORT.md`: the paired
INITEX experiment measured the missing glue-spec allocation/final free,
parent/child copy-order difference, and destination initialization difference.
The suggested observer-only follow-up is no longer an unanswered experiment.
The size table above describes bare WEB definitions, not this configured
SyncTeX-enabled oracle: directly observed glue/kern nodes are four words and
boxes nine words. Source glue specifications remain four words. A future
physical model must use generated/configured source sizes and account for
shared specification lifetime outside NodeArena. No production compatibility
model or case acceptance is established by these research artifacts.
