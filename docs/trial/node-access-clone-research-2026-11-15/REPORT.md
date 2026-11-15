# Long-document NodeArena access / node-clone research

Read-only research.  No production, test, benchmark, script, `Cargo`, `vendor`
or format change is retained.  Two temporary builds were made only to count
clone traffic and to check a source-faithful prototype; both were untimed,
were built in the existing canonical diagnostic target, and the source was
restored.  This is **not** a speed claim, a corpus/reference campaign, a full
suite run or a checkpoint/format claim.

## Verdict

**GO to one experiment:** remove the whole-`NodeSlot` clone from
`NodeArena::flush_node_list` (`crates/lrs-vm/src/nodes.rs:1692-1747`) by
snapshotting only `link` and the child list ids before recursing.  This is the
largest avoidable node-clone site measured on the long document: **691,300
clones** of a 112-byte slot on long 55p, and **539,619 / 588,099** on the two
real papers.  The removed work is scalar byte-copy, with refcount churn only in
the small heap-payload minority: only **51 / 5,403 / 1,650** of those flush
clones carry a heap payload on long / 2611.14493 / 2401.02010.

**STOP, do not rewrite `NodeArena::get`/`link`:** the 7.1 % long leaf
`Option<NodeSlot>::as_ref` is an inlining attribution.  The sampled PCs are
bounds/discriminant checks and surrounding inlined loop stores at the callers;
no single accessor seam exists that removes that share without an arena
representation change.  An equivalent combinator rewrite has no measured
upside.

**STOP, do not clone-optimise `copy_node_list`:** its clone is the semantic
deep copy (§204).  It is 419,760 / 459,585 / 477,355 slots on the three cases
and cannot be removed without changing copy-vs-move semantics.

## Pins and scope

| Item | Value |
|---|---|
| Checkout | `/home/philip/.t3/worktrees/latex-rs/t3-0fb3a12e-ecf33b8ab47e7bea`, branch `t3/node-access-clone-research` |
| Base | `83ccc02996a906f18266c19757aed6c9ad3e6035`; engine/scripts/bench/Cargo/vendor tree equals `6c293add`; `crates/lrs-vm/src` equals source `7ecb5bf6` |
| Frozen ordinary candidate | `~/.cache/latex-rs-perf-assignment-scan-2026-11-15/bin/lrs-vm-candidate`, 4,163,608 B, SHA-256 `013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a` |
| Format (unchanged) | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pdfTeX oracle | `~/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `~/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Profile binary (reused) | `~/.cache/latex-rs-perf-reviewed-current-2026-11-15/bin/lrs-vm-profile`, SHA-256 `d9b146c58de71d6e5e9bf38ddbbdee67aa07358069f0af1edf7f7c6247a769a3` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Build target | `/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial reuse, no other writer, `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp` |

The reviewed-current profile was taken at `55508c37`; the node, paragraph and
shipout files are identical at the current source `7ecb5bf6`
(`git diff 55508c37 HEAD -- nodes.rs paragraph.rs pdf/shipout.rs` is empty),
so the retained profile addresses map to this source.  The source was clean
again before any documentation commit.

## 1. The 7.1 % `Option<NodeSlot>::as_ref` leaf is not a standalone accessor

The reviewed-current long profile has 1,200 samples; 85 (7.08 %) are leaf
`<core::option::Option<lrs_vm::nodes::NodeSlot>>::as_ref`.  `addr2line -i`
shows every one is an inlined frame inside `NodeArena::get`/`link` callers,
not an out-of-line function:

| Caller of the inlined accessor | Samples | Share of long |
|---|---:|---:|
| `NodeArena::copy_node_list` `.and_then` | 27 | 2.25 % |
| `NodeArena::flush_node_list` `.and_then` | 20 | 1.67 % |
| `LineBreaker` `link` calls (paragraph) | 18 | 1.50 % |
| `Vm::delete_last` (`get`) | 10 | 0.83 % |
| `hpack_with_ratio` `link` | 8 | 0.67 % |
| other (`try_break`, `vlist_out`) | 2 | 0.17 % |

The sampled instructions are ordinary loop work.  For example, in
`flush_node_list` the hot PC `0x2f732d` is `mov %rax,-0x40(%rbp)` (saving the
slot offset) and `0x2f6791` in `copy_node_list` is `cmp $0x2,[...]` (the
`Option<NodeSlot>` discriminant); neither is a removable double check.  The
7.08 % is therefore an attribution of inlined code traffic, not proof of a
standalone 7.1 % null check.  **No accessor rewrite is justified.**

Raw disassembly: `raw/flush-node-list-disassembly.txt` and
`raw/copy-node-list-disassembly.txt`.

## 2. Exact clone traffic (untimed counter build)

One temporary module (`completeinstrumentation/nodecount.rs`,
`completeinstrumentation/nodecount.patch`) counted every clone site in
`flush_node_list`, `copy_node_list`, `hlist_out`/`vlist_out` and
`hpack_with_ratio`, and classified each node as having a heap payload
(`TokenList`/`String`/optional token part) or scalar fields only.  It was
built into a separate diagnostic binary
`~/.cache/latex-rs-node-access-clone-2026-11-15/bin/lrs-vm-nodecount`
(4,171,560 B, SHA-256 `a796be5e9dff1836f829ac53d12f5b438d010f0f5e88627fca2d53bcd6c05e76`),
never timed.  All three runs exited 0, had no `!` log line, and produced the
expected 55/10/27 pages (`raw/counter-records.json`).

| Case | `flush_node_list` clones (calls) | heap-payload flush clones | `copy_node_list` clones | shipout clones | `hpack` clones |
|---|---:|---:|---:|---:|---:|
| long 55p | **691,300** (196,922 calls) | **51** (0.007 %) | 419,760 | 193,345 | 187,890 |
| 2611.14493 | **539,619** (185,154) | **5,403** (1.00 %) | 459,585 | 61,108 | 93,606 |
| 2401.02010 | **588,099** (191,675) | **1,650** (0.28 %) | 477,355 | 88,337 | 117,517 |

`flush_node_list` accounts for 46.3 %, 46.8 % and 46.3 % of all counted node
clones respectively.  The flush variants on the long case are overwhelmingly
scalar:

| Variant | long flush clones | 14493 | 02010 |
|---|---:|---:|---:|
| Char | 512,972 | 324,019 | 353,605 |
| Glue | 78,491 | 105,581 | 106,823 |
| Disc | 49,683 | 20,076 | 8,510 |
| Kern | 40,066 | 23,212 | 32,180 |
| HList | 6,970 | 27,067 | 46,213 |
| Penalty | 1,615 | 12,641 | 10,252 |
| Ligature | 880 | 1,132 | 1,359 |
| VList | 499 | 3,062 | 4,567 |
| Rule | 73 | 8,258 | 1,662 |
| Whatsit | 51 (all heap) | 9,470 | 2,609 |
| Math | 0 | 642 | 19,419 |
| MarginKern | 0 | 3,806 | 0 |
| Mark | 0 | 554 | 44 |
| Unset | 0 | 99 | 460 |
| Noad | 0 | 0 | 396 |
| Ins | 0 | 0 | 0 |

`NodeSlot` is 112 bytes (`imul $0x70` in the disassembly), so the long flush
clone copies about **77.4 MB** of scalar bytes and then drops the clone.  The
real papers copy about **60.5 MB** and **65.9 MB** respectively in flush.
These are bytes copied into the temporary clone, not allocator requests and
not wall-time shares.

## 3. Profile corroboration of the clone site

Reusing the reviewed-current raw stacks (same binary/source), the samples
whose stack contains `flush_node_list` and also a clone frame are:

| Case | samples | flush inclusive | flush clone union | share |
|---|---:|---:|---:|---:|
| long | 1,200 | 76 | 25 | **2.08 %** |
| 2611.14493 | 2,873 | 24 | 10 | 0.35 % |
| 2401.02010 | 1,080 | 19 | 6 | 0.56 % |

On the long case the leaf composition under flush is: 20 `as_ref`, 18
`Node::clone`, 1 `NodeSlot::clone`, 11 `flush_node_list` itself, 8
`drop_glue<Node>`, 3 `drop_glue<NodeSlot>`, 3 `free_node` and 12 other.
The clone bodies plus the sampled drop work are about 2.9–3.0 % of long
samples, but some of those drops are the original payload, and sample share
is **not** a wall saving; the realistic wall ceiling is lower.

Disassembly confirms the clone is a real call, not an artefact: inside
`flush_node_list` (`0x2f72c0`) the code computes `0x70`-byte slots, calls
`Node::clone` at `0x2f7367`, later calls `drop_glue<Node>` at `0x2f74b7` /
`0x2f7569` / `0x2f7694`, and frees the original slot.  In `copy_node_list`
(`0x2f6720`) the same `Node::clone` call at `0x2f67c8` is the required deep
copy.

## 4. Exact chosen seam

`crates/lrs-vm/src/nodes.rs:1692-1747`, `NodeArena::flush_node_list`:

```rust
let Some(slot) = self.slots.get(cur.0 as usize)
    .and_then(|s| s.as_ref())
    .cloned()          // <- 112-byte NodeSlot clone, then dropped
else { break; };
match &slot.node { ... recursive flushes ... }
p = slot.link;
self.free_node(cur);
```

The function only needs `slot.link` and the child `NodeId` fields to recurse.
Proposed source-faithful shape: copy `slot.link` and the child ids into a
small fixed array (max five for `Noad`, four for `Choice`, one for the
single-child variants), end the borrow, recurse in the existing order, then
`free_node` the original slot.  No node payload is cloned.  The prototype
patch that compiled and passed the checks below is
`completeinstrumentation/flush-prototype.patch`; it is **evidence, not a
retained production change**.

### Invariants that must stay exact

1. Link snapshot: `p` comes from the slot link read before recursion, exactly
   as the old clone's `slot.link`.
2. Child order: `HList`/`VList` list; `Unset` list then span list; `Ins`;
   `Adjust`; `Ligature`; `Disc` pre then post; `Glue` leader; `Noad`
   nucleus/supscr/subscr/accent then `new_hlist`; `Choice`
   display/text/script/script_script.  No-op `None` children may be skipped
   only because `flush_node_list(None)` has no observable effect.
3. Free order: sublists and span list are freed before `free_node(cur)`.
4. Invalid/`None`/already-freed ids: keep the current `break`/no-op behaviour;
   self/cyclic graphs must not recurse differently.
5. No diagnostics, error returns, `NodeId` reuse order, list order, format,
   schema, font, ligature, discretionary, glue or shipout semantics change.
6. `TokenList` ownership: dropping the original slot once is equivalent to
   the old clone-increment + clone-drop + original-drop sequence; token-list
   `ptr_eq`/contents are unchanged.

## 5. Realistic ceiling and settling gates

The removable work is 691,300 scalar 112-byte copies plus drops on long
(77.4 MB).  The profile puts flush clone bodies at 2.08 % of long samples and
clone+drop near 3 %; a **1.0–2.5 % long wall improvement** is realistic.  On
the real papers the same absolute work is only 0.35–0.56 % of samples because
`get_next`/compression dominate, so ≤0.5 % real is the honest expectation.
This is a long/page-heavy win, not a general speedup.

Future implementation must run one coherent candidate from the current base
(no format/schema/arena representation change) and settle with:

1. Untimed counter parity: flush clone count remains 691,300 / 539,619 /
   588,099, and the new `flush_node_list` performs **zero** `Node::clone`
   calls for the slot; PDF/aux/log/status exact.
2. Matched fresh-process n=7, CPU 3, warm cache, fail-closed guards, primary
   and one independent replica on long.  Accept only if the long paired
   median is **≤ 0.990 in both runs** (at least 1 % faster), no real-paper or
   control row median is **> 1.015**, and peak RSS is **≤ 1.10×** baseline.
3. Correctness: actual strict PDF 55/55 long, 10/10 and 27/27 real, hello/gx;
   equal text/font/CMap; the full aux suffix union; the status probe; two-pass
   gx; the focused trace suite and the full native suite; format-reload and
   checkpoint tests.  Existing option/`None`/invalid-node diagnostics exact.
4. Stop on <1 % long in either the primary or replica, any real-paper/control
   median >1.5 % slower, RSS above 1.10×, or any exactness failure.  No retry,
   bin discard, threshold adjustment or alternative rescue.

If this experiment misses, the next measured direction is the smaller
read-only clone sites (`hpack_with_ratio` 187,890 / `hlist_out`+`vlist_out`
193,345 on long), not an arena accessor/representation rewrite.  Do not repeat
the measured and rejected `get_next` fast path, and do not add PNG IDAT copy
(image.rs already has it).

## 6. Prototype discriminator (untimed, not a settle run)

A second temporary build replaced only the flush clone with the child-id
snapshot described above.  It compiled cleanly and produced **byte-identical
PDFs** to the unmodified-source counter build on long (55 pages), 2611.14493
(10 pages) and 2401.02010 (27 pages); the aux files compared were equal.
Fourteen focused `scripts/vm-diff.sh` traces also pass with this binary:
grouping, showbox/showlists, copy-box, leaders copy/unbox/nested/adjust/math,
margin-kern unbox/level2, vsplit, math accent and math box.  This is
correctness-only evidence on a small fixture set; it is not a suite run and
does not establish the speed gate.

Binary: `~/.cache/latex-rs-node-access-clone-2026-11-15/bin/lrs-vm-flush-prototype`,
SHA-256 `a582c518c9b125e1bfee7c4976a60c668cf4bcffc8b6ca1a42f31cec76882380`.
Records: `raw/prototype-records.json`, `raw/prototype-run.out`,
`raw/prototype-traces.out`.  Source was restored and `git diff --quiet HEAD
-- crates/lrs-vm/src` passes.

## 7. Limits and non-claims

* One machine, one pinned CPU, warm cache, one session; profiles are the
  existing reviewed-current samples, not a new campaign.
* Counter and prototype binaries are diagnostic, never timed; counter
  classification is by variant and scalar-vs-heap, not an allocator trace.
* 112 bytes is the measured `NodeSlot` stride in the profile binary; the
  byte totals are copy volume, not wall percentages.
* No full 108/corpus campaign, no format rebuild, no checkpoint-latency,
  editor, absolute-performance or universal-speed claim.  Corpus remains 106
  verified passes plus accepted 14505/08149 limitations and the font-six
  deferral; nothing here revalidates or widens it.
* No retained ordinary production binary was rebuilt or replaced; the frozen
  `013df9…` candidate and `a527…` format are untouched.

## 8. Storage, budget and artifacts

First `date -u` was `2026-11-15T09:45Z` Sunday; the guard
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was verified enabled/bound to manager
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47` at 09:43:57Z, hard stop
`2026-11-16T00:55Z`.  Work completed inside the 35–50 min budget.  Free space
was 1.41 GiB before the counter build and 1.40 GiB after both diagnostic
builds; no old artifact was removed and the hard 1.3 GiB line was not crossed.
The canonical target was reused; no duplicate target or worktree was created.

Committed evidence is this report, [SOURCE-CONTRACT.md](SOURCE-CONTRACT.md),
`completeinstrumentation/` (both patches, the complete counter module and the
counter/prototype scripts) and `raw/` (counter/prototype records, profiles,
disassembly, toolchain).  The self-excluding `MANIFEST.sha256` is verified
from a fresh `git archive`.  Binaries and run directories stay outside Git
under `~/.cache/latex-rs-node-access-clone-2026-11-15/`.
