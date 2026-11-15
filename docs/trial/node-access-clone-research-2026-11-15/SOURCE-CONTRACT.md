# Source contract — NodeArena clone research

## Identity

* Repository checkout:
  `/home/philip/.t3/worktrees/latex-rs/t3-0fb3a12e-ecf33b8ab47e7bea`
* Research commit: `83ccc02996a906f18266c19757aed6c9ad3e6035`
* Engine/scripts/bench/Cargo/vendor tree equals `6c293add`; production source
  files in `crates/lrs-vm/src` equal source `7ecb5bf6`.
* `git diff 55508c37 HEAD -- crates/lrs-vm/src/nodes.rs
  crates/lrs-vm/src/paragraph.rs crates/lrs-vm/src/pdf/shipout.rs` is empty,
  so the reviewed-current profile addresses map to the current source.
* No engine, test, benchmark, script, `Cargo`, vendor, format or schema change
  is retained by this research.

## Current comments

`crates/lrs-vm/src/nodes.rs`:

* `Node` `982-1061`; `NodeSlot` `1372-1376` (`link: Option<NodeId>`,
  `node: Node`); `NodeArena` `1380-1383`.
* `NodeArena::alloc` `1453-1462`; `free_node` `1465-1471`; `is_valid`
  `1478-1481`; `get` `1483-1488`; `get_mut` `1498-1503`; `replace_node`
  `1508-1512`; `link` `1514-1519`; `set_link` `1521-1525`.
* `copy_node_list` `1613-1689`; its `.cloned()` at `1620-1627` is the
  required semantic deep copy (§204).  Do not remove it.
* `flush_node_list` `1692-1747`; its `.cloned()` at `1695-1699` clones a
  112-byte `Option<NodeSlot>` and is dropped after the recursive flush.  This
  is the proposed removed work.
* `hpack_with_ratio` clone `2677`; `hlist_out` clone
  `crates/lrs-vm/src/pdf/shipout.rs:1406-1413`; `vlist_out` clone
  `:1587-1594`.  These are outside the chosen experiment.

The current `flush_node_list` matches every node variant in this order:

```
HList/VList: list
Unset:      list, then span_head
Ins:        list
Adjust:     list
Ligature:   list
Disc:       pre_break, then post_break
Glue:       leader
Noad:       nucleus, supscr, subscr, accent, then new_hlist
Choice:     display, text, script, script_script
other:      no children
then:       p = slot.link; free_node(cur)
```

`flush_span_list` (`1604-1611`) frees the span chain links; it does not need
the node clone.

## Proposed experiment contract

Only `NodeArena::flush_node_list` changes.  Replace the cloned slot with a
snapshot of `slot.link` and the child `NodeId`s, end the arena borrow, recurse
in the order above, flush the span chain when the variant has one, then
`free_node(cur)`.  This is a borrow-scope/ownership change, not a
representation change.

### Required invariants

1. **Node identity and list order:** no `NodeId` is renumbered or reordered;
   the free-list order (`free_node` push) is unchanged.
2. **Link snapshot:** `p` is the slot link read before recursion, not a link
   mutated by recursion.
3. **Child order:** exactly the order above.  `flush_node_list(None)` is a
   no-op, so omitting a call with `None` is allowed only where the current
   code would call it with `None`; calls with real ids must not be omitted or
   reordered.
4. **Span order:** `Unset` flushes `list` before `span_head`, both before the
   unset slot is freed.
5. **Free order:** child lists and span lists are freed before `free_node`
   pushes the parent id.
6. **Invalid ids:** a missing/void/freed slot still breaks the loop; no new
   panic, diagnostic or silent mutation.  Already-freed nodes are not freed
   twice.
7. **Ownership:** dropping the original slot once has the same net effect as
   the old clone increment + clone drop + original drop for `TokenList` and
   `String`/`Whatsit` payloads.  Token-list contents and `ptr_eq` identity are
   unchanged.
8. **Semantics:** copy-vs-move, flush, shipout order, fonts, ligatures,
   discretionaries, boxes, glue, `\showbox`/`\showlists` and diagnostics are
   unchanged.
9. **No schema/format/checkpoint change:** nothing enters `State`,
   `FormatState`, the node capture/restore representation, or the `.lfmt`
   schema.

### Error and diagnostic paths

`flush_node_list` returns `()` and emits no diagnostics.  The rewrite must
not add logging, assertions with observable panic behaviour, or fallible
paths.  Current invalid-id and `None` behaviour is the oracle.

### Out of scope

* `NodeArena::get`/`link` accessor/combinator rewrite: the 7.1 % leaf is
  inlining attribution (see REPORT §1); no standalone check to remove.
* `copy_node_list`: its clone is the deep copy.
* `hpack_with_ratio`, `hlist_out`, `vlist_out`: separate later seams, not
  this experiment.
* Global arena representation, `NodeId`, serialization, format/schema,
  allocator/history or unsafe changes.

## Counter and prototype builds (diagnostic only)

* Counter source: `completeinstrumentation/nodecount.rs`; patch:
  `completeinstrumentation/nodecount.patch`.  It adds a temporary
  `nodecount` module and calls at the four clone sites, prints only when
  `LRS_NODECOUNT` is set, and is never part of production.
* Prototype source change: `completeinstrumentation/flush-prototype.patch`
  (only `nodes.rs`).  It is evidence that the proposed seam compiles and
  preserves the tested outputs; it is not retained.
* Both were built in
  `/var/tmp/hyperref-canonical-role-2026-11-15/target` with
  `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, and were never timed.
  The source was restored afterwards; `git diff --quiet HEAD --
  crates/lrs-vm/src` passes.

## Identity checks used

* Frozen ordinary binary SHA-256 `013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a`.
* Format SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
* Counter binary SHA-256 `a796be5e9dff1836f829ac53d12f5b438d010f0f5e88627fca2d53bcd6c05e76`.
* Prototype binary SHA-256 `a582c518c9b125e1bfee7c4976a60c668cf4bcffc8b6ca1a42f31cec76882380`.
* Both patches pass `git apply --check` against a fresh `git archive HEAD`
  extraction.
