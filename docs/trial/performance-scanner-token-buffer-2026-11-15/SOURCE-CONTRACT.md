# Source contract audit: `scan_toks` single-buffer ownership

Base `749e8c5d`, source/test commit `72b3d12b`.  One production hunk in
`crates/lrs-vm/src/scan.rs`.  This note records the complete ownership/exit
audit and the invariant boundaries checked before timing.

## Owners and readers of `scan_toks_head`

`grep -rn scan_toks_head crates/` before the change:

| Site | Access | Meaning |
|---|---|---|
| `crates/lrs-vm/src/scan.rs::scan_toks` | writes/restores | innermost scan's collected tokens |
| `crates/lrs-vm/src/error.rs::runaway` | `.clone()` read | prints `Runaway definition?` / `Runaway text?` |
| `crates/lrs-vm/src/checkpoint.rs` | `.is_empty()` read | refuses a checkpoint taken inside a scan |
| `crates/lrs-vm/src/checkpoint/loaded.rs` | `.is_empty()` read | same boundary on a loaded capsule |
| `crates/lrs-vm/src/lib.rs` | field declaration/init | plain `Vec<Token>` state |

No other writer exists.  The candidate keeps the same field type and the same
two readers:

* `runaway` clones the field while it is the innermost active scan.  A nested
  scan moves the outer buffer out of the field at entry, so the clone can only
  ever be the inner list — identical to the old duplicate-head behaviour.
* the checkpoint test refuses exactly while the innermost scan has collected
  at least one token.  In the old code a nested entry also `mem::take`s the
  diagnostic head, leaving the field empty until the inner scan pushes; the
  candidate has the same window because the field is the same buffer.

The field remains a plain `Vec<Token>`; no schema, checkpoint wire, format
dump or serialization rule changes.

## Working-buffer contract

1. Entry: set `scanner_status` (`DEFINING` or `ABSORBING`) and
   `warning_index`; `saved = mem::take(&mut self.scan_toks_head)`.
2. Record macro-definition name tokens, `#` brace + `END_MATCH`, body tokens,
   `\the` output and the trailing hash token once each, in source order.
3. Nested `scan_toks` repeats (1) on the field, keeping `saved` in its own
   stack frame; the outer buffer cannot be observed or clobbered by the inner
   scan, and is restored only after the inner buffer is moved out.
4. Exit: every return restores the outer buffer with either assignment (empty
   `done` returns) or `mem::replace` (returns the finished buffer).  There is
   no path that leaves the field pointing at a finished scan.

## Exit proof

All returns in `scan_toks` after the hunk:

| # | Trigger | Working-buffer action | `scan_toks_head` after return |
|---|---|---|---|
| 1 | `done` in macro-def parameter loop | drop partial buffer | saved outer buffer |
| 2 | missing right brace in macro definition | push `END_MATCH`, error, move buffer out | saved outer buffer |
| 3 | `done` after `get_next` in `xpand` | drop partial buffer | saved outer buffer |
| 4 | `done` after `expand` in `xpand` | drop partial buffer | saved outer buffer |
| 5 | `done` in non-`xpand` body | drop partial buffer | saved outer buffer |
| 6 | normal end | `scanner_status = NORMAL`; optional trailing hash token; move buffer out | saved outer buffer |

Invariants checked against the old code:

* token order, `END_MATCH` positions and `hash_brace` token are identical;
* the missing-brace recovery returns the same list including `END_MATCH`;
* `scanner_status` is still reset only on the normal exit and is left as
  before on error/`done` exits;
* `\the` extends the single buffer once (old code extended list and head);
* protected/expanded/no-expand selection and parameter renumbering are
  untouched;
* no copy is introduced elsewhere: the returned `Vec` is the working
  allocation, and callers still receive the same `Vec<Token>` type;
* brace stripping, `macro_call` argument ownership and `TokenList` are
  untouched;
* `scan_left_brace` recovery still runs after the field was emptied; its
  behaviour does not depend on `scan_toks_head`.

## Measured source boundary

The separate counter modules (`evidence/instrumentation/`) observed 329,551
scans and exactly 7,698,416 duplicated shadow pushes on 2611.14493, with
747,065 shadow growth allocations and 54,381,512 bytes of added capacity.  The
candidate reports the same scans, paths, nested counts and `\the` extension
counts with exactly one buffer.  Counter runs were never timed; the ordinary
candidate release was rebuilt byte-identically after restoring the source.
