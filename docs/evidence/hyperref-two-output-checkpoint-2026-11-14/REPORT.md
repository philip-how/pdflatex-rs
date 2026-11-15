# Private hyperref two-output pre-first-shipout checkpoint (V11)

Status: **crate-private prototype implementation and evidence only.**  No
source merge, public API, general PDF/filesystem transaction, suffix-edit,
post-shipout, image/import, microtype/font-runtime, performance or corpus
claim.  One separate loaded-format family supports an unchanged real
`article` + `hyperref` first pass and a genuine second pass with two owned
outputs (`article.aux`, `article.out`) at the reviewed stable positive
outer-vertical, empty-current-list, pre-first-shipout boundary.

- First actual UTC `2026-11-14T23:28:43Z` (Saturday, allowed).  The original
  evidence run was `2026-11-15T02:47Z`-`02:54Z`; the canonical-role repair
  verification ran Sunday `2026-11-15T03:04Z`-`03:22Z`.  Hard stop Monday
  `2026-11-16T00:55Z`.
- Base/trial `22a30e3a` on `t3/hyperref-two-pass-checkpoint`.
- Exact verified source `3a3f4ab713f0077d2d62e42ba1bc6f1808826b9b`
  (`fix: bind output roles to canonical write register identities`), parent
  `d80265c773b4671ab9d6539d40de5791ad2a5f39`; earlier tested repair head
  `372702dd`.  The exact-source repair evidence is the new
  `canonical-role-repair-2026-11-15/` subdirectory; the older `raw/` and
  `primary/` bytes are the historical `d80265c7` run.
- Retained genuine schema-33 format, unchanged:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11326570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Exact-source final test binary
  `/var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-final-3a3f4ab7`,
  90915840 B, SHA-256
  `ce3fab95d99215fe1e657131ba44689d98f9a7d45eb0df01e9458aee508ce49a`.
  The historical `30b17d58…` binary at
  `/var/tmp/hyperref-feature-target/debug/deps/lrs_vm-a7deaa6d1f4f3644` was
  preserved and is prior-code evidence only.  Normal stack: `RUST_MIN_STACK`
  unset; no 64 MiB setting.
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
- Each output is bound to its canonical role-specific write register
  (`@mainaux` for the main aux, `@outlinefile` for the secondary outline
  stream) and actual open stream id.  The named meaning must be a
  `CHAR_GIVEN`+`Payload::Char` chardef, matching LaTeX `\newwrite`; incidental
  primitive `Int` and count-register `IntReg` values that happen to equal the
  stream id are not owners.  Capture requires the live register value to equal
  the id.  Resume first requires the canonical role name, then recomputes that
  exact name from the restored eqtb before any effect.  A caller-supplied
  alternate name, rewritten owner data, id retarget (including pass-2
  `baseline.open_stream`) and missing registers refuse.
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

Matrix: `PREDECLARED-MATRIX.md`.  Historical commands/evidence:
`commands.sh`, `raw/` and `primary/`.  Exact-source repair commands/evidence:
`canonical-role-repair-2026-11-15/commands.sh`, its `raw/` and `primary/`.

First pass, same absolute job/source path for all runs:

| artifact | native | full-load restart | prepared-format restart |
|---|---|---|---|
| log SHA-256 | `f1f2e6c5cd1b…` | identical | identical |
| PDF SHA-256 | `638262cdd44c…` | identical | identical |
| aux SHA-256 | `1f22ecfb0441…` | identical | identical |
| out SHA-256 | `467ae7920fa5…` | identical | identical |
| PDF semantics | `pages=1 dests=4 uri_link=true outline=none` | identical | identical |

The exact-source logs are 9117 B; the historical `d80265c7` log was 9117 B at
that run's path but hashed differently because the test root path differs.
Captured pass-1 prefixes: log `4c6e8459…` 7967 B; aux
`c11b9095bba2…` 138 B; out empty (`e3b0c442…`), which is the measured
pre-first-shipout state (`\openout` created the file, deferred writes not yet
executed).  Startup banner and `HYPERREF-PREFIX-ONCE` occur once.

Genuine second pass, pass-1 aux 462 B / out 251 B used identically for clean
native and capture:

| artifact | native | full-load restart | prepared-format restart |
|---|---|---|---|
| log SHA-256 | `b597811b26ff…` | identical | identical |
| PDF SHA-256 | `21ce89fdb17f…` | identical | identical |
| aux SHA-256 | `d2c552f919a0…` | identical | identical |
| out SHA-256 | `9868297c37a3…` | identical | identical |
| PDF semantics | `pages=1 outlines=2 dests=5 named_links=2 uri_link=true` | identical | identical |

The exact-source logs are 8970 B; log hashes are path-dependent.  Pass-2 final
aux 632 B and out 367 B advance from the pass-1 baselines (462/251).  The PDF
outline root has two entries (`First section` with nested `First subsection`),
the resolved reference text (`Section 1.1`) is present, and both GoTo/named and
URI link annotations parse as real actions.  Captured pass-2 prefixes:
log `f673af48…` 7920 B; aux `c11b9095…` 138 B; out empty.  All complete final
bytes are retained separately in the exact-source `primary/` subdirectory
(native, full-load and prepared restarts).

Negatives: the exact-source negative process test produced **46**
`TWO-OUTPUT-REFUSAL-OK` lines (4 first-pass cases; 42 labelled second-pass
checks/legal-neighbour lines in the exact-source `negatives/mutations.txt`),
all with intended reason, unchanged log and both prefixes, and no PDF:
output prefix/position/stream identity, canonical role-name and typed-write
binding, real stream-id retargets (including the new pass-1/pass-2
name+value+id cases and pass-2 `baseline.open_stream`), created-new/preexisting
transitions, missing baseline, baseline bytes/order/stream/path, raw phase/role
and external-observation changes, file history/source/format/environment, PDF
token/Cs ownership, named-destination name/range, Outline kind/action/runtime,
PDF cross-role collisions, outline links/root topology, last-link/openaction,
image table and stale digest.  A different real source at the same path
refuses.  Live StartLink geometry corruption refuses at capture.  Ordinary
tracking-disabled capture, a selected TCX translation profile and a crafted
non-identity xord refuse; V10 still refuses the second-pass shape; V11/V10
frame separation is asserted.  The earlier `41`-mutation inventory and its
`raw/negatives-mutations.txt` are historical `d80265c7` evidence.

Canonical-role repair verification: with only `eqtb.rs` and
`loaded_two_output.rs` temporarily restored from `d80265c7` (new tests kept),
the old code accepted the pass-1 renamed-register retarget with exit 0 and
`RESUME-TWO-OUTPUT-OK`; its PDF (49368 B, `638262cd…`) and aux (462 B,
`1f22ecfb…`) equalled native while `.out` was 0 B (`e3b0c442…`) instead of
native 251 B (`467ae792…`).  The new test therefore failed as a behavioural RED
(`RED_EXIT=101`).  After restoring exact `3a3f4ab7`, both new renamed-register
cases refuse with `restored write register`, unchanged log/aux/out and no PDF;
the pass-2 helper re-run prints
`...must bind canonical restored write register @outlinefile, not "or"`.
`\meaning\@mainaux`/`\meaning\@outlinefile` on the genuine loaded format are
`\char"1`/`\char"3`, i.e. the typed `CHAR_GIVEN`+`Char` chardef accepted by the
repaired lookup.  Details:
`canonical-role-repair-2026-11-15/REPORT.md`, `raw/refusal-summary.txt`,
`raw/pdf-parse.txt`, `raw/provenance.txt`, retained `primary/pass*.cap` and the
two new mutated capsules under `negatives/`.

Append/retry/rollback: injected failure at log, aux and secondary-output
acquisition each leaves prefixes/PDF/keep.txt unchanged and exits before
publication; the same fresh VM survives all three in sequence and then
reproduces native pass 2.  Late unrecorded lookup restores log/aux/out
prefixes, removes `attempt.txt`, preserves `keep.txt`, and creates no PDF.

Controls: V6 article, V7 suffix edit, V8 second pass, V9 open paragraph and
V10 PDF shell positives each passed once under the retained format
(`canonical-role-repair-2026-11-15/raw/control-*.txt`, 5/5).  One final native
`cargo test -j1 -p lrs-vm -p lrs-kpse` at exact `3a3f4ab7`:
**579 passed / 0 failed / 66 ignored across 24 sections**.  The four focused
ignored V11 tests were run separately (4/4) and are counted in the ignored
aggregate; all older counts/schedules remain and 579/0/66 is the actual
aggregate.

## Limits

Fixtures only; one real hyperref article shape, not a broad package support
claim.  No suffix edit, source patch, HMODE/open-paragraph extension,
after-shipout/PDF/FS transaction, images/imports, microtype/font runtime,
public CLI/API, performance or corpus credit.  The accepted outline shape is
the measured closed-parent/zero-leaf bookmark topology; open bookmarks are an
explicit refusal, not silently rewritten.  Corpus accounting remains 106
verified passes plus the accepted 14505 compatibility and 08149 verification
limitations; the font-six-only deferral is unchanged.  Pre-review/recheck
history and the repair disposition are in `PRE-REVIEW.md`; the exact-source
verification is in `canonical-role-repair-2026-11-15/`.  This is self-verified
evidence, not final independent approval.  One final Sol HIGH review remains
with the manager.
