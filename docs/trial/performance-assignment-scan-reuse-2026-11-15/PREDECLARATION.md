# Predeclaration: assignment `scan_toks` working-buffer reuse (2026-11-15)

Written before the source change and before any diagnostic or timed run.
Base commit `84dd3a7f` (production source unchanged from reviewed
`343260f4` / source `c25ecb10`).  Feature branch `t3/scanner-buffer-reuse`.
Authorized launch `2026-11-15T08:58Z` Sunday; hard stop
`2026-11-16T00:55:00Z` (manager-bound pause, verified enabled/bound).

## Question

`assign_def` and the non-output owning branch of `\toks` assignment call
`scan_toks`, which currently starts every scan from a fresh `Vec<Token>`.
Can the two assignment sites start the same scan from a cleared reusable
runtime buffer, then build the persistent `TokenList` with
`TokenList::from_slice` and return the scratch buffer to one runtime-only
spare, without changing any token, diagnostic, error, checkpoint, format,
alias, pointer-identity, serialization or read-path behaviour?

This is a reuse experiment, not a representation change.  `TokenList` stays
`Rc<[Token]>`; no schema, wire, public API, dependency, unsafe or input fast
path changes.

## Candidate (exactly two call sites plus the private helper)

* Add a private `scan_toks` body taking a cleared caller-supplied
  `Vec<Token>`, installed in the existing `scan_toks_head` working-buffer
  role.  Keep the existing public `scan_toks` as a `Vec::new()` wrapper.
* `assign_def` and the non-output owning `\toks` branch use a private
  `scan_toks_owned` wrapper: take the spare, scan, `TokenList::from_slice`,
  return the finished buffer to the spare.
* The `\output` brace-wrapping branch keeps its existing `TokenList::new`
  path byte-for-byte.
* The spare is a `Vm` runtime field (never `State`/`FormatState` wire).
  Retain only buffers with capacity <= 32,768 tokens (131,072 B); drop larger
  ones.  The measured maximum assignment-scan body is 20,915 tokens
  (83.7 KiB), so this covers the observed maximum with a hard bound.

## Diagnostic gate before any timing

Two separate instrumented binaries built from the same patch/module, one on
the frozen baseline source and one on the candidate source, never timed.
On arXiv:2611.14493 and arXiv:2401.02010:

* collect the exact scan working-buffer capacity-growth events and
  capacity-change bytes, growth events separate from allocator calls;
* require a reduction of at least 600,000 growth events on 2611.14493 and
  125,000 on 02010;
* require the emitted scan token-sequence digest, token counts, scan counts
  and exit-path counts to be identical between baseline and candidate.

If any gate misses, stop before the timed campaign, revert production and
report the negative evidence.  Research growth/copy figures are derived from
length/`Vec` growth models, not measured allocator counts; this diagnostic is
the actual site measurement.

## Timed matrix if the diagnostic qualifies

Frozen baseline
`~/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate`
(SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96`)
versus the new candidate release from the exact final source.  Retained
format `a527f09a…` (no rebuild).  Existing reviewed fail-closed runner:
fresh process/directory, pinned CPU 3, warm cache, converged pass-3
auxiliaries, 2 discarded warmups, n=7, alternating engine order, all eight
rows (startup, `\csname`, `\ifx`, hello, long, gx, 2611.14493, 02010).
All warmups, raw samples, duplicates and outliers retained; no retries or
calibration.  Fail a campaign on any sample exit/TeX error/timeout.

STRICT KEEP, all required:

* 2611.14493 paired median <= 0.985;
* 02010 paired median <= 0.995;
* no control row > 1.015;
* peak RSS <= 1.10 x baseline;
* every correctness gate exact.

Only after primary qualification: one independent bounded target-family
replication with the same thresholds.  No primary qualification means no
replication.  No threshold adjustment, alternate change or representation
rescue.  Any miss reverts production/tests with negative evidence.

## Correctness

Focused oracle traces first: new nested definition/edef/expanded/unexpanded/
toks/empty/protected/hash-brace fixture; unchanged output-routine wrapping;
missing/right brace; runaway/EOF/error recovery; all six scan exits and outer
buffer state.  Then affected alias/snapshot/format-capture and
checkpoint-mid-scan refusal/reuse checks.  Untimed representative PDFs must
be byte-exact to baseline, with fresh pinned-pdfTeX strict gates for hello
1/1, long 55/55, gx 1/1, 2611.14493 10/10, 02010 27/27; text/fonts/CMaps,
all 11 auxiliary suffixes by key union, status probe, and two-pass gx exact.
One final native `cargo test -j1 -p lrs-vm -p lrs-kpse` only if kept; a
reverted tree runs only checks appropriate to unchanged source.

No full 108/reference campaign, no format build, no checkpoint timing.

## Storage

Reuse the inactive canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target` after a no-writer check;
jobs 1, `CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`.  No duplicate targets.
Preserve all source/history/evidence/frozen binaries/formats.  Net new
<= 350 MiB; stop before free space < 1.1 GiB; no old-artifact cleanup.
Freeze candidate and test helper before overwriting the target with
instrumented sources; restore the instrumented source and verify the ordinary
rebuild byte identity.
