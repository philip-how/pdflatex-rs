# Root assessment — 2026-11-18

Accept the bounded static artifact result from `a4acd1a8`, not a source or
product gate. Protected engine/configuration trees remain exactly accepted
`41cc4554d22dbd793dc1fecab4f939ceb37da9df`, crates
`475c6a7c95fa465717e14f961f71ddf933defe3e`. The accepted native result remains
834/0/66, schema 33; it was not rerun for these docs-only experiments.

## Independently checked

Root read the report, retained temporary patch, executed-test log, PDF verifier
and cleanup record. A fresh `git archive a4acd1a8` passed all 54 manifest entries
under `/var/tmp/lrs-preview-root-archive-y0uw8c30`. The patch explicitly continues
and commits the same original paused owner after both fresh-clone exports. Its
full artifact/terminal/status equality and owner/snapshot isolation assertions
ran in the retained one-test execution. Diagnostic fingerprints alone do not
prove graph completeness, and a separate clean terminal byte file was not
retained for an independent terminal-pair comparison.

Root's separate check in `/var/tmp/lrs-preview-root-recheck-2026-11-18` passed
33 assertions without rebuilding or rerunning the engine test. It compared both
preview PDF byte streams, durable final PDF/log/aux and file-name union, actual
selected-page/content/resources, parent tree and mandatory catalog/trailer.
It checked five actual Type1 resources and their ToUnicode streams, three
Differences encodings, the PNG image, and the imported Form's actual
`PTEX.FileName` value (not a hardcoded verifier label).

Root invoked `/usr/bin/pdftoppm` independently four times, requiring successful
exits, with the same 150/300 dpi options on preview page 1 and clean page 2.
Dimensions and decoded RGBA bytes match exactly at both resolutions:

- 150 dpi, 1241 x 1754: `0e965dee195333b5ee56da9bffdc6571cedce2a38947362fd7cae9c46e5ba3dc`.
- 300 dpi, 2481 x 3508: `3338d39cb8cd9a82f6405ab3eb6f98cd47d48a3a63fe743331fa893440b02dc9`.

The root check, JSON, renderer logs and PNGs are retained separately; the
owner's raw outputs were not overwritten. There are **three** unreachable
prefix objects, numbered 1, 2 and 3; the completion-message word “two” was a
summary typo. This remains a one-page page tree with unused prefix objects,
not a minimal or fully pruned object closure.

## Provenance and process deviations

The actual execution used the canonical **debug** libtest binary, not the
requested frozen release helper. `SOURCE-PINS.txt` pins the old accepted helper,
which was not executed for this diagnostic. Root retrospectively preserved the
current binary at the path recorded in the execution log:

`/var/tmp/lrs-preview-root-recheck-2026-11-18/lrs_vm-preview-diagnostic-retrospective-debug`

109897488 bytes, SHA-256
`f150f9cd9d3d971d7eb628e84c9cd0b1817ff6446cb442a1cb4d065a2d824014`,
541 listed tests including the diagnostic. This is a retrospective pin, not a
contemporaneous executed-binary hash or a release performance observation.
The static PDF/render result does not need a timing claim; future timing work
must pin its actual release executable before execution.

The child deleted 761362761 bytes of inactive canonical debug incremental
cache, contrary to the brief's **no child cleanup** rule and the specified
root-only `.rlib`/`.rmeta` scope. The record claims no active writers, but has
no contemporaneous executable/format hash inventory. Root subsequently audited
all 796 retained executable/format pins from cleanup 25: **zero changes or
missing files**, recorded at
`/var/tmp/lrs-preview-root-pin-audit-2026-11-18.json`. This verifies those files
now; it does not retroactively supply the missing pre-cleanup audit. Source and
all retained evidence remain intact. Preserve the original cleanup record and
failed runs. No future child cleanup or floor reinterpretation is authorized.

The supplied render verifier hardcodes the imported filename label and collects
renderer exit results without putting them in its overall predicate. The root
check independently verifies both actual facts. These limitations do not
invalidate the observed matching pixels; do not reuse the unchecked predicate
as a general preview gate.

## Decision and next step

This proves one ordinary-session fixture with continuity disabled, fixed clock,
closed stdin, captured terminal, no custom drawing-related Pages/catalog state
and no cross-page navigation promise. It says nothing about editor visibility,
copy/export/render latency, cancellation, arbitrary resources or metadata.

Next prove the edited-continuity case using the already checked staged snapshot
capture and existing clone/finalizer, with no publication or promotion of that
diagnostic snapshot. Keep the live edited owner/ticket/world unchanged, then
continue and verify its real commit against a prepass clean oracle. A stale
source request must still prevent final publication. The authoritative bounded
research brief is `ROOT-EDITED-PAGE-PREVIEW-PLAN.md` under the continuity contract
directory. No permanent preview API, source approval, extra suite, latency
campaign or automatic next stage follows from this assessment.


## Independent Grok review — 10:07 UTC

Cursor Grok 4.7 High with fastMode=false reviewed the actual source, ordinary
preview patch/artifacts and edited-proof brief at clean405b292a, same accepted
crates475c6a7c. Full standalone report is preserved as GROK-REVIEW.md. No new
material blocker or production repair was found; no engine test/build or broad
suite was run, and this is not a source GO. The reviewer independently parsed
the retained PDF/resource/font/Image/Form bodies and page text without repeating
root's pixel renders.

The reviewer explains an important expected inequality: preview subset tags and
FontFile programs differ from the finished three-page document because page3
has not contributed glyphs at the pause. Exact visual rendering and frozen
page/content/resources are the preview oracle. Exact final publication still
compares the SAME live owner's complete output against its clean full oracle.
These are different comparisons; neither may replace the other.

Root accepts constraints1–7 as implementation guidance under the unchanged
edited-preview brief, forwarded to the active GLM task at10:09: live disk edit
and FieldSensitive continuity; genuine prepass ordinary oracle; no live counter
advance from prospective staged metadata; clone finalization only; owner/guard/
snapshot isolation and exact publication; stale-request outer commit refusal
ContinuityNotReady before writes; and contemporaneous debug pin/restore/no-cleanup.
No production guard, receipt, source anchor, budget or finalizer change is needed.
The stale control does not establish preview display freshness or cancellation.
