# Next coherent experiment — ranking and predeclared settling plan

Research-only recommendation.  No production change was made in this slice.
The next implementation slice needs one coherent feature and the normal
independent Sol HIGH review; this file is the measurement-based justification,
not an implementation authorization.

## Evidence summary

The current profile and exact counters point to the same block:

* `Vm::get_next` is the top **physical leaf** on every macro-heavy row:
  26.5 % `\csname`, 29.2 % `\ifx`, 19.6 % 2611.14493, 17.0 % 02010, 6.3 %
  long.
* 93.5–99.998 % of input iterations are token-list entries.  On 2611.14493
  and 02010, 87.8 %/87.1 % of token-list entries are plain Char or Cs tokens;
  on the two macro controls, 94.8 %.  Backed-up tokens are 4.2–13.2 %;
  end-of-list is 4–7.8 %; `\noexpand`/outer-call/alignment fallbacks are
  small.
* Token-list construction is still a large exact site (2,348,625 lists /
  114.1 MB copied on 2611.14493; 828,634 / 35.4 MB on 02010), but the profile
  `TokenList::new` inclusive share is an inline-frame attribution and cannot
  be read as 25–32 % wall time.
* Long has a separate physical block: `NodeArena::get`'s
  `Option<NodeSlot>::as_ref` 7.1 %, node clone 3.8 % + 1.6 %, line-break
  3.6 %, shipout/leader 21.8 % inclusive.

## Direction 1 (CHOSEN) — token-list `get_next` common fast path

**Exact function.**  `Vm::get_next` in `crates/lrs-vm/src/input.rs` (§332–365),
specifically the token-list branch around lines 465–529, with the accessors
`Vm::cur_input`/`cur_input_mut` in `crates/lrs-vm/src/lib.rs` and
`InputState::token_list_len`/`token_list_get` in `lib.rs:119–134`.

**Shape.**  Add a common-token fast path that, when the top level is a plain
token list (`backed_up_token.is_none()`), reads the current `Token` from the
list slice once, advances `loc` once, and handles the ordinary `Char` and
`Cs`-with-`cur_cmd < OUTER_CALL` cases directly, including the existing
brace/alignment-state update.  Every non-common case must take the existing
general path without reordering observable effects: parameter tokens,
backed-up tokens, end-of-list, `\noexpand`/DONT_EXPAND, outer-call validity,
alignment-template insertion, diagnostics, `primitive_payload = None`,
`cur_cs`/`cur_cmd`/`cur_chr` and `back_input` behaviour.  This is not a
representation/schema/format change and must not touch `TokenList` ownership.

**Estimated ceiling (not measured).**  A 10–25 % reduction in `get_next`
physical time would be ~2.0–4.9 % of 2611.14493 wall, ~1.7–4.3 % of 02010,
~2.6–7.3 % of the macro controls and ~0.6–1.6 % of long.  A realistic first
implementation target is **2–4 % on the real papers and 3–5 % on the macro
controls, with <1 % long**.  These are ceilings from the leaf share, not
promises; nested/inclusive work is not double-counted into wall savings.

**User benefit.**  Broad: the same input stack serves ordinary documents,
macro-heavy real papers and controls.  It should also reduce the largest
remaining `\csname`/`\ifx` gap rather than only one page-heavy case.

**Risks.**  Highest semantic risk of the three, because `get_next` is the
token-stream choke point.  The fast path must not skip `align_state`,
`check_outer_validity`, `\noexpand` handling, parameter-stack bookkeeping or
error ordering.  Mitigation: keep the general path as the only fallback, add
branch counters, run the complete trace/oracle fixtures plus fresh
nested/active/parameter/backed-up/noexpand/alignment probes, and require
byte-identical PDFs/aux/log status.

**Settling experiment (predeclare before coding).**

1. Build one candidate from the current base; keep the ordinary frozen
   binary untouched.
2. Instrument only the fast/general branch counts (not a new allocation
   campaign) and verify every intended fast path fires on 2611.14493, 02010,
   `\csname`, `\ifx` and long.
3. Run matched fresh-process n=7, same 8 rows, same fail-closed guards,
   alternating order, CPU 3, warm cache, warm pass-3 aux.
4. Accept only if: all correctness gates pass; the paired median improves by
   at least **2 % on both real papers** or **3 % on both macro controls**
   (prefer both families), and no control row degrades more than 1.5 %.
5. **Stop** if targeted median improvement is <2 % on both real papers and
   <3 % on both macro controls, if any strict PDF/aux/status check fails, or
   if any control regresses beyond 1.5 %.  Do not retry or discard bins to
   rescue the result.

## Direction 2 (runner-up) — token-list construction copy/allocation

**Exact site.**  `TokenList::new` and `TokenList::from_slice` in
`crates/lrs-vm/src/ids.rs:170–180`, fed by `Vm::scan_toks` in
`crates/lrs-vm/src/scan.rs:1099` and macro/argument call sites.  Current
exact counts: 2,348,625 lists / 28.5 M tokens / 114.1 MB copied on
2611.14493; 828,634 / 8.86 M / 35.4 MB on 02010; 143,131 / 1.73 M / 6.9 MB
on long.  The total list counts are identical to the earlier warm-session
counters: the reviewed wins moved allocation from `new` to `from_slice` but
did not reduce the number of lists.

**Possible coherent change.**  One ownership change that removes the
element copy while preserving `Rc` sharing and format-capture identity — for
example, move the already-owned `Vec<Token>` into the shared handle instead
of copying it into an `Rc<[Token]>`, or an equivalent pooled/reusable
representation.  Do not combine it with a new format schema or a broad
token-arena rewrite in the same slice.

**Estimated ceiling.**  The copied bytes alone are ~1.2 % of 2611.14493 wall
at an optimistic 10 GB/s (114 MB), plus allocator/free overhead; a realistic
**1–3 % real-paper gain**, negligible controls, <0.5 % long.  If the change
adds an extra allocation or worsens locality, the gain can be zero.

**Risks.**  `Rc` handle identity is used by `TokenCapture::intern`
(`ids.rs:69`) and format sharing; snapshot serialization writes lists as
sequences, but representation changes can alter peak RSS and drop cost.
Must preserve `ptr_eq`, `PartialEq` contents, capture ids, snapshot bytes and
all macro aliasing snapshots.  RSS is currently 64.5 MB vs pdfTeX 41.8 MB on
2611.14493; a large increase would be a real regression even if wall time
improves.

**Settling experiment.**  Exact counter for list count/tokens/copied bytes
plus n=7 on 2611.14493, 02010, long and controls; accept only ≥1.5 % paired
improvement on at least one real paper with no control >1.5 % slower and
peak RSS increase ≤10 %; stop on any format/snapshot/alias failure or if the
gain is <1.5 %.

## Direction 3 (narrow) — long-layout node access/clone

**Exact function.**  `NodeArena::get`/`get_mut`/`link` in
`crates/lrs-vm/src/nodes.rs:1483–1525` (the `Option::and_then` chain), the
`NodeSlot::clone`/`Node::clone` path used by `copy_node_list`, and the line
breaker's `try_break_inner`/`delta_width` (`paragraph.rs:2138–2548`).

**Estimated ceiling.**  `Option<NodeSlot>::as_ref` is 7.1 % of long; a
20–30 % reduction in that accessor plus a smaller clone improvement might
give **1–2 % of long wall**, <0.5 % on real papers.  User benefit is limited
to page-heavy documents; it would not close the macro controls.

**Risks.**  Node layout/list identity is source-contract critical; any
change must preserve `\showbox`/`\showlists`, shipout order, copy/flush
semantics and format node memory.  Narrow tests are not enough; the 55-page
PDF and full trace suite are required.  This is a reasonable third
experiment only if Direction 1 stalls.

**Settling experiment.**  n=7 long plus hello/gx and the real papers;
accept only ≥1 % long paired improvement with unchanged 55/55 page gate and
no real-paper regression; stop below 1 %.

## Not ranked / explicitly rejected for now

* **Startup/format load.**  First `Host::new` is 17.35 ms, 99.7 % kpse
  initialization; `load_format` is 24.82 ms, dominated by bincode decode
  15.76 ms, restore 3.70 ms and scrub 1.50 ms.  Second scratch `Vm::new` is
  only 0.278 ms.  Lazy kpse would move the 17.3 ms to the first file lookup,
  not remove it for real documents; changing decode/restore needs a
  representation experiment with format/schema risk.  The remaining startup
  gap to pdfTeX is 7.03 ms, so this is not a cheap uniform win.
* **Compression.**  miniz is ~8.8 % leaf on 2611.14493, 2.2 % on 02010 and
  2.6 % on long.  Changing the compression level or package behaviour to win
  a benchmark is explicitly out of scope; an exact-output-equivalent faster
  deflate would be a separate dependency/byte-output decision.  Not chosen.
* **`scan_keyword` / string / eqtb-name.**  `scan_keyword` is only 6.4 %
  inclusive and 0.7 % leaf on the csname control; `Payload::as_value` is
  2.1–6.5 % leaf.  These are small pieces inside the token path, not a
  leading coherent block.

## Recommended next action

Implement **Direction 1 only**: one token-list `get_next` common fast path,
behind the existing general fallback, with branch-count evidence and the
predeclared n=7 settling test.  Do not bundle Directions 2 or 3 into the
same slice, and do not change compression level, package behaviour, format
schema, tracking policy or gate semantics.
