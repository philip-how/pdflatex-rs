# Documentation

The primary engine is `pdflatex-rs`.  Start with the root
[`README.md`](../README.md).

## Native engine

- [`trial/PLAN.md`](trial/PLAN.md) — direction, compatibility contract and
  milestones.
- [`trial/PRIMITIVES.md`](trial/PRIMITIVES.md) — generated primitive matrix.
- [`trial/PERFORMANCE-2026-11-11.md`](trial/PERFORMANCE-2026-11-11.md) —
  measured baseline benchmark.
- [`trial/PERFORMANCE-PROFILE-2026-11-11.md`](trial/PERFORMANCE-PROFILE-2026-11-11.md)
  — long-document profile and the measured language-tracking correction.
- [`../crates/pdflatex-rs/ARCHITECTURE.md`](../crates/pdflatex-rs/ARCHITECTURE.md) —
  module ownership, state/format model and command handlers.
- `trial/M*.md` — milestone design and acceptance records.  These are working
  trial records; their paths describe the native tree unless the document says
  otherwise.

## Legacy pipeline (historical)

Legacy source, assets and historical reports are under
[`../legacy/`](../legacy/README.md):

- [`../legacy/docs/ARCHITECTURE.md`](../legacy/docs/ARCHITECTURE.md)
- [`../legacy/docs/COMPATIBILITY.md`](../legacy/docs/COMPATIBILITY.md)
- [`../legacy/bench/RESULTS.md`](../legacy/bench/RESULTS.md)
- [`../legacy/BENCHMARK_BLOCKER.md`](../legacy/BENCHMARK_BLOCKER.md)

Old benchmark claims and compatibility statements in those documents are
history for the legacy engine, not native `pdflatex-rs` results.

## Shared

- [`../bench/texbench/README.md`](../bench/texbench/README.md) — differential
  full-document corpus harness.
