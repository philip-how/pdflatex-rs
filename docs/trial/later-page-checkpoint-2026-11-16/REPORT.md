# Later-page checkpoint proximity — test-only edited-reuse measurement

Actual UTC 2026-11-16. Docs/evidence only. Base
`f71f2f6833e1e5c3afc5596fb94e4e316ff5af65` (crates tree
`bd63056cc2dc0829352682e3c4704ca39bcae5ae`), reviewed source
`cf3a3f7220e1be47e7f366e1c921f4e714d978a0`, retained format
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
No production API, guard, policy, format or ordinary CLI change. The temporary
`cfg(test)` page boundary, measurement harness and timing taps were reverted;
the protected crates/scripts/bench/Cargo/vendor/.cargo diff is **empty**. No PR,
main/trial/sibling push, new worktree, agent, Arena or model review was used.

## Decision

**One complete checkpoint at page 10, 20 or 25 is admissible with the existing
end-suffix edit and preserves every current edited-reuse invariant.** All five
targets accepted; no read-ahead refusal occurred. A later checkpoint removes
`28.4%`, `66.0%` and `85.1%` of the page-1 continuation at pages 10, 20 and 25
respectively. At page 25 continuation falls from `216.841` to `32.309 ms` and is
no longer the largest phase; the fixed admission + instantiate + commit block is
then `37.825 ms`. Page work is reduced, not eliminated. This is a test-only
boundary result, not a production checkpoint policy or an editor-latency claim.

## Rows and method

- Retained 27-page arXiv 02010 warm-aux fixture, pages 1/10/20/25, existing
  actual edit: insertion before the final `\end{document}`. One checkpoint per
  row on the unmodified original source; the edit is written only after capture.
- Genuine hyperref pass-2 page-1 control with PNG, JPEG and imported PDF.
- One persistent tracked Session and one immutable snapshot per row; same
  cwd/session identity for admission, instantiation, continuation and commit.
  The checkpoint is a test-only `SnapshotBoundary::AfterShipout(n)` variant at
  the existing safe top-of-`main_control` boundary after the target shipout. It
  is compiled only under `cfg(test)`; the pending-token main loop is unchanged.
- Branch and both clean baselines start from the same template aux/out/image/
  import bytes, lengths, mtimes and inodes. The run directory is reset in place
  before every branch sample; automated guards compare every non-main entry
  (bytes, length, mtime, inode, link count) with the captured baseline. No
  pass-2→pass-3 drift occurred.
- `2` warmups + `n=7` measured, CPU3, serial release. Fixed clock
  `946684800`, captured terminal, closed stdin,
  `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
  TMPDIR=/var/tmp`, TinyTeX on PATH, canonical target only,
  `CARGO_INCREMENTAL=0 -j1`.
- Clean comparison is the edited **in-memory** artifact map captured before
  commit, not an oracle directory's durable files. Every named output
  (PDF/log/aux/out) and terminal must match. The persistent untracked clean
  baseline reuses one Session but starts a new independent attempt per sample;
  the fresh-Session clean baseline is reported separately.
- Primary numbers come from the uninstrumented release helper. Timing taps come
  from a separate instrumented build and are attribution only; their e2e values
  are not used and tap overhead is not quantified.

## Primary results

Median ms, uninstrumented release, `n=7` after 2 warmups. `e2e = admit +
instantiate + continuation + commit`; one-time session/setup/run-to-boundary/
capture and output reset are excluded and reported separately. `cont share` is
continuation / e2e. Clean columns are complete run + commit.

| row | boundary | capture | admit | instantiate | continuation | commit | branch e2e | cont share | persistent clean | fresh clean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 02010 page 1 | 119.797 | 10.298 | 12.107 | 4.703 | 216.841 | 17.145 | **251.385** | 86.3% | 356.588 | 379.728 |
| 02010 page 10 | 188.354 | 7.992 | 13.115 | 5.364 | 155.243 | 17.450 | **190.994** | 81.3% | 356.717 | 383.798 |
| 02010 page 20 | 252.514 | 8.025 | 13.354 | 5.870 | 73.752 | 17.562 | **110.615** | 66.7% | 355.147 | 384.704 |
| 02010 page 25 | 286.071 | 6.631 | 13.666 | 6.370 | 32.309 | 17.789 | **70.459** | 45.9% | 355.818 | 384.442 |
| hyperref page 1 | 140.176 | 5.172 | 8.684 | 4.431 | 5.933 | 12.499 | **31.550** | 18.8% | 162.553 | 187.267 |

- Continuation saved versus page 1: `61.597 ms` (28.4%), `143.088 ms` (66.0%),
  `184.532 ms` (85.1%). Total e2e saved: `60.391 ms` (24.0%), `140.770 ms`
  (56.0%), `180.925 ms` (72.0%).
- The non-page fixed block grows only from `33.954` to `37.825 ms` (+3.871 ms)
  from page 1 to page 25: admission +1.559, instantiate +1.667, commit +0.644.
  All guards remain enabled; the later snapshot does not shrink the captured
  readset enough to reduce validation.
- Hyperref is a control, not a page-1 02010 comparison. Its marker counts,
  artifact equality and two-edit independence are unchanged from the prior
  reviewed measurement.

### Clean baselines and one-time costs

- Persistent untracked Session clean 02010 full run is `355.147–356.717 ms`
  (setup `17.3–17.4 ms`, run `332.0–333.9 ms`, commit `5.42–5.51 ms`), with a
  one-time Session open of `22.6–29.1 ms`. This is **not** a pdfTeX comparison
  and does not include the branch capture.
- Fresh-Session clean 02010 is `379.728–384.704 ms` including Session/setup;
  hyperref is `187.267 ms`. The earlier comparison's fresh-Session setup
  inclusion is retained, not subtracted.
- One-time per row: Session `22.8–34.8 ms`, attempt setup `16.8–23.6 ms`,
  run-to-boundary `119.8–286.1 ms`, capture `5.2–10.3 ms`. Output reset median
  was `0.46–0.64 ms` on the later/hyperref rows with occasional multi-millisecond
  filesystem outliers; edit-write mean was `0.6–1.8 ms` including outliers
  (individual writes were typically ~0.02–0.03 ms). These are measurement-method
  costs, not per-edit branch work.

## Source availability and read-ahead

All rows remained inside the supported profile: the main file was still open,
an unread suffix existed, the prefix hash matched, and the observation ledger
did not overflow. The page-25 row still had 227 unread source lines and
`8,999` bytes between the consumed prefix and the actual edit (screen scale
`prefix_len / raw_len = 92,553 / 101,568`).

| row | pages | file cursor / lines | raw prefix B | edit offset B | unread before edit B | ledger entries |
|---|---:|---:|---:|---:|---:|---:|
| 02010 page 1 | 1 | 194 / 1737 | 9,082 | 101,552 | 92,470 | 738 |
| 02010 page 10 | 10 | 708 / 1737 | 46,359 | 101,552 | 55,193 | 4,166 |
| 02010 page 20 | 20 | 1,227 / 1737 | 75,306 | 101,552 | 26,246 | 7,028 |
| 02010 page 25 | 25 | 1,510 / 1737 | 92,553 | 101,552 | 8,999 | 8,693 |
| hyperref page 1 | 1 | 17 / 29 | 611 | 1,068 | 457 | 654 |

The observation cap is 65,536 entries; page 25 used 8,693 (13.3%), so no cap
change was needed or made. Local baseline remained 2 entries / 110,728 bytes.
There were **zero refusal rows**: every target was genuinely admissible. The
harness retains a refusal path that would record the exact source cursor,
prefix, edit offset and unchanged durable inventory if a future page consumed
the edit; it was not exercised by a positive target.

## Exactness, prefix and guards

- **135/135** sample variants (45 branch + 45 fresh clean + 45 persistent clean
  across 5 rows × 9 samples) have complete artifact name/length/SHA-256
  equality against the clean edited in-memory map and exact terminal equality:
  zero artifact DIFFER, zero terminal DIFFER.
- **5/5** second distinct edits from the same immutable snapshot per row match
  their own clean in-memory map, terminal and prefix proof.
- **50/50** finished uncommitted branch/second-edit samples left every durable
  baseline path byte/mtime/inode unchanged.
- **45/45** pre-admission baseline guards passed; **0** committed
  mismatch/unexpected/missing paths.
- **45/45** branch artifact prefixes are byte prefixes of their final outputs.
  Hyperref `LRS-PREFIX-ONCE` and `LRS-FIRST-PAGE-ONCE` occur exactly once in
  every hyperref branch, clean and second-edit terminal. The 02010 fixture has no
  such marker, so no direct `\everyjob` claim is made. In the instrumented build,
  the pending-token resume entry occurred exactly once for **45/45** measured
  branches and **5/5** second edits; the uninstrumented primary has no counter.
- Negative controls on the accepted page-20 row:
  - changed consumed prefix → `PrefixOrBufferedLineChanged` at admission;
    durable outputs unchanged.
  - `main.aux` changed after admission (cached dependency not reread by the
    later-page continuation) → continuation completed, then commit refused
    `EditEpochChanged { first: ExternalMetadataChanged ... }`; durable outputs
    unchanged.
- The complete guard was enabled in every accepted branch. No check was
  weakened, no marker/edit was moved, and no cursor was reset to obtain success.
- The live image/font/object/session graph is retained by the existing
  exhaustively destructured typed copy (`deep_clone_vm`); no owner was skipped
  or reset. Later-page continuations reproduce every named output, and the
  hyperref control reproduces its image/link/import objects exactly.

## Guard cost and memory

Primary admission is `12.107–13.666 ms`; commit is `17.145–17.789 ms`. In the
separate tap build, `validate_readset` is `11.35–13.67 ms`, of which observation
replay is `10.29–12.49 ms`, resolver config/DB rehash `0.86–0.95 ms`, and local
baseline `0.19–0.23 ms`. Commit guard is `12.53–14.04 ms`. Observation replay
remains the dominant removable validation cost; local traversal is negligible
at these 2-entry roots. Tap-build e2e is not used as a primary timing.

RSS (`/proc/self/status VmRSS`, KiB) within each row, one checkpoint only:

| row | paused attempt | one snapshot | first branch live |
|---|---:|---:|---:|
| 02010 page 1 | 53,560 | 70,740 | 131,952 |
| 02010 page 10 | 82,152 | 89,304 | 149,892 |
| 02010 page 20 | 85,532 | 91,420 | 141,292 |
| 02010 page 25 | 85,760 | 95,328 | 145,188 |
| hyperref page 1 | 85,880 | 85,880 | 131,016 |

These are allocator- and reuse-sensitive whole-process readings; row baselines
differ because rows run sequentially in one process. Do not read a per-snapshot
byte size or a many-checkpoint memory bound from this table. Only one complete
snapshot was retained per row, and no multi-checkpoint retention claim follows.

## Limitations

- Test-only `cfg(test)` boundary and temporary taps; no production boundary,
  automatic checkpoint selection, multi-checkpoint retention, COW/fork, daemon,
  preview, public API or fallback was added.
- One machine, one 27-page fixture and one edit location; CPU3, `n=7`, no
  statistical confidence claim. Absolute times drift with host load.
- Branch e2e is internal complete work, not visible-page/editor latency and not
  a pdfTeX comparison. The persistent clean baseline excludes its one-time
  Session open; the fresh-Session baseline includes it.
- The 02010 fixture has no terminal marker for prefix/pending-token duplication;
  the instrumented resume count and full equality are the direct evidence, and
  the uninstrumented primary has no counter.
- Instrumented taps are a separate build for attribution; tap overhead is not
  quantified against the uninstrumented primary.
- The pre-commit uncommitted inventory and test artifact capture are
  measurement checks; they can warm input pages before commit, so commit timing
  is slightly optimistic relative to a cold production path and is not a
  production service-level measurement.
- No full native suite, corpus, reference or format campaign was run. The
  reviewed accounting remains 687 passed / 0 failed / 66 ignored, schema 33; it
  was not rerun here. No crash-atomic or race-free filesystem claim is made.
- Observation ledger growth is reported but caps were not raised; a larger or
  more lookup-heavy document can still refuse edit availability.

## Provenance and storage

- Temporary patch: `instrumentation/instrumentation.patch`
  SHA-256 `6133fb4e3c30cf14db08edc531cf06d96d1b52109ba36517bff0e4f68e66ab5d`.
- Helpers retained at `/var/tmp/lrs-page-probe-2026-11-16/helpers/`:
  uninstrumented `d8ac6b5cb269d7ad1d75183aade53d30570468617bf34ec867be9d3ad64fce54`
  (9,164,688 B, 399 tests) and instrumented
  `ffe2684efa66d17d567a05c52225bdc34c5b725c140f77eeaf45e38e8759818c`
  (9,175,536 B, 399 tests).
- Raw evidence is under `evidence/primary/` and `evidence/taps/`; retained
  artifact bytes and the full scratch tree remain in
  `/var/tmp/lrs-page-probe-2026-11-16/` (≈37 MB including artifacts). The
  committed evidence carries automated paths, lengths and SHA-256 values.
- Free space before the campaign was 6,302,154,752 B and after it
  6,257,577,984 B, well above the 1.5 GiB stop line. The canonical target was
  the only target used; no new target, format rebuild, proof/helper/source/
  history deletion or cleanup occurred.
- `scripts/run.sh` reproduces the two builds/campaigns, `scripts/analyze.py`
  regenerates `evidence/analysis.txt`, and `scripts/verify_evidence.py` checks
  the self-excluding manifest, counts, helper pins, patch applicability and the
  protected diff.

## One next engineering step

The later-page checkpoint is supported by this evidence: all five targets
admitted, exact and guarded, with 85.1% of page-1 continuation removed at page
25. The smallest next step is a **reviewed private, explicitly requested
single-page-boundary retention contract** using the existing complete deep-copy
snapshot and unchanged admission/guard/commit code — no automatic selection and
no multi-checkpoint retention. Its own measurement must include the now-larger
fixed admission/commit block (`≈38 ms` at page 25), because that, not page work,
is the next ceiling. This task does not implement that contract.
