# Lossless raster transport — bounded paired research

Read this full plan and the accepted preview-latency REPORT/ROOT-ASSESSMENT/
INDEPENDENT-REVIEW and temporary decode/render helpers. Accepted engine remains
41cc4554/crates475c6a7c/native834/0/66/schema33. This is a new isolated temporary
cfg(test) GLM5.3 OpenCodeGo variantmax experiment, budget45–65min cap80, not a
production change or automatic second stage. No new Grok use: its window expired.

## Two fixed inputs, one paired campaign

Use the exact existing primary edit9 one-page preview and the untimed real-paper
page27 one-page preview under `/var/tmp/lrs-preview-latency-2026-11-18-1056`.
Declare their byte hashes, actual dimensions, complete edited markers, renderer
version and both exact argument lists before timing. Do not substitute PDFs,
shift edits/pages, change fonts, antialiasing, color, DPI or raster settings.

A: the existing `/usr/bin/pdftoppm -png -r150 -f1 -l1 -singlefile` process writes
an actual fresh PNG file; include process launch/wait/output IO, file read and
the exact previous engine parse_image/decode_png/RGBA conversion before timer end.
B: the SAME renderer/raster flags with default binary PPM output to stdout,
captured by the child process invocation, then strict P6/8-bit RGB parsing and
RGB-to-RGBA conversion. Include process launch/wait/stdout collection, validation
and full RGBA allocation/conversion. No hidden work moved outside either timer.
Read actual local tool help to confirm stdout arguments rather than assuming.

This is fixed-PDF-to-decoded-bitmap cost. It does not include main editing,
admission, VM/capture/finalization, same-owner commit, client transport or UI.
Do not subtract independent medians from the previous wall to claim measured
end-to-end feedback, or attribute a saving solely to PNG encoding or decoding.
The new route changes transport/encoding/decode together.

One release helper, actual patched-source/hash/list pinned BEFORE execution,
CPU3, warmcache, serial. For EACH input: two warmup pairs+n7 measured pairs,
counterbalance A/B order by pair, retain all. Timer starts immediately before
renderer launch and stops once RGBA is ready in the parent process. Phase times
may partition the wall but all required work stays included. Fresh PNG names;
no overwrite/delete. Hash/text/equality/dumps after timers only. No discarded
sample, retry, threshold rescue or extra timing campaign.

Every paired output must match dimensions and exact RGBA, with alpha255 and full
sample counts. Independently decode the actual PNG and parse representative PPM
outside timing with Pillow or equivalent to reduce common-mode parser risk.
Require the input PDF contains its complete expected edited marker. Never use
text presence in place of pixel equality. PPM parser must reject wrong magic,
bad dimensions, unsupported maxval, truncation/overflow and trailing extra data;
do not accidentally consume binary pixels as header whitespace. Focused in-memory
parser negatives may run, no broad suite. Report unsupported actual header rather
than falling back to a different renderer/format or weakening the gate.

Keep exact representative raw PNG and PPM bytes per input and hashes/references
for every sample. Identical fixed-input outputs may be content-addressed once
outside timing with explicit per-sample references; do not pretend duplicate
files were all separately retained. Preserve all different outputs and failures.
Render/dump bytes outside timing must not warm only one arm; use counterbalanced
pair order and disclose the fixed-input warm-cache scope.

## Process and boundaries

No TeX input/session/guard/source/receipt change. Reuse existing engine PNG decoder
in temporary cfg(test) code; add no Cargo dependency or production codec. No VM
resume/commit/capture/pool/promotion is needed for these already frozen PDFs.
Real clean precheck/restore trap; restore protected engine/config exactly41cc
before docs-only commit. Keep patch, raw rows/phase definitions, actual executable
pins/list, outputs, parser controls, commands and fresh-archive self-excluded
manifest including ignored logs. Push only the isolated feature origin/local-origin,
no PR/main/trial/sibling/history rewrite/managerPLAN/root-plan edits.

No children/reviewers/models/Arena, fullsuite/corpus/reference/format build,
in-process renderer integration, new API/UI/daemon/COW/cadence/cancellation/display
ticket, source GO or end-to-end/general speed/pdfTeX claim. Report no win or a
correctness refusal honestly. Root decides any later end-to-end experiment.

ROOT storage preflight before launch/build: first>=4GiB PLUS realistic peak/outputs
(at least500MB), later>=3GiB PLUSallowance; hardSTOP BEFORE1.5GiB EACHstage. Root
only authorized inactive .rlib/.rmeta cleanup after no writers+retained executable/
format hashes unchanged. Child may never delete cache/incremental/oldruns/evidence/
helpers/formats/source/history or reinterpret floors. Sole canonical serial target,
CARGO_INCREMENTAL=0/-j1/TMPDIR=/var/tmp. Unsafe space STOP/preserveWIP/reportroot.
