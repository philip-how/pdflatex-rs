# Source contract: assignment scan working-buffer reuse

Written before coding, from the reviewed source at `84dd3a7f`.  Production
source is unchanged from `343260f4` (source tree `c25ecb10`); the two changed
files are `crates/lrs-vm/src/scan.rs` and `crates/lrs-vm/src/assign.rs`, plus
the runtime field/initializer in `crates/lrs-vm/src/lib.rs`.

## Existing ownership (baseline, already reviewed)

`scan_toks` uses `Vm::scan_toks_head` as its **single** working buffer.  It
sets `scanner_status`/`warning_index`, moves the outer buffer out with
`mem::take`, scans into the field, and restores the outer buffer on every
exit.  `runaway` clones the field while the innermost scan is active, so it
prints exactly the inner list.  Checkpoint capture refuses while the field is
non-empty (`checkpoint.rs:816`, `checkpoint/loaded.rs:993`).  No other writer
exists.

The two owning assignment sites currently consume the returned `Vec` with
`TokenList::new(list)`: `assign_def` (`assign.rs:132-133`) and the `\toks`
assignment branch (`assign.rs:732-744`).  `TokenList::new` and
`TokenList::from_slice` both allocate one fresh `Rc` payload, copy the tokens
once, and produce a fresh address; independently created equal lists are
never `ptr_eq` in either case.

## Candidate ownership

One private scan body takes a caller-supplied, already-cleared `Vec<Token>`
and installs it with `mem::replace(&mut self.scan_toks_head, work)` after
saving the outer buffer.  The public `scan_toks` wrapper passes `Vec::new()`,
exactly the old fresh allocation.  A private owned entry at the two
assignment sites takes `mem::take(&mut self.scan_toks_spare)`, calls the body,
builds `TokenList::from_slice(&list)`, then returns `list` to the spare if
`list.capacity() <= 32,768` (131,072 B), clearing it first.  Larger buffers
are dropped.  Nothing reads the spare for meaning; it is not in `State`, not
in `FormatState`, not serialized, not checkpointed and not exposed.

## Complete exit proof for the scan body

| # | Trigger | Baseline action | Candidate action | Observable after return |
|---|---|---|---|---|
| 1 | `done` in macro-definition parameter loop | restore saved head; return empty `Vec` (partial buffer dropped) | same; partial work buffer dropped | same empty list, same saved outer buffer |
| 2 | missing `{` (right brace in parameter text) | push `END_MATCH`; error/help/align; restore saved; return list | same push/error/help/align; restore saved; return working list | same recovery list including `END_MATCH`, same outer buffer |
| 3 | `done` after `get_next` while `xpand` | restore saved; return empty | same | same |
| 4 | `done` after `expand` while `xpand` | restore saved; return empty | same | same |
| 5 | `done` outside `xpand` | restore saved; return empty | same | same |
| 6 | normal end | set `scanner_status = NORMAL`; push optional trailing hash token; restore saved; move buffer out | same | same token order, same `END_MATCH`/hash token, same outer buffer |

`scanner_status` is set only at entry and reset only on exit 6.  Error and
`done` exits leave it as before.  `warning_index`, `align_state`, help lines,
`back_error`/`error` calls, protected/no-expand handling, parameter
renumbering and `\the` extension are in the same order with the same single
extension.  The candidate does not add, remove or reorder a token push.

For an owned site, exits 1/3/4/5 return an empty list; the caller builds an
empty `TokenList` exactly as `TokenList::new(Vec::new())` did (a fresh `Rc`
payload, no shared empty sentinel).  Exit 2 returns the same non-empty
recovery list.  Exit 6 returns the same finished list.  In all three
non-dropped cases the caller copies into a fresh `Rc` and may retain the
source vector as spare capacity; no `TokenList` handle, address rule,
sharing rule or token is changed.

## Nested scans and reentrancy

The spare is taken with `mem::take` **before** the body installs its work
buffer, so a nested scanner (including a nested assignment scan reached
through expansion) cannot alias the outer work buffer. Immediately after a
take the spare is empty; a returned nested buffer may serve a later sibling
scan while the distinct outer allocation remains live.  While the outer body runs, the outer buffer is in
`scan_toks_head`; a nested scan moves it to that nested frame's
`saved_scan_toks_head` and scans into its own buffer.  At a nested exit the
nested buffer is restored/returned first; if that nested call is an owned
assignment, it may place its finished buffer in the spare.  The outer frame
still owns its own buffer and cannot observe the spare.  On the outer exit the
outer buffer is returned and, at the owning caller, replaces any nested
buffer in the spare.  No two live scans share one allocation.

## Spare semantics and bounds

* Runtime-only `Vm` field, initialized empty.  `State`/`FormatState` capture
  moves/copies only `State`; the spare is never captured.
* Never read for token content.  Cleared on recycle; the next owned scan
  clears it again before use.
* Retention bound 32,768 tokens = 131,072 B, covering the measured maximum
  20,915-token definition body (83.7 decimal kB; 81.7 KiB); larger buffers are dropped rather
  than pinned.  One spare per VM.
* Checkpoint: capture/continuation sees the unchanged `scan_toks_head`
  non-empty refusal window.  The spare may hold inert capacity across a
  continuation but is not in the capsule and cannot affect resume state.
* Format load: the spare is not format state and is never serialized; a load
  neither reads nor depends on it.  A retained buffer is ordinary runtime
  allocator capacity and is cleared before any reuse.
* Aliasing/snapshot/capture: `TokenList` still receives a freshly allocated
  `Rc` payload; sharing is exactly one handle for the assigned table entry.
  The `TokenCapture` address key therefore sees the same one-handle-per-list
  structure as before.

## Output routine

`assign_toks` keeps `is_output` detection and the brace-wrapping path
unchanged: when the target is the output routine and the scanned list is
non-empty, it allocates the same `Vec` with the same leading/trailing braces
and uses `TokenList::new`.  Only the non-output owning
result switches to `from_slice` + spare recycle.

## Non-goals

No `TokenList` representation/signature/16-byte handle change, no
`Rc<Vec>`/hybrid, no `runaway`/diagnostic change, no checkpoint/format wire
change, no `shift_case`, `\expanded`, `\the`, `back_list` or other scan site
change, no unsafe/dependency/public API/schema/input fast path.
