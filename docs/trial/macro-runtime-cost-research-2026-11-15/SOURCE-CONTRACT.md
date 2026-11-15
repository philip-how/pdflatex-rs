# Source contract and proof obligations for the stopped candidates

Research-only.  Nothing here authorizes a source change.  The sites are listed
so a future experiment starts from the exact current code and the invariants
that the existing tests/reviews require.  Current source is `8efa96c0`
(reviewed engine `fac9153f`), schema 33, 587/0/66 supplied.

## 1. `\ifx` meaning comparison — `cond.rs:473-530`, `eqtb.rs:818-823,850-859`

**Read.**  `test_ifx` reads the first token with `get_next` (no expansion),
stores `cur_cs`, `cur_cmd`, `cur_chr`; reads the second with `get_next`; if the
command codes differ it returns false.  For non-macros it compares the full
typed payload (`Payload::equiv`, which for macros is `ptr_eq`); for macros it
requires the same payload kind (`Macro`/`Macro` or
`ProtectedMacro`/`ProtectedMacro`) and compares the token slices with
`ifx_equiv`.

**Mutate.**  Only `scanner_status` is temporarily set to `NORMAL` and restored.
No `cur_val`, input stack, eqtb or token list may be mutated.  `primitive_payload`
is read, never cleared, by this function.

**Lifetime.**  `first_macro`/`second_macro` are `Rc` handle clones.  They must
not be replaced by borrows that outlive a `get_next`/`self` mutation.  A future
direct-kind check must keep the two `get_next` calls in order and must not
consume an extra token.

**Error/tracing/outer/align/parameter.**  `\ifx` must not expand, must not
report runaway, must not change `align_state` or `param_stack`, and must keep
the `\protected` distinction (unprotected vs protected never equal even with
identical text).  `\tracingifs`/`\tracingcommands` output is produced by
`conditional`, not by the comparison; a change here must not add diagnostics.
The first/second operand may be a character, a primitive, `\undefined`,
`\relax`, a long/outer call, or a macro with parameters; all must keep the
same truth value and the same subsequent input state.

**Rejected micro-edit.**  `macro_list()` is used only as `is_some()` in
`test_ifx`; replacing it with a direct `matches!(payload, Macro|ProtectedMacro)`
would avoid two handle clones.  It is not worth an experiment because real
papers do not put `\ifx` in the leading profile block.  Any such edit must
still call `get_next` twice and preserve the `cur_cmd != p` early return.

## 2. Input-level push — `input.rs:677-695`, `lib.rs:1686-1697`

**Read.**  `begin_token_list(p, t)` calls `push_input()`, which clones the
whole top `InputState` (80 B) including the old `list` handle, then overwrites
`state`, `start`, `list`, `backed_up_token`, `index`, `loc` and `limit`.  It
does **not** overwrite `name`, `line` or `eof_seen`; those are inherited from
the parent level.  `limit` becomes `param_stack.len()` at push time.

**Mutate.**  `push_input` only appends a copy.  `pop_input` only pops when
`len > 1`.  A direct-construction change must write exactly the seven fields
above and inherit exactly `name`, `line`, `eof_seen`; the inherited `list` and
`backed_up_token` must not be observed before being overwritten.

**Lifetime/error/tracing/outer/align/parameter.**  `end_token_list` uses
`index`: for `index >= BACKED_UP` and `index == MACRO`, it pops
`param_stack` down to the saved `limit`; for `U_TEMPLATE` it handles the
alignment-template guard.  `back_input` uses the inline `backed_up_token` and
deliberately leaves `list` inherited but never consults it while the token is
set.  `check_outer_validity` may push a `BACKED_UP` level while
`scanner_status != NORMAL`; that path must keep its error order and its
`spacer`/`cur_chr` substitution.  `\tracingcommands`/`\tracingmacros` and
`show_context` read `name`/`line`; they must see the same inherited values.
A spare/direct push must not change the input-stack depth, `V_TEMPLATE`
special case, or the `\read`/pseudo-file levels.

**Measured ceiling.**  `push_input` is 0.49 % leaf overall on 2611.14493 and
0.96 % of samples under `macro_call`; the removable part is one `Rc` handle
inc/dec plus the overwritten copy.  Below the experiment bar.

## 3. `\the`/conversion back-list — `scan.rs:1025-1089`, `scan.rs:257-260`

**Exact redundant copies.**  `ins_the_toks` builds a `TokenList` in
`the_toks()`, then calls `back_list(toks.as_slice().to_vec())`; `back_list`
wraps the copied `Vec` in a second `TokenList`.  The pdf-convert branch does
the same after `string_tokens`.  The ordinary `conv_toks` branch builds one
`Vec` in `str_toks()` and one `TokenList` in `back_list`, which is one copy,
not two.

**Read/mutate.**  `conv_toks` scans the argument before switching the selector
(`scan_int` for codes 0/1, `get_token` for 2/3, `scan_font_ident` for 4), then
prints into `string_buf` under `selector = NEW_STRING`; `str_toks` maps
`b' '` to `Token::space()` and every other byte to `Token::other(b)`.
`back_list` must set `index = BACKED_UP`, `state = TokenList`, `loc = 0`,
`start = 0`, `limit = param_stack.len()`, `backed_up_token = None`, and inherit
`name`/`line`/`eof_seen` via `begin_token_list`.

**Lifetime/error/tracing/outer/align/parameter.**  The selector must be
restored on every exit; `string_buf` is cleared before use; `\the` may take a
`TokenList` from `the_toks` or a `Vec` from `str_toks` but the resulting input
level must own a valid handle for its whole lifetime.  Do not change the
`\protected`/`\unexpanded` paths or the `(7..=32)` pdf-convert branch.
`\tracingcommands`/`\tracingmacros` diagnostics and `show_context` must see the
same token sequence and level names.  No `align_state` or parameter-stack
change beyond the normal `begin_token_list` limit.

**Measured removable work (retained site histogram, pre-assignment-scan but
these sites are unchanged).**  2611.14493: `ins_the_toks` 60,638 calls /
607,984 tokens, pdf branch 4,853 / 18,496; 2401.02010: 26,904 / 188,819 and
2,340 / 3,715.  Removing the second copy saves one `Vec` + one `Rc`
allocation and one token copy per call; estimated 0.3–0.5 % wall.

## 4. Transient `scan_toks`/`scan_general_text` buffers — `scan.rs:1103-1131`, `expand.rs:148-176`

**Read/mutate.**  `scan_toks_owned` takes `scan_toks_spare`, clears it,
installs it as the working buffer, builds `TokenList::from_slice(&list)`, and
returns the source `Vec` to the spare only when `capacity` is in
`[1, 32_768]`.  `scan_general_text` currently starts `Vec::new()` and pushes
each `get_token`, returning `TokenList::new(list)`.  A future reuse must keep
the `scan_toks_head` diagnostic/runaway buffer and the nested
`saved_scan_toks_head` save/restore contract exactly; every early return and
missing-brace error must restore the outer buffer and must not install a
half-filled buffer as the spare.

**Error/tracing/outer/align/parameter.**  `scanner_status` (`DEFINING` vs
`ABSORBING`), `warning_index`, `align_state`, `param_stack`, `\tracingmacros`
and `\tracingcommands` must be unchanged.  `\unexpanded`/`\detokenize`/
`\showtokens` must emit the same tokens; `\expanded` must not expand
`\protected` macros.  The spare must stay runtime-only (never in
`State`/`FormatState`/checkpoint), bounded, cleared before reuse, and must not
change `TokenList`/format identity.

**Measured removable work (derived from retained length histograms).**
2611.14493: `scan_general_text` 80,242 calls / 1.26 M tokens / 1.80 M capacity
slots; `\expanded` 19,842 / 0.35 M / 0.56 M.  About 202k growth events and
7–10 MB realloc copy.  2401.02010: 34,720 / 0.43 M / 0.64 M and 8,252 / 0.16 M
/ 0.25 M; about 78k events and 3–4 MB.  Extrapolated wall ceiling 0.5–1 %.

## 5. `macro_call` parameter staging — `expand.rs:198-449`

**Open fact, not a GO.**  `pstack` is a local `Vec<TokenList>` (line 213) that
receives one handle per found argument (252/417), serves `\tracingmacros`
indexing (255/420), and is drained into `param_stack` (443).  The retained
counters give exact `MACRO_CALLS` and `PSTACK_PUSHES`, but not the number of
calls with `n > 0` and not the number/capacity growth of `pstack`.  The
profile's direct `malloc <- macro_call` is the empty `TokenList::default()`
from `unwrap_or_default()` (line 210), not the `pstack` `Vec`; the `Vec`
growth goes through `RawVec` and is not isolated.  A future spare/inline stack
must preserve:

* the exact order of `pstack` handles and `param_stack` pushes;
* `n` and the tracing index `pstack[n-1]`;
* `macro_argument` brace stripping and empty-argument identity;
* `temp_head` reuse and `\tracingmacros` output;
* early returns/errors (extra `}`, paragraph end, runaway, non-matching
  compulsory token) without leaking handles or changing `param_stack`;
* nested macro calls: `pstack` is local, so a spare must be taken/restored or
  nested calls must still get an independent buffer;
* TeX's maximum nine parameters (the `scan_toks` check at line 1180); any
  inline array must not panic on a malformed/format-loaded macro with more
  match markers, or the loader must already reject it;
* no `State`/format/checkpoint field, no public API and no `TokenList`
  representation change.

**Exact counts available.**  2611.14493 `MACRO_CALLS=1,390,840`,
`PSTACK_PUSHES=1,660,689`; 2401.02010 `533,621` / `578,811`; long `85,851` /
`97,956`; macro-ifx `1,000,298` / `378`; macro-csname `1,000,298` / `378`.
The allocation count is missing; that is the first thing a future counter
must measure.  The existing `pstack` is not a deep token copy: its elements are
16-byte `TokenList` handles; the allocation/free is the only removable work.

## 6. Do not retry

* the token-list `get_next` common fast path (measured and rejected:
  14493 0.9910, 02010 0.9976, csname 0.9613, ifx 0.9984);
* `TokenList`/arena/hybrid representation changes (ownership research already
  rejected global `Rc<Vec>` and hybrid variants);
* compression-level/package-behaviour changes, format/decode/startup rewrites,
  or source-policy changes in this slice.
