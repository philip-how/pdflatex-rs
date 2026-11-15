# Self-review (not an independent review, no GO)

This is a self-audit of the kept experiment for the manager/reviewer.  It is
not a substitute for the one required root Sol HIGH independent review and it
does not issue a GO.

## Scope and source

* Diff is confined to `crates/lrs-vm/src/nodes.rs`: `flush_node_list` plus two
  focused unit tests.  No arena/layout/representation/schema/unsafe/
  dependency/public-API change; `copy_node_list`, `flush_span_list`,
  `get`/`link`, shipout, hpack, format/checkpoint and SIG/editor paths are
  untouched.
* The fixed child array is bounded at five, matching `Noad` (four math fields
  + `new_hlist`) and covering `Choice` (four).  The `Unset` arm delegates the
  span chain to the unchanged `flush_span_list` after the box list.
* `next` and child ids are read before recursion.  The original slot is not
  freed until after child/span recursion, preserving payload ownership and
  the child-before-parent free order.  `None`/invalid/already-freed ids keep
  the old `break`/no-op behaviour; aliasing/cycles are not special-cased or
  “fixed”.
* Counter and differential evidence agree with the source-order proof; no
  diagnostics or fallible paths were added.

## Evidence audit

* Counter gate passed with exact baseline clone counts (691,300 / 539,619 /
  588,099), identical candidate visits (691,300 / 539,619 / 588,099), and
  zero candidate slot/node clones from flush.  Child-walk and free-order
  digests/counts and per-variant records match.
* Counter limitation: the actual-clone hook is a temporary manual
  `Clone for NodeSlot` that calls a counted `Node::clone`; a hypothetical
  direct `Node::clone` inside flush would not increment it.  The candidate
  function contains no clone expression and no Node clone path, so the zero
  is backed by both the counter and source inspection.  Instrumentation was
  never timed and is not in the committed source.
* Focused unit tests observe the source contract (freed ids, exact free-list
  order, `NodeId` reuse, leak count, invalid/None/alias behaviour), not a
  copy of the implementation.  Existing copy/flush/math/leader tests still
  pass.
* The 14 trace diffs, the five PDF/font/CMap gates, the 11-suffix aux key
  union, status probe and genuine two-pass gx all passed before timing.
* Primary and replica each have all warmups, raw samples, duplicates and
  outliers in the raw JSON/CSV; zero invalid samples, no discarded sample,
  no retry and no threshold change.  The primary LONG paired median 0.9820
  and replica 0.9879 meet <= 0.990; the largest row median ratio is 1.0060
  (2611 replica), below 1.015; RSS max 1.0025, below 1.10.
* Final native suite is 587/0/66, exactly +2 tests.  The actual lib unit test
  helper was selected from cargo JSON, lists 294 tests including the two new
  tests and existing tests, so it is not the prior zero-test helper.

## Disclosures and residual risks

1. **Timing metadata.** The benchmark’s `source_sha` field records
   `1e3827f5` because the candidate change was still uncommitted while
   timing; the raw run also records `M crates/lrs-vm/src/nodes.rs` and a
   stable source-tree digest.  The timed working-tree production function is
   the one committed as `8efa96c0`; the only post-timing source edit was
   rustfmt wrapping inside the `#[cfg(test)]` test module, which cannot
   affect the release binary.  The binary SHA is frozen at `04fa1282…`.
2. **Storage trough.** Free space passed below the 1.3 GiB hard line during
   the kept-only libtest `--no-run` build (1.353 GB decimal, 1.26 GiB).  It
   was recovered to 2.06 GB by deleting only this experiment’s own new debug
   test executables, debug rlib/rmeta and build-script intermediates after
   all helpers were frozen.  No old artifact or evidence was deleted; the
   canonical target was not duplicated.  This is an operational miss and is
   not presented as a clean storage run.
3. **Generality.** One machine/CPU/session, warm cache.  The long result is
   ~1.8 % in both the primary and replica; real-paper effects are small
   point estimates near neutral and are not a universal speed claim.  The
   removed work is scalar copy/refcount traffic; 112 B is the slot stride,
   not a memcpy or wall-share proof.
4. **Scope evidence.** No full 108/reference campaign, format rebuild,
   checkpoint timing, editor or absolute-performance claim was produced.
   Corpus limitations and the font-six deferral are unchanged.
5. **No independent review.** This bundle still needs the one root Sol HIGH
   review; if that review rejects, revert production/tests and keep the
   negative evidence without threshold adjustment or an alternate rescue.
