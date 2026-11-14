# 14505 table.8 destination: full-paper raw-word measurement (2026-11-14)

Status: **research/evidence only.** One focused matching-reference debug replay of
the retained 14505 source plus its source-owned `main.bbl` reached the exact
retained reference PDF and measured `table.8` at destination construction and at
matrix-active `set_rect_dimens`. The measured raw words reproduce the retained
serialized destination `[page 34 /XYZ 471.572 4179.468 null]` exactly after the
sp-to-bp conversion. No engine, schema, format, harness, comparer, gate,
package, source, PDF, auxiliary, binary or format change is made. 14505 remains
**RED / NOT ACCEPTED**; 08149 remains **NOVERDICT**; the font-six deferral is
unchanged and applies only to font-six.

Actual UTC at start `2026-11-14T00:30:06Z` (Saturday, paid window open).
`docs/trial/MANAGER-NOTES.md` was read first. The manager's verified one-time
pause `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` is bound to manager
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47` with `nextRunAt=2026-11-16T00:55:00.000Z`;
work stayed inside the 25–35 minute budget target and stopped before that hard
pause. No polling, subagent, review, PR, second worktree, main/trial/sibling
push or corpus campaign was used.

## Retained inputs and exact pass schedule

- Source: `/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/sources/arxiv-2611.14505`
  (retained source tree digest `a0021ece75ceeaabf368c2947bfea8eef6c1f42fa95d9761f8356c37c0d1afdf`).
- Source-owned `main.bbl` present before pass 1: 37,797 B SHA-256
  `afdc45d5d0112d3cb98bdc684958d4b7d08138120f645260caabf9f9cfbfd510`.
- Three serial passes, fresh scratch directory, unmodified retained source and
  bbl, frozen environment
  `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp`,
  `-no-shell-escape -interaction=nonstopmode -halt-on-error -file-line-error
  -recorder -synctex=1 main.tex`, no external commands.
- Installed oracle: `/home/philip/.TinyTeX/bin/x86_64-linux/pdflatex`
  (pdfTeX 1.40.29), binary SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Debug reference: existing unmodified `pdftex-pristine` SHA-256
  `cc5563287a4715ac4fcf82a47be547d016da98ceab31474555922f64507c82cf`,
  used with the installed `pdflatex.fmt` (SHA-256
  `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946`),
  `TEXMFCNF=/home/philip/.TinyTeX/texmf-dist/web2c TEXMFROOT=/home/philip/.TinyTeX`.
  No reference build, format build or instrumentation research was repeated.
- Workshop: `/var/tmp/nested-dest-14505-replay-2026-11-14/` (outside Git).

## Matching-reference validation (full paper, not reduced)

Both engines were run over the same retained source/bbl with the same three-pass
schedule:

| pass | oracle PDF SHA-256 | debug PDF SHA-256 | aux SHA-256 |
|---|---|---|---|
| 1 | `38383894…5370ce` | `38383894…5370ce` | `ccfc4265…d0c0ef` |
| 2 | `db8cdaf8…5697a3` | `db8cdaf8…5697a3` | `272aeab9…edc8b` |
| 3 | `db8cdaf8…5697a3` | `db8cdaf8…5697a3` | `272aeab9…edc8b` |

The pass-2/3 PDF is byte-identical to the retained reference
`db8cdaf87143f7dd6cbe70d5f61ca885226d9b49c222d9a2bc510f81895697a3`
(1,480,610 B). The debug trace pass was a separate pass 3 started from the exact
post-pass-2 `main.aux`/`main.out` bytes; under GDB it still produced the same
reference PDF SHA-256 and aux. Thus the debug process that yielded the measured
words is validated against the installed reference **on the full paper**, not
only on reduced fixtures. The stripped installed oracle itself was not read
internally; all internal-word evidence below is from the byte-identical debug
process.

## Measured `table.8` state

Name `table.8` was decoded from the live destination token list at `do_dest`
(one trailing token in the decoded display is not part of the PDF name; matching
was by the `table.8` prefix and the resulting coordinates). Measured at
`zdodest` entry, before `set_rect_dimens` overwrites the rectangle words:

| field | table.8 (full paper) | reduced twin table.1 (independent check) |
|---|---:|---:|
| node `p` | 27570 | 2135 |
| type | 0 (`xyz`) | 0 (`xyz`) |
| named | 1 | 1 |
| id token-ref | 4413174 | 4615133 |
| raw `p+1` width | **268435455** (= `max_halfword`/`empty_flag`) | **268435455** |
| raw `p+2` height | **87283** | 842 |
| raw `p+3` depth | **268435455** | 268435455 |
| `x`, `y` | 22538971, 58990479 | 36244998, 44639296 |
| `curh`, `curv` | 22538971, 58990479 | 36244998, 44639296 |
| parent box `p` | 27577 | 2142 |
| parent width/depth/height | 0 / 0 / 0 | 0 / 0 / 0 |
| `\pdfdestmargin` | 0 | 0 |
| page height | 52099153 sp | 52099153 sp |
| effective matrix | `a=0 b=1 c=-1 d=0 e=24216780 f=-16041654` | `a=0 b=1 c=-1 d=0 e=27949137 f=-12259819` |

After the matrix-active `set_rect_dimens` call the same node held
`left=31020823, top=-222833619, right=299543561, bottom=45601836` sp. The
serialized PDF value is

- `X = left / 65781.76 = 471.571800…` → `471.572`
- `Y = (cur_page_height - top) / 65781.76 = 4179.468168…` → `4179.468`

exactly the retained reference coordinates. The reduced control independently
reproduced the audit words (`p=2135`, `w/h/d = 268435455/842/268435455`) and
serialized to `311.461 / 4445.315`, also exact. The earlier apparent discrepancy
between the captured rectangle and the PDF was only the sp-to-bp divisor
(`1 bp = 65781.76 sp`), not a state mismatch. No mag scaling is involved.

Therefore, for this valid input, the positive `max_halfword` width is directly
measured on the full-paper `table.8` node (not inferred from coordinates), the
height is 87,283 sp and the depth is also positive `max_halfword`; the
matrix-active XYZ consumes these by value. The resulting `ΔY` versus native is
`4080.697168… bp`, with width as the dominant term and exact residual rounding
accounted for. `table.8` is not a pointer null (`-268435455`) or running
`null_flag` (`-1073741824`).

Node identity: the full-paper node measured at shipout is `p=27570`; its
scan-time allocation pointer was not traced in this run. In the reduced twin,
the `do_dest` node is demonstrably a copy (`p=577` from allocation `p=763`;
perturbed `p=1000` from `p=761`) and the copy carries the allocation's raw
words, consistent with the audit's source proof. The full-paper copy chain
remains unmeasured.

## Producer provenance (priority 2): bounded allocation/free evidence

The allocation-event probe was completed after an initial GDB `finish` attempt
failed (preserved as `alloc-2135.gdb`/`alloc-2135.log`; `finish` inside a
breakpoint command list returned to `znewwhatsit` without resuming the list).
The working probe broke at the post-`get_node` instruction in `znewwhatsit`
(`s=19, w=7`) and read the returned pointer plus raw `p+1..p+3` **before** the
destination scanner writes anything. On the corrected twin, second-pass state:

| destination allocation `p` | raw `p+1` width | raw `p+2` height | raw `p+3` depth | later life |
|---:|---:|---:|---:|---|
| 353 | **268435455** | 356 | **268435455** | dest, then box/glue |
| 763 | **268435455** | 459 | 131072 | dest |
| 1517 | **268435455** | 1520 | **268435455** | dest |
| 1563 | **268435455** | 1566 | **268435455** | dest |
| 1996 | 0 | 0 | 0 | dest |
| 1989 | 0 | 0 | 0 | dest |
| 1982 (explicit FITR) | 0 | 0 | 0 | scanner later writes 655360/1310720/327680 |

At free, the same destination nodes still held those words; the explicit FITR
node held exactly the scanner-written 655360/1310720/327680. Free-node events
also showed non-destination prior lifecycles for the same physical slots (e.g.
`p=353` also lived as `s=9, type=0, w/h/d=46661633/235932/550500`; `p=2135`
lived as `s=4, type=10, w/h/d=-268435455/1/35`). The key aliasing is source
`pdf_width(#) == mem[#+1].sc`, while `free_node` stores the doubly-linked free
list in word 1: `@d llink(#) == info(#+1)`, `@d rlink(#) == link(#+1)`,
`@d empty_flag == max_halfword`, and `sort_avail` terminates the sorted free
list with `max_halfword`. `get_node`'s `found: link(r):=null` clears only word
0. Therefore the measured positive width `268435455` is the free-list
`rlink`/`empty_flag` allocator word surviving into the destination field, not a
previous live node's rectangle width. Heights (word 2) and depths (word 3) are
not free-list fields; their measured values are prior physical/format memory,
which explains the varying 356/459/1520/1566 and 131072. An explicit FITR
control shows the scanner writes only when FITR is used.

The one-harmless-allocation perturbation was then run: adding
`\pdfdest name{probe.extra} xyz\relax` at the start of the document (scratch
copy of the corrected twin, not retained source) changed `table.1` from
`p=577 w/h/d=268435455/459/131072` to `p=1000
w/h/d=268435455/764/268435455`, while `p1`/`p2` stayed `0/0/0` and the explicit
FITR stayed `655360/1310720/327680`; its serialized point remained
`311.462/4445.315` because width, the dominant Y term, stayed `max_halfword`.
The fresh destination allocations in that perturbed pass were
`p=761 268435455/764/268435455` and `p=353 268435455/356/268435455`; the
`do_dest` node `table.1 p=1000` is therefore a **copy** carrying the raw words
of allocation `p=761`. In the unperturbed pass the corresponding copy was
`p=577` carrying allocation `p=763`'s `268435455/459/131072`. This is direct
copy-history evidence and shows height/depth are allocation-history-sensitive,
whereas width remained the free-list `empty_flag` word. No constant is inferred.

The stripped oracle's internal words were still not read; the evidence is from
the byte-identical debug process.

## Smallest physical-state shadow experiment (proposal only, not approved)

Established by this run: matrix-active non-FITR XYZ reads per-node raw words;
`table.8` has positive `max_halfword` width and depth and a small positive
height; the measured values exactly produce the reference destination. The
width word is specifically the free-list `rlink`/`empty_flag` allocator word;
height and depth are prior physical/format memory outside the free-list link
fields. Still unknown: the exact prior owners of the height/depth words, how
much format-restored memory matters, and whether this paper's words generalize.
One history is not a constant contract.

A bounded safe-Rust experiment that does **not** assume a global allocator
rewrite:

1. Add a per-node indexed shadow of the three destination dimension words
   (keyed by the existing node index/arena slot), initialized at allocation
   from whatever physical bytes the engine's backing store actually exposes
   (never from a constant).
2. Preserve the shadow on `copy_node_list`; update it when the `\pdfdest`
   scanner writes `fitr` dimensions; apply the same free-list header/link
   writes on `free_node`/reuse that the physical arena performs.
3. Consume the shadow only where the oracle consumes raw words (matrix-active
   `xyz`/`fith`/`fitbh`/`fitv`/`fitbv`), leaving non-matrix and `fitr` paths
   unchanged; compare the reduced twin and this paper against retained
   reference bytes as a test, with 14505 still RED until the gate itself is
   satisfied.

Required state to model: allocation/reuse ordering, free-node header words
`p+1..p+3`, copy preservation, format restore, and scanner writes. If that
minimal shadow cannot reproduce the reduced twin, the experiment should stop and
report the missing state rather than grow into a guessed full allocator. No
hardcoded font/node/name/coordinate, sentinel, tolerance or exception is
authorized.

## Repro and evidence

Committed report-local directory
`docs/trial/nested-dest-full-paper-2026-11-14/`:
`trace-dest.gdb`, `names-reduced.gdb`, `ser-red.gdb`, `alloc-2135.gdb`,
`destalloc.gdb`, `destalloc2.gdb`, `freewatch.gdb`, `allocbounds.gdb`,
`map-dest.gdb`, `perturb-extra-dest.tex`,
`trace-pass3-gdb.log` (measured `table.8` lines),
`reduced-trace.log` (measured `table.1` lines), `names-reduced.log`,
`alloc-2135.log` (failed `finish` attempt), `destalloc*.log`,
`freewatch.log`, `allocbounds.log`, `map-base.log`, `map-perturb.log`, and a
self-excluding `SHA256SUMS`. Raw PDFs, auxiliaries and full workshop remain
outside Git in `/var/tmp/nested-dest-14505-replay-2026-11-14/`:

- oracle pass PDFs `38383894…` (pass 1), `db8cdaf8…` (passes 2/3);
- debug pass PDFs identical to those; traced pass-3 PDF identical;
- bbl `afdc45d5…`, aux pass 1 `ccfc4265…`, aux passes 2/3 `272aeab9…`.

Key command (per pass, empty/updated scratch directory):

```sh
SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp \
TEXMFCNF=/home/philip/.TinyTeX/texmf-dist/web2c TEXMFROOT=/home/philip/.TinyTeX \
/home/philip/.cache/latex-rs-font6-ref/bin/pdftex-pristine \
  -fmt=/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt \
  -no-shell-escape -interaction=nonstopmode -halt-on-error -file-line-error \
  -recorder -synctex=1 main.tex
```

The GDB trace command is recorded in `trace-dest.gdb`; it decodes the live
destination name from the token list, prints the raw words/parent/cursor/matrix/
margin/page height, captures the post-`set_rect_dimens` rectangle, and matched
the retained PDF bytes.

## Not claimed / hand-off

- No new corpus or repeated current-native paper run; no broad multi-paper
  campaign.
- No production fix, no full-allocator necessity proof, no universal matrix
  correctness claim, no normative exception, no gate acceptance.
- The stripped installed oracle's internal words were not read; matching is by
  byte-identical PDF/aux output of the validated debug build.
- Full-paper scan-time allocation/copy provenance and exact historical
  producers of its height/depth remain unmeasured. Reduced allocation and
  copy-word correspondence are recorded above; these do not identify the
  full-paper copy chain.
- Retained source/PDF/aux/reference/binary/format untouched; manager notes and
  `PLAN.md` untouched; no main/trial/sibling push.

Gate outcome unchanged: **14505 RED / NOT ACCEPTED**, **08149 NOVERDICT**,
font-six deferral only font-six.

## Manager feasibility qualification

The current Rust `NodeArena` (`nodes.rs:1380`, `:1453`, `:1465`) is a vector
of optional typed slots with a LIFO free-ID list. Freeing replaces a slot
with `None`; allocating installs a new enum value. Its format DTO retains
those typed slots and IDs, not TeX's variable-size memory words, rover or
coalesced free ranges. There are therefore no TeX-compatible residual physical
bytes in the present backing store from which a three-word shadow could
simply initialize. Reading Rust object padding would neither be safe nor model
the reference.

The shadow proposal above is a research requirement, not an implementation
recipe already supported by the arena. A workable experiment must first
identify how to supply the relevant allocation ordering, initialization/format
state and intervening writes in safe indexed storage. Measured destination
words alone cannot supply that history. A full allocator rewrite remains
unproven as a requirement; a destination-only zero/sentinel seed is equally
unproven and is not authorized as a compatibility fix.
