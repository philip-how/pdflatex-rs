# Plan and predeclared decision rule

Actual UTC 2026-11-16. Docs/evidence only. Base
`deed58be695c31365e98f378e5cfd48b50bf975a`, reviewed source
`35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`, retained format
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## Order

1. Measure per-site cost of captured external observation replay on the actual
   reviewed code for hyperref AfterFirstShipout (page 1) and 02010
   AfterShippedPages(25): lookup resolution/readable/canonical versus
   SourceOpen/read/stat/raw-hash/translation; count exact duplicate lookup keys.
2. If duplicate lookup resolution is clearly below about 1 ms per validation, or
   no credible useful ceiling exists, stop docs-only: no optimization prototype
   and no timing campaign; report the measured next seam.
3. Only with a credible ceiling, build ONE test-only epoch-local reuse of
   identical captured external lookup resolutions, keep every request/format/
   origin/entry-path/canonical/symlink/inode/absence and actual byte/hash/stat/
   source check, and run the paired uninstrumented release campaign.

## Predeclared keep bar (from the task brief, before any prototype existed)

- Candidate hyperref page-1 end-to-end gain **>= 5%**;
- candidate 02010 page-25 end-to-end gain **>= 2 ms absolute**;
- no control regression above **1.5%**;
- primary campaign, plus one bounded replica only if the primary passes;
- no threshold rescue; revert on a miss.

The task brief also required a complete real path (admit + instantiate +
continue + commit) for a timing campaign, exact immutable pass inputs and
in-memory expectations, a second edit from the same immutable snapshot, old
meaningful negatives, and separate counters from timed binaries. None of those
steps ran because step 2 stopped the experiment.

## Stop rule applied

The measured gross ceiling for removing every duplicate lookup resolution was
4.34% of the reviewed hyperref branch e2e, below the predeclared 5% leg.
Retaining the mandated per-event canonical/identity/compare checks lowers it to
3.61%. The 02010 page-25 strict ceiling was 1.809 ms, below its 2 ms leg. Since
the joint bar already fails, no prototype, no replica and no timing campaign
were started. This is the intended STOP outcome, not a post-hoc rescue.
