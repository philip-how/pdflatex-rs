# Private hyperref two-output pre-first-shipout checkpoint (V11)

Status: **crate-private prototype implementation and evidence only.**  No
source merge, public API, general PDF/filesystem transaction, suffix-edit,
post-shipout, image/import, microtype/font-runtime, performance or corpus
claim.  One separate loaded-format family supports an unchanged real
`article` + `hyperref` first pass and a genuine second pass with two owned
outputs (`article.aux`, `article.out`) at the reviewed stable positive
outer-vertical, empty-current-list, pre-first-shipout boundary.

- First actual UTC `2026-11-14T23:28:43Z` (Saturday, allowed); final evidence
  run `2026-11-15T02:47Z`-`02:54Z` Sunday.  Hard stop Monday
  `2026-11-16T00:55Z`.
- Base/trial `22a30e3a` on `t3/hyperref-two-pass-checkpoint`.
- Retained genuine schema-33 format, unchanged:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11326570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Final test binary `/var/tmp/hyperref-feature-target/debug/deps/lrs_vm-a7deaa6d1f4f3644`,
  SHA-256 `30b17d58b6d4d980d26d7e2b65b814778775d6cb579f7baa9eb611cbb534feed`.
  Normal stack: `RUST_MIN_STACK` unset; no 64 MiB setting.
- One own target with `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`,
  `TMPDIR=/var/tmp`.  No retained target/format/evidence was overwritten or
  cleaned; no format rebuild, full 108, reference or performance campaign.

## Family and code contract

| item | value |
|---|---|
| capsule magic | `LRSCKPTB` |
| capsule version | 11 |
| profile | `loaded-format-stable-vmode-latex-article-two-output-outline` |
| profile version | 1 |
| engine identity | `lrs-vm/0.1.0/schema-33/checkpoint-v11-loaded-format-two-output-outline-r1` |
| frame magic | `LRSCKFRB` |
| frame header | magic + payload length + SHA-256 |
| state payload | separate inner bincode `FormatState` payload (new-family framing only; DTO unchanged) |

The new family is implanted beside the unchanged V6/V7/V8/V9/V10 profiles.
`schema 33` and the `.lfmt` format are untouched.  Ordinary VMs and old
profile helpers keep the default tracking policy.  A new explicit
two-output policy classifies the second owned output and records its reads;
old profiles explicitly refuse the new role.

Implemented contracts:

- Both outputs are captured with actual stream ids, exact `\openout`
  spelling, canonical path, created-new/preexisting status, durable prefix
  bytes/length/SHA-256 and flushed position.
- Each output is bound to its exact named write register (`@mainaux` for the
  main aux, `@outlinefile` for the secondary outline stream) and actual open
  stream id.  Capture requires the live register value to equal the id;
  resume recomputes the named meaning from the restored eqtb before any
  effect.  Rewritten capsule owner data, id retargets and missing registers
  refuse.
- For pre-existing outputs, exact original bytes/metadata and every
  `(FileData index, read sequence, translated-line digest)` are recorded at
  the ordinary input seam before truncation.  File history for those records
  uses the recorded input, never a re-read of the now-output file.
- Created-new outputs carry only original Missing receipts; pre-existing
  outputs carry input-baseline receipts recomputed from the recorded bytes.
  Post-open receipts and phase/role contradictions refuse.  Receipt/phase
  deduplication and sticky overflow are preserved.
- PDF runtime owners: document shell; extended object runtime table (bodies,
  used/scheduled flags, active object stream and member order); named
  destinations; catalog/openaction; `last_link`; image config; outline entry
  graph (object/action/title/count/parent/prev/next/first/last/attr) and
  first/last/parent metadata; capsule-owned catalog/attr token table plus
  State raw/node token audit against the actual restored eqtb.
- Object kinds accepted only in this family: Raw, Other, unwritten reserved
  Page, reserved Dest (matching a named-destination entry) and Outline.
  `Font/Form/XImage/Thread/Pages` and live Page/Dest/Outline runtime refuse.
- Restore validates the actual capsule State/runtime, rejects serialized
  image/import tables before generic restore can reopen paths, applies the
  runtime locally, rebuilds document/catalog/outline/image owners locally,
  and acquires log + aux + second-output append handles before publishing
  State/format/handlers/guard/owners/streams.  Same-VM retry after injected
  failure at each of the three acquisitions succeeds.
- Late unrecorded lookup restores the captured log and both new output
  prefixes, removes only attempt-created unrelated files and preserves
  unrelated files.  The inherited post-`\openout` truncation limitation is
  unchanged; no new filesystem/PDF transaction claim.

A supporting ordinary-path stack repair changes only the array/matrix
deserializer implementation (`eqtb.rs`) from nested `from_fn` construction to
`Vec`/`try_into`; the wire representation and format identity are unchanged.
This lets the normal test-thread stack decode the same genuine format and the
new capsule without `RUST_MIN_STACK`.

## Actual audited boundary

First pass (real fixture, unchanged source, marker after the first paragraph):

- 29 files, open outputs `1=article.aux`, `3=article.out`, both created-new;
  `.out` size/digest probes originally Missing;
- PDF slots `Other, Page, Other, Other`, active `(3,[1])`, catalog 21 tokens,
  `openaction=1`, `last_link=4`, image config frozen, zero outlines/named
  destinations.

Genuine second pass after pass-1 aux/out (final fixture):

- 32 files, both outputs pre-existing, one `article.aux` input read and two
  actual `article.out` FileData reads; captured PDF has 13 object slots and
  two named destinations;
- two outline entries (`First section` with closed count `-1` and nested
  `First subsection` with count `0`), action/title objects in the active
  object stream, `openaction=10`, `last_link=13`; no source info/names/
  trailer lists, completed object stream or write log.

## Final recorded acceptance

Matrix: `PREDECLARED-MATRIX.md`.  Commands: `commands.sh`.  Raw evidence:
`raw/` and `primary/`.

First pass, same absolute job/source path for all runs:

| artifact | native | full-load restart | prepared-format restart |
|---|---|---|---|
| log SHA-256 | `db91f5d18e57…` | identical | identical |
| PDF SHA-256 | `638262cdd44c…` | identical | identical |
| aux SHA-256 | `1f22ecfb0441…` | identical | identical |
| out SHA-256 | `467ae7920fa5…` | identical | identical |
| PDF semantics | `pages=1 dests=4 uri_link=true outline=none` | identical | identical |

Captured pass-1 prefixes: log `51793396abfa…` 8099 B; aux
`c11b9095bba2…` 138 B; out empty (`e3b0c442…`), which is the measured
pre-first-shipout state (`\openout` created the file, deferred writes not yet
executed).  Startup banner and `HYPERREF-PREFIX-ONCE` occur once.

Genuine second pass, pass-1 aux 462 B / out 251 B used identically for clean
native and capture:

| artifact | native | full-load restart | prepared-format restart |
|---|---|---|---|
| log SHA-256 | `a40073754533…` | identical | identical |
| PDF SHA-256 | `21ce89fdb17f…` | identical | identical |
| aux SHA-256 | `d2c552f919a0…` | identical | identical |
| out SHA-256 | `9868297c37a3…` | identical | identical |
| PDF semantics | `pages=1 outlines=2 dests=5 named_links=2 uri_link=true` | identical | identical |

Pass-2 final aux 632 B and out 367 B advance from the pass-1 baselines
(462/251).  The PDF outline root has two entries (`First section` with nested
`First subsection`), the resolved reference text is present, and both GoTo and
URI link annotations parse as real actions.  Captured pass-2 prefixes:
log `b19c9b297f3c…` 8052 B; aux `c11b9095…` 138 B; out empty.  All complete
final bytes are retained in `primary/`.

Negatives (41 capsule/source-level mutations; `raw/negatives-mutations.txt`)
all refused with intended reason, unchanged log and both prefixes, and no PDF:
output prefix/position/stream identity, exact named write-register binding and real stream-id retargets,
created-new/preexisting transitions, missing baseline, baseline
bytes/order/stream/path, raw phase/role and external-observation changes, file
history/source/format/environment, PDF token/Cs ownership, named-destination
name/range, Outline kind/action/runtime, PDF cross-role collisions, outline
links/root topology, last-link/openaction, image table and stale digest.  A
different real source at the same path refuses.  Live StartLink geometry
corruption refuses at capture.  Ordinary tracking-disabled capture and a
selected TCX translation profile refuse; V10 still refuses the second-pass
shape; V11/V10 frame separation is asserted.

Append/retry/rollback: injected failure at log, aux and secondary-output
acquisition each leaves prefixes/PDF/keep.txt unchanged and exits before
publication; the same fresh VM survives all three in sequence and then
reproduces native pass 2.  Late unrecorded lookup restores log/aux/out
prefixes, removes `attempt.txt`, preserves `keep.txt`, and creates no PDF.

Controls: V6 article, V7 suffix edit, V8 second pass, V9 open paragraph and
V10 PDF shell positives each passed once under the retained format
(`raw/control-*.txt`).  Final `cargo test -j1 -p lrs-vm -p lrs-kpse`:
**579 passed / 0 failed / 66 ignored across 24 sections**.  The four new
ignored independent-process tests and the new unit tests are included; all
older counts/schedules remain and 579/0/66 is the actual aggregate.

## Limits

Fixtures only; one real hyperref article shape, not a broad package support
claim.  No suffix edit, source patch, HMODE/open-paragraph extension,
after-shipout/PDF/FS transaction, images/imports, microtype/font runtime,
public CLI/API, performance or corpus credit.  The accepted outline shape is
the measured closed-parent/zero-leaf bookmark topology; open bookmarks are an
explicit refusal, not silently rewritten.  Corpus accounting remains 106
verified passes plus the accepted 14505 compatibility and 08149 verification
limitations; the font-six-only deferral is unchanged.  Pre-review disposition
is recorded in `PRE-REVIEW.md` once the independent DeepSeek pass completes.
