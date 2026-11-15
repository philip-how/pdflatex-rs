# Source-order proof: `flush_node_list` clone removal

Written before the production edit, against base `1e3827f5` / source
`7ecb5bf6`.  The current body is `crates/lrs-vm/src/nodes.rs:1691-1747`.

## Shape being replaced

```
p = id
while let Some(cur) = p:
    slot = slots[cur]? .cloned()          # full 112-byte NodeSlot copy
    match slot.node:
        ... recursive flush calls in the order below ...
    p = slot.link                          # read from the clone
    free_node(cur)
```

Candidate shape:

```
p = id
while let Some(cur) = p:
    slot = slots[cur]?                     # shared borrow only
    next = slot.link                       # snapshot before recursion
    children = [ids in the same order]     # Copy NodeIds only
    [span_head = ... for Unset]
    # borrow ends here
    for child in children: flush_node_list(child)
    for Unset: flush_span_list(span_head)  # separate span chain
    p = next
    free_node(cur)
```

No `Node` or `NodeSlot` value is cloned or moved.  `NodeId` is `Copy`; the
snapshot copies ids, not nodes.  Child ids are read from the live slot before
the borrow ends; the slot itself remains live until `free_node(cur)`.

## Exact per-variant order

| Variant | Current calls (order) | Candidate children array (order) | Equal? |
|---|---|---|---|
| `HList`, `VList` | `b.list` | `[b.list]` | yes |
| `Unset` | `u.list`, then `flush_span_list(u.span_head)` | `[u.list]`, then separate `flush_span_list(u.span_head)` | yes |
| `Ins` | `*list` | `[*list]` | yes |
| `Adjust` | `*list` | `[*list]` | yes |
| `Ligature` | `*list` | `[*list]` | yes |
| `Disc` | `*pre_break`, `*post_break` | `[*pre_break, *post_break]` | yes |
| `Glue` | `*leader` | `[*leader]` | yes |
| `Noad` | for `[nucleus, supscr, subscr, accent]`: `SubBox(id)` → `flush(Some(id))`, `SubMlist(list)` → `flush(list)`, other fields → no call; then `n.new_hlist` | same four fields append only `SubBox`→`Some(id)` / `SubMlist`→`list` (including `None`), then append `new_hlist`; all replayed in one ordered loop | yes |
| `Choice` | `display`, `text`, `script`, `script_script` | `[display, text, script, script_script]` | yes |
| all others (`Char`, `Rule`, `Mark`, `Whatsit`, `Math`, `Style`, `Kern`, `MarginKern`, `Penalty`, `Span`) | no child call | empty | yes |

Maximum children: `Noad` = 4 math fields + `new_hlist` = 5; `Choice` = 4;
single-child variants = 1; `Unset` = 1 node child plus a separate span chain.
The fixed array is therefore 5 slots, matching the prototype shape.

`flush_node_list(None)` is an empty while-loop and `flush_span_list(None)` is
an empty while-loop.  The candidate preserves every real-id call and may call
the functions with `None` exactly where the old code also did (`new_hlist`,
optional `SubMlist`, `HList`/`VList` empty lists, ...).  The `Unset` arm sets
a variant flag and calls `flush_span_list` even when the span head is `None`,
matching the old unconditional call; no other variant calls the span flush,
matching the old code.

## Ordering proof

1. **Read before recursion.**  `next` and every child id are read while the
   slot is borrowed, before any recursive call.  The old code read `p` from
   the cloned slot after recursion; the clone's `link` was itself a copy made
   before recursion.  `flush_node_list` and `flush_span_list` only read links
   and call `free_node`; `free_node` clears a slot and pushes its id onto the
   free list.  Nothing in the flush path writes a live slot's `link`, so the
   snapshot equals the old clone's value.  If recursion reaches and frees
   `cur` through an aliased/cyclic child id, the old clone still supplied the
   pre-recursion `link`; the candidate snapshot does exactly the same.
2. **Child order.**  The table above is the current source order.  The
   candidate fills the array in that same order and replays it left to right,
   so every real id is visited in the same order.  `None` entries are no-ops
   in both shapes.
3. **Span order.**  `Unset` flushes the box list first, then the span chain,
   then frees the unset node.  The candidate runs the generic child loop
   (box list) and then the separate `flush_span_list` call, both before
   `free_node(cur)`.
4. **Free order.**  For every node, all recursively owned child lists and the
   span chain are freed before `free_node(cur)` pushes the parent, exactly as
   before.  `free_node` is unchanged, so the free-list (and therefore
   `NodeId` reuse) order is identical.
5. **Invalid / `None` / already-freed ids.**  The slot lookup is unchanged.
   A missing, void (`NodeId(0)`) or already-freed id still hits the same
   `else { break; }`, before any `next`/child read and before `free_node`.
   `flush_node_list(None)` still does nothing.  No double free is introduced:
   the second visit of an id still sees `None` and breaks.
6. **Cycles / aliasing.**  Recursion decisions depend only on child ids and
   on which slots are live.  Those are unchanged; the candidate adds no
   cycle detection and no special case, so pre-existing cyclic/aliased
   behaviour is preserved rather than silently repaired.
7. **Payload ownership.** The old clone temporarily incremented immutable
   `TokenList` Rc counts and deep-copied owned Strings; inline box records
   contain scalar fields and ids rather than uniformly refcounted payloads.
   `free_node(cur)` cleared the original arena slot before the temporary cloned
   slot was dropped at loop-scope end. The candidate clears the original slot
   at that same node-free position and eliminates the temporary clone entirely.
   Final payload destruction can therefore occur at original-slot clearing
   rather than the later clone drop; no flush-time refcount observation or
   custom payload destructor makes this transient lifetime observable. Node
   free order and persistent token identity remain unchanged.
8. **Diagnostics / errors / API.**  The function still returns `()` and has
   the same body reachability: no diagnostics, assertions, fallible path,
   logging or public signature change.  `copy_node_list` and
   `flush_span_list` are unchanged.

## Non-goals restated

This proof does not claim that the removed 112-byte copies are wall-time
(they are scalar copy and refcount work, 112 B is a stride, not a memcpy
total), and it does not change the arena representation, schema, format,
checkpoint state, `NodeId`, `get`/`link` or shipout.
