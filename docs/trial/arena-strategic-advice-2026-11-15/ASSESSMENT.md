# Next-phase roadmap after the one-off Arena advisory

User priority: near-real-time incremental editing first; ordinary compilation
faster than pdfTeX second. Architectural changes are welcome where justified.
The original advisory is preserved unchanged in REPORT.md. This assessment
adopts its direction, with the qualifications below. No engine code, PLAN.md,
compatibility requirement, test or benchmark changed in this handoff.

## Ranked work

1. **Measure the architectural choices before implementation.** On a small,
   deliberately varied set of existing passing documents, measure preamble
   work, time to each page, and capture/restore cost and marginal memory for
   candidate in-memory snapshot mechanisms. Report a State-only/DTO prototype
   as incomplete, not a whole-VM snapshot. Demonstrate unchanged-source
   continuation with independent outputs before attempting edited reuse.
   Broaden the sample after the observation/capture mechanism is validated;
   do not begin with hundreds of speculative edited runs. Decide whether a
   preamble snapshot is sufficient for the first useful milestone and whether
   copying, structural sharing or an OS-level experiment is worth pursuing.
2. **Establish a persistent session and transactional host I/O.** Reuse format
   and resolver setup. Support repeated clean compilations in one session,
   initially before incremental reuse. Record actual reads, failed lookups,
   file utilities and environmental observations. Keep all output streams and
   PDF runtime attempt-local with explicit commit/discard. Test independent
   consecutive runs and cancellation without cross-run state leakage.
3. **Add complete in-memory snapshots and validated prefix reuse.** Cover the
   actual engine/runtime/host state rather than growing format DTO profiles.
   Choose sharing granularity from measurement. Preserve the distinction
   between bytes loaded into an input cache, lines consumed by the scanner,
   and raw-file observations that depend on the entire source. A changed
   suffix may be reusable under the first two but invalid under the third.
   Validate memory, aliasing, I/O and lookup behavior explicitly; use edit-vs-
   clean differential tests together with targeted observation/refusal tests.
4. **Provide cancellable, visible-page-first preview.** Reach the edited page
   from a valid earlier snapshot in execution order; TeX pages are not freely
   reorderable jobs. Separate preview artifacts from committed final PDFs.
   Keep exact final PDF gates and auxiliary semantics; references settle via
   normal passes. Establish actual latency distributions before promising an
   interactive service level.
5. **Pursue structural ordinary-build wins second.** Measure resolver-index
   caching, format loading/sharing, reuse across passes and off-thread backend
   work. Select changes that help the session foundation first. Guarded macro
   accelerators require actual per-meaning cost evidence. Different compression
   bytes are already outside PLAN's gate, but changing the backend is a separate
   measured decision; do not weaken semantic gates or silently discard byte-
   continuity checks merely to produce a speed result.
6. **Evaluate exact convergence later.** State equality, future input and
   external observations must justify suffix reuse. PDF/object counters,
   auxiliary effects and line-number-dependent behavior matter. Do not assume
   edits converge quickly or normalize observable state to force equality.

## Work to park

- Park unreviewed V12 at source bf1831eb / docs d4b3313d on its feature branch.
  Keep its hyperref fixtures, raw-observation and two-output tests as evidence;
  do not merge it as approved support or spend the next review on it.
- No V13+ capsule-profile expansion or fresh-process checkpoint optimization.
- No further micro-optimization campaign with an unsupported small ceiling.
- The accepted 14505 reference bug and 08149 comparer limit remain accepted,
  with their strict FAIL/NO VERDICT statuses; font-six deferral remains limited.

## Corrections and uncertainty

- The advisory uses an outdated restart baseline. The later retained
  performance-v7-resume-format-prep-2026-11-14/REPORT.md measures fresh resume
  at 67.618/68.279 ms on its two synthetic fixtures, rather than the earlier
  approximately 92 ms. It already beats its clean tiny-fixture compile. This
  weakens the report's categorical timing argument; it does not demonstrate
  a general editor or remove process/I/O/snapshot restrictions.
- The claimed 20–40 ms session compiles and other speed/latency targets are
  hypotheses, not measurements. Subtracting old startup time does not measure
  the cost of preparing an independent run or copying the baseline state.
- Deriving Clone makes field coverage easier to audit but cannot prove
  semantic independence. Shared mutable objects, OS handles/offsets, thread-
  local guards, resolver state, time/random observations and output ownership
  need explicit treatment. A successful clone and a complete read journal are
  requirements to establish, not consequences of choosing the architecture.
- Randomized differential testing supplements targeted safety cases; it does
  not replace them or prove a complete journal. Fork-based experiments also
  need isolated outputs, defined handle behavior and a safe process/thread
  boundary. No production fork or platform commitment is made here.
- Corpus timing ratios in the advisory predate the two latest reviewed wins;
  do not multiply successive gains or splice unmatched oracle measurements.

Current reviewed engine remains 587/0/66, schema 33; V12's supplied 590/0/68
is unmerged evidence. No advisory speed or completeness forecast is an exit.

## Session provenance

One authorized OpenCode arena/coding-router-preview session, variant high.
Requested 2026-11-15T13:35:22Z, completed 13:40:52Z. Underlying routed model is
not exposed (executedModel=null); spend is not exposed. No cost or Fable identity
is inferred. No builds, tests, code changes or further agents were launched by
the advisor. No automatic repeat or follow-up Arena session is authorized.
