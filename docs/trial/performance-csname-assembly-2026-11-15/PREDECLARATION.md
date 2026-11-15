# Predeclaration: direct byte assembly in `do_cs_name` (2026-11-15)

Written before the timed campaign.  Base `444fe5d3` (merged reviewed scanner
`7f71450f`, source `72b3d12b`).  Actual UTC at writing: 2026-11-15T06:31Z.
Feature branch `t3/optimize-csname-byte-allocation`, prepared checkout.

## Question

`do_cs_name` (`crates/lrs-vm/src/expand.rs` §368) currently collects the
name as `Vec<Token>` while scanning, then, for names longer than one byte,
allocates a second `Vec<u8>` with `with_capacity(len)` and copies each token's
`byte().unwrap_or(0)` into it before `id_lookup`.  The token vector is only
ever read through `len()`, `byte()` and indexing; no token identity, catcode,
diagnostic or timing state is observed after the scan.

Can the loop collect the exact same byte conversion (`byte().unwrap_or(0)`)
directly into one local `Vec<u8>`, so the multi-byte path drops the
intermediate token vector growth and the second allocation/copy, with no
change to expansion, `is_in_csname`, error/`back_error`, empty/single-byte,
interned/defined, nested `\csname`/`\ifcsname`, checkpoint or output
semantics?

## Candidate

One source change in `expand.rs::do_cs_name` only:

* replace the local `Vec<Token>` with one local `Vec<u8>`;
* at the same point in the loop (after the `cur_cs != NONE` break test) push
  `self.cur_tok.byte().unwrap_or(0)`;
* keep the empty (`NULL_CS`) and single-byte (`SINGLE_BASE`) direct paths and
  pass the same byte string to the same `id_lookup` for longer names;
* keep `is_in_csname` save/restore, the missing-`\endcsname` diagnostic and
  `back_error`, the undefined→relax definition, and the final `cur_cs`/
  `cur_tok`/`back_input` sequence byte-for-byte in order.

No new VM field, no inline buffer, no hasher/registry/`get_next`/
`scan_keyword`/IO/`TokenList`/schema/format/checkpoint change.  `Token::byte`
is a pure function of the `u32` token bits (`kind()`/`as_char()`), and the
token is copied before any later VM mutation, so capturing the byte at the
same loop position is value-identical.

## Source-proof obligations

Before timing, record in `SOURCE-CONTRACT.md`:

* the exact old data flow (token push → byte conversion → `id_lookup`) and
  why no consumer observes anything but the bytes and length;
* `Token::byte` purity and the single `unwrap_or(0)` fallback location;
* that `get_x_token` sets `cur_tok` from `cur_cmd`/`cur_chr` when
  `cur_cs == NONE`, so the byte captured is the byte previously read after
  the loop;
* all exits/error paths and the `is_in_csname` window are unchanged.

## Counter ceiling (untimed, separate counter binaries)

Base and candidate instrumented builds get a temporary module with:
whole-run `GlobalAlloc` counters, whole-routine allocation deltas, and exact
site counters for the local vectors (pushes, capacity-growth events,
capacity-added bytes, allocator-request bytes, the baseline second name
allocation) plus length buckets, `lookup` existing/new, defined/undefined
result, missing-`\endcsname` and `get_x_token` iterations.  `Token` elements
are 4 bytes; byte elements are 1 byte.  Report **capacity-added** and
**allocator-request** bytes separately; never divide capacity bytes by
whole-run allocator bytes to claim a share.  Run once each on the `\csname`
fixture and the two real documents; counter binaries are never timed and the
instrumentation is not in the final release.

## Timed matrix

Frozen baseline: ordinary release `lrs-vm-candidate` SHA-256
`52ba33e17f8c927c82cdb42622799feb1faf01d423ce914f8dc350376a415dcf`
(`~/.cache/latex-rs-perf-scanner-buffer-2026-11-15/bin/`).

Candidate: new ordinary release built once from the exact final source, then
rebuilt after the counter run and checked byte-identical.

Format: retained `pdflatex.lfmt` (11,326,570 B, SHA-256
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`);
no rebuild.  Rows: startup, `\csname`×10⁶, `\ifx`×10⁶, hello 1 p, long
55 p, gx 1 p, arXiv:2611.14493 10 p warm aux, arXiv:2401.02010 27 p warm aux.

CPU 3, fresh process/directory, warm cache, frozen environment, 2 discarded
warmups, n=7 per engine, alternating order by repetition, `-interaction=
batchmode -no-shell-escape`; wall spawn→wait4, child CPU/RSS.  Discard only a
visible competing engine/build, load1 > 2, timeout, nonzero exit, a `!` log
line, or missing/wrong-page PDF; all other attempts retained including equal
samples.  Primary n=7 all rows plus one replication of `\csname`, `\ifx`,
long, gx, 14493 and 02010 with the same n.

## Decision rule (fixed before timing)

Keep production only if **all** hold:

1. Source contract and focused/new differential traces pass; no changed
   diagnostics, PDFs, auxiliaries, status probe or format reload.
2. Counter evidence shows the candidate removes at least one local allocator
   event and the second name copy for every multi-byte csname, with the same
   token/byte/lookup/expansion counts.
3. `macro-csname` primary paired median ratio ≤ 0.995 and ratio-of-medians
   ≤ 0.998, with child CPU in the same direction; the replication paired
   median is ≤ 0.998.  This is the targeted worst control.
4. Neither real document regresses: primary and replication paired medians
   ≤ 1.010 and ratio-of-medians ≤ 1.010 for 14493 and 02010.
5. Other controls are not consistently degraded: paired median ≤ 1.010.

If (3) is not met, or any real regression remains unresolved, revert
production and report the honest bounded result.  A neutral real-document
result is allowed and reported; it is not converted into a wall-time claim
from allocation counts.  No criterion is loosened after seeing samples.

## Correctness

New differential trace covering direct-byte names: spaces, high bytes
(catcode 11), active characters (missing-`\endcsname` recovery), a protected
non-character token via `\noexpand`/`\protected`, empty, single-byte, long,
new vs already-defined names, malformed missing `\endcsname`, nested
`\csname` inside `\edef` and nested expansions.  Fresh oracle log with
pinned pdfTeX, `vm-diff` clean; existing `03-expansion-csname`,
`02-macros-byte-names`, `04-conditionals-ifincsname`, `08-etex-ifcsname`,
`07-edef-*`, protected/active traces re-run.  Fresh strict-oracle PDF/gate/
text/fonts/CMap and full auxiliary suffix union for hello, long, gx, 14493,
02010; representative PDFs byte-equal retained baseline.  One full native
suite `cargo test -j1 -p lrs-vm -p lrs-kpse` at the final source.  No full
108/reference campaign, no format rebuild, no checkpoint benchmark.

## Storage

Reuse `/var/tmp/hyperref-canonical-role-2026-11-15/target` serially, jobs 1,
`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`.  Net-new evidence/build budget
~150–200 MiB; stop and report before free space < 1 GiB or on ENOSPC risk
(before this run: 1.097 GiB free).  No new duplicate target and no
pre-existing cleanup.  Keep compact raw sample arrays/hashes and
representative artifacts only.
