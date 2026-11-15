# Source contract: direct byte assembly in `do_cs_name`

Base `444fe5d3`; source commit `c25ecb10`
(`perf: assemble csname bytes directly in do_cs_name`).  One production
function changed: `crates/lrs-vm/src/expand.rs::do_cs_name` (§368).  No public
API, schema, format, checkpoint, `TokenList`, registry, scanner, IO or
representation change.

## Old and new data flow

Old (base `444fe5d3`):

```text
loop:
  get_x_token()
  if cur_cs != NONE: break
  chars.push(cur_tok)                    // Vec<Token>, 4 bytes/element
after:
  if cur_cmd != END_CS_NAME: diagnostic; back_error()
  len 0 -> NULL_CS
  len 1 -> SINGLE_BASE + chars[0].byte().unwrap_or(0)
  len>1 -> Vec::<u8>::with_capacity(len); for t in chars { push(t.byte().unwrap_or(0)) };
           id_lookup(&name)
```

New (source commit):

```text
loop:
  get_x_token()
  if cur_cs != NONE: break
  name.push(cur_tok.byte().unwrap_or(0)) // Vec<u8>, 1 byte/element
after:
  if cur_cmd != END_CS_NAME: diagnostic; back_error()
  len 0 -> NULL_CS
  len 1 -> SINGLE_BASE + name[0]
  len>1 -> id_lookup(&name)
```

The byte conversion is moved from after the loop to the same loop position
where the token used to be stored.  Every other statement keeps its order:
`is_in_csname = true` before the loop, restore after the loop, missing-
`\endcsname` printing and `back_error` after the restore, the
undefined→`\relax` definition, then `cur_cs`/`cur_tok`/`back_input`.

## Why the value is identical

* `Token` is `Copy` and immutable (`token.rs:25-26`).  Capturing it or its
  byte at push time cannot be changed by later VM mutation.
* `Token::byte()` (`token.rs:158-160`) is `as_char().map(|(_, byte)| byte)`;
  `as_char()` (`token.rs:145-150`) and `kind()` (`token.rs:113-126`) read only
  the token's `u32` bits.  No VM state, allocation, logging, borrow or side
  effect.  It is a pure function of the value.
* `get_x_token` (`input.rs:835-859`) sets `cur_tok` immediately before
  returning: when `cur_cs == CsId::NONE` it is
  `Token::char(cur_cmd, cur_chr as u8)`, otherwise a cs token.  The loop body
  only runs when `cur_cs == CsId::NONE`, so the token pushed by the old code
  was exactly the character token whose byte the new code pushes.
* `unwrap_or(0)` is retained at the same semantic conversion point.  For the
  tokens this loop can receive (`get_x_token` constructs a character token
  when `cur_cs == NONE`) it never fires; counter runs record
  `byte_none=0` on all measured inputs.  If a future token source ever made
  it fire, both old and new code map it to byte 0, identically.
* Empty and single-byte paths read the same byte/absence of a byte:
  `chars.len() == name.len()`; `chars[0].byte().unwrap_or(0) == name[0]`
  because that is the value pushed.
* For `len > 1`, the old code built a byte vector containing exactly those
  converted bytes and passed `&name`; the new code passes the byte vector it
  built with the same bytes in the same order.  `id_lookup` is keyed by the
  slice contents, not by address or capacity.  `&Vec<u8>` dereferences to
  the slice of length `len`, never capacity, so no uninitialised or extra
  byte is visible.

The only observable difference is the representation/capacity of a local
temporary that is dead after `id_lookup` returns.  No consumer reads token
identity, catcode, origin, hash, `cur_tok` or the temporary after the loop.

## Exits and state

| Exit | Behaviour |
|---|---|
| `get_x_token` returns a cs token | break at the same point; the byte list does not include it, exactly as the token list did not |
| `cur_cmd == END_CS_NAME` | no diagnostic; name built from collected tokens |
| missing `\endcsname` | same three print calls, same help lines, same `back_error()` after `is_in_csname` restore |
| empty / single / multi name | same `CsId` selection and same `id_lookup` call |
| undefined result | same `eq_define(cs, Meaning::new(RELAX, Payload::Int(256)))` |
| completion | same `cur_cs`, `cur_tok`, `back_input` |

`is_in_csname` visibility and its checkpoint meaning are unchanged: it is set
and restored at the same points, and only `cond.rs` (`\ifincsname`),
`checkpoint.rs` and snapshot fields read it.  `do_cs_name` is a private method;
no signature or call site changed.  The local `name` is not stored on `Vm`,
so no snapshot/format/checkpoint wire is touched.

## Non-changes (verified by diff)

`git show --stat c25ecb10` changes only `expand.rs`, the new trace `.tex`,
its oracle `.log` and `PASSING`.  `git diff 444fe5d3 c25ecb10 --
crates/lrs-vm/src` is the 21-line `expand.rs` hunk above.  No change to
`get_next`, `get_x_token`, `id_lookup`, `eq_define`, `back_input`, the
registry, `TokenList`, IO, schema/snapshot/format, or any public API.

## Regression surface checked

New trace `03-expansion-csname-bytes` (gated in `PASSING`) covers empty,
single-byte, space, high byte (catcode 11), long new/again names, unprotected
macro expansion, nested `\csname` inside `\edef` with missing-`\endcsname`
recovery, protected macro inside an `\edef` csname, `\noexpand` operand
bytes, active-character expansion, undefined active character, and a
`\relax`-terminated malformed scan.  Existing `03-expansion-csname`,
`02-macros-byte-names`, `04-conditionals-ifincsname`, `08-etex-ifcsname`,
`07-edef-protected`, `07-edef-expand` and `03-expansion-case-active` are
re-diffed against pdfTeX; the full trace suite passes 581/0/66.

`id_lookup` is still called with the same byte slice, so existing-name hash
lookup, new-name interning and eqtb save/restore are untouched.  `eq_define`
and `back_input` are called exactly as before.
