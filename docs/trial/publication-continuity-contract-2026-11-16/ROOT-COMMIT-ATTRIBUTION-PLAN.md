# Attribute commit subphases before choosing an optimization

Accepted source remains reviewed c8a03d16+comment381fbb53, crates4dd5a417,
770/0/66/schema33. Repeated-publication research merged3eb4e774 (docs only).
Root ran546 exactness checks and independently recomputed all raw medians;
archive56/56 and external716/716verified after root report/script corrections.
Original run58d7 remains in history; corrected64fc report has ratio direction
ordinary/primary, ratio of medians. Reproducer never deletes retained OUT.

Do not treat current timer as own-write attribution. CompileAttempt.commit
constructs continuity_guard before its publication timer. That timer then
covers FileLayer.commit, including EditGuard.revalidate BEFORE preflight,
current-world checks, planning, actual writes and receipt verification/apply.
The ~12ms inner time could largely be fresh dependency replay. No output-fact
retention/cache experiment is authorized from those timers alone.

Next research SAME branch/thread, no production retained change: test-only
subphase attribution of repeated edit commit on02010 page25 and normal row
control. Reuse existing one-C/originalP0/nine successive-publication driver;
no resets/deletes/outputmtime rewrites, real aux, exact per-pass actual-input
ordinary oracles, new request/head each time, immutableC/owned inodes. Existing
firstpage real row need not be rerun unless a concrete attribution question
requires it.2warmups+7samples per row, all retained. Raw timings with inclusive/
exclusive distinction; disjoint sums+residual reconcile outer timings.

Separate wrapper continuity-guard construction/world clone/preparation;
FileLayer.flush; EditGuard.revalidate (source, late lookups/resources/scalars,
captured readset/resolver/local world where feasible); ordinary preflight;
continuity before-write/main/world verification; own-write plan; each actual
write; post-write capture/read-back/hash; directory delta computation; owner
receipt verification/application; other/drop residual. Measure what is actually
inside each scope, not guessed labels. No skipped check/shared epoch/caching/
retention/policy/guard/semantics change. No optimization implementation.

Bound observer overhead with same final binary taps off/on representative
outputs and some serial repeated timing; disclose overhead/drift and retain
all runs, no hidden discard. Use CPU3 warmcache serial, no competing engines,
Instant around true production seams. Use unique new output directories;
NEVER delete original measuredOUT/frozen helpers or old proofs. Keep existing
16MiB test-driver stack setting explicit; not a product requirement. Persist
full patch and exact baseline/source/helper/pin attribution, restore source
before docs commit. No full suite/reference/corpus/format/perf expansion.

Return one ranked smallest worthwhile next experiment based on measured
removable work/ceiling and exact ownership/epoch/negative obligations. If
attribution shows no worthwhile narrow win, STOP and say so; selection/retention
policy may be a product direction but is not authorized for implementation
here. No premature editor/pdfTeX/general speed or memory budget claim.

Storage last~2.13GiB (reconfirm actual+anticipated peak): canonical serial target
only CARGO_INCREMENTAL0/-j1/TMPDIRvar/tmp, STOPBEFORE1.5GiB; preserve all source/
history/proofs/helpers/formats. Pricing guard must be updated/verified before
paid launch; no new worktree/children/models/reviews/Arena. Root owns final
interpretation and any future code/review gate. Source unchanged770/schema33.
