# Predeclaration — complete typed capture / independent continuations

Written before the final measurement campaign; the fixed sequence and gates
below were not selected after seeing results.

## Scope

One research slice toward near-real-time editing: measure a **complete typed
in-memory copy** of the actual session VM at two safe interpreter boundaries,
and prove independently mutable branch continuations for unchanged source.
No edit reuse, dependency invalidation, suffix reuse, production API, fork,
COW production implementation, daemon or editor is in scope.

Base: `2d963c84` (reviewed session merge `fcf93315`, reviewed code
`d77e7e11`). Feature branch `t3/measure-complete-state-capture`. Hard stop
2026-11-16T00:55:00Z. Actual measurement window 2026-11-15T20:23–20:55Z.

## Fixed sequence and schedules

Order and inputs are fixed; no substitution after results.

1. **plain-article** — local `\documentclass{article}`, two pages with a
   `\newpage`, an empty seeded `plain.aux` so the genuine begin-document aux
   read occurs, job `plain`. No cross-reference advancement is expected.
2. **hyperref-second-pass** — reviewed V11 fixture pair. Pass 1:
   `article-original.tex`, job `article`, commit so the boundary baseline has
   the exact pass-1 aux and out (expected nonempty, and observed 827/517 B).
   Pass 2: `article-edited.tex`, same job, reads that aux/out. This is a
   genuine second pass; the measured continuation itself is unchanged-source.
3. **arxiv-2401.02010** — retained prepared `main.tex`, retained warm-aux seed,
   job `main`, 27 pages, real math/font state. No generated-file substitution.

Environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
`LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`, CPU 3, warm cache, fixed session clock
`946684800.0`. Session profile: batch mode, eTeX, no shell escape, captured
terminal, closed stdin, one format baseline.
Format: `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
(SHA-256 `a527f09a…`), no rebuild.

## Boundaries

Both are top-of-`main_control_loop` points after the reswitch/token-fetch step
and before dispatch; no dispatcher/page/shipout Rust frame is suspended.

- **end-preamble**: top-level main file current, main `<job>.aux` at EOF, zero
  pages shipped. The already-fetched current token is part of the snapshot.
- **after-first-shipout**: first top-of-loop with `total_pages >= 1`; the
  first page and its PDF object state are retained.

A branch resumes by dispatching the pending fetched token
(`reswitch = true` at instantiate), not by replaying startup, format load,
`\everyjob`, prefix tokens or `start_input`.

## Exactness gates

For every measured case/boundary/rep:

1. Baseline (uninterrupted VM from the same boundary) and branch A/branch B
   every dirty attempt output — complete PDF, log and every named output
   (aux/out/toc/etc.) — byte-equal, not just same length/hash.
2. Captured terminal bytes byte-equal.
3. Branch A is discarded uncommitted; a separate deep copy is mutated
   (`\count0`, job name) and dropped; branch B is then restored from the same
   retained snapshot and remains exact. Snapshot fingerprint unchanged.
4. No new `!` log line; PDF/aux nonempty.
5. Prior durable artifacts unchanged while all baseline/branch attempts are
   uncommitted.
6. One additional branch per case/boundary is committed from a cloned layer;
   published bytes equal the uncommitted baseline.
7. Hyperref: pass-1 aux/out nonempty; PDF has a real outline root and page
   annotations; end-preamble vs after-first-shipout differences are genuine
   page/annotation state.
8. 02010: 27-page PDF and the retained candidate PDF hash
   `f929b9a3…`/389,815 B at both boundaries.
9. Old page/object state after first shipout: captured page count 1, nonempty
   PDF object store, and final pages/objects exact.

## Measurement design

- Release only. Two warmups per case/boundary, then **n = 5** measured rows.
- Capture = live VM → retained snapshot. Instantiate = retained snapshot →
  independent runnable branch. Continuation = boundary → finished attempt.
  These are separate columns; continuation is not folded into capture.
- Memory probe: five fresh processes per case/boundary; process `VmRSS` from
  `/proc/self/status`; drop the baseline; retain 1,2,3,4,5,8 snapshots.
  “Marginal/extra” = `(RSS_8 − RSS_1)/7`. This includes allocator retention.
  First extra clone and sustained clone times are recorded.
- Owner-cost probe: clone-and-drop each typed owner group after first shipout
  (2 warmups + 5 measured) to rank copy work, not byte ownership.
- Investigative thresholds: capture+independent restore ≤ 10 ms and marginal
  retained ~≤ 20 MiB. Crossing is evidence for sharing/COW investment, not a
  reason to relax exactness. One snapshot passing does not authorize a
  page-per-snapshot policy.

## Controls and intentional refusals

- No source serialization/`FormatState` DTO; exhaustive typed destructuring.
- Native `Host` file/stream handles and `Forward` terminal are refused rather
  than silently dropped. Session path must have none.
- Immutable `Rc`/`Arc` sharing is allowed only after audit; mutable
  `CharInfoStore` is deep-copied with alias preservation.
- Live-clock `\pdfelapsedtime`, process-global `TZ`/`PROGRAM_NAME`, checkpoint
  thread-local guards and empty image/import/VF stores are explicit gaps, not
  default-restored completeness claims.
- No full suite, 108/reference/format-build/corpus/timing campaign beyond this
  slice.

## Stop conditions

Stop and report the last successful rows plus the first concrete blocking
owner/boundary if (a) a complete owner/boundary cannot be faithfully captured,
(b) exactness fails and the mismatch is not a missing observation class, or
(c) storage would fall below 1.5 GiB. Do not substitute another document,
normalize state, weaken exactness, or call a partial path complete.
