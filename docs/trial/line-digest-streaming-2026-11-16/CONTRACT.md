# Source contract — streaming identity line facts

Frozen 2026-11-16T19:43Z before code.

## Production surface

One crate-private function, identity translation only, used by exactly one
call site:

```rust
pub(crate) fn identity_lines_count_and_sha256(raw: &[u8]) -> (usize, [u8; 32])
```

`session::edit::validate_readset` replaces only:

```rust
let lines = crate::host::split_lines(&raw, true, &xord);
if lines.len() != *line_count || translated_lines_sha256(&lines) != *lines_sha {
    return Err(EditMismatch::new(
        "ExternalSourceLinesChanged",
        target.id.display().to_string(),
    ));
}
```

with the same comparison against the helper's count and digest. The `xord`
local in `validate_readset` is identity; the helper takes no translate table.

Unchanged: every other call to `host::split_lines`, every other call to
`translated_lines_sha256`, `host::split_lines` itself, observation capture,
ledger fields, receipt encoding, limits, resolver/local baseline validation,
main-prefix/guard/admission/derive/commit code and ordinary input paths.

## Exact algorithm

```
line start = 0; count = 0; hasher = SHA-256
for i in 0..raw.len():
  if raw[i] == b'\n':
    end = i
    if end > start && raw[end-1] == b'\r': end -= 1
    while end > start && raw[end-1] == b' ': end -= 1
    count += 1
    hasher.update((end - start) as u64 LE)
    hasher.update(&raw[start..end])
    start = i + 1
if start < raw.len():
  end = raw.len()
  while end > start && raw[end-1] == b' ': end -= 1
  count += 1
  hasher.update((end - start) as u64 LE)
  hasher.update(&raw[start..end])
else if count == 0:
  count = 1
  hasher.update(0u64 LE)      // empty file is one blank line
return (count, hasher.finalize())
```

This is the identity-`xord` specialisation of:

- LF-only split;
- CR removed from the in-progress line only in the LF branch
  (`cur.last() == CR`), before trimming;
- trailing `0x20` bytes removed from every finished line;
- final partial line pushed only when its in-progress buffer is non-empty;
- empty input with `empty_file_is_blank` yields one empty line;
- framing `u64 LE length || bytes` per line, concatenated; count separate.

No other processing, allocation or caching.

## Refusal predicate

`validate_readset` must return `ExternalSourceLinesChanged` when either the
computed count or the computed digest differs from the captured expected
value, with raw SHA-256 still equal. Count and digest are compared exactly as
before; no short-circuit based on raw equality or a prior phase.

## Test obligations

1. Differential tests call the unchanged oracle
   `host::split_lines(raw, true, identity)` +
   `translated_lines_sha256` on:
   - every structured edge listed in `PLAN.md`;
   - all byte strings up to length 3 over a reduced meaningful alphabet, and
     selected exhaustive combinations over `\n`, `\r`, space, tab, NUL, high
     bytes and ASCII;
   - deterministic pseudo-random buffers from a fixed seed covering lengths,
     CR/LF/space placements and truncated tails.
2. Meaningful negatives: forged expected line count and forged expected
   digest with byte-identical raw both refuse; a raw change that normalises to
   the same line bank still refuses at the earlier raw-SHA check; changing the
   source to another byte string with the same line count still refuses.
3. Existing neighbours stay: two distinct edits from one immutable snapshot,
   changed prefix/consumed line, cached dependency change after admission,
   byte filename/lookup presence/absence guards and raw-utility guards.
4. The oracle functions themselves remain unchanged; tests import them
   directly (no reimplementation mirror in the test).

Allocator probe (temporary, separate binary): count global allocations for one
old-path call and one new-path call on the same realistic multi-line buffer;
record counts and bytes. Never timed as part of the campaign.

## Timing harness contract (temporary, reverted on every outcome)

- Baseline and candidate builds differ only by this helper and its call site.
  The same measurement module and fixture helpers compile into both.
- One persistent tracked session and one immutable snapshot per measured
  sequence; pass-2 aux/out/image/import bytes, lengths, mtimes and inodes are
  never rewritten between capture, admission, continuation and commit.
- The edit is written after capture; the actual `EditedInput::Disk` admission,
  derivation, continuation and commit paths run.
- The full edited artifact map (PDF, log, every named output) and terminal
  bytes are captured in memory from a clean edited run and compared outside
  the timed region; durable publication is inventoried afterwards.
- Timed region: admission + instantiate + continue + commit only.
- 2 warmup pairs then 7 measured adjacent alternating pairs; no discard.
