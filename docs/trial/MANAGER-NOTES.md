# latex-rs manager handoff

Current state only. Direction: PLAN.md plus the incremental-first roadmap and latest ROOT-IMPLEMENTATION-PLAN below. Detailed history preserved in [latest archived notes](manager-history/MANAGER-NOTES-THROUGH-2026-11-16T001400Z.md); older history is linked there. Read only specific historical sections when needed.

## User intent and budget

Autonomously pursue near-real-time incremental editing first, ordinary compilation faster than pdfTeX second. User welcomes major architectural changes when evidence supports them. Questions steer work, do not pause it. No needless permission questions. Independent read-only tasks may run in parallel; builds/timings share a canonical target and stay serial. Do not agree reflexively with user suggestions.

Conserve GPT: substantial engineering/research/tests via DeepSeek, approximately unlimited. One coherent final Sol HIGH review, focused rechecks; root fixes small findings directly. Explicitly authorized DS independent pre-review when useful; own implementations may be given ONE child in brief, no grandchildren. Native/T3 delegation per current developer rules. No speculative spend estimates.

THREE additional Arena Coding Router strategic advisory sessions authorized; **3 remain,0 used**. Initial completed advisor e6f83e2e is not one of these3. Only genuine stalls/important direction changes, not routine reviews; track actual attempts/purpose before launch. provideropencode/modelarena/coding-router-preview/variantHIGH (NOTmax), concise brief/no children/code. $50 shared credits is not per-call allowance; no enforceable dollar cap/executed model/spend exposed. Failed old Cursor Fable quota is not permission to retry it.

## Reviewed source and support boundary

Branch tex-engine-trial. Snapshot core GO exact28599aa0231c4c80d7fdf30cef758acf9cc11ba8/source473c5a13, merged46c529c44c0a75c429abc892d1a246af30f1f11c. Current reviewed **635 passed/0 failed/66 ignored**, schema33. No public Session/snapshot API or CLI; no automatic edit reuse. Private fixed-clock captured/closed terminal, closedstdin, uncommitted session FileLayer, same Session identity. Pauses preamble/afterfirstpage, exact typed complete copy and pending-token continuation. No COW/fork/daemon/page-retention policy yet.

Independent review `/var/tmp/review-snapshot-core-28599aa0/REVIEW.md`: scopedGO;78distinct active tests inclall7 genuine proofs. Fullsuite supplied635/0/66; three gated fixture tests no-op without proofenv; don't equate count with campaign executions. Root read full report. Evidence/rooterrata under docs/trial/private-session-snapshot-core-2026-11-16/. Retained local+11date hashes were wrongly attributedUTC; independent explicitUTC campaigngreen with differenthashes. Preserve originalbytes, don't citeoldhashes asUTC. Mutable backend PdfFont.info/DescriptorStyle::Tfm.info are frozen independent character-store copies, not immutable faces only; live aliasgraph inState fonts is identity-preserved. Noaliasbug found.

Nonblocking root-owned metadata fix remains: instantiated paused attempts use cached defaultstatus.pages0 even if VMpages1. Output/commit unaffected. Fix directly next lifecycle touch with paused-status assertion; do not delegate tiny fixes. Also same-cwd/differentSession rejection was inspected statically but not explicitly tested dynamically.11refusalrows=10uniquecategories. No further sourcefix/retest yet.

Corpus historical108compiled/292auxpasses exact,106fullpasses + accepted14505referenceallocatorbug (strictFAIL) and08149comparerbudgetNOVERDICT. Font-six-only ignoredRED deferral unchanged. No100%parity/speed/fullcorpus exit claim. V12 parked/unreviewed bf1831eb/d4b3313d, not imported.

## Latest design: next work, no active children

DeepSeek b3aad516 COMPLETE docs-only contract f49e9453d00b02b89c3d6b71e629c9fe4d760876, merged6e9cee5023c575fc9ba9d1eb9d9f0dca044735f1. Protected source unchanged, fresharchive3-entry manifest verified. Read:
- docs/trial/session-edit-admission-contract-2026-11-16/ROOT-IMPLEMENTATION-PLAN.md (root decision takes precedence)
- REPORT.md, SEAM-TABLE.md, TESTS.md (typed receipts/readset, prefix binding, private resolver memo view, localbaseline, lateguard+commitpoison).

Next04:00 paidwindow: P0 opt-in source/read/stat/lookup observation producers, phase/generation binding and resolver baseline/freshmemo view, boundedlocalbaseline; focusedtests, no positive edit API. Keep featureWIP unmerged, no finalreview yet. Budget90–100min/stop05:45 (guard05:55). At10:00 continue SAME feature prefixadmission/derive+runtimeguard/commitpoison, complete positives+negatives, independentDSpre-review, onefinalsuite+SolHIGH. Estimate4–5.5h total, splitwindows; don't omit guard to fit2h. Tracking enabled BEFORE allreads; ordinaryCLI/untrackedSession retain fastpath. Generaljournal is currently diagnostic, not a validator.

Important correctness: exact readbytes validation, no hash-then-unchecked-reread; commitrevalidate cache-only prefix dependencies too; positive+negative search/shadowing/casefold with freshmemo view; actual eventtime aux/out input vsownedoutput generation; mainrawutility edits refused; prefix/currentbuffer/pendingtoken preserved; admission boundexact snapshot; memorysource overlay andlinebanks consistent; unsupportedoutside-rootfuture reads canrefuse. No race-free filesystem/crash-atomicity promise. Complete coherent feature required before merge/support.

00:55 pricing pause enforced at2026-11-16T00:55:08Z. Latest paid design b3aad516 is completed; notes/delegation completion records show NO active paid tasks or WIP, so none needed cancellation. No paid work launched during pause. SAME guard updated to04:00UTC resume, returned enabled/bound manager/future04:00 verified. Atresume MUST schedule andverify05:55pause beforepaidlaunch. NextP0plan unchanged; no source/test/count changes. End turn, no sleep/polling/wake loops. Root may handle independently steered small tasks.

## Research evidence retained

Initial Arena report/qualified roadmap: docs/trial/arena-strategic-advice-2026-11-15/{REPORT,ASSESSMENT}.md. Measurements show realpreamble25–44%, page/body dominates; serialDTO23–43ms incomplete.
Typed whole-owner research4b8430ca under complete-snapshot-capture-2026-11-15/: within-run branch equality useful; ROOT-ASSESSMENT documents old hyperref passbaseline drift and impossiblehash summary. Never repeat oldhashes.
Edited image/import researchfc90f8f0 under unread-suffix-snapshot-2026-11-16/: actualpostcapture edits4case/boundaryrows exact, immutablepassbaselines,10refusals, nonemptyimages/imports,2edits fromsnapshot. Root verified121manifestentries+56artifactsize/hashrows. Controlledfixturefreeze only, no generaldependencyproof.
PersistentSession foundation/repairedGO reports under persistent-session-{foundation,review-repairs}-2026-11-15/. Rootnotes archive contains alltaskids andsourceprovenance. Historical exploratory realSession4–12%slower, no speedclaim; don't infer speed by subtracting startup. No new benchmark needed until featurecoherent.

## Retained pins and storage

Genuine format /home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt,11326570B, SHAa527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea; never rebuild/overwrite.
Final actual snapshot helper /var/tmp/lrs-snapshot-core-2026-11-16/helpers/lrs_vm-libtest-snapshot-core,97416776B,SHA61dad554c1c75894200fc9f4cec75e98775e624c7965ebe74253a1333fecb53c,341namedtests. kpsehelper samefolder SHA56544a56f3e455365e574c191aaf2df9ff70868edf9da377887f1bd496ddbd32.
635fullsuite /var/tmp/lrs-snapshot-final-cargo-test-6.log. Rawproof /var/tmp/lrs-snapshot-evidence-2026-11-16; verifier requires explicitrawdir, notdefaultdocsTSVdir. IndependentUTC proof /var/tmp/review-snapshot-core-28599aa0/evidence/.
Reviewed prior ordinaryrelease /var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs-vm-release SHAba99a5d5c7581066ca336389a387e3edd6430087b647f8abcaa4af4f42866d8a;334test priorhelper samefolder SHA58be5a95a29ad46ba34ab85a56436e30dc3cb2102d1b6c196b37c1d053d16662.
Unreadresearch helper /var/tmp/latex-rs-snapshot-unread-frozen-2026-11-15/lrs_vm-libtest-unread SHA71fe049d31ce79a578c0fa394eebef3d744e2812647b5adb4b5db363e4c5fe1c.

Free1.73GiBlastcheck; NO builds before headroom. Canonical /var/tmp/hyperref-canonical-role-2026-11-15/target, serialCARGO_INCREMENTAL=0/jobs1/TMPDIR=/var/tmp. Stop BEFORE1.5GiB. Userauthorized redundantcache cleanup onlyafter no-writercheck; preserveALLsource/history/proofs/frozenhelpers/formats. Previoussix maintenance records in /var/tmp/latex-rs-cache-maintenance-*.json. Sixthreclaimed1087928177B in4inactiveoldtargets,171executables/formats hashesbefore/afterunchanged. Root may free more inactive rlib/rmeta, never retainedbinaries/format/evidence. Freezeactual libtest --list/hash beforetargetoverwrite; nonzerotestinventory required.

## Pricing guard — explicit user constraint

ActualUTC and these notes FIRST everyresume/paidlaunch. Paid OpenCodeGo DeepSeek NEVER Mon–Fri[01:00,04:00)or[06:00,10:00)UTC; stop5min early00:55/05:55. No quota/providerbypass. SMALL bounded opencode/deepseek-v4.1-flash-free allowedduringpause butscarce/noautomaticfallback.
One reused task scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be, enabled/bound managerc5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47, next2026-11-16T04:00:00Z (pause enforced00:55Z, no activepaidtasks). Atpause recoveractivepaidtaskids, task_cancel (NOTthreadinterrupt), preserveWIP UNVERIFIED; scheduleONE nextallowed04:00or10:00resume using sameguard. ResumeFIRST schedules nextpause andverifiesenabled/bound/future BEFOREpaidlaunch. Chain00:55→04→05:55→10→nextweekday00:55; Friday10→Monday00:55. Recalculateactualtimeiflate. Do not poll runningdelegates oraddwakeupwatchers. Completionnext=endturn. Codexreview/rootwork notsubjectpaidDSwindow.

## Publication/orchestration

No PR/main/master/historyrewrite; roottrialpushauthorized afterGO. Historypublication disabled without freshsnapshot/rehearsal/finaluserapproval. Actions remain disabled. AuthorPhilip Howard<161447541+philip-how@users.noreply.github.com>.
Use toolprepared isolatedworktree; no shell-createdchildworktree. Newreview is newdelegate_task, neverrestartfinishedthread. No extraorchestrator_capabilities call unlessprovidererror/usernamedproviderchange (alreadycalledinthismanagerthread). Given threadid readbeforeansweraboutit; linkthreadonlybyreturnedMarkdownlink. User wantsconciseupdates, notartifactdump. Every final answer selfcontained. Smallrootfixes direct; no delegates forthem. No skillcurrentlyapplied.
