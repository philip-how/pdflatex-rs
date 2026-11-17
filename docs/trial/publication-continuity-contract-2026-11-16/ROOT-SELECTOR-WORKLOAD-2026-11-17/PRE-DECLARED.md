# Predeclaration — real 2401.02010 root-selector workload

Actual UTC 2026-11-17T16:05Z. Written after the untimed capture probe completed
(setup/result.txt actual UTC 16:03:25Z) and BEFORE any timed production
sequence, any select, and any publication. This file and `edits.tsv` are frozen
before timed execution. No edit or expectation below may be changed after a
refusal, mismatch or unfavourable measurement.

## Fixture and capture facts (actual, not printed page labels)

- Baseline: `/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate`
- `main.tex` 101568 B, 1737 lines, SHA256 `8ecf590fbc2a202da305f93a9a7ccf9a6157493095ef45a68764929fb46e4375`
- Warm `main.aux` 9160 B, SHA256 `d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca`
- Setup probe: one temporary continuity owner, caller capacity 4, manual
  EndPreamble/page10/page20/page25 captures, no publication, separate context.
  Captures (actual pages / raw prefix bytes / next consumed line):

| capture | pages | raw_prefix_len | next_line | capture_epoch | head |
|---|---:|---:|---:|---:|---:|
| preamble | 0 | 4462 | 130 | 1 | 0 |
| page10 | 10 | 46359 | 708 | 1 | 0 |
| page20 | 20 | 75306 | 1227 | 1 | 0 |
| page25 | 25 | 92553 | 1510 | 1 | 0 |

Full cursor/world/fingerprint facts: `setup/captures.tsv`. The probe source and
captures are a separate context and are never adopted into a production
sequence.

## Frozen edit declaration

Each edit replaces the whole selected source line with the same line containing
exactly one same-length word substitution. The full old line occurs exactly
once in the actual pre-pass source. The substitution introduces no command,
label, citation, input or dependency, and changes visible prose in the PDF.
Offsets are byte offsets in the actual source; typesetting positions are not
inferred from printed page labels.

Sequence 1 (one immutable original pool, one late location, 2 warmups + 7
measured distinct revisions): source line 1520, byte offset 92725, line length
63, after the page25 prefix 92553. Word `variety` (7 bytes) is replaced by
`varie01` … `varie09` in the line
`Next we consider Chow stability for a polarized toric variety. `.

Sequence 2 (fixed late → middle → early → late navigation, preserving all
earlier changes):

| pass | kind | line | offset | len | substitution | expected capture |
|---|---|---|---:|---:|---|---|
| late1 | late | 1530 | 93688 | 105 | `technical` → `technic01` | page25 |
| middle1 | middle | 1245 | 75857 | 54 | `proposition` → `propositio1` | page20 |
| early1 | early | 178 | 7179 | 163 | `classical` → `classic01` | preamble |
| late2 | late | 1520 | 92725 | 63 | `variety` → `varie02` | preamble |

Expected selection is computed from the actual captured raw prefixes before
execution:

- Sequence 1: every revision is entirely after the page25 prefix, so page25 is
  the longest prefix-compatible capture; expected page25 for all nine passes.
- Sequence 2 late1 is after page25 → page25.
- Sequence 2 middle1 is after the page20 prefix but before the page25 prefix;
  the earlier late1 edit is after both prefixes, so page20 is the nearest
  prefix-compatible capture; expected page20.
- Sequence 2 early1 is after the preamble prefix and before the page10 prefix;
  middle1 lies before the page20/page25 prefixes and late1 is after them, so
  page10/page20/page25 prefixes are now invalid and the preamble is expected.
- Sequence 2 late2 is after page25, but early1 lies inside every later
  capture's prefix; only the preamble prefix remains intact, so the preamble is
  expected. This is the planned permanent-invalidation observation, not a
  workload defect.

If the actual selected capture differs from the declared expectation, the
driver records the actual selection and continues only if the production
selector returned a fully admitted candidate. The declaration is not revised.

## Exact method and stop rules

- Two independent production contexts, each copied once from the pinned warm-aux
  baseline. Within each sequence the production directory, outputs and
  metadata are never reset, deleted or mtime-rewritten.
- One original progressive owner and one capacity-4 pool per sequence; original
  P0 publication, then the declared edits in order.
- Every pass: explicit source request, actual `select` (including every
  attempted full admission), instantiate, continue, commit. Source write and
  request are timed separately; select includes all attempted admissions; the
  full source-to-published boundary is source write + request + select +
  instantiate + continue + commit.
- Every pass has an independent ordinary clean Session oracle in a separate
  context copied from that pass's actual pre-input bytes and metadata. Expected
  outputs are compared in memory; actual committed oracle outputs are retained
  separately and never adopted into production. Exact PDF/log/full named-output
  union, terminal/status/pages and durable file bytes are required.
- At the first NeedsClean/NeedsNewSession/semantic-input/readset/runtime/commit
  refusal, or the first exactness mismatch, STOP that sequence. Preserve the
  exact error, durables, head and snapshots; no bypass, retry, new candidate or
  workload change. The other independent sequence may continue.
- At most one separate untimed recovery row: fresh ordinary clean pass plus new
  continuity Session/C2 on actual current inputs, in a separate copied context.
  No claim that old snapshots became usable.

## Frozen hashes before timed execution

- `edits.tsv` SHA256 `032a2a75ab343f38cfcd92aeaafba4fa1ec49f14fc743f5a4b9ea40c106318a9`
- `predeclaration.json` SHA256 `5ce13cc9756de539862625da501f24d7abcaedd6bd35cb204e5e356687ef96c9`
- `setup/captures.tsv` SHA256 `9094e3be15b4d8f8592563b496db13acdb529dd95420a954e8ab71a2527335da`

Commands, build identity and environment are retained in `COMMANDS.sh`.
