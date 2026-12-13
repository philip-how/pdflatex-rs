# latex-rs compact current handoff

2026-12-12: manager is Claude Opus 5.5; workers are GPT-6.2 Sol High (Codex,
5-hour limits: restart in the same thread after reset); Gemini Neon only for
occasional idea bursts. With the user's approval all old cargo target dirs in
worktrees and /var/tmp were deleted (~60 GB). Disk had 65 GB free afterwards, so
the storage floors and old binary "pins" below are obsolete. Keep
/var/tmp/hyperref-canonical-role-2026-11-15/target warm for the main agent. The
current engine uses `~/.cache/latex-rs-build-tmp/schema34/pdflatex.lfmt`. Keep
older format pins paired with their historical binaries. With 6 GB RAM, run
at most two compiling agents.

2026-12-13: the user approved Gemini 4 Neon High (antigravity) for regular use.
All README, website and other prose writing goes to Neon, not Sol ("sol is not
good at writing"). The user has much more Neon usage than Sol and rates Neon
better on most tasks: Neon is the default worker; use Sol mainly to review large
or risky Neon branches (its first review found a dangling-pointer bug and two
ls-R lookup mismatches). Skip reviews that aren't surfacing important issues. Neon's open-ended perf
branch t3/93deb5cf (claimed article -25%, paper -9%) is under Sol review
before merge.

Updated 2026-12-05 UTC. User authorized Antigravity Gemini 4 Neon High
for engineering and research. Manager is Codex 6.2 Sol High.
Specific earlier history: manager-history/MANAGER-NOTES-THROUGH-2026-11-18T103900Z.md.
The November provider block and DeepSeek pricing chain are recorded in 803f21c0.

## Current engineering priority

The user wants aggressive interactive performance improvements. Treat
measurement and review as short checks that support implementation.
The manager should coordinate and make decisions. Have Neon implement and
fix source issues to conserve Codex usage. Keep Codex review use selective. The
reviewed 49 ms article result is sufficient to choose the next source change.
A longer-paper comparison can wait until it informs a concrete design decision.

Completed Neon High implementation, local base `8d3a17a9`: remove whole-VM
copies from paused-page preview export. Return one-page PDF bytes from
a PDF-only finalization view. Keep owner/commit isolation and require one
focused correctness check and one bounded paired measurement.
Task `node:delegated-task:command%3Amcp%3A973abe3d-81a5-4f4b-9d6e-ed90c0cbb33e%3Adelegate-task%3Ade36df44-e74b-42d9-84dc-297a60525677`.
Candidate `491091e2` in `t3-569b6ade-c95c7fd5b7e0149f`. One focused
paired run: 47.063 to 36.266 ms median, paired saving 10.979 ms with
exact preview PDF, bitmap and final publication. The old arm includes
the staged snapshot drop within the wall. Eight focused preview and
three PDF tests passed. No second benchmark planned.
Focused Codex 6.2 Sol High source gate caught an image whose color-space
object was still unwritten at the pause. Root added a conservative preview
refusal for explicit image color spaces and a two-page regression fixture.
The same owner continued and published exactly. Release verification on the
fixed source: nine preview tests passed, one performance case ignored, and
three PDF tests passed. The performance numbers above are from the measured
candidate before the small refusal. The earlier 834-test suite is historical.
Build logs and frozen helpers: `/var/tmp/lrs-preview-fix-build`.
Root reclaimed 408,975,867 bytes in inactive .rlib/.rmeta files from two old
targets, after checking no writers and preserving 2,000 pins.
Receipt: `/var/tmp/latex-rs-cache-maintenance-2026-12-05-preview-fix.json`.

Completed Neon High viewport raster implementation at `aafb8e48` in
`t3-62a899d6-637e0f0593f4ce8d`. One paired run on the article at 150 DPI:
900x600 viewport raster median 22.919 to 14.541 ms, median paired saving
8.447 ms, nine exact pixel pairs. Shared edit-to-PDF plus viewport wall
medians 36.815 to 28.426 ms. Full-page memfd-only change was small (0.690 ms
paired) and kept separate. Linux opt-in, no public UI.
Root fixed Poppler's equal-size out-of-bounds quirk by bounding crops to
the generated MediaBox. The bounds round inward and viewport export refuses
custom page geometry. The focused source review confirmed both equal-size out-of-bounds cases are
closed and flagged a late-success deadline race. Root fixed the exit check.
Three focused release tests passed on the final source, performance case
ignored, no timing rerun. Frozen helper and logs: `/var/tmp/lrs-viewport-bound-fix.AhInBE`.

Next target is the per-edit renderer process cost. A scratch direct C++ probe
with the installed Poppler 25.03.0 library and matching Debian headers rendered
the same 900x600 viewport bit-for-bit as pdftoppm with AA enabled and text
hinting off. This is parity, without timing. Sources and outputs: `/var/tmp/lrs-poppler-direct-probe.xElQuO`.
Prototype a warm, isolated renderer process without adding a default dependency.

Warm worker prototype completed in `/var/tmp/lrs-warm-poppler-worker-2026-12-05`.
Matched viewport raster transport: 16.035 ms fresh Poppler vs 7.216 ms warm
worker, paired saving 8.652 ms, nine exact frames, separate 5.439 ms startup.
This measures PDF bytes to RGBA only. See the scratch receipt.

Completed Neon High opt-in integration on base `eee4ac64`, isolated checkout:
`node:delegated-task:command%3Amcp%3Ad3fccd19-9551-447b-82ff-f520b247a532%3Adelegate-task%3A4919a438-1bc2-4315-bf86-261225e5f5e3`.
100-minute cap, completion wakes root. No default native dependency or public API.
Root removed 938,056,645 B of inactive compiler libraries and checked 2,201
pins with no writers. Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-05-warm-integration.json`.
Free before launch 5,128,982,528 B; first-build floor 4 GiB plus at least 500 MiB.

Worker integration candidate `254c1d69` in `t3-d638cce2-987c8f28ff2b2c78`.
Five focused passes. Same-fixture paired edit-to-viewport medians
28.855 to 20.451 ms, 8.242 ms paired saving, nine exact viewport frames.
Warm full-page mode can lose one edge pixel because Poppler C++ rounds
fractional page sizes differently. Cursor Grok High issued a scoped GO with
Fast off and 256k:
`node:delegated-task:command%3Amcp%3A76d966dc-d3c6-43d8-8043-7d55510759d5%3Adelegate-task%3A73df4ccd-45b8-43f5-890f-47a496bd1b60`.
Reviewed source integrated locally. Warm full-page returns its own bounded
dimensions, while explicit viewport remains the bit-exact comparison path.
Codex coordinates only; source fixes go to Neon.

Completed Neon High engine optimization from `671a30b0`: reduce edited-snapshot
instantiation copies; one focused clone/isolation check and paired timing.
Task `node:delegated-task:command%3Amcp%3A473b6a42-b27c-4c4f-b862-17488c7e67fe%3Adelegate-task%3A806e1bb2-ef1e-4525-b000-0b5b7302f482`.
100-minute cap, no polling. Launch free 5,730,238,464 B.

Control-sequence sharing candidate `610d8515`: 1.417 ms paired savings for
article instantiation, 1.443 ms for edit-to-viewport, 1.560 ms for paper
instantiation. Focused branch isolation, format bytes and output parity pass.
Focused Grok High source review, Fast off and 256k:
`node:delegated-task:command%3Amcp%3Acf550de3-5a93-449a-9b2b-0160227d52b6%3Adelegate-task%3A22eb6295-99ae-4768-94a6-f23569c8ff37`.
Grok cleared the production changes. Integrated locally. Neon owns source work.

Completed Neon High preview pipeline optimization from `0c71db82`: use the
latest admissible retained checkpoint before the requested physical page.
Task `node:delegated-task:command%3Amcp%3A5646a710-7785-49ba-a11d-2e98fef6ea9b%3Adelegate-task%3A0b181948-6468-420f-a81b-0f84b0a52f38`.
100-minute cap, no polling. Launch free 5,454,905,344 B.

Retained-preview candidate `3fd19457`: real 27-page late edit, page-25
checkpoint vs forced preamble, 68.971 vs 248.669 ms edit-to-viewport with
exact pixels, 179.526 ms paired saving. Three extra captures cost 35.203 ms
in measured capture time. 22 focused passes. Grok High scoped GO:
`node:delegated-task:command%3Amcp%3A1296cc4b-594c-42bc-90fc-0631786d57c5%3Adelegate-task%3A68dd7930-aa2e-40d0-b61f-43b80f540ea0`.
Integrated locally. No second campaign.

Completed Neon High readset optimization from `a9222005`: reuse the actual
whole digest for identical whole-result bytes within a single read validation.
Both captured comparisons and all freshness checks remain. Task
`node:delegated-task:command%3Amcp%3A61afe560-8ca0-4fc3-9188-725017d985f8%3Adelegate-task%3Ad3a4972e-debd-45a5-86ca-7e487c9be712`.
80-minute cap. Launch free 5,586,669,568 B after removing 634,071,225 B of
inactive compiler libraries; preserved 2,344 pins. Receipt:
`/var/tmp/latex-rs-cache-maintenance-2026-12-05-readset.json`.

Readset candidate `3d76432c`: 27-page late-preview median 69.211 to
67.792 ms, paired saving 1.459 ms. Tail and commit saved 1.243 ms paired.
Sixteen focused passes. Grok High scoped GO (Fast off, 256k):
`node:delegated-task:command%3Amcp%3Af199ae34-5c15-4b23-8cc1-8d33967e4cc7%3Adelegate-task%3A189dfcea-04ac-46ad-8c05-a5c5f5b2cd54`.
Integrated locally. Both digest comparisons and error order retained.

Completed Neon High long-document preview export optimization from `68125c3b`.
Task `node:delegated-task:command%3Amcp%3Adaa196ed-c99d-425f-8bc9-aacb48f78963%3Adelegate-task%3A970fab98-6497-485a-a996-0bdf5f86d8a5`.
One source improvement and paired check, no polling; 100-minute cap.
Launch free about 5.28 GB.

Preview export candidate `050ab654`: 27-page export 14.449 to 3.053 ms,
export+raster paired saving 14.852 ms, 9 exact viewport comparisons,
21 focused passes. Limited typed fast path, others use existing export.
Focused Grok High GO, Fast off, 256k. Integrated locally:
`node:delegated-task:command%3Amcp%3A0e6cdcbd-a6af-4e65-9139-e8f139341cd1%3Adelegate-task%3A16da1e04-9ffb-43ef-950a-7be2475ca9d6`.

Completed Neon High readset construction optimization from `66b67880`.
Task `node:delegated-task:command%3Amcp%3A2f9b43e3-711c-4427-b490-594dad9f2f4e%3Adelegate-task%3Adc78177f-cdb7-4a7f-82a8-701d865ac195`.
One scoped source change and one paired check. 95-minute cap, no polling.
Launch free 5,618,352,128 B after removing 620,322,634 B of inactive libraries;
2,499 pins verified. Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-readset-sharing.json`.

Shared capture candidate `2b9a7a37`: 3.309 ms paired preview saving on
27-page late edit, 49.741 ms median; 4.611 ms paired preview+commit saving.
24 focused passes. Grok High scoped GO (256k, Fast off); integrated locally:
`node:delegated-task:command%3Amcp%3A33b2b53f-79d6-45f8-bcbc-eb7077e9a820%3Adelegate-task%3A34a7675e-dad0-4db7-a4df-f0c50df88920`.

Completed Neon High opt-in unchanged-frame optimization from `45e2b538`:
reuse a bounded raster only for exact PDF/request/backend identity, after
fresh admission and export. Task
`node:delegated-task:command%3Amcp%3A3e603faa-9d4c-4ebf-885a-fb2356d3d96d%3Adelegate-task%3Afc5ad3a6-94c1-4f9a-9903-3e71c28ffc5c`.
90-minute cap, no polling. Launch free 5.34 GB.

Unchanged-frame candidate `45480483`: 14.629 to 7.132 ms for page-3 edits
while viewing unchanged page 2, 7.593 ms paired saving. Eight focused passes.
Grok High scoped GO (256k, Fast off). Integrated locally:
`node:delegated-task:command%3Amcp%3A7b43b9a0-661a-4791-ae75-5671799f9e14%3Adelegate-task%3Ad96f7f11-ae46-4302-8e6f-cd99e7074521`.

Active Neon High retained-preview refresh integration from `483494fc`:
preview first, explicit staged capture and verified publication/promotion.
Task `node:delegated-task:command%3Amcp%3A1d73ca81-b801-43a6-95e9-99a7752ced1a%3Adelegate-task%3A2f9b075b-121c-4548-934c-bf594332d703`.
100-minute cap; launch free 5,061,480,448 B. If checkout reduces headroom
below the first-build floor, preserve untested source for root.

Untested WIP `0103762e` stopped below the build floor. Root reclaimed
348,479,610 B in inactive compiler libraries, verified 2,554 retained pins,
and resumed the same Neon thread at 5,136,646,144 B free. Receipt:
`/var/tmp/latex-rs-cache-maintenance-2026-12-06-preview-refresh.json`.
Completed focused build/test continuation:
`node:delegated-task:command%3Amcp%3A72298e30-21cb-43eb-853e-ee2ee1c29dbf%3Athread-send%3A0007ecff-265a-46e8-bcd3-66e1492884cf`.
55-minute cap, no polling.

Refresh candidate `3efacbc8`: two focused passes, real 02010 early/late
oracle parity. Early preview 62.086 to 68.496 ms with refresh; later preview
233.853 to 50.999 ms, paired saving 182.854 ms. Capture/promotion overhead
after early preview about 25.7 ms. Grok found a post-preview overshoot defect:
`node:delegated-task:command%3Amcp%3Acc1aae65-53a6-4a66-9742-2096c14ab3a4%3Adelegate-task%3A3dbf5a91-ff14-412a-b84f-6e917d382d93`.

Overshot refresh targets now skip without staging an unrequested or mislabeled page. Completed same-Neon repair:
`node:delegated-task:command%3Amcp%3Aeef320b5-237e-4527-9fe3-2b50f3b32eea%3Athread-send%3A5ab7517f-c3cc-4c75-8c85-426e174241ac`.
50-minute cap. Focused real multi-shipout regression only, no timing rerun.

Repair `45e718aa` covers real multi-shipout skips, old-pool preservation
when no exact capture exists, and later exact promotion. Three focused
passes. Diff-only Grok GO; integrated locally:
`node:delegated-task:command%3Amcp%3A9205ae2b-f2f7-4b11-a512-d90f970a8e69%3Adelegate-task%3A7dfaa530-a328-43df-9422-95a8269508ca`.

Completed Neon High exact displayed-page checkpoint experiment from `363b797b`:
explicit opt-in, unchanged prefix proven by full admission, no replay when
the physical page and stored boundary both exactly match. Task
`node:delegated-task:command%3Amcp%3A7adf1fb2-aa80-4e9d-aae8-c950e449bb8b%3Adelegate-task%3A265e8bf0-ad1f-471e-8ba2-997b0abe97f6`.
90-minute cap, no polling. Launch free 5,110,829,056 B.
Candidate `325035be` in `t3-3d706a33-9628d93b1f0b89c2`. Four focused passes.
Real 27-page paper, editing page 27 while viewing page 25: 68.044 to 30.324 ms
median viewport latency, 37.753 ms paired saving, exact preview bytes and
pixels. Final free space was 4,662,886,400 B, below the next first-build floor.
Grok High issued a scoped GO with Fast off and 256k. Integrated locally.
Full admission, current request checks, and earlier fallback all remain.
`node:delegated-task:command%3Amcp%3A442f2c60-2c58-4651-a8fb-1fc5cd1399e1%3Adelegate-task%3Ab462705c-b539-40ee-bb41-42094d1e7316`.

Completed Neon High implementation from `e16f55f3` combines exact-page
checkpoint selection with existing exact-PDF frame reuse. One focused test
and one short paired page-25 view/page-27 edit measurement. 75-minute cap.
`node:delegated-task:command%3Amcp%3A6256e71b-7207-4e83-930f-52a159af5f02%3Adelegate-task%3A13d3a686-915a-4cee-8f7d-657afe24bf0b`.
Root reclaimed 547,140,063 B of inactive compiler libraries with no writers
and 2,647 pins unchanged. Free before launch 5,198,360,576 B. Frozen
exact-target helper `/var/tmp/lrs-exact-target-325035be-release`.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-exact-frame.json`.
Candidate `52cdf441` integrated locally after checking the small composition
diff. Four focused release tests passed. Real page-25 view / page-27 edit:
30.784 to 19.179 ms on cache hits, 11.579 ms paired saving, exact pixels,
and no renderer dispatch on seven hits. No measurable miss penalty on
viewport pans or displayed-page edits in the short comparison.
Frozen measured helper `/var/tmp/lrs-cached-exact-preview-release`.

Completed Neon High implementation from `ef9258ed` targets actual visible-page
edits on the 27-page paper, where frame reuse does not help. One performance
change, one focused check and one bounded paired release measurement.
`node:delegated-task:command%3Amcp%3A89c6a719-c314-455a-91db-5d7abdd3baef%3Adelegate-task%3Ac438bf47-8105-463a-8620-894ddf10ab4f`.
90-minute cap. Root reclaimed 311,199,957 B of inactive compiler libraries
with no writers and 2,780 pins unchanged. Free before launch 5,227,606,016 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-visible-edit.json`.
Candidate `7a12d00f` in `t3-a652e7fe-3bbc03f6a87941a9`. Same uncached
page-27 visible edit: median viewport wall 49.846 to 45.650 ms, 4.142 ms
paired saving. Preview plus commit saved 8.474 ms paired. Frozen helper
`/var/tmp/lrs-readset-cache-v2-release`; 51 focused tests reported passed.
Grok High scoped GO on filesystem freshness and lookup semantics. Integrated
locally. Admission and commit each sample again. Within one validation call,
a repeated observation shares the first filesystem sample for the same key,
so a concurrent change after that sample can be missed within the call.
`node:delegated-task:command%3Amcp%3Ab9474362-dbb1-41b5-bde5-19a8b4e4b900%3Adelegate-task%3A8564d830-3b36-4468-8f00-d7c5f8a2c642`.

Completed Neon High engine optimization from `d2ba875e`: reduce actual TeX
continuation cost for visible-content edits, with one focused regression
and one short paired measurement. 90-minute cap.
`node:delegated-task:command%3Amcp%3A03264578-8d98-4839-ad66-0d1426383689%3Adelegate-task%3Acdebf0ed-7e6a-48ed-b5c0-743c294232ee`.
Root reclaimed 307,413,821 B of inactive compiler libraries with no writers
and 2,833 pins unchanged. Free before launch 5,230,219,264 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-tex-replay.json`.
Antigravity returned individual quota reached at 2026-12-05 17:44 UTC,
with 1h08m until reset (about 18:52 UTC). The isolated checkout
`t3-c5d0e4a0-29c622c57080220a` is clean at `d2ba875e`. No relay build or
profiling process remained. Neon later resumed in place and committed
`a55ca4a6`, reducing PDF shipout work. On the same 27-page paper, replay
saved 1.559 ms paired from page 25 and 13.006 ms from the preamble.
Visible late edit-to-viewport medians 45.732 to 44.141 ms. 53 focused tests
passed. Frozen measured helper `/var/tmp/lrs-shipout-fast-release`.
Grok High scoped GO on ordinary shipout, font and VF cache behavior.
Integrated locally using the reviewed source. No benchmark rerun.
`node:delegated-task:command%3Amcp%3A03efb309-0649-463a-bf59-fb414c1027ea%3Adelegate-task%3A99fd6717-1a1d-47e6-8409-2d40f858a0d2`.

Completed Neon High token expansion optimization from `4996077b` targets
actual TeX work on interactive replay. One focused regression and one
bounded paired release check on real late visible edits. 90-minute cap.
`node:delegated-task:command%3Amcp%3Acc504e13-74f7-4f49-b882-3f8d555f81b0%3Adelegate-task%3Aa7eb3b98-91d8-4a7a-b199-fcb70cd74c0d`.
Root reclaimed 306,361,014 B of inactive compiler libraries with no writers
and 3,072 pins unchanged. Free before launch 5,217,566,720 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-expansion.json`.
Candidate `dfb8e686` in `t3-9b0cbe2c-3705bb8754055e4a`. 56 focused passes.
Same warm 02010: preamble-to-page-27 replay saved 27.488 ms paired; replay
from page 25 saved 1.573 ms paired. Late viewport medians 44.290 to 42.700 ms.
Frozen helper `/var/tmp/lrs-token-expansion-fast-release`.
Grok High scoped GO on the parameter arena, scanner and snapshot invariants.
Integrated the reviewed source locally. No benchmark rerun.
`node:delegated-task:command%3Amcp%3Aa534528b-da86-41e4-9c09-b1fc3f7d525f%3Adelegate-task%3A699ac467-8f97-4835-904b-eb1078d2f87f`.

Completed Neon High first-preview optimization from `70766208` targets early
body edits with visible pixel changes on real 02010, uncached warm worker,
and replay from EndPreamble. One focused regression and one bounded paired
release check, 90-minute cap.
`node:delegated-task:command%3Amcp%3Ac5e9f467-80ff-46f1-871c-5cf660061931%3Adelegate-task%3Ae41cc4b7-a7b5-4a6a-901e-dbe093a26050`.
Root reclaimed 292,122,911 B of inactive compiler libraries with no writers
and 3,213 pins unchanged. Free before launch 5,204,824,064 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-early-edit.json`.
Candidate `00b4ea83` in `t3-d7f84d7e-ea0895f5d024ba14`. Session font
resource cache: 54.645 to 45.211 ms medians, 9.775 ms paired saving on an
early page-2 edit with changed viewport pixels. Exact preview PDF and RGBA
for all pairs, clean publication oracle on final pair, 25 focused passes.
Frozen helper `/var/tmp/lrs-pdf-resource-cache-release`.
Grok High scoped GO on fresh file reads, cache keys and font-map isolation.
Integrated locally. No timing rerun. Session caps are 8 maps, 256 faces,
and 256 subsets. The ordinary batch host does not use the cache.
`node:delegated-task:command%3Amcp%3A539296f4-6d62-4094-b3e6-44e37d48132a%3Adelegate-task%3A6a89613e-569c-48e2-843e-c1e86e8f9517`.

Completed Neon High renderer optimization from `9661a0e4` targets the 18–19 ms
warm raster phase on changed visible pages of the real paper. Preserve exact
pixels and quality, worker isolation and limits. One focused check and one
bounded paired run, 90-minute cap.
`node:delegated-task:command%3Amcp%3A581d42b4-9aaa-4ffe-af32-bab4159cb54d%3Adelegate-task%3Ae3835b13-c4cc-4427-b676-27ca12d3143a`.
Root reclaimed 286,638,184 B of inactive compiler libraries with no writers
and 3,366 pins unchanged. Free before launch 5,190,766,592 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-raster-phase.json`.
Candidate `76b9eabb` in `t3-c0688ec6-a075d3213bcdcfbe`. Warm-worker FreeType
glyph cache cut real visible edit-to-viewport from 45.195 to 33.994 ms at
page 2 and 39.357 to 28.214 ms at page 27. Exact pixels and publication
oracles. Native regression and seven frozen Rust checks passed. No Rust
source/build changes. Candidate `/var/tmp/lrs-poppler-worker-ft-cache-candidate`.
Grok High scoped GO on the exercised Linux x86_64 Poppler 25.03 / FreeType
2.13.3 Splash path, with text antialiasing on and hinting off. Integrated
locally from the reviewed source. No timing rerun or wider ABI claim.
`node:delegated-task:command%3Amcp%3A452ced56-e853-40bf-9f85-ac72450e9ae4%3Adelegate-task%3A0c65a6a9-629b-4e41-85f9-3f16ee21fbad`.

Completed Neon High paired interactive comparison from `51547e6a`: same warm
paper, early page 2 and retained late page 27, real source writes through
identical warm Poppler viewport raster against fresh pdfTeX. No production
changes. 75-minute cap.
`node:delegated-task:command%3Amcp%3Ab27ce6d7-447a-41d3-be1c-2a3e64c2fad7%3Adelegate-task%3A60f39e5b-6f1e-48cb-a8b3-7d8071653f12`.
Root reclaimed 367,162,752 B of inactive compiler libraries with no writers
and 3,580 pins unchanged. Free before launch 5,177,438,208 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-06-compare-pdftex.json`.
Docs-only results in `interactive-pdftex-02010-2026-12-06/REPORT.md`.
Paired source-write-to-decoded-viewport medians with the same warm renderer:
page 2 was 34.344 vs 284.627 ms (8.348x per-pair median speedup), page 27
was 27.652 vs 279.013 ms (10.090x). Exact pixels across all edited pairs.
Prepared checkpoints and worker startup are measured separately. Completing
and saving the latex-rs document took 207.544 / 45.788 ms including preview.

## Provider switch and resume

Use Antigravity `gemini-4-neon` with `thought_level=high` explicitly. The user
retired OpenCode Go from this workflow after its November 18 monthly limit.
Do not retry the failed Go task or automatically switch providers if Neon hits
its limit. Preserve work and report the exact failure.

Paused the existing DeepSeek pricing task
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`. Readback confirmed
`enabled=false`, `nextRunAt=null`, and the original manager binding
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`. The old schedule was specific to
DeepSeek. No replacement schedule was created.

First Neon task is a new isolated audit of the existing raster transport run.
The original GLM task failed at the provider limit. It is terminal, as are the
earlier delegates. At preflight the trial tree was clean, no cargo/rustc process
was found, and /var/tmp had 5,513,019,392 bytes free. The audit needs no build.

Neon audit completed 2026-12-05T04:02:48Z. Task
`node:delegated-task:command%3Amcp%3A6b513606-e615-4ae2-84ae-63ef823c9fd2%3Adelegate-task%3A6cf613bf-4380-49f2-bfa2-3b8b6f11bded`.
Local candidate `7173c54f` in `t3-dd4f10ac-535f4369a4150f15`, packet
`docs/trial/raster-transport-evidence-audit-2026-12-05`. Root reran the manifest
and verifier successfully. The run is a fixed-PDF signal with a confirmed
first-build storage floor violation and incomplete logs. Disposition pending review.

Independent Codex 6.2 Sol High review completed and reproduced the fixed-PDF
result. Root accepted it as exploratory evidence and repaired reproduction and
provenance wording. See the audit packet's `ROOT-ASSESSMENT.md`. The historical
campaign failed its mandatory build gate. It is ineligible as a clean benchmark.
Two Cursor Grok 4.7 High attempts, `25949a03` and `ca0e95fa`, used
`contextWindow=256k`, `fastMode=false`, and failed at SDK worker registration.
Both are terminal. No further retry or alternate provider used for Grok.

## Preserved raster transport run

Failed taskId node:delegated-task:command%3Amcp%3A0aa9c564-fe76-400f-9df0-dfb7a08f9ab9%3Adelegate-task%3Af391549a-2a26-48b3-b3af-5a7f3128f960
thread:delegated-task:command%3Amcp%3A0aa9c564-fe76-400f-9df0-dfb7a08f9ab9%3Adelegate-task%3Af391549a-2a26-48b3-b3af-5a7f3128f960
Worktree /home/philip/.t3/worktrees/latex-rs/t3-2087aee5-06d43f0cefd0133e branch
 t3/research-pdf-raster-transport-cost HEAD6b50aced. Sourcealreadyrestored41cc;
rootrecorded thenremovedONLY staleintent-to-add indexentry, nowclean. Critical
WIP copied into docs/trial/raster-transport-blocked-2026-11-18. Raw+helperpreserved
/var/tmp/lrs-raster-transport-2026-11-18; preservationbundle
/var/tmp/lrs-raster-transport-root-preservation-2026-11-18T1214Z/STATE.json and
RAW-MANIFEST67files,43287Bcfgtestpatch/pins/list/driver/logs. Frozenhelper10736768B/
543names;3single-test successlogs, NO acceptedtiming/docspacket/review. Allresults
UNREVIEWED. Rootdidnotrerun. Actualfree4517662720B12:14, no cleanup performed.

Resumeaudit REQUIRED: childreinterpreted failedFIRSTbuildgate aslaterstage despite
explicitno-floorshift; reported initialcargo-not-foundlog overwritten. Neither
waived nor independentlyassessed. Don't silentlyrerun/replace/discard samples or
claim a clean process. The user has since switched the provider to Antigravity.

## Accepted measurement / root decision

GLM70c8728d and SolHIGHef06c03d COMPLETE. Do not cancel stale IDs. Root accepted bounded measurement+untimed
page27 probe after FULL independent HIGH report read, no material validityfailure.
Review /var/tmp/review-preview-latency-7d8c03dc-t87zma_w/REVIEW.md copied into
packet INDEPENDENT-REVIEW.md with independent scripts/output. Accepted source41cc/
crates475c6a7c/native834/schema33 unchanged; no API/UI/sourceGO. Root merged owner
7d8c03dc preserving history; accepted docs6b50aced. Fresh assessedarchive313/313
/var/tmp/lrs-preview-latency-accepted-archive-9tde_5qv. Feature omittedpush repaired byroot bothremotes.
Packet docs/trial/edited-page-preview-latency-2026-11-18 ROOT-ASSESSMENT authoritative.
Root archive304/304 valid /var/tmp/lrs-preview-latency-root-archive-zfe_dt3s;
independent reviewer checked304files, helper/format/patch reconstruction, rawchain,
9Pillowpixelpairs/text, staleinventory andactualeditedpage27 supported. No reruns.

Measured n7 after2warmups bitmapreadymedian131.439157ms; pre-render groupedmedian
23.751091ms, render85.859246/decode22.077986, render+decode grouped107.877485ms.
No UI/pdfTeX/general speed claim. Chart uses EACH sample's actual groupedphases,
not stacked medians. Six reporting corrections applied without changing samples:
engine subtotal21.7wrong;6.420753capture+extra clone INCLUDESvalidation, instantiation
also clones; historical sum_minus_wall labels meanWALLminusSUM30–51ns; straydevtxt
STILL retained notdeleted;11:35labels editorialnotobserved; four exactinvocations
1passed/543filtered EACH,540base names neverexecuted. Originalrawrows/pins preserved.
Intermediatecandidatepublications overwritten normally; runtimeassertions/digests/
terminalstatuspairs+oraclechain, not separateintermediatecandidatePDFcopies.
## Review and advisory routing

User renewed Cursor Grok 4.7 High for review. Always select the shorter context
window and explicitly set `reasoning_effort=high` and `fastMode=false`.
Run 6.2 Sol High through Codex.
The later Cursor smoke test `a2bdb236` used 256k / High / Fast off and
again failed at `Cursor Agent SDK worker.register` before reading files.
Compare the two on the same candidate and evidence when there is a meaningful review question.
Track reproduced findings, false positives, and useful coverage. Use Grok for
lighter reviews where it earns that role. Keep the independent Sol High source gate.

Ask Neon for hypotheses and counterarguments. Decide review disagreements using
reproducible failures and the supported contract before requesting changes.
Use the Arena router through OpenCode for consequential architecture or performance
choices. This authorization is specific to the router. Claude Opus 5.5 on
Antigravity is an option for a short, high-level second
opinion given its tight usage limit. Neither is an automatic provider fallback.

## Accepted engine / scope unchanged

Source/tests41cc4554d22dbd793dc1fecab4f939ceb37da9df,
crates475c6a7c95fa465717e14f961f71ddf933defe3e,
834passed/0failed/66ignored/25sections/schema33. Reviewed repeated-refresh merged
1a3c6d40; acceptance2e1f5a3b. No code-identical broad suite repeated for docs.
Private DISK main/one-job/serial Session: original SourceOpen + immediate parent/
livepool/rawlinebank/cursor, inherited strong lookup/resource/scalar/phase/budget/
poison, full admission/runtime/commit/root/world/request/head/receipt/seal rules.
No fakeSourceOpen/Original relabel/reseed/disk adoption/budget reset/guard waiver.
Memory-main staged refresh unsupported; changed semantic aux fresh pass/Session,
no settling promise. Witness O(1) ONLY, not global RSS; count caps exclude caller
leases/transient clones/other coordinators. Ordinary None fast path unchanged.
Corpus106verified+accepted14505referencebug(strictFAIL)/08149budgetNOVERDICTof108/
font-six ignored RED deferral unchanged. V12 parked/unimported. No API/editor/UI/
daemon/COW/fork/capsule/speed/parity/race-free/crash-atomic claim. No PR/main/master/
history rewrite; reviewed trial push authorized, Actionsdisabled/PhilipHoward.

## Edited-preview artifact accepted

Candidate c7730723858a15fa2414c2b9cb2608a747a12ac3, GLM isolated branch
 t3/cfgtest-page-preview-diagnostic at t3-a3b7480b-ba376547e0a33d8a, protectedsource
restored41cc/clean. Root merged docs preserving history, accepted dca28c10. Packet
 docs/trial/edited-page-preview-diagnostic-2026-11-18; ROOT-ASSESSMENT authoritative.
Full report/critical patch/profile/oracle/capture/commit/stale code read. Grok
report /var/tmp/review-grok-edited-preview-20261118T103937Z/REVIEW.md copied as
GROK-REVIEW.md; no material defect, bounded two-proof scope, no source GO.
Owner helper787f3730/109522952B/542names frozen BEFORE executed two tests10:32,
basef5e21e6f PLUS temporarypatch162d0643, not cleanacceptedbuild. Both failed
setup/sequencing runs retained; actual restoretrap/empty restored tree, no cleanup.

Normal real-aux article C->P0->live disk edit/request/admit/instantiate_edited->
actualpage2->EXISTING checked staged snapshot->two exhaustive finalizer-onlyclones.
No pool/promotion/genadvance/Original relabel/instantiate bypass. Same editedowner
exact PREPASS ordinary oracle publication/terminal/status, aux stable, head1->2/
epoch2/gen0. Separate same-byte epoch3 stale commit ContinuityNotReady beforewrites.
Root fresh ownerarchive75/75 at /var/tmp/lrs-edited-preview-root-archive-l1o5sumn.
Root assessed archive101/101 at /var/tmp/lrs-edited-preview-accepted-archive-l7icdm18.
Root independent25 assertions/no engine rerun: actual helperpin, terminal/status
pairs, durablePDF/log/aux, previewdeterminism, saved stale pause inventory vs
surviving post-refusal files including mtime/inode/nlink/hash/union. Four new
pdftoppm renders150/300 exact decoded pixels, actual resources/PTEX/edited text.
Root strengthened verifier and two isolated negative probes both reject; original
verify-owner.py and historical verify.json retained. Font wording corrected3doc
fonts atpause vs5Type1objects final inclForm. CandidateP0 overwritten by E1;
runtime equality + independentoracle0/terminal/statuspairs, not a retained P0copy.
PreviewFacts is selectedbody/count/cursor diagnostic, not complete graph hash.
Root records /var/tmp/lrs-edited-preview-root-check-2026-11-18; smallfiles inpacket.
No latency/visibility/cancellation/API/source gate claimed. All guards unchanged.

## Next research authority

The next authorized research is one clean paired live edit-to-RGBA experiment
on the accepted three-page fixture. Follow `ROOT-ASSESSMENT.md` in the raster
transport evidence audit packet for endpoints, acceptance checks, and limits.
The November `ROOT-RASTER-TRANSPORT-PLAN.md` is historical fixed-PDF scope.
Root owns review and any subsequent production decision.

Antigravity Neon High live paired experiment completed, base `a151f186`.
Task `node:delegated-task:command%3Amcp%3Ad958b18e-9a51-45b8-8f75-c85b4fa6ebe3%3Adelegate-task%3A7872a308-9b4c-4a8a-9302-da8188e443d8`.
Local candidate `f53732e5`, worktree `t3-33d92ba2-bdf4c05166a68fc9`, packet
`docs/trial/live-paired-raster-2026-12-05`. Owner reports A 131.327 ms, B
49.611 ms and paired saving 79.421 ms, measured on the three-page article only.
Independent Codex Sol 6.2 High review completed and reproduced all nine raster
pairs and both timing targets. Accepted as a bounded measurement. See the
packet's `ROOT-ASSESSMENT.md` for the corrected receipt and next comparison.
Root storage record `/var/tmp/latex-rs-cache-maintenance-2026-12-05-raster.json`.
Reclaimed 1,433,468,976 B from 660 inactive libraries in five old isolated
targets and verified 1,561 executable/format pins unchanged. Launch preflight
5,917,536,256 B. Recheck before the first build against 4 GiB + 1 GiB (or higher
actual anticipated peak), later 3 GiB + allowance, hard stop before 1.5 GiB.

Completed matched interactive latex-rs vs pdfTeX benchmark, Antigravity Neon High,
base `ea42b346`. Same article and edits, independently settled aux, same P6
renderer to decoded page pixels, fresh pdfTeX per edit, separate latex-rs
tail commit timer. Root brief in live paired packet `ROOT-ASSESSMENT.md`.
Task `node:delegated-task:command%3Amcp%3A3a087c3f-f60e-4be1-96c8-1fbaa3fb470d%3Adelegate-task%3A7a977f7f-5b8d-41e5-b198-ec729a93e01e`.
Local docs-only candidate `e11becab`, worktree `t3-c39b0843-2f2f49b9496c1678`,
packet `docs/trial/live-paired-pdftex-2026-12-05`. Root ran full verifier:
nine exact decoded raster matches, ten strict full-PDF gate checks, 49.042 ms
latex-rs vs 86.441 ms pdfTeX, median paired saving 37.399 ms, ratio 1.763x.
Independent Codex 6.2 Sol High review completed:
`node:delegated-task:command%3Amcp%3A973abe3d-81a5-4f4b-9d6e-ed90c0cbb33e%3Adelegate-task%3A3074b399-e598-4385-8f85-bff37e77d427`.
Root accepted the corrected docs-only packet as a bounded workflow benchmark.
It records the fixture-pin and failure-retention corrections and the independent
review. No active benchmark or review of this result. First build floor 4 GiB + at least 1 GiB. Root prelaunch reclaimed 869,937,405 B
from 308 inactive compiler libraries in old isolated targets, with no writers
and 1,924 retained executable/format pins verified. Free 6,289,453,056 B.
Receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-05-pdftex-launch.json`.
Earlier cleanup receipt `/var/tmp/latex-rs-cache-maintenance-2026-12-05-pdftex-interactive.json`.
Both frozen historical helpers are immutable. The later release build reused a
canonical build path, so the historical audit verifier now treats the live
cache match as diagnostic and verifies the exact frozen November helper.

## Storage and preserved pins

ROOT30th cleanup NOWRITERS891287131B/416 inactiveold .rlib/.rmeta files,
1393executable/formatpins unchanged ->4903600128B11:45. Record/script
/var/tmp/latex-rs-cache-maintenance-2026-11-18-thirtieth.json(.py).
Root29th cleanup NOWRITERS1636180492B/878 inactiveold .rlib/.rmeta files,
1254 executable/format pins unchanged ->5149356032B10:53. Record/script
/var/tmp/latex-rs-cache-maintenance-2026-11-18-twenty-ninth.json(.py).
Only old isolated targets; no canonical/source/history/proof/helper/format/run/
executable deletion. Earlier27/28 records retained. Recheck actual+peak BEFORE
launch/build; first>=4GiB PLUS allowance(atleast500MB), later>=3GiB PLUSallowance,
hard STOP BEFORE1.5GiB EACH stage. ROOT-only authorizedinactive .rlib/.rmeta cleanup
NOWRITERS+retained executable/formatSHAunchanged. NEVER childcleanup/incremental/
oldproofdeletion/floorreinterpretation/duplicate target. Unsafe STOP preserve WIP.
Solecanonical /var/tmp/hyperref-canonical-role-2026-11-15/target serial
CARGO_INCREMENTAL=0/-j1/TMPDIR=/var/tmp. No competing writer.
Genuineformat /home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
11326570B SHAa527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea;
never rebuild/overwrite. Acceptedhelper /var/tmp/lrs-repeat-root-final-2026-11-17/helpers/lrs_vm-repeated-final-41cc4554
108792672B SHA986bb74c542e379df6d2b7c5cb7cb796c330df13567deffab2fa38ef7e5794c9/540names.
Ordinarypreview retrospectivedebugf150f9cd/109897488B/541names retained; cleanup26
child violation recorded in older packet, root796pins unchanged/no future waiver.
