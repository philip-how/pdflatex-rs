# V8 receipt phase and alias repairs

Manager small repair of two independent P2 findings against HOLD candidate
7b80e1bff35d1083fa6aeb6cc59df41b0c777656. Original review:
/var/tmp/review-v8-7b80e1b/REVIEW.md. Neither finding demonstrated a wrong PDF;
both violated the required closed provenance/refusal contract. Candidate
remains unmerged pending a new independent review.

F1: compute event-time phase before deduplication, retaining a receipt only
when both its observation and phase are already present. Parallel arrays
remain aligned, bounded and sticky-overflow guarded. Equal empty or nonempty
results on opposite sides of actual openout remain distinct, so the existing
V8 post-open refusal sees the latter. Same-phase repetition still deduplicates.

F2: V8 resume reuses the original request canonical-target resolution seam
from V6/V7 and requires that target to remain the bound aux before validating
the historical result against input-baseline bytes. Missing or retargeted
requests refuse before append and preserve log/aux/external files. Current
output bytes are not confused with historical input bytes.

V8 engine identity is now r2: original r1 captures cannot certify the corrected
phase-preserving producer, and are rejected with IncompatibleEngine. Frame,
DTO layout, schema33 and old V2/V3/V6/V7 identities/contracts are unchanged.
Ordinary untracked execution still skips raw-observation work. No new runtime
store or public API/profile broadening.

Tests added: organic pre/post equal empty dump and equal nonempty dump (forced
mainaux writer flush, one stream); unchanged alias exact restart/clean outputs;
alias retarget/missing refusals preserving prefix bytes and unrelated data;
old r1 engine refusal. Existing four-utility positive now preserves initial
aux mtime on both comparison inputs and compares COMPLETE log/PDF/aux bytes,
instead of normalizing PRE-DATE.

Runtime RED on original production plus the new tests: both fail with actual
acceptance where capture20/resume40 refusal was required. These are runtime
failures, not compile-error RED. Fixed source commit:
4eb5875871af75b4f06847c646a1557deea41904. Final focused/native results follow
after completion. No new performance/corpus/reference/format build claim.

Final source focused loaded controls: 32 passed / 0 failed (30 old plus two
new ignored receipt regressions). Actual empty/nonempty cross-phase refusal,
unchanged alias exact output, retarget/missing preservation and old-r1 engine
refusal all pass. The full native suite is running on this same committed
source.

Evidence qualification: earlier V8 backup-absent wording means no backup was
supplied to or consumed by resume; native historical pass1 evidence remains
in sibling paths. The first independent review separately removed its
scratch original inputs and confirmed no runtime dependence. This repair
does not claim all historical backups were physically removed. Original
reports/raw evidence are retained unchanged, including their pre-repair
utility-date normalization; this repair's matched-metadata test is exact.

Final native suite on exact committed repair source: 24 sections, **573 passed
/ 0 failed / 58 ignored**. Baseline candidate was 573/0/56; two new ignored
process controls explain the difference. Loaded controls: **32 passed / 0
failed**, including all previous 30 plus the two new receipt controls. No
source changes after those runs. Full native includes the existing checkpoint
units; no redundant native or corpus campaign was run.

Manager independently read actual matched-mtime utility log/PDF/aux and the
unchanged-alias clean/resumed bytes: all exact. Utility log SHA-256
6eb85ee266efd3a3f08c490599aa2bc87623c6a48e2493ed8c43f81c8a5f0a1e,
PDF69f790ae0c6ed2b7aae9b3af9d15235333ca2dba6146c2bbb2ec96c276f8227c,
aux6161099f2fcee5da0b3ec93ef5421c3794517be213cea11a08960612543f879f.
Retained format unchanged a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea.
All verification artifacts remain /var/tmp/v8-receipt-manager-evidence.
This repair is not self-GO: independent review is still required.
