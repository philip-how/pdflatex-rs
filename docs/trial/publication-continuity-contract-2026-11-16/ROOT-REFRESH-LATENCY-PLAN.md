# Measure accepted refresh cost and next-edit recovery

Acceptedsourcefc4cfa57/crates34e9563d/823passed0failed66ignored25sections/schema33,
wholefeature review+focused F1GO complete. This is RESEARCH/docs/evidence ONLY,
not sourceimplementation or another guard/lineage/promotion change.

## Question

On retained real2401.02010 warmaux, what does refreshing during a mandatory
 early-edit continuation cost, and what is the next late edit's measured benefit?
Also record time until requested page1 is shipped in VM, explicitly NOTrendered
preview/display latency. Do not infer latency from oldphase-sum measurements.

## Two matched persistent contexts

One independently initialized productioncontext perpath, same pinned source/
warmaux/profile, one originalrun/manualcountcap4 EndPreamble/10/20/25 +P0.
No production resets/deletions/mtime rewriting between publications, no oracle
outputs adopted. Fixedclock/FieldSensitive/continuity, sameformat, CPU3/serial/
warmcache. No source/main raw-utility or dependency exemptions.

Both receive ONE deterministic earlyproseedit, line178 classical→classic01 as
acceptedcorrectnesscase, and successive late line1520 variety→varie01...varie09.
Declare exactsource bytes/substitutions before execution, retain them, no tuning
if a refusal/auxchange occurs. Stop that context atfirst unexpected refusal or
mismatch, report typedreason/candidate path; don'tretry/reseed/settle/reset.

A: no refresh control. Earlyedit selects oldpreamble, pauses at requested page1
for diagnosticthen finishes/commits. Subsequentlateedits continue using original
pool; persistentearlyprefix means preamblefallback. No stage/promote.
B: explicit refresh. Earlyedit selects oldpreamble and, while initialderived
branch is stillpaused there, capture a STAGEDderived EndPreamble checkpoint.
Then commonrequestedpage1pause; continue10/20/25 andstage each, cap4 total,
finishcommit andpromote exactseal. Newpool shouldretain derivedpreamble+10/20/25.
Do not silentlyomitpreamble: it preserves a validfallback for a futureearlieredit.
If initialstagedpreamble legitimately refuses, record andstop, no new API or
workload adjustment. This is existing genericpaused-stage API, not newboundary.

Earlypassonepercontext is descriptive, not n7statistics. Recordactualsource/
request/head/generation/prefix/cursor/pagefacts andsetup costs separately.
Then2warmup+7measured successive late revisions percontext, sameindices,
counterbalance A/B order across editindices, retainallpairs/outliers/refusals.
Do NOTkeep strongold snapshot leases just for diagnostics through promotion;
the oldpool VMdestruction should occur normally and count in promotion time.
Extractscalar metadata orweakrefs instead, document anyleases intentionallykept.

Aftertimedlate sequence, optionalONEdescriptive second-earlyedit inB:
classic01→classic02 atsameearlyline. Expectderivedpreamblefallback stillusable,
but begin_staged mustrefuse unsupportedchainedg1 promotion. Thebranchmayfinish/
commitnormally exactoracle. No forcedgenerationreset orautomaticcleanpass.
Thisrow shouldsettle nextpriority for repeated-generation design, not implementit.

## Continuous wall boundary — avoid prior hidden gaps

Before each timededit, copy production PREPASS inputs/outputs into a separate
oracle stagingdir, with bytes+metadata preserved. Do NOTcompileoracle yet.
Then start ONEwalltimer: sourcewrite →explicitrequest→select(including every
admission)→instantiate→continue/progress/capture(ifBearly)→finish→commit→promote
(ifBearly). Stop timer after publication/promotion. Only APIwork, cheapInstant
phase taps and explicitlyINCLUDED output/terminalsnapshotdiagnostics inside.
No oraclecompile, fsinventorywalk/hashdump, evidencewrite or diagnosticpause
inside this interval; never report a phasesum as contiguous walltime.

For strict in-memory artifact proof, the existing test artifactgetter may be
called beforecommit; include its whole flush/copy cost in BOTH walltotal and a
separate diagnosticphase (terminalcopy likewise). Do not stop/subtracttimer or
hideits potentialcommitcachewarming. If using actualpublishedoutputs instead,
explicitlystate that proofboundary andverifycommittedpublishednames/hash/status;
never compare a stale precopied oracle PDF as ifordinarycompiled it.

Aftertimedcommit, main.tex is not an ownedoutput and cannot have been written
bycompiler: copy ACTUALjust-admitted current main bytes+metadata into the saved
prepassoraclecontext. All OTHERoracle files remain from the PREpublication
copy, NOTpostcommitoutputs. This reconstructs that pass's actualeditedinputs.
Assert sourcehashmatches admittedrequest and savedinputsnotchangedunexpectedly.
Runordinarycleanoracle there AFTERtiming, never touches production. Compare
candidatein-memory(ifcaptured), fullactualpublishedunion/bytes, terminal/status/
pages and oracleactualcommittedbytes. Useactualfreshcompiledoracle, notstale
files. Ordinarycleantotal may be measured with matchingdiagnosticboundary and
reported separately; it is sameprocessfreshSession, NOTfreshCLI/pdfTeX timing.

Measure requestedpage1pause offset fromwallstart on both earlypaths as
"page1 shipped in VM" plusactualpagecount. No previewimage/outputbytes emitted
atthatpoint, no visible/affected-page claim absent actual layoutmapping.
Phasebreakdown: sourcewrite/request/select/instantiate/continue/stagedcapture
perboundary/diagnosticartifactcopy/commitincludesVMdrop/promotionincludesoldpool
VMdrop. Reconcile wallsum/residual without excludingwork. Setup/P0/run-to-boundary/
originalcapture costsoutsideeditrows, noamortization hidden in primaryresult.

## Correctness / evidence

Perpassactualpre-input cleanoracle exact, stableauxmeasurednotassumed, distinct
PDFs, head/request/generation, write-throughinodes/currentworld/captureimmutability,
actualselectedpage25(B) vspreamble(A), no resets/retries/fallbacks/waivers.
Original/source/mainaliases/lookup/fullStat/scalar/read/range/import/runtime/
commit/receipt rules unchanged. One separateexternalaliasmutation refusalcontrol
is sufficient; don'trerun all historicalnegative suites. Drivertapson/off
onecaseoutputneutrality, no productionoptimization/representationchange.

Report earlyrefresh overhead descriptively andlate medians/min/max/pairs/raw
walltime/cumulativeearly-plus-followingedit cost. Confidence limited toonepaper/
host/workload, not statisticaluniversality/editorlatency. No publicAPI/perfexit/
pdfTeX/corpus/schema/format claim. Ifcontinuation/validation/promotiondrop dominates,
ranknextexperiment fromfacts. Chained-generation remainsunsupported; propose
futurecontract onlyifthisevidencewarrants, no codeauthorization fromthisslice.

Reuse oldselector-workload/repeatedpublication cfgtestdriver/helpers, adapting
ORACLEORDER and wallboundary correctly, notcopyingoldphase-sum bug. One temporary
cfgtestpatch only; restoreprotectedsource viaactualtrap/cleanprecheck. Unique
nonexistentOUT; neverdelete/overwrite anyoldproof/helper. Onefrozenreleasehelper/
actualtestlist/sourcepins, compactreport/raw/commands/proofs/selfexcludedmanifest
fresharchive verified. Commit ownisolateddocsbranch only, protectedsourceexactfc4.
No fullsuite/corpus/reference/formatbuild/source gate, children/models/Arena/
reviews/PR/maintrialpush/manager-or-rootplan edits.

Budget90–120min/cap150, absoluteSTOP22:45UTC2026-11-17 (earliercapwins), before
00:55pricingbuffer. FIRST taskbuild>=4GiB PLUSrealisticpeak/artifacts, later>=3GiB
PLUSallowance, actualpreflight EACHbuild/run/evidencestage, hardSTOPBEFORE1.5GiB.
Solecanonical /var/tmp/hyperref-canonical-role-2026-11-15/target serial
CARGO_INCREMENTAL0/-j1/TMPDIRvar/tmp, no competingbuild/timedagent/source changes.
Root twentiethcleanup NOWRITERS960896269B/490compilerfiles/157pinsunchanged,
free4975468544B (~4.63GiB); no oldsource/history/proofs/helpers/formatsremoved.
No ownerfloorreinterpretation/childcleanup: unsafeSTOP preserveWIP/handoffroot.
Rootowns SAME75b3pricingguard scheduling/cancel, verifybeforepaidlaunch.
