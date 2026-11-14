# User-accepted corpus limitations (2026-11-14)

The user explicitly accepted the two remaining limitations after the manager
explained the all-108 checkpoint:

> 1. okay that's fine we don't need to match a bug if you're certain it's a bug
> 2. that's fine lol i dont care

This authorizes continuing the trial without closing the following two cases.
It does not change the measured comparisons or authorize a general exception
for reference differences.

## 1. Transformed point destination: arxiv-2611.14505

The reference reads uninitialized destination dimension words under an active
transformation. Independent source audit, matching-reference full-paper debug
replay and direct raw-word measurement establish that this is a reference bug.
The debug PDF is byte-identical to the installed reference; its measured raw
width/height/depth explain the incorrect off-page link coordinates exactly.
The native engine need not reproduce that residual allocator state.

Disposition: **accepted compatibility limitation**. Keep the strict gate
result **FAIL**, with target/raster/all-pass auxiliary matches retained. Do not
change destination coordinates, add case-specific behavior, normalize away
links, or relabel the result as a strict pass. No further shared-memory/allocator
compatibility project is required for this case.

Evidence: [full-paper measurement](FULL-PAPER-DESTINATION-MEASUREMENT-2026-11-14.md),
[corrected source diagnosis](NESTED-TRANSFORM-DESTINATION-2026-11-13.md), and
the independent audit at `/var/tmp/nested-dest-audit-96d978c/AUDIT.md`.

## 2. Inspection resource limit: arxiv-2301.08149

Both reference and native produce valid PDFs and matching every-pass auxiliary
files. Genuine vector-figure content exceeds the comparer's unchanged form-call
inspection budget; both PDFs independently reach that guard.

Disposition: **accepted verification limitation**. Keep the strict gate and
target **NO VERDICT**, not pass. No budget increase, resource omission, comparer
shortcut or further work on this case is required to continue the trial.

Evidence: [stage-six diagnosis](STAGE6-RESIDUAL-DIAGNOSIS-2026-11-13.md) and
[current 108-document checkpoint](CORPUS-CURRENT-108-READINESS-2026-11-13.md).

## Reporting and scope

The checkpoint remains **106 verified full passes, one accepted compatibility
limitation and one accepted verification limitation**, over 108 declared real
documents. All 108 compile; all 292 passes' auxiliary files match. This is
user-accepted progress with explicit limitations, **not literal 100% strict
gate-level parity**. Keep the full inventory, original raw evidence and strict
checks intact. The separately approved font-six deferral is unchanged.

Do not generalize these decisions to other reference bugs, failing documents,
comparison limits, or future regressions. No production source, format/schema,
test, golden, normalizer or comparer change accompanies this decision.
