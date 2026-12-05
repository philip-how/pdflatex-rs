# Root disposition and next experiment

The November 18 run is exploratory evidence from two fixed PDFs. It failed the
mandatory first-build space gate, and its logs do not establish a clean build
process. Its retained pixels and paired reductions reproduced in independent
review. That is sufficient to prioritize a new, clean live-pipeline run. The
old timings cannot establish live edit latency or the isolated cost of encoding.

Neon delivered a thorough evidence inventory and independent pixel checks in
about 10 minutes. The Sol reviewer reproduced the result and caught a broken
archive recipe, several claims stronger than the retained evidence, and a gap
in the original helper's failure retention. The corrected packet keeps the
original Neon commit and Sol review in history. Earlier DeepSeek preview work
had different tasks and does not provide a controlled model comparison.

At the original audit and independent review, the canonical output matched the
frozen November helper. The subsequent live build reused that Cargo path for
a different helper. Both versions are preserved in separate frozen copies.
The verifier checks the immutable historical copy and reports the current
canonical path match separately.

## Live paired comparison

Use the accepted three-page article fixture, immutable checkpoint, and nine
edits from the accepted preview-latency packet. Run two independent, equivalently
prepared publication chains and pair the same edit ID. Alternate A/B order by
pair, use the first two pairs for warmup, and report all seven measured pairs.
Both arms render fresh exports at the same DPI and settings with one timed
render per arm. A uses the existing PNG file and engine decoder; B captures
binary P6 on stdout and converts it to RGBA. Bound the accepted raster size
and test the parser's payload and separator checks. Preserve mismatching output
before refusing, and release each pair's buffers after outside-timer evidence
retention. Keep post-timer work equivalent across arms where practical.

Measure continuously from each arm's live source write through full decoded
RGBA. Measure tail continuation and same-owner commit separately. Match pixel
bytes across arms and against the clean edited page. Keep independently copied
prepass clean oracles, exact publication and terminal checks, stable aux,
existing guards, and immutable checkpoints. Predeclare two separate targets:
B median at most 65 ms and median paired A minus B at least 60 ms. Report the
actual data regardless of the result. The historical 131.439 ms is context.

Use a temporary test-only patch and restore the accepted source before committing
the evidence. Freeze and verify the exact release helper before execution.
Record renderer version, help and binary hash, command lines, runtime affinity,
and storage checks. The first build requires 4 GiB plus a realistic peak allowance
of at least 1 GiB for this run. Later stages require 3 GiB plus the planned
allowance, with a hard stop before 1.5 GiB. Check all gates at the relevant
stages, including a clean tree and restore trap before any patch or build.
Keep failed runs and logs, and propagate failure exit codes. Use the sole
canonical target and serial build. The resulting packet is measurement only.
