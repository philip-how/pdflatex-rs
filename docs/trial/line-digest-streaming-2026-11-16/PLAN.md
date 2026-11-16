# Plan — identical-result streaming line facts for `validate_readset`

Predeclared 2026-11-16T19:43Z (actual UTC), before any prototype or source
edit. Docs/evidence first; one bounded measured optimization.

## Base and reviewed pins

- Base commit `03e60face2a4ceafb6f4de38ef881b2469d7a988`.
- Reviewed source `35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`; crates tree
  `1d04032fdb2a093a0d6be03b6ad27a04de30d49e`.
- Accounting `699 passed / 0 failed / 66 ignored`, schema 33.
- Retained format
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/target`,
  serial, `CARGO_INCREMENTAL=0 -j1`, `TMPDIR=/var/tmp`.
- Free space 3,386,609,664 B at 19:39:37Z; stop before 1.5 GiB free.

## Question

`validate_readset` replays every captured `SourceOpen` by reading the file,
checking the actual raw SHA-256, then rebuilding
`host::split_lines(raw, true, identity)` and hashing the translated line bank.
The prior measurement attributed `3.19–3.43 ms` to `split_lines` and
`0.84–0.95 ms` to the translated-lines hash per validation. Can one private
identity-only borrowed-byte scanner with incremental SHA-256 reproduce the
identical line count and framed digest while removing the per-line `Vec<u8>`
bank and the aggregate framing buffer?

## Contract (frozen before code)

Only the `Observation::SourceOpen`, disk-origin, non-main branch of
`session::edit::validate_readset` changes. It keeps, in the same order and with
the same mismatch categories:

1. `SourceOverlay` refusal, `OutputOverlay` skip, main source (`file_index 0`)
   skip;
2. `validate_external_identity` (`ExternalSourceIdentityChanged` family);
3. `std::fs::read` and missing-file error (`ExternalSourceMissing`);
4. actual raw SHA-256 comparison (`ExternalSourceChanged`);
5. actual line count and translated framed line digest comparison against the
   captured expected values (`ExternalSourceLinesChanged`).

The count/digest pair is computed by one identity-only private helper using
`sha2` incrementally over borrowed raw byte slices. It must be exactly the
result of the unchanged oracle:

```
host::split_lines(raw, true, &identity).len()
observation::translated_lines_sha256(&unchanged_old_split(raw))
```

with the existing framing: for each trimmed line, `u64` little-endian byte
length then the line bytes, concatenated; line count is separate. No line or
framing `Vec` is materialised by the helper.

Preserved exactly: resolver config/DB revalidation, fresh memo view, local
baseline revalidation, main-source/prefix guards, commit-phase guard and
publication ordering, owned output phases, ledger/receipt layout, limits,
source input reader, ordinary/non-identity paths, and every other map.
No raw-equality or derivability shortcut, no cached hash across phases, files,
branches or validations, no secondary `Read` double-SHA change, no new API,
schema, capsule, pool, daemon, format or ordinary-CLI behavior.

`host::split_lines` and `observation::translated_lines_sha256` stay unchanged
and are the test oracle. The helper is identity-only and must not be
generalised to `TCX`/non-identity translation.

## Edge contract

The helper must match the oracle on:

- raw LF splitting; no other byte terminates a line;
- remove a CR only when it is the last line byte immediately before a
  terminating LF, before trailing ASCII-space trimming; do not strip a CR
  from an unterminated final line;
- an empty file with `empty_file_is_blank=true` yields one blank line;
- a final LF yields no extra trailing line;
- a non-empty all-space final partial line is a line and counts before
  trimming (trimmed to empty);
- tabs, high bytes, NUL and BOM are content and are never removed or decoded;
- no UTF-8 decoding and no end-line-character insertion;
- malformed expected line count or digest with byte-identical raw still
  refuses with `ExternalSourceLinesChanged`.

## Decision rule (predeclared)

Measure complete edits: `admit_main_suffix_edit` + `instantiate_edited` +
`try_continue` + `commit`, baseline (reviewed source) versus candidate
(helper only), same harness and fixtures, one persistent tracked session and
one immutable snapshot sequence per sample, pass-2 aux/out and images
metadata-identical within a sample, real post-capture edit, full in-memory
PDF/log/aux/out and terminal equality against a clean edited in-memory map.

Rows: genuine hyperref + PNG/JPEG/imported PDF pass 2 at
`AfterFirstShipout`; 02010 warm aux at shipped page 25; plain two-page disk
source at `AfterFirstShipout` as control.

Method: CPU 3, warm cache, `2` warmup pairs + `n=7` adjacent alternating
baseline/candidate pairs, process-pinned, release, uninstrumented, same
canonical target and environment, fixed clock, captured terminal, closed
stdin, `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`.
No silent discards: warmups and all outliers are retained and labelled;
medians use the 7 primary pairs only. Output checks run outside the timed
region. The counter/allocation probe builds separately and is never timed.

**KEEP only if all three primary legs hold:**

- hyperref page-1 end-to-end median gain **>= 5%**;
- 02010 page-25 end-to-end median absolute gain **>= 2 ms**;
- plain control end-to-end median regression **<= 1.5%**.

One bounded replica of the same 7 pairs runs only if the primary passes and
must satisfy the same three legs. No retries and no threshold rescue. If any
leg misses, revert all production/test/harness changes, keep the complete
patch, counters, raw samples, report, manifest and docs, and run no final
review or full suite.

If the primary and replica pass: keep only the small helper, its one
validation call and meaningful regression tests as an isolated feature; revert
the temporary timing harness/probe; record timed source to committed function
identity; run one independent DeepSeek read-only pre-review on the coherent
exact source, contract and focused proofs; run one final full native suite on
the final source; freeze the actual final debug libtest; root Sol HIGH decides
merge, not this report.

## Budget and stop

100–140 min target, 180 min cap, stop at `2026-11-16T22:39Z` and well before
the paid DeepSeek pause. Canonical target only; serial builds; no concurrent
timing; no root maintenance; stop before 1.5 GiB free.
