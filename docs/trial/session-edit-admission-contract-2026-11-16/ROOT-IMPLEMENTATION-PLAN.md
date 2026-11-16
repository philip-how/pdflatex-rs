# Root implementation decision

Design f49e9453 retained docs-only; three-entry manifest and protected source identity verified. This is a source-backed proposal, not independently reviewed code or proof of complete I/O coverage. Current reviewed source473c5a13/private snapshot635/0/66/schema33 unchanged.

## Adopt with these qualifications

- Build one coherent private edited-suffix feature across engineering windows; do not expose a positive-only reuse path without guard and commit refusal. No new capsule or public API.
- Observation tracking must be opt-in BEFORE source/package/resource reads. Ordinary CLI and untracked clean Session attempts must not acquire unconditional hashing, tree walks or receipt maintenance. A snapshot of an untracked attempt can still continue unchanged, but edited reuse is explicitly unavailable.
- Conservative full content hashes are acceptable initially. A bounded local-tree baseline is an availability/cost tradeoff; enforce entry/byte caps, do not follow uncontrolled symlink trees, exclude only precisely modeled source/output roles, and document large-root refusal. No permission to weaken absence/shadowing checks.
- Revalidation must consume/check the exact bytes returned by the actual read. A preflight hash followed by an independent unchecked reread is a race gap. Commit must revalidate the entire relevant dependency/local baseline, including cached prefix dependencies that continuation never touches again. Preserve existing documented no-concurrent-publication/crash-atomicity limits; do not claim race-free filesystem snapshots.
- Baseline means the views actually observed at each read, not merely the final disk path state. Bind pre-open aux/out input and post-open owned generations at event production. Equal values must not erase phase identity. Source read receipts must bind actual raw bytes; raw main observations before capture refuse edits.
- Private resolver memo state must not leak between edited branches. Re-resolve recorded misses and positives against captured policy with fresh memo state. Cached input/font/image/import answers remain conditional on validated dependencies. Unreceipted outside-root reads can refuse; no whole-distribution fingerprint claim.
- Main-source branch derivation must keep raw overlay/read/stat view consistent with new unread line banks. Preserve pending token, consumed/current-buffer prefix and all other owners. Bind admission to exact snapshot identity; no reusable admission token accepted against another snapshot.
- Capture-time failure leaves the existing paused snapshot/owner usable. Admission failure is read-only; late mismatch poisons commit before any durable publication. No automatic clean fallback yet.

## Engineering windows

The report's own line-item estimates add up to approximately4–5.5h including tests, despite the3–4h headline. Plan with that uncertainty, not a compressed promise.

1. Next paid window04:00–05:55UTC (stop05:45): implement **P0 producers only** on one isolated feature branch: opt-in typed observation ledger/source raw receipts/event-time generations, actual central read/stat/lookup hooks, resolver baseline identity/fresh memo view, bounded local-baseline capture. Include focused producer tests, off-path checks and source/overlay phase tests. Leave all edited-positive APIs unavailable. Preserve coherent WIP with explicit no-GO; do not merge or spend a final Sol review yet. Budget90–100min, hard stop05:45. Root-owned paused-status metadata fix can be made separately before continuing source work, with a focused assertion; do not delegate a tiny fix.
2. Next allowed10:00UTC: continue SAME feature with prefix binding/admission/derivation, runtime guard+commit poison, positive edited-vs-clean proofs and full negative matrix. Use same immutable pass baselines and actual retained-byte hashes. One independent DeepSeek pre-review once coherent/stable, owner repairs, ONE final full native suite and representative ordinary gates, then ONE final root Sol HIGH gate. No intermediate feature-promotion claim.
3. If producer audit finds a materially missing route or architecture issue, report that before inventing broad support. Three Arena strategic reserves remain available for a genuine direction stall; no reserve needed now.

No source work launched at00:10UTC: fewer than45min remain before the mandatory00:55 pricing buffer. Existing pricing guard remains scheduled then chains a04:00 resume. No polling/wake loop. Root can do small bounded independent tasks when steered; no paid large job started across the forbidden window.

## Completion and next measurement — 2026-11-16T13:10Z

P0/P1/P2 and root paused-status metadata are complete and independently reviewed after focused repair closures. Source cf3a3f72, final scoped GO a3dbf368, merged bb18cad8; 687/0/66, schema33. See edited-reuse-byte-lookup-repair-2026-11-16/ROOT-ACCEPTANCE.md. Earlier window instructions above are history, not pending work.

Next is a docs-only release measurement of actual complete edited reuse: admission + instantiation + continuation + commit against a clean edited compile from identical immutable pass inputs. Exercise plain, hyperref/images/import pass2 and02010 warmaux at preamble/first-page boundaries. Measure one-time capture separately, repeated-edits latency, validation/local-baseline cost and memory before selecting sharing or preview work. No weakening of guards, new public API, daemon, COW/fork or speed exit is authorized by this measurement.

## Measurement assessed — 2026-11-16T16:10Z

The preceding six-row release measurement is complete (e129e4cc, protected source unchanged). Root assessment at edited-suffix-latency-2026-11-16/ROOT-ASSESSMENT.md corrects attribution arithmetic and prioritizes a test-only nearer-page checkpoint experiment for the27-page document. Keep one checkpoint per row, exact original guards, immutable pass inputs and honest read-ahead refusal. No production policy or new API; next engineering choice follows that experiment.

## Later-page proof assessed — 2026-11-16T16:55Z

Research444079da is complete and retained: root verifier/fresharchive49entries pass, protected source unchanged. Next coherent private source slice is the explicitly requested positive shipped-page threshold described in later-page-checkpoint-2026-11-16/ROOT-ASSESSMENT.md. Preserve all old boundaries/guards, safe>=target semantics and actual page status, invalid/beyond/overshoot behavior, immutable single-snapshot branches. DSpre-review/fullfinalsuite/finalSolHIGH before merge. No automatic selection, multi-retention, publicAPI or preview.

## Page threshold accepted — 2026-11-16T17:57Z

Privatepage-targetcfcd31a0 scopedGO682cf520 merged3241141a,693/0/66/schema33, protectedsourceidentical. Next smallest architectural source slice is progressive paused-owner continuation to a strictly later absolute shipped-page target in the samejob. Preserve pending-token dispatch once, no start_job/everyjob replay, actual>=requested/EOF semantics, premutation backward/equal/nonpaused refusals and all old continue-to-completion behavior. Atmosttwo manuallyretainedsnapshots inproof, no pool/auto-selection/retentionpolicy. DSpre-review+finalnativeproofs+SolHIGH beforemerge.

## Progressive pause accepted — 2026-11-16T19:07Z

Source35b1c2c0 scopedGO3fd0f6ec mergedfe8f72f0,699/0/66/schema33/protectedsourceidentical. Nextindependenttracks: read-only boundedretention/editselector design (including auxinputgeneration invalidation/clean decision, not resettingdurabledisk), and test-only per-validation-epoch duplicate lookup cost/prototype with fullguards retained. Designnobuild/minimalIO; experimentonlycanonicalwriter. No productionpool/optimization or newAPI until coherentproof/review.

## Lookup grouping STOP — 2026-11-16T19:39Z

Attribution9daae448 belowkeepbar, no prototype; researchretainedprotectedsourceunchanged. Next sole-writer bounded performanceexperiment is exact-equivalent allocation-free identitysource linecount/digest, preserving current rawSHA and framedlinechecks. Details ROOT-ASSESSMENT in lookup-validation-epoch-experiment-2026-11-16. Designselector task remainsread-only independent. Keepcriterion/missrevert/review discipline unchanged.

## Cross-publication blocker — 2026-11-16T19:43Z

Selectiondesign03cacb7a identifies source-backedlocalbaselineinvalidations afterownpublication. Parkone-shotpoolimplementationpendingpassinput/ownedoutputepochdirection. OneauthorizedArena strategicreserve session1 toadvise(no code/children/builds);2remain. Keepallchecks andordinaryexactfinalpasssemantics, no output-path exemption/durablediskreset. Allocationexperimentfb0independent/solewritercontinues.

## Publication-owner direction adopted — 2026-11-16T19:55Z

Arena1advice retainedunderarena-publication-advice-2026-11-16; rootassessmentadopts verifiedcommitreceipts+documenthead/source-revisiontickets separatefromimmutable semanticreadsets, actualFSpassinputs. Source-backednextcontractseams beforeimplementation; firstC/P0/P1/P2noresets+tamper/semanticauxinvalidationproof, oldabsent/inode/typepreflight secondblocker included. Selectorremainsparked. fb0allocationexperimentsolecanonicalwriterindependent. TwoadditionalArena reservesremain.

## Continuity source plan ready — 2026-11-16T20:22Z

Contractc4deb37a retained; publication-continuity-contract-2026-11-16/ROOT-IMPLEMENTATION-PLAN.md takesprecedence: correct explicitrequest-vs-immutablecheckpoint permissions, requesteventcoverseditedreuse too, no captured-epochinvalidatingC. Plan11–12h oneisolatedunmergedfeatureacrosspaidwindows; tonightP0owner/receiptfoundationonlyAFTERfb0canonicalwritercompletion. No positiveeditedAPI/waiveruntilfullguards;04boundedcontinuationstop05:45/10remainingcoherentintegration+proofs/review. No polling/secondbuild or omittedchecks.
