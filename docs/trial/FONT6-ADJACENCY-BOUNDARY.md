# Font-ID-6 adjacency boundary — source/feasibility report

Status: HOLD. Source feasibility only; not acceptance or correctness.

## Contract read

`pdftex.web` SHA `a40dcca5…6529e6`. A ligature is exactly two low-memory words: allocated with `small_node_size=2` (3495), `type(p)=ligature_node(6)`, and the second word `lig_char(p)=p+1` stores `font`/`character` (3528–3543). `get_node` sets only `link(r):=null` (3227) and does not zero the rest; live nodes have no size field (3044–3052). `free_node` turns the first word into a free-block header (`link=empty_flag`, `info=size`) and links the block into the rover ring (3290–3297). Low memory also contains the `lo_mem_max` boundary word, initialized `link=null, info=null` (3928); allocations end at `lo_mem_max-1`.

`char_pw` unwraps a non-char pointer only once: if `type(p)=ligature_node`, it sets `p:=lig_char(p)` (20877–20880), then reads `font(p)`/`character(p)` (20883–20890). On reentry, `lp` is the earlier `p+1` (20886). Because the stored font is 6, the bytes at `p+1` are also `type=6`; `char_pw(p+1)` therefore descends to `p+2`.

## What `p+2` can be

`p+2` is outside the ligature object. For a size-2 allocation it is the next physical low-memory word, but its meaning is allocator state, not node semantics. It can be:

- the first word of an adjacent live low-memory node: its `type`/`subtype` bytes, not a font/character pair;
- a free-block header: `empty_flag=65535` plus block size, not a glyph;
- the `lo_mem_max` sentinel (`null`/`null`);
- an old boundary word after low-memory growth (3238–3248).

It cannot be a high-memory char node: char nodes require `p>=hi_mem_min` (3385), while `p+2<=lo_mem_max<hi_mem_min`. Which case occurs in the minimal run is unknown; no supplied artifact records it. The observed `lpcode\f0=0` is not evidence for any adjacent value.

## Semantic inference

Cannot infer `font(p+2)`/`character(p+2)` semantically. Their values depend on split/merge/free history, format dump layout, rover position and prior allocations. A typed `NodeArena` can represent logical node identity and list links, but low memory has no physical boundary tags or next-physical pointers. The current typed links alone do not determine `p+2`. Reproducing the physical relationship would require additional allocator/format-layout state, outside this bounded source check. Such state could be modelled safely in Rust; its necessary extent has not been established by an instrumented run. No stable semantic relation was established here.

## Exact next step (not run here)

Add one compile-time debug print in `char_pw`/`cal_margin_kern_var` logging `p`, `mem[p].hh`, `mem[p+1].hh`, `mem[p+2].hh`, `is_empty(p+2)`, `lo_mem_max`, `hi_mem_min`, `rover`; build once, run the exact `font6-min/ref/main.tex` once. Repeat with one harmless extra allocation to test stability. This decisively classifies `p+2`; until then, do not encode a constant or guessed value.

Manager note: this preserves the free worker's previously uncommitted report.
The exact adjacent word remains unmeasured. This is not an approved scope
exception or proof that the entire allocator must be replaced. The next
step is the bounded matching-reference debug run described above.

## Status update (appended 2026-11-13)

The bounded debug run was subsequently completed in
`FONT6-REFERENCE-DEBUG-2026-11-13.md`: the reentry word was measured as a live
adjacent ligature node (and, in another edge, a live glue-node word).  The
approved partial ligature correction is integrated with this font-ID-6 gap
still open as a user-deferred P2; the permanent ignored oracle remains red and
no allocator/physical-adjacency implementation was added.  See
`APPROVED-LIGATURE-INTEGRATION-2026-11-13.md`.
