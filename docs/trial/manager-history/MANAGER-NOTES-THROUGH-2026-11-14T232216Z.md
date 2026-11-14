# Manager notes (handoff, 2026-11-13)

Direction lives in PLAN.md. Current state here; history/evidence in trial reports.

## Latest user direction — supersedes older pending-decision notes

User clarified2026-11-14: continue actual project while answering questions;
questions are steering, NOT a pause/cancellation. Answer briefly and resume
authorized engineering independently, respecting pricing guards.

2026-11-14: user explicitly accepts BOTH remaining corpus limitations:
(1) no need to reproduce confirmed reference bug14505, (2) inspection-budget
case08149 does not block progress. Exact wording and narrow scope recorded in
USER-ACCEPTED-CORPUS-LIMITATIONS-2026-11-14.md and PLAN scope amendment.
Report **106 verified full passes + one accepted compatibility limitation +
one accepted verification limitation**. Strict outcomes remain14505FAIL and
08149NOVERDICT; do NOT relabel108pass or claim literal100% parity. All108
compile/all292passaux match. Existing font6 deferral unchanged. NO blanket
waiver for other bugs/limits/regressions, no gate/harness/source changes.
Stop further allocator/glue-identity/physical-memory reproduction work for
14505; completed research retained. Those tasks are complete; do not launch
another observer/replay/design loop. Current active speed task is below.
Trial may proceed beyond this checkpoint with explicit limitations; next
independent work is PLAN speed/checkpoint readiness, grounded in current
reviewed engine554/0/25 and schema33, without repeating full108.

## Storage maintenance (user-authorized, 2026-11-14)

User reported nearly full storage and explicitly asked to clear old/unnecessary
stuff. Root had8.4GiB free, /tmp tmpfs100% full. Removed ONLY190 >=2h-old
inactive target/{debug,release}/incremental directories under latex-rs
worktrees and latex-rs-build-tmp; about62.17GiB regenerable compiler cache.
Active t3-431161b2-573b2cf0938416d3 checkout/targets entirely excluded. No
source/worktree/history/deps/library/testbinary/release/format/evidence deletion.
Relocated /tmp/opencode,/tmp/m1rev,/tmp/review-m38-rereview into
/home/philip/.cache/latex-rs-tmp-archive-2026-11-14/; kept SAME original paths
as symlinks. Verified every copied regular file SHA256/size/mode/mtime and
symlink target before removing old copies, plus source unchanged duringcopy.
No process cwd/executable/open-file under these retired trees at preflight.
Maintenance manifests: /home/philip/.cache/latex-rs-storage-maintenance-2026-11-14/
(incremental-candidates/removed.json, relocations and per-tree manifestJSON).
Final root68GiB free; /tmp2.1GiB free,37%used. Active engineer notified to
exclude maintenance-overlap benchmark samples and resume afterward.
Continue TMPDIR=/var/tmp. New build targets should normally use
CARGO_INCREMENTAL=0; avoid redundant full targets/profile builds. Keep
retained executable/test/library artifacts and evidence. Old incremental
caches rebuild if needed; their deletion does not invalidate existing binaries.

## Pricing boundary and active work

COMPLETED speed baseline (launched 2026-11-14T01:55Z):
node:delegated-task:command%3Amcp%3A3ee62d96-fdf0-4462-b3cd-6719bf94161c%3Adelegate-task%3A52837048-866a-4bf4-a6fc-c6d337ff8033
One paid DeepSeek test engineer, no other agents/reviews. Current release
performance baseline only, base431f458/runtime40c362d; one optimized -j1
build isolated from all retained targets, genuine33 a527f09a format reused.
Six fixed historical fixtures with current engines, alternating paired fresh
processes, medians/MAD/CPU/RSS; correctness outside timed samples. Up to two
real cases if practical, explicitly converged-aux one-pass measurements.
Warm filesystem cache, matched flags/no-shell-escape, CPU affinity/load records;
no host tuning. At most one separate post-timing profile if practical; read-only
checkpoint API inventory, no incremental support assumed from format loading.
No optimization/source/format/harness/guard changes yet, no broad corpus or
suite repetition. 35–50min budget, cap60, five-minute setup checkpoint. Disk
about12GiB free at launch; no retained-evidence cleanup or /tmp-heavy build.
Pause enabled/bound/nextMonday00:55 verified BEFORE paid launch; HARD STOP
2026-11-16T00:55:00Z in brief. Completion wakes/no polling. No new waiver.

UTC checked 2026-11-14T04:14:12Z, Saturday paid window OPEN. One-time pause
scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be reverified enabled=true,
boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47,
nextRunAt=2026-11-16T00:55:00.000Z (Monday). Paid OpenCode Go DeepSeek
NEVER Mon–Fri [01:00,04:00) or [06:00,10:00) UTC; stop five minutes early.
Before paid launch check actual UTC/notes and enabled/bound/future pause.
Every brief includes the hard stop. At pause enumerate paid children,
recover taskIds and task_cancel (NEVER thread interrupt); preserve/push WIP
as UNVERIFIED yourself, with no paid checkpoint or provider bypass.
Reuse this task for ONE-TIME next future allowed 04:00/10:00 resume in THIS
manager thread. Weekday chain 00:55 pause → 04 resume → 05:55 pause → 10
resume → next weekday 00:55; Friday 10 → Monday 00:55. SMALL bounded
opencode/deepseek-v4.1-flash-free jobs allowed during paid pauses; scarce
quota, no automatic fallback. DeepSeek engineering/routine verification;
one batched Sol HIGH review per coherent source delta. No running-task polls.

Batched review 176cff8a COMPLETE GO for exact f1bad165414a2a4854a28535ef4960cef9ea6ffb
(tested 40c362dcedc909ba855301cf47204d2af090aecc), report
/var/tmp/review-middle-type1-f1bad16/REVIEW.md. Both features received their
first source review. Independent oracle/persistence/binary-boundary controls
and retained paper/aux comparisons passed; supplied suite/evidence verified.
Only D1/P3 documentation finding: complete font descriptors differ in
inherited /StemV. Manager corrected the report to exact program bytes plus
tested descriptor name/bbox/CharSet profile, with no engine/gate change.

Reviewed middle+RD union merged --no-ff as 31058ec. Staged engine/tests/
harness/scripts/Cargo/vendor equal the exact reviewed candidate; manager
notes/PLAN preserved. Source tests remain the supplied verified union:
554 passed / 0 failed / 25 ignored; no redundant full-suite rerun. Python
harness remains 71 passed / 1 skipped. Schema 33 unchanged. No active review
or engineer at merge; next authorized work is ONE current-engine all-108
readiness campaign, keeping all failures and no-verdict cases in accounting.
PLAN exit is 100% gate-level on the declared corpus of at least 100, NOT
100 passing documents cherry-picked from 108. Font-six deferral ONLY font-six;
14505 RED and 08149 NOVERDICT are not waived. No parity/performance claim.

Current retained union binary (not rebuilt/overwritten):
/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm
64312352 B SHA256 fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c.
Current genuine schema-33 middle format:
/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
11326570 B SHA256 a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea.
Old a147 format still loads with middle undefined; no primitive injection.
Union verifier 925c54f9 completed f1bad16 on t3/integrate-middle-type1-features.
Math/nodes/print files equal middle 0cbe67a; subsetter equals RD 81547c8;
shared tests additive, no dropped oracle or ignored RED. Full suite 554/0/25;
ignored middle probes 2/2, RD real-font PDF 1/1. Actual fresh 01700 28 pages /
2 passes and 02010 27 pages / 3 passes: strict gate + target + all 55 suffix
presence flags / 7 actual auxiliary byte pairs exact; zero errors/tools.
Verified 83 raw hashes and 7 compact entries (compact paths from docs/trial).
Raw middle-type1-union-2026-11-13 manifest SHA256
bf4e46191a87e6ef4652a575735d8007f10b217e8ce81ce2231652d7a901e8e3;
full suite log SHA256 30bc79af9c25d5c2b74b370335425f79c47685b1cbf0b623412432872b37f51e.
Report MIDDLE-TYPE1-UNION-2026-11-13.md. Historical worker handoffs below
were superseded by this source review and merge; retain their original scope.

COMPLETED paid test task (launched 2026-11-13T23:22Z, finished 2026-11-14T00:23Z):
node:delegated-task:command%3Amcp%3A046ba8d9-7c40-48cc-96c4-88d5e21a489b%3Adelegate-task%3Afccbf1fd-e609-4255-b897-f687f66fe841
One current-reviewed-engine all-108 readiness campaign; base 0d9914f,
engine f1bad16/40c362d, retained fbd86fda binary + a527f09a format. Exactly
108 inventory locked before outcomes; keep compile-fix labels, no corpus
shrinking. All locked native passes, every auxiliary suffix/actual byte pair,
strict unchanged comparer. Generated bbl only AFTER its producing pass.
Missing old intermediate reference bytes: narrowly rehydrate in NEW cache
with pinned source/oracle/schedule and verify old locks, or report evidence
blocked. Never borrow final aux as intermediate. Budget 60–75 min, cap 90;
five-minute setup checkpoint; HARD STOP Monday 2026-11-16T00:55Z in brief.
No builds, suite repetition, production fixes, source/harness/gate changes,
subagents/reviews/PRs or main push; own report/helper/results feature only.
Result 48005b7 merged as 26a7b33: 106/108 full gate+target+all-pass aux,
107/108 target, 108/108 auxiliary. 292 passes / 2,466 pages, 108 valid PDFs,
zero engine errors/external tools. 106 unmodified + 2 compile-fix variants.
38 missing-intermediate-reference-byte cases rehydrated in NEW cache with
retained final PDF/hash/locked pass evidence exact; 70 retained directly.
First loop shell-timeout after104; reused completed records, six deliberate
fresh reruns for report-local warning/source-hash status corrections disclosed.
Manager verified all6,812 raw hashes +9 compact entries, and independently
re-read all716 actual auxiliary file byte pairs/292 passes/3,212 flags exact.
Committed distilled raw-manifest pointer corrected to final306941c0 digest;
raw results' earlier self-reference digest preserved, all external hashes valid.
Known14505 gate RED (link/table.8) and08149 NOVERDICT (genuine form budget)
remain; PLAN 100% declared-corpus exit NOT MET. No new waiver/parity claim.
No active test/review after completion. Next bounded work: directly measure
full-paper table.8 source destination words and trace reduced allocation
producers using retained matching reference/debug machinery; no guessed
constants, no assumed full allocator rewrite, no source exception.

COMPLETED paid research task (2026-11-14T00:30–00:53Z):
node:delegated-task:command%3Amcp%3A3ee62d96-fdf0-4462-b3cd-6719bf94161c%3Adelegate-task%3Ad633fc0d-63ad-49ba-9807-b28a0001a368
Bounded 25–35min/cap40 destination physical-word provenance. Reuse matching
reference/debug build and audit scripts; one full-paper debug capture of
actual table.8 constructor/copy/do_dest words/cursor/bounds/CTM and validate
against retained oracle; reduced watchpoint/allocation producer plus one
perturbation. Propose minimal safe physical-shadow experiment from measured
facts, not constants/full-allocator assumptions. Report/repro only; no engine,
harness/gate/source/format change or acceptance waiver. If setup >5–8min
blocked, record blocker and prioritize reduced provenance; no big build.
Actual UTC00:29:24 Saturday open, Monday00:55 pause reverified enabled/bound/
nextRunAt BEFORE launch, hard stop in brief. Full108 done; no broad repetition.

Middleworker8baa1be6 COMPLETE0cbe67a9262da5c1588a8a9db3d9f31260e00fab
origin/t3/etex-middle-delimiters, UNMERGEDnotreviewed. Genuineleft_right/
MIDDLE_NOAD1, fin_mlist/delim_ptr fractionplacement, style/classhandling,
meaning/printing/boundedrecovery. SemanticNestdelim_ptr serdeSKIPPEDruntime
push/pop, existingnoadsubtype reused, schema33unchanged claimed(needsHIGH
snapshot/load/sourcecontract scrutiny). Oldformatloads middleundefined.
Supplied550/0/25 (549+unit,+2ignoredrealformat); new2gatedtraces/nested/
multiple/invisiblemiddles/styles/fractions/operators/errors. RealbraketSet
fixtureusesmiddleNOTvrulefallback strictPDF/fontpass. Actual02010pristine
3pass27pages0errors/PDF+fontgatepass, savedpass1/2/3.aux; unionmustcaptureALL
suffixbytes/schedule notonlyauxhashes beforefullacceptanceclaim.
Actual01700onepassnoTeXerrors/pass1aux-outreferenceequal, separateType1fatal
persists/noPDF/notpass; full2passdeferreduntilreviewedunion.
Binary ~/.cache/latex-rs-build-tmp/etex-middle-target/debug/lrs-vm
SHAc746f0dbdbf1bde6d0003164392dbaccbb4ca56b0751c7c9450b1442281f3620.
Freshgenuine33format ~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
11326570B SHAa527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea,
knownformatdump-tailonlydiff. Parentverified61rawhashes+binaryformat,
selfexcludedmanifeste843a7186582da79b686e4b34609e159ae7c8f36332d94d0eabdeba8984e9725.
Report ETEX-MIDDLE-DELIMITERS-2026-11-13.md. No sourceGOortrialmerge yet.

RDworkerdc5868c3 COMPLETE81547c8ebf3b2c1740e1ad172311aca38099a4a7,
code42f42ce, origin/t3/fix-type1-rd-separator UNREVIEWED/unmerged. Narrow
parse_entry_rest consumesONEspace/tabseparatorafterRD/-|thenpayloadexact,
checkedlengthaddition/missingtokenseparator/truncation/overflowtypederrors.
No math/dump/format/stackvalidation/subset/embeddingpolicy edits.
Supplied553/0/23 (549+3units+1PDF), all5realglyphsbaselineRED/fixedexit0,
combinedoracle fontprograms/descriptors/CharSets byteequal +PDF/fontgatespass.
Middle-freegenuineformatpairstrictpass, no full01700rerun untilunion.
Parentverified35rawhashes+16supportentries, rawtype1-rd-separator-2026-11-13/
manifest47d9a440becf20313c9e89fa04ccd461a8e112bb459b61662f5986ecd23b130f.
Report TYPE1-RD-SEPARATOR-2026-11-13.md. No formatrebuild/versionchange.
After reviewed union lands, consider ONE consolidated all-108 current-engine
readiness checkpoint, without cherry-picking or waivers. PLAN.md's corpus
exit requires 100% gate-level on a corpus of at least 100 documents; merely
passing 100 of 108 would NOT satisfy it. Historical batches alone are not
current acceptance; 14505 RED and 08149 no-verdict remain unresolved and must
stay in the declared accounting. Do not silently shrink the corpus to pass.

Fontdiagnosis0e89a86e COMPLETE01e9e048 mergedfb480ed report/reproONLY.
Parentverified31rawhashes+14supporthashes/sourceunchanged; originalTeXlogs
whitespacepreservedbyteexact(excludedONLYfromgittextwhitespacecheck).
Report STAGE7-FONT-RESIDUAL-DIAGNOSIS-2026-11-13.md/rawstage7-font-residual-
diagnosis-2026-11-13/manifest46ecb93c793a5326ec7752db95a3de804586fe72574c5e9db43e55bb8c1370a2.
01700ROOTseparatefrommiddle:xyatip10.pfb d124 /d12478RD SPACE SPACE H0B...
firstspaceSEPARATORsecondENCRYPTED0x20. Nativeparse_entry_rest skipsallspaces,
corruptsvalid77 8b0d(hsbw) into10numbers+04vmoveto/exactfatal. Sourcewritet1
402–441/960–1005 retainsallcslenpayloadbytes. Validmiddle-freepairrefexit0/
nativeexit1fatal. Alsoxybsql10d124/xybtip10d124/xydash10a116/sfti1200divorced
affected, genericboundaryrule notsinglefont. Newfixworkerabove.
02010ROOTmiddle/braketfallback, NOToutline-rewrite:39/39commonCMEX10glyphs/
Subrclosuresbyteequal,CMEX8equal. Referenceextra vextendsingle41uses/native0;
CMSY10bar36/native23. braket.sty81–88 fallbackmid@vertical=1mu+vrule+1mu
whenmiddleabsent, centereddisplay+0.797bp scalar. SentFACTUALsteeringmid-turn
toactivemiddleworker8baa1be6 (no progresspoll/newreview/replacement): addreal
braketSetcontrol andifbudgetactual02010pristine3pass27p; don'timportfontfix.
Full0170028p2passreplaydeferreduntilbothsourcefixesreviewed/integrated; may
batchonecoherentHIGHreviewafterverifiedunion. No acceptanceclaimednow.

05280engineerb9eb17ed COMPLETEec21336bc52c163ce1ed4f9271e8325dcc689249,
tested520826cf4a3eb9a7ce492254ced3c2ae426aef4e, origin/t3/generic-bibliography-linebreak.
Measuredroot: T1closingquoteligaturefollowedNORMALkern64155sp subtype0, then
glue. Oldlegal=false/no try_break inEITHERpass. WEB25602–25609 thirdclause
type(prev)=kern &&subtype!=explicit omitted. Genericglue_break_legal addsit,
first2clauses/explicitkernownpath/autobreakingunchanged. Fixedsameglue b0 under
pretolerance100/reftrace@via@@0b0p0d100. No width/tolerance/metric/writerfix.
Unit+newformatgated2ignoredrealoracle/neighbour, supplied549/0/23 (548+1unit,
2additionalignored), separateignoredrun2/2passed. Schema33/formatunchanged.
ActualONE05280fresh20p2passes gate+target+22suffixflags/4presentauxfilepairs
exact,0errors/tools, finalPDF3f555a91f1876b1f5937e4ce24c209dee124c895717d053543d559cb80dba781.
Fixedbinary ~/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm
SHAcaf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9.
Report BIBLIOGRAPHY-LINEBREAK-05280-2026-11-13.md, rawbibliography-linebreak-
05280-2026-11-13/36selfexcludedmanifestb7fe6d21e30b8fa765d38b1cf53273d39cae1b65be326b4a27de2a6364642a49.
Parentverified36raw+6committedhashes, no sourceGO yet. UNMERGEDpendingHIGH.

HIGH0af702c6 GOec21336 /var/tmp/review-ec21336/REVIEW.md: focusedunit+2ignored
tests/18freshoraclecontrols/15freshPDFpairs+retainedpapercompare pass; source
thirdclause/explicitkern/autobreaking directlyconfirmed, no newregression.
Merged5b8d6b4 withENTIREengine/test/scripts/bench/vendor/Cargo BYTEIDENTICAL
to reviewedcandidate/tested520826c; notes/PLANpreserved; no newsuite needed.
Review notedoriginalpass1auxbytesnotpersisted, onlyhashrecords. Managerclosed
withONEfresh20page2passsource-onlyreplay;ALL22suffixflags/4presentfilepairs
byte/hash exact, strictgate+targetpass,0errors/tools, same3f555a91...PDF.
Proof docs/trial/linebreak-05280-aux-proof-2026-11-13/ andnewHOMEcachematching
name; originalhistoricalproofnotrewritten. Source/harnessunchanged.
549binary ~/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm
SHAcaf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9.
Format33a14707ec... unchanged. Python71pass1skip unchanged. Currentcorpusnot
freshcombined89/100;08149stillnoverdict/14505RED/font6knownscopeonly.

Nestedtask75d0e99b COMPLETE96d978c docs/reprosONLY merged604411d; engine/
harness/format/schema unchanged. Parentverified386rawhashes+7reportlocalhashes.
Report NESTED-TRANSFORM-DESTINATION-2026-11-13.md, rawnested-transform-
destination-2026-11-13/manifestfb2d01a99aca49a29d16d6fc4b939ac215bb2100bfb9264c1953bdb7ae24ddc7.
Engineerdiagnosis (independentauditconfirmedwithcorrectionsbelow): non-FITRxyz scanner leaveswidth/
height/depthuninitialized; active-matrixdo_dest readsstale livewords. Twinxyz
atSAMEcursor differreferencebutnativeequal; explicitfitr+saveposmatch. Old
rotationcontrolmatchedallocationluck, hyperrefperturbationchangesreference.
Actual548baseline14505stillonlytable.8XYZdiff,51streams/335destinations one
diff,ALL3passauxexact,target/rasterexact. Ydelta4080.697bp~2^28sp inferredfrom
coordinates, NOTdirectmemmeasurement. Claimfullallocatoremurequirednotyet
established; no constants/geometryguess/gatewaiver. ReportsretainREDnotpass.

Auditcba5fcce COMPLETE /var/tmp/nested-dest-audit-96d978c/AUDIT.md CONFIRMS
liveuninitialized-for-node dimensions+reducedcausality; checkedcopy/flush/
shipoutlifetime. DirectreduceddebugGDBrawtable.1 width+268435455=max_halfword,
NOTpointerNULL(-268435455)orrunningNULL_FLAG(-1073741824). FullpaperwordsNOT
directlymeasured. Scratchprocesszeroingdimensions makesreducedXYZmatchnative.
Nativezeropointpolicy NOTnormativecompatibilitywaiver; fullallocatoremu
necessity/universalmatrixcorrectness NOTproved. FourcompleteFITR/nestedmatrix
controls match, boundedonly. Engineerhelperonlyreadfirst2coords, auditreadsall4.
Managercorrectedreportandfixture in e7059e6, historic96d978creport/rawpreserved.
Originaltwinhadundefinedspsaveonfinalauxreread/exit1 BOTHafterPDFwritten;
correctedcallbackbeforeenddocument auditedexit0/mismatchretained, manager
independentlyfreshpairedsamecorrectedinput BOTHexit0/refp1!=p2/nativep1==p2,
proof /var/tmp/nested-dest-manager-corrected-pair/results.json. Manifestupdated.
Nextifcompatibilityengineeringresumed: capturefullpapertable.8constructor/
copy/do_destwords+effectiveCTM/parentbounds/cursor; reducedallocationwatchpoint
forpositiveflagproducer; boundedsafeRustphysicalstateshadow beforeassuming
fullallocatorrewrite. No hardcode/sentinelguess/gatewaiver. KeepREDwhile
independentcorpusbreadthprogresses; no userdecision requiredtokeepitRED.

Rasterworker64004f13 COMPLETE46d39aae29f01645004b894de8e40b58c1fbc8b5
origin/t3/isolate-raster-inspection-state (base6c81eb9). FreshUNINSPECTED
render_a/render_b dedicatedhandles isolateMuPDFper-documentcache fromsemantic
inspection; nosemanticcall/guard/tolerance/imagehash/dependencychange.
SelfcontainedindexedRGB3imagefixture baselinefalse17640pixels; fixedself/
repack/swap/repeated/inspectionorder0diff, genuinechangedpixel10574FAIL,
Interpolate semanticnegativeFAIL. Python72run=71pass1skip supplied.
Actualretained14425PDFpair unchangedpubliccompare5/5gate+target/rasterexact;
baselineold16420p4failure reproduced. This isOLD541PDFartifactcomparison,
notnew542enginepapercompile; pilot3/3auxproof unchanged. Parentverified33raw
hashes and2committedreportlocalmanifestentries (relativecwd, notreporoot).
Rawpdf-raster-state-isolation-2026-11-13/manifestSHA
75bbb3a02c09d66bf4377a373a58991c0523c6038312a9d9e31755ee39fe4ea0.
Report PDF-RASTER-STATE-ISOLATION-2026-11-13.md. HIGHf6b2372f GO46d39aa,
/home/philip/.cache/latex-rs-build-tmp/raster-review-46d39aa/REVIEW.md:
newtests/order/isolation/pixelnegative/missingpages/handlecleanup/retainedCLI
independentlypass; supplied71pass1skipverified. Mergedb88bcaf withENTIREbench
treeexactcandidate, engine/managerfilesunchanged. ManagerfixedP3commandsstderr
capture2>&1/manifest andretained541sourcewording onlyin761941d; bash-npasses,
no suite repeat fordocs. CurrentPython71pass1skip; Rust542unchanged.

Fontattrengineer5b5dfa4d COMPLETEf784f780a86e2851fc038b62c487786b1291d3d8
origin/t3/pdftex-font-attributes-cmap-mappings, testedf148056/docs-onlydelta.
OriginalNO-GO repaired/rechecked/mergedbelow. Genuinepdffontattr+pdfnobuiltintounicode, rawattrs/
aliasmerge/customToUnicodeafterbuiltin/sourcegroupbehavior/runtime-loadreset,
schema33unchanged; native45nobuiltin preservespartokenname44. Review mustcheck
actualpersistedprimitivechr/aliascompatibility (reportclaimsnotstored; verify).
Supplied547/0/21,2newtraces/2pPDFfixture, freshgenuine33format11326528B SHA
a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224.
Actual14493fresh3passes10pages gate+target+ALLauxexact/0errors, source-ownedbbl
6381B, candidatePDF8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f.
Parentverified95rawhashes+3committedmanifestentries, notfreshsourceGO yet.
Report PDF-FONT-ATTRIBUTES-2026-11-13.md, rawpdf-font-attributes-2026-11-13/
manifestSHA23eecb4f5cf4550539916253c5e374c3853ebcef109a10a19b12d5667978489a.

HIGH0e12ef55 NO-GOf784f780 oneP2 E1 /var/tmp/review-f784f78/REVIEW.md:
auto-expandedsizeB usedonlythroughvariants whileother sizeAownsresource;
native marks onlyvariantused, skipsB'sattrs/CMap in finalascendingmerge.
Sourcepdf_init_font16126-16135 recursivelyinitializesbase/pdf_use_font16097-
16104marksused. Entirelyunusedsame-namefontMUSTremainexcluded. Otherfeature/
format/aliasdispatch/controlchecks pass; notfont6waiver.
Manager repairedSMALLfinding directly perworkflow (noimplementationdelegate):
feature t3/fix-expanded-base-font-attributes code dbb4afebaa06c7d22e053d8d6b73d70504eaf83e,
docshead2708ae91cd8e1465cac1f4d4bff5341e3c68c1c2 pushedorigin/clean.
pdf_font_for marksresolvedauto-basechainused AFTERsuccessfulphysicaluse.
Permanentm3x-fontattr-expanded-base fixture/oracle testsactualOT1CMap+rawattr/
nonzeroTm/sharedresource/unused14ptaliasexcluded. BaselineoldreleaseRED,
fourreviewerprobes auto/auto-cmap/unexpanded/unused matchbothPDF/fontgates.
Onefullsuite548/0/21/22groups, log /var/tmp/fontattr-base-fix-proof/full-suite.log
SHA4e72c150f453f7942d9ce6f5a29f18a08fa75fef5bd048a48941fa7e388b1542.
Newdebugbinary ~/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm
SHAfc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af.
Existingfreshfontattrformat a14707ec... reused/no rebuild; oldbinarypreserved.
New14493replay ONEcase3passes10pages gate+target+33suffixflags/9presentbyte
pairs exact,0errors/tools; PDF8efeabda... unchanged. Rawhelperintakecounters
selected20/BibTeX5 not replaycounts; reportexplicitonecase only.
Proof /var/tmp/fontattr-base-fix-proof/36selfexcludedmanifestb5aef75b9889eeba9d9738b53635d231cb988643e00fe7353943e0ea49185e34.
Replay ~/.cache/latex-rs-build-tmp/fontattr-base-repair-2026-11-13/replay-14493/
61selfexcludedmanifest44ad94335ac6a24d2e12bd1ad5e71589260af021c4100ca082d08f8d0c3d65ee.
Report docs/trial/fontattr-expanded-base-repair-2026-11-13/REPORT.md infeature.
CorrectedD1persistedmodifiercomments/report andD2SHA-256label. UNMERGEDpending
focusedHIGHrecheck nowGO andmerged as recordedbelow; no parity/full76 claim.

HIGH62635ce5 GOexact2708ae91, /var/tmp/review-2708ae9/REVIEW.md:
newtest/4originalprobes/freshfixturelateattrs/conflictloadorders independently
pass, oldbinaryRED. Supplied548suite/36raw/61replay/33suffix+9bytepairs checked.
Mergedtrialeda34a8, ENTIREengine/test/Cargo/vendor/scripts tree byteidentical
to reviewed2708ae91/testeddbb4afe; mainbench/rasterisolationbytepreserved and
managerfilesunchanged. No extra fullsuite/review for exactdisjointmerge.
GeneratedoraclePDFwhitespaceexcludedONLYfromgittextwhitespacecheck; oracle
bytes preservedexact, no content/gate edit. Recomparedsame14493PDFviaMERGED
publiccomparer gate+target PASS at /var/tmp/fontattr-merged-harness-14493/.
Notnewenginecompile/corpusproof, source+binary exactretained548 above.

## Current merged engine / retained artifacts

Currenttrial5b8d6b4 exactreviewedec21336/tested520826c: Rust549/0/23,
Python71pass1skip/schema33, sourceartifactandfreshauxproofabove. Currentbinary
bibline-05280-target/debug/lrs-vm SHAcaf5fe6e..., currentgenuine33format
pdf-font-attributes-2026-11-13/pdflatex.lfmt SHAa14707ec... (paths below).

Trialeda34a8 mergesreviewed2708ae91/testeddbb4afe: Rust548/0/21,
schema33unchanged; Python71passed1skip (reviewedb88bcaf). Bothfontprimitives
andexpanded-onlybaseattrs/CMaprepair inmain. Actual14493onepaper3passes10p
ALLaux/strictgate+target proof andfournewregressioncontrols above. No full76.
Current548binary DONOToverwrite:
/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm
SHAfc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af.
Currentgenuine33format (newnames defined):
/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt
11326528B SHAa14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224.
Older33c68stillloads butnewnamesabsent(sourceoldformatcharacteristic), no fake
newprimitiveinjection. Olderretainedbinary/formatpaths belowarehistorical.

Trialb121af8 merges exactverified735b788/tested586e3a4: schema33,
full542passed0failed21ignored (541+reviewedhpackunit), Python unchanged.
Parent verified328rawhashes/6committedmanifestentries/binaryformat/suite22
groups and ENTIREstagedengine/test/bench/vendor/Cargo tree byteidentical to
testedunion, managernotes/PLANpreserved. No extra suite/review needed.
Corrected14140/13962/14508/14162 all4gate+target+ALL11passaux exact,126pages,
0errors. Independentparent bytecomparison35presentfilepairs, all121suffix
presence checks retained.14140 pass1NOgeneratedbbl/50pages/aux63728922...;
lockedbbl installedAFTERpass1, fixingreviewE1. Oldbadruns explicitlyhistorical.
Report HPACK-CURRENT-ENGINE-UNION-2026-11-13.md/raw /var/tmp/hpack-union-2026-11-13/.
Raw328selfexcluded SHA c4a16f5596a1325911769cd2e5b57f8a6f858cc33efaa17af49e4afa6cbb35c3.

Trial4ed9679 mergesexactreviewed8aff613 onruntimeb7a3036: schema33,
full541passed0failed21ignored (540+predisplaysizeunit), priorPython69pass1skip.
HIGH77a1baca GO /home/philip/.cache/latex-rs-build-tmp/review-8aff6133/REVIEW.md:
11freshcontrols match, boththresholdcasesREDbaseline/GREENcandidate,
117rawartifacts/7committedmanifestentriesverified, supplied541suiteinspected.
Parentverified117rawhashes/reviewedbinary/exactengine-testtreebeforemerge.
Vertical14162 now26p/2passes gate+target+ALLauxPASS, no schema/format change.
Priorf604c63 mergesverified2a17bb8/testedb7a3036 writer540suite below.
Parentverified412rawhashes/committedmanifest/binaryformat/allengine+testtree
exacttotestedunion. 5papers168pages16passes strictgate+target+ALLaux pass
(14032/14492/14514+bothTufte); 0errors. No additional source review/suite needed
for exactmerge. Report tj-schema33-union-2026-11-13/REPORT-2026-11-13.md. Reviewedletterspacing
andchar-infoidentity/VFlocalpropagation +reviewedlastnodetype preservedexact.
Parentverified217rawartifacthashes/committedmanifest/finalbinary+format and
stagedsource/test byteidentity; no extra suite/review needed for exactmerge.
Report letterspacing-schema33-union-2026-11-13/REPORT-2026-11-13.md.
Tuftehandout5p/book42p/1446830p ALLgate+target+9/9EVERYaux snapshotspass,
77pages/0errors. Font6ignoredRED retained; no whole49/fullparityclaim.
Strictcomparer e7ab953 unchanged500000/depth/allvalues; no gateweakening.
Currentbinary(DONOToverwrite):
/home/philip/.t3/worktrees/latex-rs/t3-9386e1db/target/debug/lrs-vm
SHA8d571c2b2e85f9439883a5347a7e3c5919a89f6dcd3d60c21368a963f83ffea3.
Retained541binary:
/home/philip/.t3/worktrees/latex-rs/t3-c82afa97/target/debug/lrs-vm
SHA252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18.
Retained540binary t3-4570e39a/target/debug/lrs-vm
SHA5b9982ef420c0ee0c5b089c7605b5c88998bbdfa31f7b9aee4c9ff57af65d692.
Retained538pilotbinary t3-2ccfddca/target/debug/lrs-vm
SHA5fc6f50623c83b6a7fe3966fbfd1eaa62373d6f179219f97daffb479797bedd4.
Genuine33format:
/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
11326404B SHAc68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96.
Oldschema32formatsrejecttyped, no fake migration; rebuildneededforoldformats.
Retained523binary /var/tmp/lrs-diag-target/debug/lrs-vm
SHA856f4031a5a89fe483dfc20f53632a32d742b70efae81c3507f3ddc50a0235ca.
Retained32format /home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
SHA32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d.
Oracle ~/.TinyTeX/bin/x86_64-linux/pdftex1.40.29/TL2026
SHA2561c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b.
CanonicalWEB /home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web
SHA256a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6.
Matchingofficialsource/build /home/philip/.cache/latex-rs-font6-ref/.
HOMEbuild/artifactcaches, jobs1, TMPDIR=/var/tmp (GSAppArmor HOMEtempissue),
notnearlyfull/tmp. No securitysetting changes or retainedbinary overwrites.

## Last-node fix / evidence scope

14468 engineer92f6e635 found lastnodetype native-1 vsreference1 afterpagebuilder
processedhlist. HyperrefHy@SaveLastskip nativeemitsnobreak afteranchor,
blockingsectiongluebreak untilafterheading; immediatecreflabelcaptures27
not28. Deferredordinarylabelshipoutpage28both, explainingPDFexact/auxonly.
Patchupdatespagebuildercache/useemptyexternalVMODEfallback/mode0-1/current
listpriority/type+1clamp15/freshpage+loadscrubreset. No schemachange.
HIGHdd3a8bc4 GO435ed21: newtest+8freshcases68observations match, genuine32load
works. /var/tmp/lrs-review-435ed21/REVIEW.md. Parentverified5stagedsource/test
pathsbyte-identical; full523/0/21 logSHAc255dd22d8c15595ca0305f3030c08af14915f1e066149fb0db19f5f97e2f149.
Fresh523engine replay9209af74 COMPLETE03ac90a merged059e6e9 CLOSED14468
ALLintermediatesidecarproof: 3/3 .aux/.bbl/.outbytes/hash/presenceexact,
source-onlystart andlocked8056Bexternalbbl beforeeachsnapshot. Parentverified
467rawhashes/8repoartifacts; rawmanifest792fdb7dbb418b1ecdfeb737407131d2b11ad461f38f25b7d4a753a9be331cf9.
Report STAGE3-LASTNODETYPE-RECHECK-2026-11-13.md; rawHOMEcache/
corpus-stage3-lastnode-recheck-2026-11-13/. Fivecases/18passes/196pages:
14468 gate+target+3/3ALLauxPASS;14511 gate+target+4/4ALLauxPASS;
14492 gate+4/4auxPASS buttargetTJgroupingp4;14514 gate+3/3auxPASS buttarget
TJgroupingp2;14140 samefourp25glyphorigins-0.010925bp/rasterexact, gate+target
FAIL/4/4auxPASS. All5clean/valid;2/5FULLpasses, no fresh49corpusclaim.

## Letterspacing corrections reviewed and merged

Original4d077df/t3/tufte-letterspacing-tagcode(runtime712a243) supplied529/0/21,
Tuftehandout5p/book42p gate+target+6/6ALLaux exact. Freshformat32 11326232B
SHAed02ff8361cf5326418ee58df20fc6fa35bd9668e0a9e009c8ef31b0c04c28cc.
HIGH4176fbd1 NO-GO /var/tmp/lrs-review-4d077df/REVIEW.md:
1 tagcode mutationdoesnotpropagate across persistentchar_base aliases from
  auto_expand_font, evenafterdump/load; actualffiwidth differs. Requireexplicit
  sourcecharacter-info identity; freshTFM/letterspacedfonts remainindependent.
2 sourcevf_expand_local_fonts missingwhenpdffontexpand calledonalreadyvirtual
  letterspacedfont; ordinary52ptparagraphdiesmissingcmr10-14 vsreferencePDF.
Engineer99f4f4a6 COMPLETE8011d0ed24e297d645a9e68ce769732179f1f738 on
origin/t3/fix-letterspace-font-identity, codec51f70a; supplied537/0/21.
CharInfoStoredeepClone/explicitauto-share; FormatState.font_char_aliases
ownerIDs preserveidentity, typedvalidation, schema33rejectsolderheaders.
VF-localparamsrecursivepropagation fixesauto-min/paragraph controls. Exact
originalrepros matchoracle BOTHaliasdirections andnonunitTm/onephysicalface.
Freshgenuine33format /home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
11326404B SHAc68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96.
Candidatebinary /home/philip/.t3/worktrees/latex-rs/t3-985f5ebc/target/debug/lrs-vm
SHA5607e965839714060cb93e17895545c211c80bb463c7fe3a4bfdbabc612e6745.
Tufte47pages/6ALLaux snapshots stillpass. HIGHrecheckGO8011d0e:
/var/tmp/lrs-review-8011d0e/REVIEW.md, sevenintegration+sixfocusedunits,
bothoriginalrepros/persistence/realTFMindependence/nestedVFlocals/oldheaders
independentlyverified. Supplied537suite/Tufteproofinspected, no broadrepeat.
Managerrestored7intendedignoredartifacts fromengineer'sretaineddir (aliaslog
and6PDFs), byte-exactmanifest; all27entriesverify. Commit0ed7a0a on
origin/t3/letterspacing-reviewed-artifacts, sourceunchanged8011d0e.
Report letterspacing-identity-fix-2026-11-13/REPAIR-2026-11-13.md.
Mergedvia verified82a9c91/trial1842d5e, full538/0/21above. Historicalcandidate
DOESNOTincludecurrentlastnodetype; managercoherentunionneededafterGO.
No fulltrackingkn/st/sh/beforeaftercodes implemented.
Persistentlayoutchange needsnewversion/rejectalloldheaders/typedvalidation;
no serde-defaultfakecompatibility. RuntimeVFmappingstillresetsonload(source).
Managerfixed SMALLmissingtexput.log manifestentryonly: c3709bf on
origin/t3/letterspacing-review-base,62probehashesverified. No sourcechange.
OriginalfeatureUNMERGED; Tuftepassesdon'twaivethesenewvalidinputdefects.
Sourcecontract/probes LETTERSPACING-SOURCE-CONTRACT.md; proposedimplementation
usesfreshTFM widths+halftracking syntheticVF, onephysicalface, persistenttags.
OnefocusedHIGHrecheck aftercorrections; no duplicatebroadreview.

## Approved partial fix / known font-six gap

UserEXPLICITLYapproved2026-11-13T10:54Z partialligaturemergewhiledeferringvalid
font6case. Exact1acef17runtime1eb8643 integrated503a774, mergedab32622.
Full511/0/21 +4/4actual14043/14480/14333/14515 gate+target+15/15ALLaux/59pages.
Permanentfont6ignoredoracleRED(refb3323/native10000), no should_panic/gatechange.
This exception is ONLYthatknownP2, notletterspacingorotherdefects.
FONT6-MERGE-DECISION.md/FONT6-REFERENCE-DEBUG-2026-11-13.md preserve approval,
normal-fontreview and measuredadjacentwords. Matchingreferenceinstrumentation
COMPLETE, no rebuild/guessedconstant/blanketinvalidinput/physicalallocatorwaiver.

## TJ grouping reviewed, verified and merged

HIGH8e2d9745 GO58965b5 /home/philip/.cache/latex-rs-build-tmp/review-tj-58965b5/REVIEW.md:
11unit+8focusedPDF+5freshcontrols pass, baselineRED/candidateGREEN reproduced;
291rawhashes/all30auxpairs/supplied525suite verified, no fullreruns.
Onlywriterdeltaapproved; later33integrationverified/mergedabove. No newwaiver.
Engineer92a63729 COMPLETE58965b5/engine64c97fb on t3/pdf-tj-array-grouping,
sourcebaseline435ed21/schema32/full525/0/21. Genericpdf_begin_string closesTJ
whenINTERNALpdf_f changes; sharedPDFresource identityisn'tsame. Tfstillonly
whenresource/rawsizechanges. SeparateinternalFontId/sourceauto-ratiotracking,
no octal32768/numeric/resource/compressionchange. Newlivefixture REDbaseline
[(ABCDEF)]TJ vsref/new[(AB)]TJ[(CD)]TJ[(EF)]TJ.
Actual14032/14492/14514 allgate+target+10/10ALLaux,121pages/0errors. Candidate
NOTcurrentmain33; hasreviewGO andverified540union mergedf604c63, proofabove.
Report PDF-TJ-ARRAY-GROUPING-FIX-2026-11-13.md; rawcorpus-stage3-tj-recheck-
2026-11-13/291selfexcludedfiles SHA f01754a7da90ab6a94791eec6c8111cc81621e66ff2f06a33ae2eb98a711db93.
No full49/65/100claim, no font6waiverchange.

## Vertical14162 reviewed correction merged

Engineer1405dc6f COMPLETE8aff6133eb5186dfda5a076e78a3fd5fdb409ea1 on
origin/t3/fix-14162-link-position; HIGHGO, mergedtrial4ed9679. Current540
baselineconfirmedoldPDF74c7bd4c.../26pages, samep17y/dest/linkdifferences.
Firstwrongscalarpredisplaysize foronewordwhere: ref49.51964pt vsold49.91383pt,
threshold49.69876, missingleftMarginKern-0.3942pt. SourceWEB30657–30673counts
margin_kern_node; candidateignoredit. Onegenericmatcharm+redgreenunit,
full541/0/21, schema33/formatunchanged. Actual14162 pristine2passes now
strictgate+target+ALLaux2/2PASS,26pages0diff; sourcebox17 now3675linesequal.
Fixedbinary t3-c82afa97/target/debug/lrs-vm SHA252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18.
FixedPDFSHA42435fea6fadbff4e0a873243c525ab257a39fe9e3fed2a6f691e5f339e5be33.
Report STAGE4-14162-VERTICAL-LINK-RESIDUAL-FIX-2026-11-13.md;
rawstage4-14162-recheck-2026-11-13/117selfexcludedfiles manifest
160f03c9900e86183bb3184f7d63de466571cd6cd5d35d4567bfd686bfde7e8a.
No otherpaper/corpus/performanceclaim. Sourcecountermeasurenotycalibration.

## Horizontal14140 source GO and corrected union acceptance merged

HIGH14d53df9 COMPLETEGO forSOURCEONLYd388222:
/var/tmp/review-d388222/REVIEW.md. Newunit+5suppliedrepros+13freshcontrols
independentlypass; baselinefailures reproduced; final14140/13962PDFs strict
gate+target pass. Supplied541/0/21 and7manifestentries verified.
NO-GO every-pass acceptance: native14140 generatedbbl seeded BEFOREpass1,
referenceBibTeX AFTERpass1. Refpass1NoMain.bbl/50pages vsnative52; aux/out/toc
actuallydifferpass1 andsomepass2; final files match. For13962 legitimate
source-ownedbbl preexists but intermediateproofmissing. This is runprotocol
error, no productiondefect; do NOT count suppliedruns asfullpaperacceptance.
Union735b788/tested586e3a4 mergedb121af8 CLOSED thisprotocolgap: corrected
timing andALLauxeachlockedpass, bad-runhistorypreserved, new14508passes too.

Engineer8f7bfc24 COMPLETEd388222100ffa2838ac520b3355b3a1654ba93c0 on
origin/t3/diagnose-horizontal-spacing, base0def384 (540 source, before8aff613).
Firstwrongscalar is hpack box glue sign/set: identical x30785920,w30785865,
font capacities487068/487063,left margin-18658,integer expansionratio0;
reference normal/0, old engine shrinking3.6953e-5. Source21157/21220 returns
before glue assignment/diagnostics;20949-20956 repacks only nonzero ratio.
Narrow CalExpandRatio zero-ratio return in nodes.rs, new unit shrink/stretch/
nonzero/off/non-tie controls. Supplied541/0/21 (540+newunit), schema33 unchanged.
14140 fresh4passes52pages gate+target PASS PDF4ec48f2e...;13962 3passes25pages
gate+target PASS PDF1830ab9a.... Finalaux matches; all-pass reference proof
not yet established by manager. Do not claim full acceptance on that basis.
Parent verified7evidence manifest entries and fixedbinary72514fc0a676c81a6e75f0b4ee2c171d0c210bcb18cd3ef35aee1597b50a3fdd.
Report HPACK-EXPAND-RATIO-2026-11-13.md, evidence hpack-expand-ratio-evidence-
2026-11-13/. Source now mergedvia coherent542union with pre_display_size arm
and corrected affectedpaperproof above. Olderfinal-only results superseded.
No writer/TFM/protrusion/tolerance/golden change; font6 deferred gap untouched.

Initiale0f61344 COMPLETEdocsc6ce00f merged0def384. Current540baseline52pPDF
905f1faba4fa117240706a1c8db8a6277be8771bd4a0d8dc8c4a2ad7dba25954
UNCHANGED; fourp25glyphs dx-0.010925bp/rasterexact. Diagnostic savepos TRUE
wordpositions43–49spleft, interwordspaces3spnarrower; glyphadvances/fontdimens/
skips/BaseWidthsidentical. ONLYprotrusionON+expansionONdiffers, eitherOFF
matches. Tm1/ratio0; printedTJquantumcrossing magnifies tinylinesettingdrift.
Historicaldiagnosis had not provedhpackroot; reviewedzero-ratioreturnabove
now does. Report
DIAG-14140-P25-GLYPH-ORIGINS-2026-11-13.md. Parentverified24externaldiaghashes
manifest6c29333c259cd8249e9c5cd0326a254bf779fef3f298532726d973e1dcbb0410;
rawdiag-14140-p25-2026-11-13/ isinstrumented/variant NOTacceptance. Oldaux
statusquotednotremeasured in thatoldreport. Corrected542union nowaccepts
14140/13962/14508; no broadcorpusclaim.

## Stage4 native pilot complete (on retained538, beforeTJmerge)

Pilot a6a992ca COMPLETE2ce7648, mergedce79306. Parentverified718rawhashes
manifest5373073cbf4948029d9241a2a0af47b99d3a5d2526c838fbe027a4613e59f655,
all5committedartifactsrelative-to-manifest-directoryverify.
Actual14/16FULLgate+target+EVERYauxPASS,16validPDF/0errors/45of45auxpasses
exact,352pages/45passes. Newresidual13962p2x -0.010910bp, ref(ab)-28(out)
vsold538(ab)-27(ou)-1(t), precedingto -333vs-334. Activehorizontalengineer
receivedevidenceonly; mustcurrent540baselinefirst. Distinct14162 firsttarget
p17byte1923/y -0.375bp+dest/linkoffsets, aux2/2pass, verticalengineerabove.
Report CORPUS-STAGE4-NATIVE-PILOT-2026-11-13.md/rawcorpus-stage4-native-pilot-
2026-11-13/. This isNEW16batch14passes, NOTfull65acceptance.

## Corpus / remaining direction

108distinctREALreference-ready:8originalpapers+13stage1+12stage2+5class+11stage3
+16stage4+11stage5+13stage6+19stage7. NOTnativepasscounts/100engineacceptance.
Stage7bb527cf4 merged56f9451 afterparentverified610rawhashes+5intakefilehashes,
engine/harness/managerfilesunchanged. Selected30SOURCE-newIDs beforeoutcomes:
10untouchedstage6metadata+20newofficialmath.DG2024Q1query(60metadatapinned).
29archives27trees,19ready/11unavailable (2PDFonly/1ambiguousmain/1official404/
6missingpackages/1sourcecompileerror), no capskips/install/patch. Ready510pages/
47passes/1BibTeX/460warnings/3sourcebbl. Replay2302.07105exact2passPDFb67466d2...
andALLauxbytes/flags/schedule. Rawcorpus-stage7-arxiv-2026-11-13/logs/raw-sha256.txt
610selfexcludedSHAace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac.
Report CORPUS-EXPANSION-STAGE7-ARXIV-2026-11-13.md +separatehelperlocks/metadata;
all19nativeNOTRUNatintake, newpilotactiveabove. EnoughREFERENCEinputsfor100
butnotwholecorpusengineacceptance, no full108parity/performanceclaim.

Stage7nativepilote85f2b83 merged6117fb4 (docs-only); parentverified617rawhashes+
5repoartifacthashes, noengine/harness/manager-filechanges. Actual19attempted,
17/19FULLgate+target+ALLauxPASS,18validPDF/exit0/zeroTeXerrors,0timeouts/
comparererrors/budgetnoverdict. Onefailure01700exit1/pass1/46TeXerrors middle
undefined+fatalCharStringstack10command4needs1, noPDF, reference28p2passes.
Onegenuinediff02010clean27p3passesALLauxequal, gatep3CMEX10outlinefingerprint,
targetp4Td x58.13vs58.927; no assumedroot. 47refpasses/45completedcandidate
auxsnapshots exact/510refpages482candidatepages. Failedcase2referencepasses
retained andfailedpassfiles separate NOTcountedcompleted. Generatedbbl4481B
01129installedONLYafterpass1;3sourcebblcases/7installs;0candidateexternaltools.
Report CORPUS-STAGE7-NATIVE-PILOT-2026-11-13.md/rawcorpus-stage7-native-pilot-
2026-11-13/617selfexcludedmanifest9c62c9411324f9e5d38c5cd12dc70b0d05a9920362bf232a7f42c5ff55a8b97a.
610referencehashes unchanged. Current549caf5fe6e/format33a14707ec. No old89
case rerun/freshcombined108/100nativeacceptance/performanceclaim.

Stage6referenceintake233af84b merged d208771; parentverified827rawhashes+
5committedfilehashes/noengine/harness/managerfilechanges. Newofficialmath.GM
APIcatalogue40pinned, first30dedupselectedBEFOREdownload/compile;0overlap119
priorinventoryIDs.30archives/22TeXtrees,13ready/17unavailable (8PDF-only+
missingpackages/class/encodings/EPSnoshEscape/sourceerror/ambiguousmain).
218pages30referencepasses0externaltools,3readysourceownedbbl; originalsource/
preparedtrees equal. Replay2301.06224exact2passesPDF0f7434eb... . Actualsource
compressed19.31MiB/extracted24.29MiB undercaps, no skip/install/sourcepatch.
10newcataloguemetadata entriesremainUNATTEMPTED; original100remaindone.
Rawcorpus-stage6-arxiv-2026-11-13/logs/raw-sha256.txt827selfexcludedSHA
6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3.
Report CORPUS-EXPANSION-STAGE6-ARXIV-2026-11-13.md plusseparatehelperlocks/
new-catalogue-metadata.json. Nativepilot13 completebelow.
Need11moreuniqueready toreach100reference-ready, thenactualnativeacceptance
stillrequired; noforcedsuccess/waiver/roundingup. Existing14505REDunchanged.
Nextreferenceintake(notlaunchedyet): consume10untouchedstage6catalogueentries
plusnewfixedofficialmetadata20candidateIDs (dedupallpriorattempts/versions),
ornewdisjointcatalogue. Target11morereadytoreach100, actualoutcomesonly;
doNOTcountmetadataorcurrent89asnativepasses/acceptance.

Stage6nativepilotd368c2de mergedb0ad0cf; parentverified403rawhashes+5committed
artifacthashes, engine/harness/managerfilesunchanged. Current548fc0d8bba/
genuine33a14707ec.13cases/30passes/218pages,ALL13validPDF/cleanexit0/0TeX
errors/timeouts/tools;11/13FULLgate+target+ALLauxPASS. Every30auxsnapshots/
51presentfilepairs/330suffixflags exact;7sourceownedbblinstalls,0generatedtools.
05280 genuinep18layout gate+targetFAIL:123glyphpositions/2text/1raster,
firstdx+4.3397369bp, canonicalbyte4607 TJsplit+immer-/sionshyphenation, nearONLY.
08149 valid21pagePDF NOVERDICT: BOTHref/native exceedpublic500000instruction
form-callguard onpages2/9/13/15; notnativeerror/notpass/notgatefailureverdict.
Report CORPUS-STAGE6-NATIVE-PILOT-2026-11-13.md/rawcorpus-stage6-native-pilot-
2026-11-13/403selfexcludedmanifestef944cb7d8f5f6c20a960f813a78069103dec967238242c944d1b56c46ecd5be.
827referencehashes unchanged, sourcebbl/frompristinesourceonly. No fresh89/
100/nativefullcorpus orperformanceclaim. Tworesidualdiagnosisactiveabove.

Residualdiagnosis351b2fa5 COMPLETEf4848b2 merged459ee90 (report/reproONLY),
parentverified30rawhashes+7supporthashes/sourceunchanged.
Report STAGE6-RESIDUAL-DIAGNOSIS-2026-11-13.md/rawstage6-residual-diagnosis-
2026-11-13/manifestc7325a9184bca7a7dbf1f97c187400cf0889f3679a78b221f140a28884053339.
05280reducedpair BOTHexit0/identicalsource6e13882e... reproducesimmersionquote
linebreak. Refpretoleranceglueafterclosingquoteb0p0d100; nativeonlysecondpass
hyphenbreaksaccepted. Glyphadvancesidentical, spaceafterChen3.1681vs7.5079bp
isOUTCOMEofchosenbreak, notnecessarilyfirstcause. No root yet/no microtype.
Sourceengineerabovechallengestraceabsencevsactualmissingnode andinstruments
try_break shortfall/activewidth/background/legal/threshold/liststate first.
08149inspectionguardCORRECT/notalgorithmicamplification: p2 page390+first
uniqueForm946523=946913>500000 BEFOREsecondform. Executedtree1893539;
p9/13/15 totals878812/2649185/549607. Genuineuniquevectorfiguresref/native
streamhashes/instructioncountsexact, nocycle/large-formrepeat/inheritedpool
amplification; tiny12-instructionnestedFm0repeatnegligible. LeaveNOVERDICT,
no budgetraise/inspectionomission/acceptanceclaim. Cachedsummaryseparate
proposalonly; exactexecutedguardaccounting cannotbedropped.

Stage5 fa2028d merged7d0dfb6 after parent verified all1576
raw entries and four committed intake hashes. EXACTfinal20metadata IDs:
11ready/7unavailable/2XeLaTeXexcluded,302pages/33passes/5BibTeX; no native work
at intake. All original100metadata candidates consumed; remainder0 does NOT
mean100ready. Rawcorpus-stage5-arxiv-2026-11-13/logs/raw-sha256.txt,
selfexcluded SHA bd18bd90eeabfe5ebde44a797470dd4221bde0985d2bb359103a75eb6f4e782e.
Report CORPUS-EXPANSION-STAGE5-ARXIV-2026-11-13.md/separatelocks/helper.
Native11pilot complete below. Need additional distinct real
sources beyond original catalogue to reach100 reference-ready.

Stage5 nativepilot6109fc2 mergedf755b4a. Parentverified996rawhashes and all5
committed artifacts, no source/engine/harness/manager-file changes in pilot.
11/11validPDF/cleanexit,302pages33passes,ALL33auxsnapshots equal,0timeouts/
no-verdict.7/11FULLgate+target+ALLaux,10/11target. Four genuine differences:
14508p22 TJ/glyphx-0.010895bp(gate+target),14493bullet/mathitalic extraction
(gateonly),14505table.8destination/linky(gateonly),14425p4Fig3image raster
(gateonly). Last3diagnosis activeabove;14508 NOT presumed samehpackroot.
Report CORPUS-STAGE5-NATIVE-PILOT-2026-11-13.md, rawcorpus-stage5-native-
pilot-2026-11-13/raw-sha256.txt996selfexcluded entries SHA
4fd0aae53449e6d85cb9ef4cb2f4b4072bb18842c2abb169846c65630a312082.
Pilot used current541binary252ce05c/format33c68, not pendinghpackcandidate.
No combined76native/fullparity/performanceclaim. Reference1576hashes unchanged.

Threegate-onlydiagnosis55e58c6d COMPLETEec58b8c merged6c81eb9; parentverified6
committedhashes+11rawhashes, selfexcludedrawmanifest
e12b62471d7fcb4fee268a4f3aeb46eeb81f01b19ac6ae74e84e37baddbc7fff.
Report STAGE5-GATE-ONLY-DIAGNOSIS-2026-11-13.md.
14493root: cmap.sty detectsno pdffontattr/pdfextension andexits; reference
packageTeX-OMS-0/TeX-MI-H/TeX-OT1-0 CMaps absentnative, builtinbullet2022 vs
reference2219 andr/mplain vs mathitalic. All10streams/rasterequal. Genuine
pdfTeXpdffontattr required, notLuaTeXwrapper/generalCMapcalibration.
14425root: get_image_info(hashes=True) changesMuPDFimagecache/subsequentrender;
bothPDFs directrenderidentical, bothpostinspectionalteredidentically. Pilot
PNGrefnormal/nativealtered causesfalse16420pixeldiff; decodedimage/palette/
dictionaries/5streams equal. Fix comparerstateisolation, no enginechange.
14505boundedunknown: only1of335destinations table.8 page34 differs XYZ
471.572/4179.468 vsnative472.899/98.771;51streamsidentical. Nestedsidewaystable
+adjustboxscaling/captionanchor matrixrewind suspects, singlerotateboxcontrol
matches. Next reducednestedpair/instrumentmatrixstack+transformrectinputs,
doNOTdismissoraclecoordinateorassumebasicrotation/page-layoutbug.
Stage4intaked104d9d merged31a96af, parentverified790rawhashes
manifestba4534dd7df2f2a139122a939d7346fc7a8844e4aca3bb37656be5149ef0c561;
20newIDs/20archives,16ready352pages45passes7BibTeX;3unavailable(mainambiguous/
cciconsmissing/PDFonlysource),1XeLaTeXexcluded, nativeNOTRUNatintake.
Report CORPUS-EXPANSION-STAGE4-ARXIV-2026-11-13.md/separatelocks/helper;
5generatedsmokes separate. NOT76nativepasses/freshcombinedcorpus/100milestone.
No packages/sourcepatches toforce acceptance.
Old13casecheckpoint13gate/target+31auxpasses, 181pages onreviewedearlierengine;
notfreshcurrent49. Stage2precision14515 and80page14517+3/3ALLauxclosed, reports
CAPTION-PRECISION-FIX/CORPUS-14517-AUX-ACCEPTANCE; don'trepeatevidenceunchanged.
Current523parent (522) recheck08733f6 merged7533fb0: fivepriorstage3residuals
allstillfailed then. Parentverified581rawhashes/7repo artifacts. 14468nowfixabove;
14492/14514/14032 subsequentlyFULLpass reviewedTJ/schema33union above;
14511fullpass;14140glyphposition residualunchanged. Latest source-specific
proofs supersede old08733f6/03ac90a target failures without a combined rerun.
Shellpolicy0matchesdisabledreference;
default2queryonly/restrictedexecutionexplicitunsupported/unrestrictedrejected.
Reports STAGE3-RESIDUAL-RECHECK,REVIEWED-REPAIRS-UNION,TYPE1-MATHPAZO-CR-SUBSET.
FormalM1dump-statisticstail/TRIP-eTRIP/DVI, lesscommonfontprimitives andM5
speed/incremental remain. Last55pageprofile~205ms vs~127pdfTeX(~1.6x), no
newperformanceclaim afterlaterfeatures. No100-document/fullparity claim.

GitHubattributionproposalofflineonly; no historyforcepush/publicationwithout
FRESHsnapshot/rehearsal andFINALapproval. Notblockingenginework.

## Operating lessons

- **Pricing guard (UTC):** never run `opencode-go` DeepSeek Monday-Friday
  during [01:00, 04:00) or [06:00, 10:00). Check UTC before every launch
  or resume. Stop active paid delegates five minutes before each window
  with `task_cancel`; preserve uncommitted WIP in their worktrees and resume
  only after the window ends. User clarification2026-11-12: small bounded
  jobs MAY use opencode/deepseek-v4.1-flash-free during paid pricing pauses;
  free quota is limited, so no large work or automatic paid fallback. Other
  providers remain unauthorized as pricing bypasses. Keep the next pricing
  boundary scheduled in this manager thread using explicit UTC timestamps;
  recheck the time on delivery (a delayed wake may land in another window).
  Maintain ONE-TIME alternating events: weekday 00:55Z pause -> 04:00Z
  resume -> 05:55Z pause -> 10:00Z resume -> next weekday 00:55Z pause.
  Friday 10:00Z resumes through the weekend; next pause is Monday 00:55Z.
  On delayed delivery use actual UTC, never resume inside a blocked window
  or its five-minute-early buffer; recreate the next future boundary.
  Before each paid launch verify an enabled scheduled pause exists and put
  its hard stop in the brief. At pause enumerate active child tasks, recover
  taskIds from delegation records and cancel paid DeepSeek with task_cancel;
  checkpoint any remaining WIP yourself as unverified, not via a paid agent.
  **Resumed2026-11-12T10:00:12Z:** paidwindowopen.
  Next ONE-TIME pause verified enabled/bound:2026-11-13T00:55:00.000Z,
  task `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`.
  Include that hard stop in every paid brief; no launch without verification.
- Delegates: DeepSeek V4.1 Flash on `opencode-go` (variant max) writes all
  code. `opencode/deepseek-v4.1-flash-free` for small bounded jobs (daily
  limit), explicitly permitted during paid pricing pauses. Cap scope and
  stop on quota failure; never silently substitute paid Go or another model.
  **Budget policy (2026-11-09, clarified): retain GPT independent reviews;
  DeepSeek can miss defects. Reduce cost by batching coherent implementation
  changes into fewer substantive reviews, with focused rechecks of unresolved
  findings rather than repeated broad audits. DeepSeek handles implementation,
  fixes and routine verification. The manager directs work, inspects evidence
  and keeps turns brief; avoid manager engineering and duplicate test runs.**
  Prefer Sol for reviews because Terra can leave reviews
  incomplete; reserve Terra for a specific reason. Both must use explicit
  reasoningEffort=high, never inherited/default effort. User
  reported Grok balance **25%** on 2026-11-08 and explicitly requested
  switching from now on; no new Grok reviews, regardless of prior 10% guard.
  Gemini 3.8 Flash High is authorized as an optional backup/limited trial,
  not a default. Verify any Gemini finding independently before relying
  on it; judge usefulness by reproducible findings, not confident prose.
  No account quota meter is exposed: never claim to monitor balance or
  infer it from task counts. Earlier personal Codex provider is disabled;
  current available Codex provider can review. Verify reviewer findings,
  especially consequential or disputed decisions. Reviews are read-only,
  capped, file:line + verified repros. Historical Grok reviews used explicit
  256k context; never use its costly 500k default if later reauthorized.
- Push back on reviewers too: they lack context (e.g. flagged work already
  in flight, wanted to drop the compact `u32` token).
- Every brief: commit+push after each step AND every 5 minutes (recent streams
  both dropped after ~15 minutes); never print
  >100 lines to the terminal; stream big traces to files.  Disconnects were
  frequent; this rule is what made them cheap.
- Delegates push ONLY their explicit feature ref, never `tex-engine-trial`,
  master/main, or another track. A packing agent violated this; manager
  restored reviewed source with revert `d6e8543` (no history rewrite).
- After a failure: check the branch and the worktree (`git worktree list`),
  commit uncommitted WIP as `wip: ... (unverified)`, push, and relaunch with
  "review the WIP critically".
- Require final-head verification before merging: `cargo test -p lrs-vm
  -p lrs-kpse`, gate counts and meaningful live-oracle checks. Delegate routine
  execution and independent checks to DeepSeek; inspect evidence and spot-check
  consequential claims without routinely duplicating entire runs.
- Parallel tracks branched from the same base cost one merge-resolution task
  each.  Tell tracks to `git merge origin/tex-engine-trial` and go green
  before hand-off; keep shared files (scan.rs, nodes.rs, eqtb.rs, print.rs,
  PASSING) additive.  Track A's parameter numbering is canonical.
- DeepSeek executes well against an exact oracle and drifts without one.
  Always give: spec sections, a repro, a pass/fail command.  Never let it
  choose direction; its PLAN objections are worth reading (several were
  right).
- The machine has 8 cores and 6 GB RAM.  No OOM kills happened during the
  trial so far, but rustc was OOM-killed here before it; keep building agents
  to two or three at once (~/.cargo/config.toml caps jobs = 3).  System cc,
  pdftex and kpsewhich are now on the default PATH; the .tools symlink is no
  longer required.

- GitHub Actions is disabled at repository level at the user's request
  (temporary account deactivation). Do not enable it; run local checks.

## Queue (in order)

1. **Reviewed trial source:** PDF import/lifetime6f8bd89 merged09dc544,
   schema27/206PDFtests/308gates; final VM/kpse/trace/reload reportedGREEN
   /tmp/opencode/lifecycle-full-tests.log. Sol focused GO
   /tmp/pdf-lifetime-review-6f8bd89/REVIEW.md;3PDF+2cache tests,
   6freshoracle comparisons/retained-format load pass. Source per-document
   InObj lifetime/reset fixed while global descriptors/programs share.
   Existing observable query differences documented, no full-parity claim.
   Crates/scripts merge tree exactly equals tested candidate; no duplicate
   full tests/review. Native-first repository reorganization and runtime font-map support are complete.
2. **Genuine format/package evidence:** retained schema27
   /tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt11325003bytes,
   5617glyphmap(5404Numeric,213Raw,953tfmkeys). Real graphicxPDFpages+
   xcolor/hyperref/nativeimages/form articles match scoped PDF/font/aux gates.
   Source-invalid freed-object typed recovery and remaining profile gaps
   remain explicit; no whole-M1/PDF parity, dump-statistics tail differs.
3. **Performance correction reviewed and merged:** bd837a2, focused SolHIGH
   GO c938dc56, /tmp/clang-review-1t1l59it. Five existing language traces,
   three independent crosscases, four language tests,15snapshot tests and
   retainedformat load passed; benchmark not redundantly repeated. Source
   cache follows TeX lifecycle; incremental continuation remains out of scope.
   Integrated measurements~205ms vs~859msbefore/~127.5msreference. Report
   PERFORMANCE-PROFILE-2026-11-11.md/raw current-integration evidence merged.
4. **Benchmark complete:** PERFORMANCE-2026-11-11.md + committedraw/harness.
   Reviewed enginefe45ab1/schema26, i5-1135G7 CPU3 warmcachepairedprocess,
   7–15samples/two consistent runs: ratioslrs/pdfTeX startup1.11,csname1.65,
   ifx1.48,hello1.14,long55pages6.68,packageimages1.40. Original long853.73msvs127.76ms,
   startup45.41msvs40.76ms; media/allpagecontentstreams/144dpi rasters/fonts/
   CMap/aux match. RSS~46.6vs25–28MB. Reviewed merged correction improves long case4.2x. FullType1 embedding was the then-current policy; subsetting now implemented.
5. **User-authorized repository reorganization (complete):** branch
   `t3/promote-lrs-vm-layout`13624b5, feature commit `0cc3fa2`.
   Manager bounded path review fixed legacy/bench/compare.py workspace ROOT
   and verified its actual CLI benchmark smoke; native code/lock unchanged.  `crates/lrs-vm` + `crates/lrs-kpse` are primary and
   workspace default-members.  The old five crates moved together to
   `legacy/crates/` with their package names and source unchanged; legacy-only
   assets, examples, historical bench/docs/tools/smoke moved under `legacy/`.
   Shared `bench/texbench`, native scripts and native oracle data stayed at the
   root.  Root README describes the native engine, real format build/load,
   scoped parity, measured ~205 vs ~127.5 ms long case and GPL/native vs
   MIT/Apache-legacy licensing; old README/benchmark claims are labelled
   historical in `legacy/README.md`.  Validation at head: default release
   build native; `cargo test -j1 -p lrs-vm -p lrs-kpse` 387 passed/0 failed/
   10 ignored (206 PDF, 145 unit, 308/308 gated traces, format reload);
   legacy explicit packages 46/0 and old CLI hello + five-example smoke green;
   real format-loaded article passes PDF stream/raster and font/ToUnicode gates.
   Known inherited format-log difference remains only the dump-statistics tail
   (first normalized diff line ~1399), documented, not caused by relocation.
6. **Type1 subsetting complete:** ae4f7e6, policy/closure/identity review
   plus manager explicit-index fix verified. Defaultsubset programs exact in
   testedfonts,55page168619Bvs204613Bbefore, source154372B, unchangedrendering.
   Runtime mapfile/mapline primitives and source cache timing now implemented. No claims
   of PFA/VF/TTF support, descriptor-metric exactness or whole-PDF identity.
7. Later: threads/structure destinations, outputobjectstreams, generalspecials,
   fontformats/maps/subsetting,microtype,broadconformance. PLAN governs order
   except user explicitly prioritized this performance investigation now.
   No PRs/Actions; local checks. Managerbrief/DeepSeekengineering/batchedGPT.

## Deferred authorship cleanup (user requested)

User wants old commits linked to their GitHub account instead of plain Philip;
allowed waiting until current work settles. Read-only inventory found346shared
ancestor commits authored/committed Philip <philip@localhost>. Repo future
identity is already Philip Howard <161447541+philip-how@users.noreply.github.com>.
Keep that identity in future delegate commits; preserve unrelated authors.
Do not rewrite live branches/worktrees while implementation/profiling is active.
Parallel preparation authorized; live source work continues untouched.
Prepared docs/trial/author-attribution/ from899b189 (tools + report only).
Frozen2026-11-11T23:10:38Z snapshot under
/home/philip/.cache/latex-rs-author-attribution/snapshot-20261111T231038Z,
362MiB complete bundle SHAeececcb2cfede9de8137fb4f9381bd233ff6333f71a449528ef649f38e1b15a9.
Offline rehearsal346exact identity edits/913changedcommitIDs,72merges;
trees/rawmessages/dates/unchangedidentities/mappedparents verifiedzeroerrors,
repeat deterministic. Proposed refs master+tex-engine-trial; tagv0.1.0 optional,
other oldheads/T3checkpoints untouched. Frozen trial486a4df is already stale.
Do not publish it. At quiet implementation checkpoint take freshsnapshot,
repeat verification, explain affected currentrefs/force-with-lease/rollback
and request final publication approval. No live rewrite/force-push performed.
No need broad GPT review of metadata preparation.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates). Fresh release
  benchmark: csname1.65x/ifx1.48x slower, original long document6.68x slower, cached-language candidate1.60x;
  PERFORMANCE-2026-11-11.md and candidate profile report. Remaining costs
  distributed; no promised future speedup.
- Realformat candidate:11.3MB lfmt vs2.31MB pdfTeXfmt; measuredreloads vary
  bybuild/machine(about28/59ms release/review,377msdebug). No controlled
  head-to-head benchmark yet; size/load dedup/performance remain M5 work.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.

## Latest full-paper destination measurement (2026-11-14)

Research d633fc0d/edbba02d merged; report
FULL-PAPER-DESTINATION-MEASUREMENT-2026-11-14.md. Manager verified all21
committed evidence hashes. Full debug3pass PDFs byte-identical to installed
oracle/retained14505 reference; tracedpass3 still db8cdaf8. Actual table.8
p27570 XYZ raw w/h/d=268435455/87283/268435455, matrix(0,1,-1,0,24216780,
-16041654), cursor22538971/58990479; rectangle exactly produces471.572/4179.468.
Reduced raw words present before scanner; free-list rlink/empty_flag alias
supplies positive width, height/depth history varies under perturbation.
Full-paper constructor/copy chain and prior height/depth owners NOT measured.
Do NOT infer constant initializer or normative zero geometry/exception.
Manager qualification: current NodeArena stores enum slots/LIFO free IDs,
freeing clears them; no TeX physical bytes/rover/free ranges in backing store
or format DTO. Three-word shadow cannot simply read nonexistent bytes; no
Rust padding/unsafe guesses. Need concrete safe indexed-history feasibility
assessment before production work, not assumed full allocator rewrite.
14505 remainsRED;08149NOVERDICT;font6-only user deferral unchanged.

COMPLETED bounded feasibility research (2026-11-14T00:55–01:04Z Saturday):
node:delegated-task:command%3Amcp%3A3ee62d96-fdf0-4462-b3cd-6719bf94161c%3Adelegate-task%3Ab9abca63-534b-4954-b640-f92c3f53f6ee
20–30min/cap35, no polling. Concrete native-safe physical-word state design:
map actual allocation/free/copy/write/format seams and source pool users
outside NodeArena; establish reconstructible initial state vs discarded
history. Optional tiny standalone safe-Rust source allocator mechanics
prototype, no production patch, oracle-seeded constants or fake integration.
No repeat debug/full-paper/corpus/build. Return scoped implementation route
and precise blockers/next runnable criteria, not abstract shadow language.
Enabled/bound Monday2026-11-16T00:55 pause verified00:55:44 BEFORE launch;
hardstop in brief. No scope exception, format change, gate change or acceptance.

Feasibility17a3b0b merged2613438. No production source change. Manager
verified3manifest entries, corrected size table (glueNODE2 vs SPEC4, unset7,
radical/accent5,fraction6,style3,margin-kern3), missing low-pool GlueSpec
events bypassing NodeArena, and future checkpoint wording. Prototype is
synthetic illustration ONLY: NULL=0 vs source-negative, changed singleton
exact-fit branch, manually assigned terminator; not faithful replay engine.
Need measured native/reference event divergence including glue specs before
any parallel source-memory model/schema decision. No unique-minimal-route or
full-allocator necessity proof. All108results/source554/0/25 unchanged.

COMPLETED Phase0 event comparison (2026-11-14T01:07–01:22Z Saturday):
node:delegated-task:command%3Amcp%3A3ee62d96-fdf0-4462-b3cd-6719bf94161c%3Adelegate-task%3A9761a667-34ce-4f6e-a0d5-6ef4e93c6b39
20–30min/cap35; compare first source/native alloc/free/write event divergence
on tiny paired INITEX input, at most one reduced genuine-format twin. Include
glue-spec low-memory events outside NodeArena and filter high-memory chars.
Prefer retained GDB, setup5–8min limit; optional small temporary observer
only if practical incremental artifacts, revert production edits beforecommit.
No prototype trace replay (not sourcefaithful), sourceword constants, reference
format seed, new format, productionfix, broadbuild/corpus/review. Deliver
measured divergence/callpaths or precise blocker and smallest next engineering
step. Monday00:55 pause enabled/bound/future reverified01:06:17 beforelaunch;
hardstop inbrief. Completion wakes/no polling. 106/108 checkpoint unchanged.

## Phase0 conclusion: concrete architecture boundary

b450a95 physical-word-event-comparison-2026-11-14 merged; manager verified
all15 evidence hashes. Paired INITEX both exit0, no format-state conflation.
Source firsthskip allocs shared GlueSpec4 then SyncTeX glueNODE4 then box9;
native only inline-spec Glue/BoxNode. Copy source parent-box then childglue,
no specalloc, native child before parent with inline valuecopy. Last-owner
specfree has no nativeevent. XYZ sourcewords leftuntouched vsnativeNULL_FLAG.
The minimal callback-only observer is already disproved; do NOT delegate
another observer-only experiment predicted to fail on these exactinputs.
Reference SyncTeX adds2words to measured box/glue/kern/math/penalty classes;
bareWEB size table is NOT configuredoracle map. Need actual generatedsource
sizes for othertypes before physicalmodel. Low-pool GlueSpec identity/refcounts,
parent-before-child copy ordering, complete write history and INITEX/format
physicalstate are implementation dependencies, not a destination-only fix.
No source/format/gate change; current engine554/0/25, corpus106/108 unchanged.
No active paid children/reviews at completion. Next meaningful work requires
choosing whether to prioritize cross-cutting shared-spec/source-memory
compatibility now or defer this strictRED while pursuing other trial work.
Neither choice waives14505 or turns08149NOVERDICT into a pass. Onlyfont6 has
user deferral. Preserve these limits and avoid repeated diagnostic-only loops.

## Current release performance baseline COMPLETE

52837048 returned53ba5e5/eda0f71, report PERFORMANCE-BASELINE-2026-11-14.md
merged unchangedengine. Baseline source431f458 equals reviewedf1bad16/40c362d.
Release /home/philip/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target/release/lrs-vm
4107784B SHA8a47496b5b0885914018938ebdfba87caa69e505e5157e49318a1074401dff0c.
Format a527f09a unchanged. Fixed6workloads warmcachefreshprocess CPU3 paired
alternating: startup47.977ms vs40.949, csname540.539vs325.305,ifx481.922vs321.798,
hello70.089vs59.199,long55p215.089vs127.746,gx215.360vs150.943.
Realwarm-auxonepass14493(10p)1040.390vs848.684,02010(27p)417.405vs274.222.
n7–15, MAD/rawsamples retained; no concurrentbuild/engine in snapshots.
All fixturegates/fonts/CMap/aux pass including55/55rasters. Bothrealcandidate
PDFs byte-identical retained108candidate, refs byte-identical lockedoracle.
Manager verified1333rawhashes(manifesta15e1400...),6retainedartifacthashes and
14unchangedfixtures. Corrected commands.sh to avoid repurposing HOME; no
engine/helpersemantic/gate/test/format edit. No duplicatefullsuite/108run.
Coarse657sample profile inclusive font_for21%,emit_char25%,shipout34% overlap
(DO NOT add). FontInfo deepclones appear percharacter; next task should COUNT
and confirm hotpath before ONE narrow optimization, not guess from profile.
Mid-document resume UNSUPPORTED: formatload scrubs nest/input/page, delimpointer
serde-skipped; format startup timing NOT editinglatency. No speedup claim yet.
No active baselineengineer/review; upcoming implementation must keep all
sourceidentity/lateattrs/map timing/objectallocation/font6deferral intact.

COMPLETED paid implementation (2026-11-14T02:18–02:42Z Saturday allowed):
node:delegated-task:command%3Amcp%3A3337f100-2b11-4eb1-beee-e7452235250f%3Adelegate-task%3A4ab6621d-313e-4250-b58e-de9687d043c5
Measure and remove redundant PDF-font hotpath work. Basec673362; first
non-timed counters verify per-glyph FontInfo clones/cachehitcost long+14493.
Only ifsupported, narrow borrowed/lazy coldresource init, preserve owning
font deepClone semantics/no broadcache/schema/writer rounding change.
All map/face timing/warnings, canonicalallocation/markchar/expanded-baseUSED
flags/lateattrs/VF/letterspace/import/form/leader/cache-reset sideeffects
unchanged. Finalfullsuiteonce + focusedfontoracles, unchanged PDFgates and
ALL55longrasters, bothrealbenchPDFhashes. Paired currentbaseline release
8a47496b vs candidate release, alternatedsameCPU/load/frozenflags/warmaux,
rawmediansMAD/controls/keyreplication. No speculativegain/nofull108 rerun.
45–60min/cap75; ownfeature only, oneHIGHreviewafteractualdelta; no agent
reviews/subagents. No parallelbuilds/agents duringtiming. Nextpauseverified
enabled/bound/Monday00:55 BEFORElaunch02:17:44, hardstopinbrief; taskcomplete
wakes/no polling. Baseline targets/raw and genuine33a527format unchanged.

## Font hotpath optimization reviewed GO and merged

Engineer completion initially delivered only final maintenance acknowledgment;
manager read finished thread and recovered substantive handoff at position216.
Do NOT restart engineer or repeat completed work. Candidate34e450f1b3b1fec2be7e69bb3e41e0bf6210a8a7
(code/tested52144a26e7d84d170d338690c2e8e4a5479b9669) clean on
t3/perf-font-for-hotpath-2026-11-14, docs-only latercommits4f13cbb/34e450f.
Engineer had pushed LOCAL-ORIGIN ONLY despite report wording. Manager pushed
exactfeature to GitHub origin and verified matchingremoteSHA. NOTmergedtrial.
Source2files pdf/mod.rs+shipout.rs: existing(canonical,object) lookup, borrowed
percallface lookup/warnings, ownedFontInfo clone onlycoldresourcecreation.
No newcache/CharInfoStore sharing/schema, glyphmark/baseUSED flags preserved.
Counters long135498calls/135496hits/2misses,270996deepclones/2.71Mallocs;
1449337158calls/37136resourcehits. Countersnon-timed/temporarynotcommitted.
Pairedrelease long215.175→178.301ms(MAD.429/.360),paired.829 replica.827;
02010paired.947;14493paired.989(noisyreplica.976). ifxnonPDFcontrol2.5–4.2%
SLOWER withunchangedpath, unexplained layout/frequency drift; do NOT dismiss
asnoise or claim blanketno-regression. Reviewer tasked toassess qualification.
Fullsuite554/0/25, loge0138e35..., all5PDFs byte-identicalbaseline/current
candidates; oraclestrictstreams/raster/font/CMap/auxstatus inclALL55longpages.
Releasecandidate7f6cae264539df31bd216caf5f1e1e7605267baf71866805fd44595a8792aad8
4108376B in perf-fontfor-candidate-2026-11-14-target/release/lrs-vm.
ParentverifiedALL1905rawhashes rawmanifestf40633d2d59cb6525a087ff8d688fc05e11042b121e012ece0ce2f91b270f5fe.
Raw /home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/; report infeature
docs/trial/performance-font-for-2026-11-14/REPORT.md. Finaltimedsample02:34:47
precedesmaintenance02:37–02:41; untimedsuitefinished02:39exit0/noENOSPC.

One NEW focused SolHIGH review, firstsource review of thisdelta,25–35min/cap40:
node:delegated-task:command%3Amcp%3A3337f100-2b11-4eb1-beee-e7452235250f%3Adelegate-task%3A66dd1f4c-4924-4bd2-9f4a-7f7244b28410
Exact34e450f vsc673362; independent validcold/hot/alias/map/expandedattrs/
VF/form/reset/object-order controls, directindexvspreviousfontfallback;
inspectsuppliedsuite/papers, no broadrepeat. Benchmarkintegrity/ifxtradeoff
assessed; readonlynoedits/reviewagents/push. No activeDeepSeekengineer.
HARDSTOPMonday00:55 inbrief, completionwakes/no polling. AwaitactualGO
beforemerge; no newexceptions or full108claim.

HIGH66dd1f4c COMPLETEGO34e450f, /var/tmp/review-fontfor-34e450f/REVIEW.md.
Independent30tests+ninefreshvalid/error/reset controls, stats/hashesverified.
Freshlongpaired.8255, ifx1.007 vs supplied1.025–1.042; unexplainedcontrol
slowdown still disclosed (layout/frequency unproved), no universal speedup.
SmallP3 helpergap: realauxcheck iteratedoutputs only (emptyoutputfalsepass);
fixedfixturesdidnotcompareoracleaux. Manager fixed expected/output keyunion,
candidate/oracleaux equality and all11suffix collection; fourmissing/extra/
changed/equal checks pass. Fresh hardenedhelper ALL5PDFcases/status PASS,
including55/55longrasters and real10/27pages, currentcandidatewholebytes
unchanged, rawoldcache untouched. New proofcache
/home/philip/.cache/latex-rs-perf-fontfor-manager-verification-2026-11-14/.
Exactreviewedsource merged3f8ff06, stagedengineequals34e450f; managernotes/
PLAN preserved. Currentengine source52144a2, full554/0/25 unchanged; no
redundantfullsuite/108rerun. CURRENTrelease is perf-fontfor-candidate target
7f6cae264539df31bd216caf5f1e1e7605267baf71866805fd44595a8792aad8,
NOT oldfbd debugunion/8a474baseline. Genuine33a527format stillcurrent.
No activeengineer/review afterGO. Nextspeeddirection: measure macro/token
allocation hotpaths from currentrelease before choosing secondoptimization.
Userarchitecturediagrams requested; visual describes currentsource and marks
mid-document incrementalresume as PLANNED/unsupported, not shippedfeature.

COMPLETED paid macro/token implementation (2026-11-14T03:14–03:40Z Saturday):
node:delegated-task:command%3Amcp%3A3337f100-2b11-4eb1-beee-e7452235250f%3Adelegate-task%3Ac27a9f02-34f0-411d-af71-00d4f5f73e69
Base7901fa7/currentengine52144a2, release7f6cae264539df31bd216caf5f1e1e7605267baf71866805fd44595a8792aad8
(genuine33a527format unchanged). Measure actual input/back_input/macro_call
Vec/Rc traffic oncsname/ifx+real14493; ONE evidence-backed ownership/allocation
optimization ifsupported. No broadcache/globaltoken/fontidentity rewrite,
sourcebehavior/expansion/error/trace/alignstate/formatlayout changes; ifnew
schema/checkpointdesign needed, stop/reportscopeddecision. Finalfullsuiteonce,
focusedmacro/input/reloadoracles, unchangedfixed/realPDFbytes/gates/ALL55raster
andhardenedauxkeyunion. Paired current7frelease vsnewrelease n>=7/CPU3/frozen
flags/warmcache, replicatekeygain/regression. No concurrentbench/buildagents.
45–60min/cap75, five-minute checkpoints. TMPDIRvar/tmp,CARGO_INCREMENTAL0/
jobs1/newtarget; preserve allretainedtargets. OneSolHIGH onlyafteractualdelta.
Monday00:55 pause verified enabled/bound/future03:12:37 BEFORElaunch,hardstop
inbrief. No polls/manualwake; completionwakes. Userquestions do NOT stopwork.

## Inline back_input optimization reviewed GO and merged

Candidate7370721b876f4f05e637e235286f854244378095, code/tested85b210d5eb333924d910dcc5189afdbf3f2f9710,
origin/t3/measure-macro-token-allocation SHA verified; docs-only later5086c23/
7370721. Parentverified2168rawhashes, manifestd9f59ad9def46f6cb4516df89d453a6010dd190737f2493f096801da129c7baf.
Raw /home/philip/.cache/latex-rs-perf-macro-2026-11-14/, reportlocal
docs/trial/performance-macro-back-input-2026-11-14/REPORT.md.
InputState new Option<Token> inlinebackups, unused inheritedRc retained;
get_next uses token_list_len/get and copiedtoken. Align/page/error/expand
consumers and noexpand/file/list replacements adapted. FormatInputState
capture materializes equivalentone-tokenlist, restore/scrubNone, schema33
unchanged claimed (requires HIGH onallconsumers/snapshot/tokenidentity).
Full556/0/25 at85b210d incl80.4sreloadtraces,2newfocusedstate tests.
Counters back_input allocs:csname6M/10.43M57.5%,ifx4M/5.43M73.7%,144932.38M/11.96M19.9%.
Paired current7frelease vscandidate6381f0ccf08ae070d9146f3005e737226867278bf334a7a4b4b12e9542ebed95
(4114416B) macro .897csname/.872ifx,14493 .963; keyratiosrepeated~3runs.
Startup/long noiselevel, no universalno-regression/absoluteoldruncomparison.
All5PDFs byteequalbaseline/retained, strictoracle55/55+real10/27,fontsCMap
auxkeyunions/status pass supplied. Format a527 unchanged. NOTmergedtrial.

One NEW focused SolHIGH review c0f4b31a (firstthisdelta),25–35min/cap40:
node:delegated-task:command%3Amcp%3A3337f100-2b11-4eb1-beee-e7452235250f%3Adelegate-task%3Ac0f4b31a-4b59-4000-b364-a30bcfdd6fa3
Exact7370721vs7901fa7; ALLInputState/list/start/loc/limit consumers, macro
noexpand/outer/protected/align/output/EOF/errorprinting/scantokens and
structuralcapture/realformat semantics. Independentfocusedvalid+error
oracles, suppliedsuite/stats inspect no fullrepeat; readonlyclean.
HARDSTOPMonday00:55 inbrief; completionwakes/no polling. No activepaid
DeepSeekengineer; awaitGO for source merge, no duplicatedreview.

HIGHc0f4b31a COMPLETEGO exact7370721; /var/tmp/review-macro-7370721/REVIEW.md.
Independent30units/29traces/10freshprograms/snapshotcontrols/genuine33load
pass; all2168rawhashes/stats verified. SmallP3 pairedratiossetdedupbug fixed
by manager in BOTH macro/font benchhelpers; [1,1,2]control n3median1 passes
actualfullsummaryfunctions. Existingallratiosunique, publishedstatsunchanged.
Exactreviewedenginetree merged4a111c6; no duplicatefullsuite/108run. CURRENT
engine85b210d, full556/0/25, release perf-macro-2026-11-14-target/release/lrs-vm
4114416B SHA6381f0ccf08ae070d9146f3005e737226867278bf334a7a4b4b12e9542ebed95.
Genuine33a527formatunchanged. No activeengineer/review aftercompletion.
NextPLANM5 checkpointspike mustbe distinctfromINITEXformatloading: liveVM
input/eqtb/groups/layout/page/PDF/I/Ostate and dependency/invalidation boundary
need audit; inlinebackup nowmaterializescorrectlyinFormatInputState but
formatload STILLscrubslivejob anddelim_ptr runtime-only remains. No false
claimofincrementaleditsupport or unsafeformatshim. Userquestionsdon'tpausework.

COMPLETED paid checkpoint research spike (2026-11-14T03:55–04:13Z Saturday):
node:delegated-task:command%3Amcp%3A3337f100-2b11-4eb1-beee-e7452235250f%3Adelegate-task%3A80906643-3218-4c03-9768-0077bf2a848d
Base667c695/currentengine85b210d556/0/25/release6381f0/schema33a527format.
25–35min/cap45; ONE narrow stableboundary contract, exhaustive State/Vm/Host
continuation coverage/omissions andoutputtransaction/I/Oidentity requirements.
Attempt ONE focusedtest-only actual continuation roundtrip if practical;
in-placeState-only withpreservedruntime is LIMITED diagnostic, notfork/edit
reuse. No formatloadscrub ascheckpoint, no serializedschema/publicAPI/production
behavior change; wholeVM/PDF/I/O gaps explicit. If hooksetup5–10minblocked,
return exact blocker+smallest nextimplementation/red-greenacceptance; no
abstracttoyproof/fullsuite/108rerun/profile/buildsprawl. OptionalownCFGtest
smallbuildCARGO_INCREMENTAL0/jobs1/TMPDIRvar/tmp. Source/format/oldartifacts
immutable, no allocatorbug work. ActualUTC03:54:25 andMonday00:55pause
enabled/bound/future verified BEFORElaunch; hardstop inbrief. Completion
wakes/no polls, no subagents/reviews/PR/mainpush. Userquestionsdon'tpausework.

## Checkpoint research result (no production feature)

80906643/c02b111 COMPLETE on t3/checkpoint-continuation-spike. Manager
verified15hashes and preserved ALL intended evidence including ignoredPDF/log
files via docs-only import. CFG(test) source hooks (dispatch/object/snapshot)
remain ONLY on featurec02b111, NOT merged into production/test tree yet.
Currentengine stays85b210d556/0/25. Researchreport/test-hook.diff+commands
identify the feature to reproduce tests; currentmain lacks those test hooks.

Actual same-Vm State→FormatState→bincode→restore, WITHOUTload_formatscrub,
at firststableVMODE/unshippedpage INITEXboundary passed identicallog/PDF/aux:
484391bytes, PDF16562B13b247de..., log0bc791a8..., auxb4bc37c0....
Contrasting afterpage1 probe differsPDF15434vs15101: ObjectStore formatcapture
drops runtimebodies/used/write_log while PdfDocument retainsreferences.
This proves in-place state roundtrip ONLY: runtime Vm/Host retained, notfresh
process/fork/rollback/editreuse. No outputtransaction or elapsedtime claim.

Manager caveats for nextimplementation: probe DOES NOT check eqtb save-group
stack explicitly despite broadboundaryheading, and noPdfDocument/noobjects
does NOT prove all fontcodes/expansion/attrs/VF/color/regex/Host configuration
are empty/default. Preamble can mutate those BEFOREfirstshipout. RealLaTeX
opensauxstreams/groups, so proposedemptyHost/no-group boundary currently
excludes ordinaryarticleflow. Do NOT promote this spikeguard verbatim.
Next meaningful slice: explicit fail-closed initial checkpoint/profile with
independent-process continuation and log/output/dependency transaction;
normalformatload/schema untouched, unsupported states rejected. No claim
ofgeneralincrementaleditinguntil actualsafe reuse+invalidation demonstrated.

## Active checkpoint implementation (2026-11-14T04:20Z)

One paid DeepSeek engineer launched from f1470c4:
node:delegated-task:command%3Amcp%3A3337f100-2b11-4eb1-beee-e7452235250f%3Adelegate-task%3A93df297a-31e4-434d-9fed-05b9a3735721
Task ID for cancellation: 93df297a-31e4-434d-9fed-05b9a3735721.
Feature t3/live-checkpoint-foundation, isolated checkout
/home/philip/.t3/worktrees/latex-rs/t3-738ce1e1-98fd84febd1aa9bf.
Paid window open Saturday; pause verified BEFORE launch at 04:17:52Z:
enabled, bound to this manager, next 2026-11-16T00:55:00.000Z. Hard stop
included in brief. Budget 45–60 minutes, cap 75; no running-task polling.

Build ONE crate-private experimental, fail-closed checkpoint profile with
independent OS-process continuation. Stable outer vertical mode before first
shipout; strict save-group/input/conditional/alignment/runtime/I/O guards.
Separate versioned envelope, no ordinary format/schema change. Preserve or
reject every State/Vm/Host field; validate source/path/environment/dependencies
before output effects. Log prefix/position transaction; fresh Vm resumes real
scanner/dispatcher without format-load scrub or replaying already-run input.
Baseline versus independent capture/resume must match final log/PDF/aux bytes;
unsupported/corrupt/changed-source cases must reject without damaging output.
Current INITEX-only empty-stream scope excludes ordinary LaTeX documents.
No edit reuse, public CLI, general PDF transaction, or incremental speed claim.

Unreviewed spike hooks c02b111 may be imported explicitly into this feature;
final coherent Sol HIGH review must cover them plus all new implementation.
If missing state prevents the bounded proof, preserve exact failure and stop
rather than expanding into a generic Host/PDF/editor rewrite. Final full Rust
suite once, focused negative/continuation controls; no full 108 rerun or genuine
format build. One target, CARGO_INCREMENTAL=0, jobs=1, TMPDIR=/var/tmp; retain
all existing binaries/formats/evidence. No subagents/review/PR/main push.
Completion wakes manager; no duplicate implementation or review launched.

## Independent-process checkpoint candidate: completed, review pending

Engineer 93df297a completed 2026-11-14T04:58Z. Exact source/test tree
684b29d77e869e16799a63eeac92957d9167ca01, report head 7fd7ef4.
Manager preserved 24 ignored manifest-listed log/PDF/aux artifacts in feature
commit 1152d0e5d86a13dd9609697d2e8fed05aa95be46; source unchanged, GitHub
origin/t3/live-checkpoint-foundation pushed. All 45 hashes verify from the
evidence directory. Initial manager hash command used repository cwd instead
of evidence cwd and failed paths; corrected cwd passes all entries.

Supplied full suite 563/0/25 (556 + 7 checkpoint tests), same schema33.
Independent baseline/capture/fresh-process resume outputs identical:
log983eee9b... (837 B), PDF e00c1c92... (17299 B), auxb4bc37c0... (25 B),
capsule d8ec7bd4... (486221 B). Private INITEX-only profile; ordinary LaTeX,
source edits, open streams, prior shipout/PDF runtime remain unsupported.
Independent restart found skipped SemanticNest::clang; capsule stores live
clang explicitly and rejects delim_ptr. Static version identity is disclosed,
not a build hash/signature. Dependency/log/unsupported-state coverage requires
HIGH review before source merge. No production merge or incremental claim.

One NEW Sol HIGH review of the whole delta against f1470c4:
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3A887759c9-96de-4c6a-900f-f4953b8e3079
Exact candidate1152d0e, including all unreviewed spike-derived code. Focus on
complete live-state/default-runtime boundary, source/dependency/lookup identity,
log/output failure atomicity, actual independent continuation, ordinary CLI
behavior and format preservation. Focused independent controls; supplied suite
accounting, no full suite/108 repeat. Budget30–45min cap60; hard stop Monday
2026-11-16T00:55Z included. Pause reverified enabled/bound/next before launch.
No paid DeepSeek engineer active; await completion without polling or duplicate
review. Current merged engine still85b210d, full556/0/25, release6381f0/a527format.

## Checkpoint HIGH HOLD and bounded dependency repair

HIGH887759c9 completed HOLD exact1152d0e. Report and independent repros:
/var/tmp/review-checkpoint-1152d0e/REVIEW.md (manifest alongside).
R1 P1: continuation font/input lookups and absent VF are not closed over;
valid future cmss10 TFM shadowing and absent-to-present valid cmr10.vf both
resume successfully with changed output. Future input scope not enforced.
R2 P2: changed effective LRS_LOG_OPENOUT changes resumed log unnoticed.
R3 P2: decodable one-bit saved-register corruption changes4242 to4243.
Independent seven tests passed; supplied563/0/25 and all45 hashes verified.

Manager repaired SMALL R2/R3 directly on completed feature as ad5515e0b8e6e2b9f1b5d07ee0e87bb5e50f07c7
(origin/t3/live-checkpoint-foundation, pushed). Shared ordinary io helper for
effective log setting; capture/check pre-append. V2 frame LRSCKFR2/length/SHA256
validates payload BEFORE decoding, engine identity checkpoint-v2; .lfmt33
unchanged. Tests cover actual resume env0/false plus decodable one-bit register
mutation; all seven focused tests pass. Existing V1 evidence remains historical,
docs explicitly HOLD; no full suite rerun and no source merged to trial.
Initial cargo/rustfmt commands failed PATH lookup; used /home/philip/.cargo/bin
and retained /var/tmp/live-checkpoint-target successfully. No artifact removal.

One paid DeepSeek substantive R1 repair launched after UTC05:09Z/notes and
enabled/bound/nextMonday00:55 pause verification (Saturday allowed):
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3Ae288805e-76b0-4a17-8845-3ccbd0ccb078
Explicit dependent base ad5515e to merge into its prepared checkout. Budget
35–50min/cap60, five-minute setup checkpoint, HARDSTOP2026-11-16T00:55Z.
Require enforceable bounded future-resource/negative-lookup closure BEFORE
append/output; no positive-only list, lexical regex, unchecked manifest,
fixture hardcoding, silent after-effects failure, or general PDF/Host rewrite.
If bounded closure is impractical, preserve runnable reds and exact blocker;
do not force green. Preserve manager R2/R3 fixes, new separate evidence,
focused actual review repros and one final full suite if a coherent fix lands.
No full108/format build, no subagents/review/PR/mainpush, no polling.
Needs one fresh Sol HIGH recheck after actual repair, not duplicate review now.
Current merged production remains85b210d556/0/25/schema33 unchanged.

## Lookup repair completed; rollback contract under HIGH recheck

e288805e COMPLETE; feature origin/t3/bound-checkpoint-dependencies exact
278172c40a9cfadc456e990f070a069dc03aa081, tested source cc02b9062aedc8a3a4c421d8b9e42964d0164a59.
Source unchanged after tested head; manager verified76evidence hashes and
actual GitHub remote. Report REPORT-R1-2026-11-14.md in checkpoint docs.
Supplied full565/0/25, focused9/0; originalR2/R3 fixes retained.
Captures positive and negative VF lookups; preappend revalidates entries.
Host lookup seams enforce key/path/hash closure during continuation. Unknown
future fonts/input/missinglookups are refused, not supported resources.

CONSEQUENTIAL scope change: unknown lookups discovered DURING execution
roll back uncommitted log append and newly created outputs, rather than
pre-execution proof. Do not silently equate this with original before-effects
requirement. One fresh HIGH must validate rollback/ordinary late failures,
pre-existing paths and aliases, resolver bypasses, guard lifecycle and normal
Host behavior. No source merge or new acceptance inferred from unit counts.

One NEW SolHIGH recheck exact278172c against prior1152d0e/f1470c4:
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3Afc4d38ab-1129-4c00-b78e-5d5287dfec17
Budget25–40min/cap50, original review/repros mandatory plus late-violation
afterwrite/close/shipout and repeated/alias output controls. Focused only;
no fullsuite/108/formatbuild. ActualUTC05:36:56Z Saturday open; pause verified
enabled/bound/nextMonday2026-11-16T00:55Z before launch; hardstop inbrief.
No activepaidDeepSeek engineer. Awaitcompletion, no polling/duplicate review.
Current trial source stays85b210d556/0/25; capsule feature remains unmerged.

2026-11-14T05:43Z: recheck fc4d38ab FAILED before report with automated
"content flagged for possible cybersecurity risk". This is not a source
finding or GO. No code changed, no merge. Capabilities refreshed after error;
same authorized codex/gpt-6.1-sol HIGH remains available, no provider fallback.
One replacement local Rust/TeX correctness review with a shorter ordinary
file-handling brief (platform restrictions explicitly respected):
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3A86477f36-1e58-427d-a49d-f5dbd458d6ee
Exact278172c, unchanged scope/finding history, rollback and file preservation
still require actual review. Prior task terminal failed; no concurrent or
duplicate review, no cancellation required. UTC05:43:28 Saturday allowed;
pause enabled/bound/nextMonday00:55 reverified before launch, hardstop inbrief.
Await completion without polling. No active DeepSeek engineer.

## Checkpoint R4 manager repair and focused recheck

Review86477f36 COMPLETE HOLD exact278172c: /var/tmp/review-bound-278172c/REVIEW.md.
PriorR1–R3 independently passed; onlyR4 repeated attempt-created output open
was falsely refused. Ninefocusedtests/23additionalcases passed as reported.
Manager repaired R4 on completed feature checkout: commit12c02537210397141681c3e0dd9230d98babea9d,
GitHub origin/t3/bound-checkpoint-dependencies pushed. LookupGuard owns only
successful File::create entries by canonicalparent+filename; repeated regular
path/./alias allowed, pre-existing and final symlink entries still refused.
Host records ownership only after successful creation. New integration test
proves repeat FIRST/SECOND output/log/PDF/aux equality and late-refusal cleanup
after both opens while preserving keep.txt. All10focusedtests pass.

Manager adopts narrower rollback semantics ONLY as crate-private prototype
engineering scope: no before-effects/observer-isolation guarantee, no panic or
failed-cleanup-I/O recovery, no general binary-write transaction. Ordinary TeX
errors retain output; INITEX dump writes not covered. DESIGN corrected its
contradictory before-any-output claim. No new corpus/user waiver or public API.

One full suite on exact12c0253 source RUNNING at handoff; execsession97874,
log /var/tmp/checkpoint-r4-full-suite-2026-11-14.log. Finished earlier test
groups and trace_logs; format_reload_equivalence still running at last read.
Do not start duplicate suite; recover exit/result and sum actual counts.
Report REPORT-R4-2026-11-14.md says suite pending; update docs-only afterward.

One NEW focused SolHIGH R4 recheck (not another full review):
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3A04fa73c0-1657-4305-832c-8f6436ef6e8a
Exact12c0253, previousreport mandatory, small output/alias/late-refusal controls,
scope semantics explicit. Budget15–25min/cap35; hardstopMonday00:55 inbrief.
ActualUTC05:51:08/05:53:47 Saturday open; future pause enabled/bound verified.
No activeDeepSeek engineer or other review. Await completion, no polling.
Current merged production remains85b210d556/0/25/schema33; checkpoint unmerged.

## Reviewed checkpoint foundation merged (current state)

2026-11-14T05:58:26Z Saturday allowed. HIGH04fa73c0 COMPLETE GO exact12c0253:
/var/tmp/review-r4-12c0253/REVIEW.md. R4 closed, ten focused tests and21
independent fixture cases pass; previousR1–R3 conclusions retained. Manager
recovered execsession97874 exit0, summed24sections566/0/25; full trace/reload
passes. Log209c01d297fd689f088579f77c714141866f8200731370ed52933c36ee37fd76
preserved in evidence-r4-2026-11-14 (manifest self-excluded). No repeat suite.

Exact12c02537210397141681c3e0dd9230d98babea9d merged --no-ff as
ff5dd8bc59afdd6c1e81b2900565fc4fdd7aff9f. Staged engine/scripts/bench/Cargo/
vendor tree equals reviewed candidate exactly; merge clean, ownnotes preserved.
CURRENT engine/source12c0253, full566/0/25, schema33 unchanged. Retained release
6381f0 and genuinea527format are unchanged older artifacts, not rebuilt to
claim this source. Capsule remains separateV2; private INITEX-only continuation.
No publicCLI/ordinaryLaTeX/editreuse or speed claim; accepted rollback scope
and exclusions in DESIGN remain. Corpus106verified+2acceptedlimitations and
font6-only deferral unchanged. Next slice should demonstrate honest same-prefix
suffix-edit reuse experimentally before general LaTeX/I/O widening.

Next paid DeepSeek research/test-only slice launched from a782a7e:
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3A7faccb48-03fb-4db0-8e85-ad4aee6bf679
Same-prefix suffix-edit reuse experiment. ActualUTC2026-11-14T06:00:22Z
SATURDAY allowed (weekday06–10 rule does not apply). Pause enabled/bound/
nextMonday2026-11-16T00:55 verified BEFORElaunch; hardstop inbrief.
Budget25–35min/cap45, five-minute setup checkpoint. Audit actual buffered
input/cursor/TCX/lookahead; ONE cfg(test) independent originalcapture → actual
suffixedit → freshresume versus cleanEDITEDrebuild proof, changed output versus
original, meaningful savedprefix/macros/registers not replayed. Enforced prefix/
cursor identity; reject overlapping edits/resources/env before outputeffects.
No capsule-hash rewrite or skipped validation pretending to establish reuse.
Ordinary production unchanged-source checkpoint contract MUST stay unchanged.
Narrow INITEX/resourceclosed scope; no LaTeX/API/generalinvalidation/speedclaim.
If runnable setup blocked, preserve exact blocker/smallestchange rather than
designloop. Focused only, one own target/no fullsuite108/formatbuild, no
subagents/review/PR/mainpush. Completion wakes, no polling. All resulting
experimental source unmerged pending manager assessment/review.

## Test-only suffix-edit experiment complete; focused HIGH pending

7faccb48 COMPLETE exact60a11e51efdf2b9596e6b1e53d27ae7f3c00718c on
origin/t3/test-edit-aware-prefix-reuse (actual GitHub SHA verified). Report
docs/trial/EDIT-AWARE-PREFIX-REUSE-2026-11-14.md and evidence dir. Manager
verified17manifest entries including HASHES.sha256 (18evidencefiles tracked).
Source delta is cfg(test) only; production fullsourceidentity remains unchanged.
Supplied11focusedtests/0failed; no fullsuite/corpus/formatbuild/timings.
Originalcapture→actualsuffixedit→freshVmresume equals cleanEDITEDrebuild
for log/PDF/aux, and all3 differ original uninterrupted outputs. Prefix466B,
next_line15, physical25→26lines, warningnumbers21–22→22–23. Prefixmarkeronce,
savedmacro/count4242 used; no replayed everyjob/startupbanner.
Boundary binds raw consumed+buffered prefix through first unread physical
line; validates restoredcurrentline/cursor/buffer/endlinechar, identityTCXonly.
Ordinary INITEX/no-group/no-stream/resourceclosed restrictions still apply.

One NEW focused SolHIGH review of test-only proof before any code merge:
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3A56ed91f3-4282-4185-b342-1a4d34e6596a
Exact60a11e5 againsta782a7e; lineboundary/rawprefix/lookahead/cursor/TCX,
plan-versus-capsule binding, realindependentreuse, negativecontrolsnotmaskedby
staleoutputs, duplicatedresumehelpers/deps/rollback. Focusedonly20–30min/cap40,
no fullsuite/108/formatbuild. ActualUTC06:15:29Z Saturdayallowed; futureMonday
00:55 pause enabled/bound verified BEFORElaunch, HARDSTOPinbrief.
No activeDeepSeekengineer. Awaitcompletion withoutpolling/duplicatereview.
Current merged engine12c0253/full566/0/25/schema33; edit source remainsUNMERGED.

## Edit-plan review HOLD repaired by manager; focused recheck pending

HIGH56ed91f3 COMPLETE HOLD60a11e5; /var/tmp/review-edit-60a11e/REVIEW.md.
Positive editedreuse and11focusedtests independently pass. R1 P2 plan wasn't
associated with the actual capsule passed to resume: normalized-line equality
could hide a different consumed raw prefix/TCX. R2 P2 malformedcursor control
was masked by LogMismatch after positive completed outputs. Fresh review
control confirmed actual cursor rejection; original evidence claim corrected.

Manager fixed both on feature t3/test-edit-aware-prefix-reuse exact
7b75001d06faca701664593afe84fb00b1891087, pushed GitHub. EditPlan fingerprints
exact capsule encode; edited resume checks association BEFORErestore/output.
New real two-capture samepath/consumedwhitespace test verifies normalized
source equal but rawhash different; planA/capsuleB refuses specifically and
preserves B's files. Cursor test now has fresh capture/noPDFaux and requires
UnsupportedBoundary plus buffer-cursor reason, unchanged prefix/capsule.
All12focusedcheckpointtests pass. No production change/fullsuite/corpus/format
run. Separate repair evidence23manifestentries+manifest alltracked; original
evidence preserved. Script updated12tests/separatedocs/crosscapsulearchive.

One NEW focused SolHIGH R1/R2 recheck exact7b75001 (not broadduplicate):
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3Ad84da923-dc44-449b-97ba-f373c8ca724f
Budget15–25min/cap35; actualUTC06:21:42Z Saturdayopen, Monday00:55pause
enabled/bound/future verified before launch, HARDSTOPinbrief. No activeDeepSeek.
Awaitcompletion withoutpolls. Current production12c0253/full566/0/25/schema33;
editprototype stillUNMERGED and no publicediting capability claim.

## Test-only edit-reuse proof reviewed and merged

HIGHd84da923 COMPLETE GO exact7b75001; /var/tmp/review-edit-7b75001/REVIEW.md.
Fresh independent compilation12focusedtests/0fail, actual capsuleassociation
and intendedcursor refusal/artifactpreservation pass. All23repairhashes verified.
Exact7b75001d06faca701664593afe84fb00b1891087 merged --no-ff as
3ef85de736fc4a2a6d4dd5600303959bc3d20f7d. Staged engine/scripts/bench/Cargo/
vendor tree equals reviewedcandidate exactly. Productioncode unchanged;
566/0/25 remains lastACTUALfullsuite, no inferred568total. Twelvefocused on
testonlyeditedreuse are separately verified. Schema33/oldartifacts unchanged.
Proof remains narrow INITEX/noTCX/firstunreadline/resourceclosed. No public
editing API/ordinaryLaTeX/timing claim. Ordinary compiled checkpoint still
rejects ANYsourceedit. Next bounded slice: separate explicit versioned internal
edit-aware capsule/profile storing prefix identity at capture, without caller
supplying old source or pairing independentcapsules/plans; preserve oldprofile.

Next paid DeepSeek implementation from4c2ad66:
node:delegated-task:command%3Amcp%3A591f13fa-446f-43fa-bfa9-73278ea0d3b6%3Adelegate-task%3Ad7ca6a55-8bb8-45cc-8a51-28fb945270f9
ONE compiled crate-private versioned suffix-edit capsule/profile; prefixraw
identity/cursor/translation metadata derived at capture, serialized with owned
snapshot; resume needs onlycapsule+currentsource, NOToldsourcebackup or free
plan/capsule pairing. Preserve ordinary full-source-equality profile unchanged,
schema33/normaldispatch unchanged. Reuse exact reviewed narrow INITEX boundary,
closedresources/absentVF and limitedrollback; no generalLaTeX/editor/PDFtransaction.
Independent savedcapture→actualedit→freshresume vs cleanEDITEDrebuild exact
logPDFaux, no replay, negativefreshcaptures with specificrefusals. Share resume
preflight if practical without an unchecked bypass. One finalfullsuiteactual,
no full108/formatbuild/referencecampaign/timingclaim. Own target incremental0,
jobs1/TMPDIRvar/tmp; no retainedartifactchanges. NewcoherentHIGHbeforemerge.
Budget40–55min/cap70,5mincheckpoint, HARDSTOPMonday00:55 inbrief. ActualUTC
06:28:09Z Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch.
No other activeengineer/review; completionwakes, no polling.

## Compiled V3 edit-aware candidate complete; HIGH pending

d7ca6a55 COMPLETE origin/t3/edit-aware-checkpoint exact
fb93877f2f1347ae03a5825670324a2b965283b1 (GitHubverified), tested source
00d5b7423c396c6623f5e735da1432867f080c7d; laterdelta docs/evidence only.
Report EDIT-AWARE-CHECKPOINT-PRODUCTION-2026-11-14.md and newevidencedir.
Manager verified95MANIFESTentries inclHASHESfile (all96filestracked perarchive).
Supplied focused15/0, full571/0/25, onefinalsuite; retainedgenuine33a14707ec
format actualmap/primitives test passed. Not newa527formatbuild/proof.

V3 distinctframe/capsule/profile captures rawprefixlen/digest/firstunreadline/
linecount/endlinechar from actualsource+VM. Freshresume requiresonlycapsule+
currentsource, backupabsent during test. ExacteditedlogPDFaux vs cleanrebuild,
differentoriginal, savedmacro/register4242/prefixonce/linewarningshift. CRLF/
trailingspaces/no-finalnewline/netdeletion cases pass supplied. Freshnegative
cursor/prefix/state/path/profile/env/resource/absentVF/frame/lateoutput controls.
Sharedtypedresumebody replacesduplicatedcfgtestprototype; oldV2layout/frame/
fullsourcecontract and .lfmt33 claimedunchanged. No publicCLI/ordinaryLaTeX/
generalinput/editor/timingclaim. Source remainsUNMERGED pendingactualreview.

One NEW batched SolHIGH for entire coherent V3delta against4c2ad66:
node:delegated-task:command%3Amcp%3Adee9ea1e-23b7-424f-ae91-e08abaf5b00a%3Adelegate-task%3A2feb7c07-d81d-4245-9247-bfbd026b2548
Exactfb93877, bodyassociation/rawprefix/cursor/TCX/lookahead/EOF, sharedV2
compatibility and lookup/log/rollback, retainedcoverage notweakened, actual
separateprocessproof andfreshnegativeerrorreasons. Focusedindependent only,
suppliedsuiteaccounting no repeatfullsuite/108/formatbuild/benchmark. Budget
30–45min/cap60, HARDSTOPMonday2026-11-16T00:55Z inbrief. ActualUTC07:02:10Z
Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch. No activepaid
DeepSeekengineer, no otherreview. Completionwakes; no polling/duplicates.
Currenttrial stillproduction12c0253/full566historical+reviewedtestproof7b75001,
schema33; no inferredfull571currentmain claim beforeV3merge.

## V3 internal edit-aware profile independently GO and merged

HIGH2feb7c07 COMPLETE GO exactfb93877; /var/tmp/review-prod-fb93877/REVIEW.md.
Independent15focused/0fail plus extra process controls: genuine two-capture
rawprefix association, bufferlookahead/endlinechar, actual changedTFM, late
lookup/pre-existingoutput rollback all pass; V2 fullsource unchanged. All96
tracked evidence/hashfiles verified; supplied24sections571/0/25 checked.
Exactfb93877f2f1347ae03a5825670324a2b965283b1 merged --no-ff as
f26f73f0042ac2b80c867d9b2cedbe31b5a48ab6. Stagedengine/scripts/bench/Cargo/
vendor tree equals reviewedcandidate exactly; clean merge, ownnotes preserved.
CURRENT compiled source00d5b74/full571/0/25/schema33. SeparateV2ordinary
fullsource andV3rawprefixedit profiles; bothcrateprivate, no CLI/editor/public
feature. ActualLaTeX documents still rejected by INITEX/groups/streams/runtime
constraints. No new benchmark/releaseartifactbuild/formatbuild/full108rerun.
Retained6381f0release/a527format unchangedolderartifacts; a147format load was
the explicit genuine33 proof supplied for this delta. Current testcase binary
is /var/tmp/edit-aware-prod-target/debug/deps/lrs_vm-a7deaa6d1f4f3644,
SHA710b38bdf248edb09c9bf3976e776ea99873893f491c1b6b4f7b7fbfa546f00c.
Next meaningful gap is genuine loaded-format LaTeX paragraph boundary: actual
savegroups/openaux/dependencies/runtime coverage before firstshipout, not a
claim current INITEX profile already supports it.

Next paid DeepSeek research fromd0c0d78 (no production change authorized):
node:delegated-task:command%3Amcp%3Adee9ea1e-23b7-424f-ae91-e08abaf5b00a%3Adelegate-task%3Ac1477d52-ac05-4460-a417-1327a4092073
Actual genuine-loaded a527schema33 simpleLaTeXarticle stableparagraph BEFORE
firstshipout: measure exactrefusals/groups/openaux/runtime/inputhistory and
serializecoverage, not guess. ONEcfgtest StateDTO/bincode/restore continuation
diagnostic with retainedVm/Host permitted ONLY labelledsameprocess; compare
logPDFaux with separateuninterruptedarticle. Auxflush/path/offset/handle
replacement experiment tied to actualarticle if practical. First actualmissing
state observable if red, exactremainingVm/Hostrequirements if green. Concrete
smallestnextfresh-processslice, no broadtransaction/editorrewrite/guardloosening.
25–35min/cap45,5minsetupcheckpoint, no fullsuite108/formatbuild/benchmark,
one own target/no retainedchanges. Testhooks remainunmerged forlaterreview.
ActualUTC07:08:59Z Saturdayallowed; nextMonday00:55pause enabled/bound verified
beforelaunch, HARDSTOPinbrief. No otherengineer/review, no polling.

## Genuine article boundary research complete (same-process only)

c1477d52 COMPLETE featureda5e6cae8ca22fe1cd563cd925bc91e30f28bcdb,
origin/t3/latex-article-continuation-research verified. Manager imported ONLY
report/evidence and verified17manifesthashes. The~889linescfgtesthooks remain
UNMERGED/unreviewed; source-diff.patch retained, no source support inferred.
Actual article with genuinea527format beforefirstshipout: positiveVMODE,
unshippedfirstparagraph, savegroups0/cond0/paramstack0,4inputlevels incltop
Macro142tokens and4FileDatarecords butin_open1. Original11refusals mostly
INITEX/one-file/bufferformula/interaction constraints; actual omittedHost data
is open stream1 article.aux. AllPDF/font/runtime stores pristine;43fontdeps.
StateDTO8,095,047B/19629tokens capture-restore-capture fixedpoint; sameVmHost
retainedcontinuation logPDFaux equal independent uninterruptednative run.
Auxstream1position8 durableprefix8B backslashrelax+space+LF; flush/reopenappend
sameprocess alsoexact. This is NOTfresh-processsupport; singlepassunresolvedref
only. Researchreport names remaining ownership/data requirements; followactual
stack rather than assuming activegroups. Prefer a token-frame-free mainfile
boundary if practical, otherwise explicit serializedframe validation.
Current compiled support stays reviewedV2/V3 INITEX, full571/0/25/schema33.

Next paid DeepSeek bounded implementation fromc7e2f77:
node:delegated-task:command%3Amcp%3Adee9ea1e-23b7-424f-ae91-e08abaf5b00a%3Adelegate-task%3Abe0cf977-e100-4b31-afee-3879b5430d24
ONE separate compiled loaded-format/oneaux checkpoint profile, unchangedsource
only. Bindactualsuccessfulformatloadprovenance; allsavedState versus freshHost
resume withoutformatloadscrub/replay. Prefer mainfiletoken-frame-free stable
paragraphpoint; ifmacroframes retained validateactualsnapshotcoverage. No
savegroups/cond/parameter/nest/runtime widening. Captureactualstreamid/path/
durableauxprefix/hash/position; appendonlyfreshresume aftervalidation. Captured
auxbaseline ownership DIFFERENT from attemptnewoutputs: late-refusal rollback
restoresprefix notdeleteaux; dynamiccontrolledauxreadback allowedexactpath,
unknownotherresources stillrefused. Independentarticlefreshprocess logPDFaux
equality andfreshnegativepreservation matrix required, no sameVmclaimassupport.
One finalfullsuiteactual; no full108/formatbuild/referencecampaign/benchmark.
Budget45–60min/cap75,5minsetupcheckpoint; no subagents/review/PR/mainpush.
ActualUTC07:33:37Z Saturdayallowed, nextMonday00:55pause enabled/bound verified
beforelaunch, HARDSTOPinbrief. Relevantresearchhooks remainunreviewed unless
explicitlyusedandcoveredbyfinalcoherentHIGH. Docsimportinitiallyskippedignored
files; manager forceaddedall17manifestentries in c7e2f77, evidencecomplete.
No otheractiveengineer/review. Completionwakes, no polling.

## Loaded-format oneaux candidate complete; coherent HIGH pending

be0cf977 COMPLETE featureorigin/t3/loaded-format-aux-checkpoint exact
5a37fca7b49e4059665ae759760e4f538923c644 tested/pushed (GitHubSHAverified).
Report LATEX-LOADED-FORMAT-CHECKPOINT-2026-11-14.md. Parentverifiedall13
manifestentries inclreport. FullWORKSPACE618/0/30 supplied (not directly571
native comparison); focusedloaded5/0 ignoredoptin, existingcheckpoint16/0/5ignored.
V4frame/capsule separate, actualsuccessfulload_format provenance/hash/ident/
interaction, fullsource+allFileDatahistory, onecapturedaux actualpath/id/@mainaux/
durableprefix/position. Preferredtoken-frame-freeboundary inputlevels2/files4,
no groups/cond/params/nest, unshippedfirstparagraph; pristinePDFruntime.
FreshloadedVmHostresume exactnative log2916B/PDF28647B/aux66B, no replay,
singlepassunresolvedref explicit. Auxprefix8B3345a075... restoredonlaterefusal,
newoutputsremoved/otherfilespreserved. Dynamicauxreadbackexactpath allowed.
Disclosed captureexisting-output detection POSTopenout mayfollowTeXtruncation;
notpreopenfilesystemtransaction. V2/V3andformat33 unchangedclaimed. UNMERGED.

One NEW batched SolHIGH entire coherent V4delta againstc7e2f77:
node:delegated-task:command%3Amcp%3Aab342a50-81e3-45f8-ae97-f8d39bebd2e8%3Adelegate-task%3Acdcca175-af82-4700-bb40-ee0360747bdf
Exact5a37fca. Freshprocess/formatloadprovenance/normalformatpathregressions,
inputhistoryandruntime, capturedauxvsnewownership/path/append/rollback/dynamic
readback, intendednegativeerrorreasons, V2V3compatibility. Sourceordinaryload
nowhashesformat/canonicalizesUTF8path; no assumptionofzeronormaloverhead.
Focusedindependentcontrols, inspect618workspaceaccounting not repeatfullsuite/
108/formatbuild/benchmark. Budget30–45min/cap60, HARDSTOPMonday00:55 inbrief.
ActualUTC08:13:50Z Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch.
No otherengineer/review; completionwakes/no polls. Currentmergedsource00d5b74/
full571/0/25/schema33; no618mainclaim beforeactualreview+merge.

## V4 HIGH HOLD: coherent provenance/append repair active

HIGHcdcca175 COMPLETE HOLD exact5a37fca; /var/tmp/review-loaded-5a37fca7/REVIEW.md.
F1 P1 aux.path validated but aux.name append canfollowretargetedparentalias
andwriteunrelatedexistingfile (unchangedcapsule realrepro). F2 P1 currentdisk
packagehash cancertifydifferentbytesfromthoseactuallyexecuted beforecapture.
F3 P2 savedFileData/buffer notassociated withvalidateddisk/history; reframed
storedtext changesrenderdespiteunchangedsourceidentity. F4 P2 normalformatload
newUTF8canonicalpathrestriction regression. F5 P2 secondappendacquisitionfailure
returnsafterVmstate/log/TLSguardpublication, callerthread/VM leftdirty.
Independentloaded5/5 andV2V3 16/16 passed; nativefull572/0/30 supplied,
legacy46 => workspace618/0/30. V4sourceUNMERGED, no supportapproval.

Manager SMALLF4 repair exact7f44a7e13dd1d24250cae4bbd7f761471ab01cf5 on
origin/t3/loaded-format-aux-checkpoint pushed. Ordinaryloadsuccess independent
ofcanonicalUTF8representation; optionalprovenanceNone onunsupportedpath,
checkpointprofilemustrefuseit, no lossyidentity. NewignoredUnix genuineschema33
bytepathname+ASCIIlink ordinaryload/run regression passed1/0. Initialtest
expectedarticle.pdf though helperwrites spike.tex; correctedspike.pdf assertion,
rerunpasses. No fullsuiteafterF4. REVIEW-REPAIRS.md separatefromoldmanifest.

One paidDeepSeek coherentF1/F2/F3/F5 implementation (not smallfixdelegate):
node:delegated-task:command%3Amcp%3Aab342a50-81e3-45f8-ae97-f8d39bebd2e8%3Adelegate-task%3A4b22f5d9-5c96-4ca8-ac4a-b45186da68d1
Explicitdependentmerge7f44a7e into preparedtrialcheckout. Actualbytesread/path/
translationprovenance, FileData/restoredcurrentbufferassociation, validatedaux
canonicalappendtarget andspellingbinding, acquirehandlesbeforestate/guardpublish
plusinprocessfailure/retry tests. PreserveF4/oldV2V3/schema33/tinyV4scope.
Freshoriginalreviewrepros/specificrefusals andonefinalnativefullsuiteactual;
no full108/formatbuild/reference/benchmark. Budget40–55min/cap70,5minsetup,
HARDSTOPMonday2026-11-16T00:55Z inbrief. ActualUTC08:25:15Z Saturdayallowed,
pauseenabled/bound/futurereverifiedbeforelaunch. No otherengineer/review;
completionwakes/no polling. Currentmerged00d5b74/full571/0/25 unchanged.

## V4 repair candidate complete; exact-head HIGH recheck pending

4b22f5d9 COMPLETE ownorigin/t3/repair-v4-review-findings exact
d43aba92fd931c89ff92f546e1696236d3b40716 (GitHubverified), testedsource
b0b11458a8c897bbdb4e54dd5b54944510e3f7d4, laterdelta docs/evidence only.
Parentverified16newmanifesthashes. Report LATEX-LOADED-FORMAT-CHECKPOINT-REPAIRS-
2026-11-14.md; oldevidenceuntouched. Suppliedloaded10/0/native572/0/35;
notworkspace618native. FramingnowLRSCKFR5/LRSCKPT5 envelope5/profile2,
oldV4rejectedbeforebincode; V2V3/format33 unchangedclaimed.
F1canonicalspellingbinding+validatedcanonicalappend, F2currentdisktranslated
linecomparisonagainstretainedFileData (NOTnormalreaderrawprovenancetracking),
F3perrecordpath/index/order/main/linehash/next+buffer/line/endlineassociation,
F5localacquisitionofbothhandlesbeforeVm/guardpublication. ManagerF4retained.
Freshpositive logPDFaux exact andoriginalreviewcontrols suppliedgreen.
AllremainUNMERGED untilindependentrecheck; reportnotselfGO.

One NEW focused SolHIGH coherentF1–F5 recheck:
node:delegated-task:command%3Amcp%3A22e54199-97a7-4e4d-b972-025a74d0ff9f%3Adelegate-task%3A8a0f8cee-8e01-4cfe-ba0f-6d128d43d478
Exactd43aba9 againstpriorHOLD5a37fca/manager7f44a7e; actualaliasretarget,
executedhistoryversusdisktranslation/provenancescope, restoredtext/buffer,
normalUTF8pathbehavior, inprocessfailedappend+retry/threadguard lifecycle.
Focusedindependentcontrols/suppliedsuiteaccounting, no fullsuite/108/formatbuild.
Budget25–40min/cap50,HARDSTOPMonday00:55inbrief. ActualUTC09:58:49ZSaturday
allowed (weekday06–10blockdoesNOTapply); pauseenabled/bound/futureverified
beforelaunch. No activeDeepSeekengineer orotherreview. Completionwakes,
no polling/duplicates. Currentmergedcompiled00d5b74/full571/0/25/schema33.

## Loaded recheck HOLD: remaining raw-file semantic gap

HIGH8a0f8cee COMPLETE HOLD exactd43aba9; /var/tmp/review-loaded-d43aba92/REVIEW.md.
F1/F3/F4/F5 independentlyclose; loaded10/0 andV2V3 16/0 plusfreshcontrols pass.
F2-R nowP2: package rawtrailing-space/CRLFchange preservesnormalizedlines, but
saved pdfmdfivesum file result retainsOLDrawdigest. Genuinecapsulecapture/resume
succeedyetcleanCURRENTnativePDFprintsNEWdigest. ClosedFIFOonlycoordinates
completedprecapturechange; notobserverrace/forgedcapsule. Normalizedcomparison
alone cannotcertifyallrawfileobservations. Source/historyclaims remainHOLD.

One paidDeepSeek boundedremainingF2-R repair:
node:delegated-task:command%3Amcp%3A22e54199-97a7-4e4d-b972-025a74d0ff9f%3Adelegate-task%3Aa8547805-50c7-4bb7-b88e-dae58eb7c9a8
Explicitdependentmerged43aba9 into preparedtrial. Eitheractualinitialread/raw
observationreceiptbinding, OR explicitlyenforcedprivateprofileexclusionafter
unrepresentedrawfileutility bytes/metadataobservations (reviewerallowsbounded
exclusion). No sourcegrep/normalized==rawclaim; cover md5file/filedump/filesize/
filemoddate/missingqueries, stringmd5normal. Actualreviewrawsemanticrepro must
refuseorcorrectlybind; normalized-onlychange controlhonest. PreserveclosedF1/F3/
F4/F5/V2V3/schema33, ordinaryTeXbehavior. Onefinalnativefullsuiteactual and
freshpositive/focusedcontrols; no full108/workspace/reference/formatbuild/benchmark.
Budget30–45min/cap60/5minsetup; HARDSTOPMonday00:55inbrief. ActualUTC10:09:05Z
Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch. No otheractive
engineer/review, no polling. Currentmerged00d5b74/full571/0/25; loadedunmerged.

## Raw-file ledger candidate complete; HIGH scope recheck pending

a8547805 COMPLETE ownorigin/t3/guard-raw-file-observations exact
3415cace9ed4483e3757175387cab25da1f311ec GitHubverified, source486fb47afc60249e4dce40ba83cf607d7f1e7b47;
laterdelta docs/evidence only. Parentverified21manifestentries inclreport.
Suppliedloaded14/0/native572/0/39. Exactreviewrawsemanticrepro capture20,
sameVMcancontinue; fourutilities/missingqueries trackedactualrequest/path/result
inruntimeledger, replayedatcapture; stringMD5/zerodumpunrecorded,1024overflow
refuses. Originalnormalreader unchanged; notrawinputprovenance receipts.
Profile/engine r3/v3 rejects r2, V5DTO/format33 unchangedclaimed.

CONTRACT concerns for recheck: ledger NOTserialized; report excludes utility-only
files changed AFTERcapture. Capturedauxexemption cancurrentlyuseCURRENTpath
resolution; need verify unrelated/missingrequestlateraliasaux notexempted.
No automatic acceptance of dependency/invalidation weakening. KnownFileData
history stillrawcheckedatresume; normalizedinput alone isn'tallrawsemantics.

One NEW focused SolHIGH actualcontract/F2-R recheck:
node:delegated-task:command%3Amcp%3Aade1e59e-c312-48e1-9295-4e974d8ebd85%3Adelegate-task%3Ad8290376-3e54-4462-92c4-e8bda24bba96
Exact3415cac. Fourutilityobservation/missing/overflow/reset, auxexemptionoriginal
identity, capture→changeutility-onlyfile→freshresume andscope, previousclosed
controls/ordinarybehavior. Focused25–40min/cap50,no fullsuite/108/formatbuild.
First attempted orchestration script had an unescaped backtick in its JS task
literal and failed BEFORE delegate invocation; no task was launched. Corrected
brief launched once asabove, no duplicate. ActualUTC10:44:25Z Saturdayallowed;
pauseenabled/bound/futureverifiedbeforelaunch,HARDSTOPMonday00:55inbrief.
No activeDeepSeekengineer; awaitcompletion/no polling. Currentmergedsource
00d5b74/full571/0/25/schema33; all loadedprofilecode remainsUNMERGED.

## Raw-ledger HIGH HOLD: original aux identity and persistence

HIGHd8290376 COMPLETE HOLD3415cac; /var/tmp/review-raw-3415cace/REVIEW.md.
P2 auxexemption usesCURRENTresolution: originallymissing/arbitraryexternal
request laterredirectedtoarticle.aux becomeswronglyexempted; actualunchanged
capsulecapture/resume printsOLDresult vscleanCURRENTnative. Bothrealcases
independent. Loaded14/0,V2V3 16/0; F1/F3/F4/F5remainclosed, native572/0/39
suppliedverified. Utility-onlyfilesaftercaptureresumeunchecked confirmed;
reportexplicitcapture-onlyexclusion is NOTaccepted ascompleteinvalidation.

One paidDeepSeek coherent originalidentity+persistence correction:
node:delegated-task:command%3Amcp%3Aade1e59e-c312-48e1-9295-4e974d8ebd85%3Adelegate-task%3A6d7815a8-e522-473e-8bd0-0e52cd17aee7
Explicitdependentmerge3415cac into preparedtrial. StampORIGINALtarget/role
atutilityobservation, genuineownedauxearlymissingprobe narrowlyrecognized;
arbitrarymissing/externalalias mustnotbeexempted bylaterresolution. Persist
typedreceipts innewversionedloadedcapsule; validateexternalrequests BEFORE
resumeappend/restore too. Actualcapture→change/remove/appearutility-onlyfile
controls mustrefuse, no silentcapture-onlyclaim. Newlayoutrequiresnewframing/
profile/engine notserde-defaultshim; format33/V2V3 unchanged. Preservegenuine
auxgrowth/oldclosedfindings/tinyunchangedarticlescope. One finalnativefullsuite
actual+freshloadedcontrols; no full108/workspace/reference/formatbuild/benchmark.
Budget40–55min/cap70/5minsetup, HARDSTOPMonday00:55inbrief. ActualUTC10:52:25Z
Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch. Nootheractive
engineer/review; completionwakes/no polling. Currentmergedsource00d5b74/
full571/0/25/schema33; loadedcandidate stillUNMERGED.

## Persisted raw-receipt V6 candidate complete; HIGH pending

6d7815a8 COMPLETE ownorigin/t3/persist-observation-receipts exact
525d9644f24b5118e2dd193c74ffe249060acbcc GitHubverified; testedsource
e3b442f1d4c5ad3b2282b5bc0294fcb6e3a52109, laterdelta docs/evidence only.
Parentverifiedall10manifestentries inclreport. Report underlatex-loaded-format-
raw-receipts-2026-11-14; branchheadline mentionsstaleintermediate16725d4 but
sourceprovenance clear; final525d964 usedforreview. Suppliedloaded20/0/native
24sections573/0/45 (one newnonignored overflow test), no618workspaceclaim.

NewLRSCKFR6/LRSCKPT6/envelope6/profile4/engine-r4 owns typedserialized
utility/targetcanonicalbytes/missing/ORIGINALauxrole/request/args/resultdigest.
Role stampedatprimitiveexecution, missingauxexactname+canonicalparent only;
externalaliaslateraux noownershiptransfer. Externalreceipts reobservedcapture
ANDresumebeforeState/handles/guard. Genuineownedauxrole agreesactualcaptured
creatednewstream/path/prefix. Unknownfuturelookups stillrefused, rawreceipts
notnewlookupallowlist. OldV5rejects, format33/V2V3 unchangedclaimed. Exact
reviewerauxcasesnowcapture20; aftercapturechange/remove nowresume40 supplied.
Actualcontract requiresindependentrecheck; no selfGO/source merge.

One NEW focusedSolHIGH coherent originalidentity+persistence delta:
node:delegated-task:command%3Amcp%3A14deeb3a-8aff-4889-8c20-47c474a79482%3Adelegate-task%3Ae92f347f-ba01-413c-8903-d8534c17d064
Exact525d964. Auxoriginalrole/missing/external/retarget, persistedexternal
change/remove/appear/date/range/pathvalidation BEFOREeffects, capturedcontext/
semanticmetadata/version, oldclosedF1/F3/F4/F5, focusednativeproof/suiteaccounting.
No fullsuite/108/formatbuild/benchmark repeat. Budget25–40min/cap50,HARDSTOP
Monday00:55inbrief. ActualUTC11:24:29ZSaturdayallowed; pauseenabled/bound/
futureverifiedbeforelaunch. No activeDeepSeekengineer/otherreview. Completion
wakes/no polling. Currentmergedsource00d5b74/full571/0/25/schema33 unchanged.

## Loaded article/oneaux V6 independently GO and merged (CURRENT)

HIGHe92f347f COMPLETE GO exact525d964; /var/tmp/review-receipts-525d964/REVIEW.md.
Fresh independentcompile loaded20/0 andcheckpoint/ledger17/0; originalalias
retargets andcapture/resumeutilitydependencychange/remove/appear/date/range/
path/refusalcontrols independentlypass. Genuinearticle nativecapture→OSexit→
freshloadedVmHostresume logPDFaux exact, no replay/referenceauxseeding.
Supplied24sections573/0/45 verified; all10manifestentries checked. No blockers.
Exact525d9644f24b5118e2dd193c74ffe249060acbcc merged --no-ff as
ab72aa171e0ae1eb2c8888425791a1935181cd6c. Staged engine/scripts/bench/Cargo/
vendor equals reviewedcandidate exactly, cleanmerge/ownnotes preserved.
CURRENT compiledsource e3b442f1d4c5ad3b2282b5bc0294fcb6e3a52109/full573/0/45,
schema33 unchanged. V2unchangedINITEX/V3prefixeditINITEX/V6loadedarticleoneaux
separateprivateprofiles. Loadedsourceediting/generalLaTeX/editor/API unsupported.
Capturedauxownprefix/actualformat/filehistory/serializedrawobservations bound;
oldlookup/rollback/scope exclusions unchanged including post-openoutcapture
truncation limitation. No full108/releasebuild/formatbuild/newtimingclaim yet.
Raw-receipts report stale16725d4head corrected toreviewed525d964, manifestreport
hash updated only; historicalproof/source unchanged. Retained old optimized
6381f0release and a527genuineformat remain immutable olderartifacts.
ActualUTC11:33:31Z Saturdayallowed; nextMonday00:55pauseenabled/bound verified.
Next measurement should establish normal-load/utility overhead and bounded
checkpoint cost before broadening loadedformat editreuse.

Next paidDeepSeek measurement-only task fromde04df1:
node:delegated-task:command%3Amcp%3A14deeb3a-8aff-4889-8c20-47c474a79482%3Adelegate-task%3A0793ef49-793d-4d4a-a2b6-fa10edf95381
Paired optimized normalcompile beforeloadedprofile00d5b74 versus currente3b442f;
baseline readonlyretained t3-bed229f8-d40869584d38f7de sourceequalityverified
beforeoneowntargetbuild, candidateownpreparedcheckout/target. No shellworktrees/
sourceoptimization/formatbuild/fullsuite108. Startup/hello/long/gx/macros andup
to2realexistingcases plusoneutilityworkload, matchedflags/genuinea527format,
alternatingpairs/warmups/n>=7(real5)/CPU3/environment, hardenedauxkeyunion/
PDFfontsCMapverificationoutsidetiming. Allbuildsserialbeforebench, no competing
agents. Disk51GiBfree atlaunch; incremental0/jobs1/TMPDIRvar/tmp.
Optional releaseTESThelper unchangedarticle fullrun/capture/freshresumecost,
samewrapperbothsides/exactoutputs, prefixrestoreprepoutsidetimingdisclosed,
notincrementaleditbenefit. Ifsetup>10min blocked preserveexactprobe/blocker.
Budget35–50min/cap65,5minsetup, HARDSTOPMonday00:55inbrief. ActualUTC11:33:31Z
Saturdayallowed/pauseenabled/bound/futureverifiedbeforelaunch. No otheractive
engineer/review/no polling; completionwakes. Currentmerged573/0/45/schema33,
V6unchangedarticleonly; performanceunknown untilmeasured.

## Loaded overhead measured; opt-in tracking is next

0793ef49 COMPLETE docs-only8c8d9c41716be6b7fca0b37c81c3b278cccb79d2,
origin/t3/measure-checkpoint-overhead verified. All12manifesthashes checked;
report-only feature merged2582160, source unchanged. Manager independently
recomputed all9pairedratios and7restartpairs fromrawsamples; verificationJSON
allpass andhardenedauxunion/list-ratios helpers inspected. Corrected rawutility
paired rounding1.267→1.266 (actual1.2664895); reportmanifesthash updated only.
Baseline source00d5b74 release7e09d135... vs V6e3b442f/de04df1releasec641df56...,
serialbuilds/matchedgenuinea527format/CPU3/warmcache, n7fixed/n5real. Ordinary
startup48.307→54.652ms paired1.133 (+6.345ms), hello+7.114ms, long55p+7.169ms;
formatcanonicalization/full11.3MB SHA cost on everyordinaryload. Rawutility2002
calls +20.701ms, indicative~7.2us/call beyondstartupdelta. 14493/02010 paired
1.014 each. Macrocsname unexplainedregression1.049primary/1.169replica with
widebins; ifx~1.005primary/1.009replica. Don'tdismissasnoise/no-regression.

PrivateV6 same releaseTESThelper tinyunchanged354Barticle: full84.571ms,
capture101.407ms/resume93.045ms, pair194.571ms/2.301x/+110ms, capsule8,107,835B.
All7samples logPDFaux exact/fullprefixpreserved/noerrors. This is slowerthan
fullrun onsmallfixture, NOTeditingbenefit or measuredphasebreakdown.
All6ordinaryPDFs baselinecandidatebyteequal/strictoracle55long+10/27real etc,
fonts/CMap/text/auxunions/statusprobe pass; raw1482filesimmutablecache retained.
No sourceoptimization/fullsuite108/formatbuild done. Currentcompiledstill
e3b442f/full573/0/45/schema33. ActualUTC11:58:19Z Saturdayallowed; disk50GiBfree,
nextMonday00:55pauseenabled/bound/futureverified. Next narrowoptimization:
explicit internaltracking opt-in BEFOREexecution/formatload; defaultordinary
load/utilities avoidcheckpointwork, captures mustrefuse missinghistory.

One paidDeepSeek opt-inoptimization from61a2ba8:
node:delegated-task:command%3Amcp%3A14deeb3a-8aff-4889-8c20-47c474a79482%3Adelegate-task%3A3e7bf4da-d234-4e79-b0d8-f2e764290f11
DefaultVm ordinarytrackingdisabled; explicitprivateenable/initmode BEFORE
formatload/job/prefix. Ordinaryload avoidsformatSHA/canonicalprovenance and
utilityobservation construction/classification/hash/dedup. LoadedV6capture/
resume requirecompletetrackedhistory; lateenable/capturemustrefuse, no lazily
certifyingoldexecutedprefix. Successfulformatload resetledger/preservepolicy,
failedload/newVm invariants tested. V2V3/V6/layout/format33 unchangedifpossible.
KeepnonUTFordinaryload+allclosedraw/aux/provenancerefusals. Actualnormaloutputs
andtrackedcheckpointfreshrestart exact; onefinalnativefullsuiteactual and
focusedmode/loadedtests. PairedcurrentV6c641df56releasevsnewrelease ordinary
timings startup/utility/maincontrols/macros/up2real, correctedauxunion/LISTstats,
serialbuildbeforebench, no unrelatedmacro/codeoptimization/hosttuning.
Reportunexplainedcsnameregressionifpersists; no restart/editwinclaim.
Budget40–55min/cap70/5minsetup,HARDSTOPMonday00:55inbrief. ActualUTC11:58:19Z
Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch. Oneowntarget
incremental0/jobs1/TMPDIRvar/tmp, disk50GiBfree/retainedartifactsimmutable.
One coherentSolHIGH after actualdelta; no otherengineer/review orpolling.
Currentmergede3b442f/full573/0/45/schema33 until reviewedoptimizationmerge.

## Opt-in tracking candidate complete; HIGH pending

3e7bf4da COMPLETE featureorigin/t3/opt-in-checkpoint-tracking exact
083e577cfe5186d500e5cd47d0f09f675a3a1ebc GitHubverified; all14manifesthashes
checked. Report performance-loaded-checkpoint-optin-2026-11-14/REPORT.md.
Constructor-selectedDisableddefault/Enabledprivatefactory, no lateenablesetter.
Ordinaryformat skipscanonicalSHA and utilities skipreceiptconstruction before
expensivework. Loadedcapture/resume TrackingDisabled beforehistory/output.
loaded_format_loaded separatesunrepresentablenonUTFidentity fromneverloaded.
Successfulload resetledger/preservepolicy; handlerrebuild movedpreStatecommit
sofailedloadleavesoldstate. ClaimedV2V3V6layouts/format33 unchanged; UNMERGED.
Suppliedfinalnative573/0/47 (two newoptinignored), loadedfocused21/0 plus
ordinarytracked1/0. Untimed6PDF/auxunion/fontsCMap/strictoracle/status pass.
PairedcurrentV6c641df56vsnewbd33e191: startup54.170→47.701ms paired.880,
hello-6.273ms/long-8.116/gx-8.736/rawutils-21.232(.789), real.991/.983.
csnameanomalypersists(primary.969, replica medians1.095 paired.985), nofixedclaim.

One NEW coherentSolHIGH optimization/mode+evidence review:
node:delegated-task:command%3Amcp%3A14deeb3a-8aff-4889-8c20-47c474a79482%3Adelegate-task%3Ae84b3804-b98f-4297-8062-51634d35adb8
Exact083e577 against61a2ba8; failclosedcompletetrackinglifetime, ordinaryskipwork/
semantics, load_formatfailure/resetpublication, freshcheckpointoldcontrols,
samplemath/hash/verifiertruth. Focusedindependent only/no fullsuite108/format/
timingrepeat. Budget25–40min/cap50,HARDSTOPMonday00:55inbrief. ActualUTC12:29:51Z
Saturdayallowed; pauseenabled/bound/futureverifiedbeforelaunch. No activepaid
DeepSeekengineer/otherreview; completionwakes/no polling. Currentmerged
e3b442f/full573/0/45/schema33 until reviewedcandidate integration.

## Opt-in tracking reviewed and merged; loaded suffix-edit reuse next

Independent HIGH e84b3804 GO for exact 083e577cfe5186d500e5cd47d0f09f675a3a1ebc.
Review /var/tmp/review-optin-083e577/REVIEW.md: loaded 21/0, ordinary/tracked
1/0, existing checkpoint 17/0; supplied native 573/0/47 and paired raw ratios
verified. No blocker. Merged --no-ff as 248a527; staged engine/scripts/bench/
Cargo/vendor byte-identical to the reviewed feature. No redundant full suite
or timing campaign. Report P3 corrected: csname replica samples, in order,
498.788/497.652/576.302/566.823/567.109/562.388/497.837 ms; prior prose
confused running medians with individual samples. Rehashed only REPORT entry;
all 14 manifest entries verify. Anomaly remains unexplained; no general
no-regression, restart-speed or incremental-benefit claim. Ordinary startup
54.170->47.701 ms and raw utilities 99.950->78.717 ms under paired conditions.
Current native 573/0/47, schema 33 unchanged. V6 remains unchanged article/
oneaux only; V3 INITEX supports unread-suffix edits. Next bounded functional
slice: separate private loaded-format suffix-edit profile, preserving V6's
full-source contract and all raw receipts/aux/history/dependency checks.
Actual UTC 2026-11-14T12:41:28Z Saturday allowed. Existing one-time pause
75b3d8e5-e3ff-45ee-bf56-ee5278c612be verified enabled, bound to manager
c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47, next 2026-11-16T00:55:00.000Z.
No active paid engineer/reviewer; source review complete. Corpus stays
106 full passes plus two explicitly accepted limitations, not 108 strict
passes; no history publication.

## Loaded-format unread-suffix edit implementation launched

One paid DeepSeek implementation from 2a4672b (reviewed opt-in source merge):
node:delegated-task:command%3Amcp%3A14deeb3a-8aff-4889-8c20-47c474a79482%3Adelegate-task%3Af9bb6ce1-9a44-4ec7-9807-a4f8074c87b3
Separate private loaded-format edit capsule/profile; only unread main suffix
editable, actual consumed+buffered raw prefix bound to captured State/cursor.
V2/V3/V6 existing layouts/contracts and schema33 unchanged. Retain tracked
constructor, exact format/history/aux/receipt/environment/dependency closure,
pre-effect refusals and late-lookup rollback. Main-file raw observations must
remain semantically valid; no receipt exemption to force a positive fixture.
Independent-process actual suffix edit vs clean edited article, no old source
backup, exact log/PDF/all aux, saved prefix not replayed; fresh intended
negative controls and one final native suite, no benchmark/108/format build.
Budget40–55min cap70/5–10min setup; HARD STOP Monday00:55 explicitly in brief.
Actual UTC12:42:36Z Saturday allowed; pause enabled/bound/nextRunAt verified
before launch, disk47GiB free. One own incremental0 target/jobs1/var/tmp.
No other engineer/review launched; completion wakes manager, no polling.
Current merged 573/0/47 until new delta reviewed; no new support/speed claim.

## Loaded-LaTeX suffix-edit candidate complete; independent HIGH pending

f9bb6ce1 COMPLETE own feature origin/t3/loaded-format-suffix-edit-2026-11-14
exact baf68f3087d33ab2f95c4026d6f9382837c7c021, GitHub SHA verified. Tested
source040b4a75; manager verified crates/scripts/bench/Cargo/vendor diff to
finalhead empty and all9 evidence manifest entries. V7 separate frame/profile
for loaded article/oneaux unread main suffix; exact consumed+buffered raw
prefix bound to State/cursor, retained V6 history/aux/receipts/rollback checks.
Existing V2/V3/V6 identities and format33 unchanged. Supplied fresh-process
actual suffix edit vs clean edited build log/PDF/aux byte-equal, original
different, no backup/replay, warning lines12--15->13--16. Focused25/0, native
573/0/51 (4newignored). Not manager acceptance or speed/general support claim.
Candidate remains UNMERGED.

One NEW coherent Sol HIGH review launched:
node:delegated-task:command%3Amcp%3A1de7ef75-3b7b-4f5b-8db5-10faf7ab00b6%3Adelegate-task%3Ac1cd4951-c770-4948-acf3-90fe4598d947
Exact baf68f3 vs2a4672b, independent prefix/state/cursor/receipt/aux binding,
refusal ordering and rollback, actual fresh restart/edit/negative controls,
V6 unchanged contract, evidence/count/provenance truth. Retained executable
preferred, focused checks only; no fullsuite108/timing/format repeat.
Budget30–45min/cap55, HARD STOP Monday00:55 in brief. ActualUTC
2026-11-14T13:19:27Z Saturdayallowed; scheduled pause75b3d8e5 enabled/bound
to manager c5ec5f34... and nextRunAt2026-11-16T00:55:00.000Z verified before
launch. No paid engineer active or duplicate review; completion wakes, no
polling. Current merged573/0/47 until candidate approved.

## V7 loaded-LaTeX suffix-edit profile reviewed and merged

Independent HIGH c1cd4951 GO for exact baf68f3087d33ab2f95c4026d6f9382837c7c021.
Report /var/tmp/review-v7-baf68f3/REVIEW.md: loaded25/0, existingcheckpoint17/0,
30 independent process controls; all9 manifests and actual artifacts/source
provenance verified. No blockers or documentation corrections. Independent
controls include prefix/State association, buffered same-line tokens, raw main
size/MD5/date/dump receipts (safe unchanged-range dump allowed), non-main
history, late lookup rollback and incompatible frames. Merged exact feature
--no-ff; staged crates/scripts/bench/Cargo/vendor identical to approved head.
All9 manifest entries reverified in manager tree. Native573/0/51 supplied
and independently accounted, no redundant suite/corpus rerun. Schema33 and
V2/V3/V6 contracts unchanged. This is private onearticle/oneaux/pre-first-
shipout/closed-resources suffix-edit reuse, not a general editor/API or speed
approval. Ordinary compilation tracking-disabled remains unchanged.

Next task: measure actual V7 suffix-edit reuse cost versus a clean edited
compile using matched release process wrappers, with small and progressively
more expensive supported prefixes. Include capture cost, per-edit resume,
capsule size and amortization explicitly. Existing tiny V6 full84.571ms vs
capture+resume194.571ms/2.301x is not evidence of an incremental win. No
optimization or profile expansion before measurement. ActualUTC
2026-11-14T13:27:08Z Saturday allowed; next hard pause Monday00:55 remains
future. Current corpus106 full passes plus two accepted limitations; no new
waiver, full108, performance exit or public checkpoint claim.

## V7 incremental cost measurement launched

One DeepSeek measurement task from e23b4dc (merged V7 1800559):
node:delegated-task:command%3Amcp%3A1de7ef75-3b7b-4f5b-8db5-10faf7ab00b6%3Adelegate-task%3Add6f8f3e-1e00-4371-b534-8c82e37911b4
Same release helper/process wrapper for ordinary clean edited compile versus
fresh tracked V7 suffix-edit resume; tiny plus two predeclared progressively
more expensive synthetic macro prefixes inside supported genuine article.
Report capture, resume, capsule, capture+resume and repeated-edit amortization
separately; preparation/prefix restoration outside timing disclosed. CPU3,
paired alternating fresh processes, warmups2/n>=7 where feasible, raw LIST
samples/matchedformat/output equivalence for every sample. No production
optimization/support expansion/formatbuild/fullsuite108/reference campaign.
Any required helper remains cfg(test), exact delta identified. No assumed
win: earlier tiny V6 restart2.301x slower remains disclosed. Budget35–50min/
cap65/5–10min setup; HARD STOP Monday00:55 explicitly in brief. ActualUTC
2026-11-14T13:27:51Z Saturday allowed; existing pause75b3d8e5 verified enabled/
bound manager c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z before launch.
Disk43GiB free, one incremental0 own target/jobs1/var/tmp, serial builds before
measurements. No other active engineer/review or polling; completion wakes.
Current native573/0/51/schema33, narrow V7 reviewed; no speed claim yet.

## V7 measured prefix reuse evidence merged; restart phase diagnosis next

Measurement dd6f8f3e COMPLETE exact7f1153fb4c1e861deb0f20c414f519e9646597a4,
GitHub SHA verified. Manager checked all45 tracked manifest hashes, no code/
profile/format diff, then independently read actual log/PDF/all aux suffix
bytes/presence for all21 timed full/resume pairs and recomputed medians, MAD,
LIST paired ratios and derived amortization. All pass. Docs-only feature
merged --no-ff, no production source change. Fixed minor amortization table
heading: columns compare T(k)/(kF), not T(k)/F; underlying JSON/calculations
were already correct. Rehashed REPORT manifest entry only.

Same release helper/fresh processes, CPU3, n7/fixture plus2warmups, no discard:
full/capture/resume medians ms tiny78.372/103.999/94.042 (resume1.200x slower);
100k118.004/148.945/94.206 (resume .798x); 1M484.296/513.758/93.803 (.194x).
One capture+resume remains slower at all3 prefix sizes. Reusing one capture
for repeated valid unchanged-prefix edits has DERIVED payback6.259edits100k
and1.316edits1M; not a measured multi-edit campaign. Synthetic macro prefixes
in genuine article, NOT actual-package/editor/general incremental evidence.
Ordinary untracked full vs tracked capture/resume disclosed, ~8.108MB capsules.
Source unchanged current573/0/51/schema33. No optimization/benchmark exit.

Next bounded task: instrument separate release diagnostic restart phase
costs (fresh VM/format, frame read/decode, validation, state restore, output)
with production behavior unchanged, identify largest avoidable work before
choosing one optimization. ActualUTC2026-11-14T13:47:53Z Saturday allowed;
Monday00:55 hard pause remains enabled/bound/future. No active engineer/review
after measurement completion, no polling or duplicate source review.

One bounded DeepSeek restart-phase diagnosis from a5413ba:
node:delegated-task:command%3Amcp%3A1de7ef75-3b7b-4f5b-8db5-10faf7ab00b6%3Adelegate-task%3A3d837f94-ce06-4fc6-8725-f31a0903aeb4
Separate release diagnostic timing patch only, no net production/source/profile
change or optimization. Attribute freshVm/format read/hash/decode/restore,
capsule read/integrity/decode, validation, checkpoint State restore, append/
guard, continuation/shipout/residual; nested times distinguished. Tiny plus
optional1M,2warmups/n7, actual edited resume vs clean outputs exact, no changes
to prior uninstrumented timing claims. Prove largest avoidable work/source
seams before next optimization; no blind format validation bypass. Commit
docs/repro patch/raw data only after restoring own source instrumentation.
Budget25–40min/cap50/setup5–10min, HARD STOP Monday00:55 in brief. ActualUTC
2026-11-14T13:49:22Z Saturdayallowed, pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified before launch. No
other active engineer/review or polling; completion wakes.

## Restart phase diagnosis consumed; measured redundancy selected

3d837f94 COMPLETE docs-only origin/t3/diagnose-v7-restart-cost exact
31daec979609a4b7680b99dc210a622e6847e017 verified, all5 manifest entries
checked. Merged9aa7c1b; staged production tree unchanged. Manager recomputed
phase/wall medians from raw spans, verified28 recorded outputs/exits match
edited artifacts and actual final logs have no diagnostic stamps. Retained
code path in dump.rs inspected: fullformatState decode/restore/scrub is then
replaced by capsuleState, while exact format identity and handlers remain
needed. Tiny diagnostic Vm18.907ms/format33.412ms/capsuleread2.422ms/decode
12.212ms/resume16.207ms; format decode17.169+restore3.754+scrub1.823ms is
materialized only to be discarded. Required formatSHA6.27ms/capsuleSHA4.47ms
and source/aux/history/dependency checks remain intact; no duplicate samebyte
hash found. Diagnostic measurements separate from original uninstrumented
claims. Prefix1M restart phases within0.7ms; no generic realpackage claim.

Next engineering slice: private resume-only exact-format validation/handler
preparation without constructing discarded format State, subject to explicit
proof that capture's successful full format validation + matching exact file
SHA is sufficient under current non-hostile-capsule model. No ordinary load
behavior change, no silent DTO-validation bypass or capsule trust expansion.
Fallback keep full decode if required provenance/warning/validation semantics
cannot be preserved. ActualUTC2026-11-14T14:17:15Z Saturday allowed; next
Monday00:55 pause enabled/bound/future verified. Current573/0/51/schema33,
no source optimization yet; no other active engineer/review.

One DeepSeek measured V7-only restart optimization from7576a7a:
node:delegated-task:command%3Amcp%3A1de7ef75-3b7b-4f5b-8db5-10faf7ab00b6%3Adelegate-task%3A6a5a75c1-efed-405e-9dd1-7dfdc51d9967
Private resume format-preparation path avoids discarded format State only if
legitimate successful capture validation plus exact unchanged-format bytes
proves safe under current non-hostile-capsule contract. Explicit proof first;
no ordinary load/V2V3V6 changes, handler/format header-footer/fullSHA/capsule
State fontvalidation/runtime/freshness/warning effects preserved. Full decode
fallback if proof fails; no silent validation bypass or hardcoded format.
All prefix/history/aux/receipts/negative lookups/refusal ordering/late rollback
retain. Fresh mode controls and one final native suite actual, old/new release
matched CPU3 paired n7 tiny+1M, every output exact; no assumed speed win.
One coherent independent Sol HIGH required after actualdelta, not self-GO.
Budget45–60min/cap75/setup5–10min,HARDSTOPMonday00:55 in brief. ActualUTC
2026-11-14T14:18:42Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified before launch. Disk41GiB
free, one own incremental0 target/jobs1/var/tmp. No other active engineer or
review/polling. Current573/0/51/schema33 until reviewed candidate merge.

## V7 restart preparation candidate complete; independent HIGH pending

6a5a75c1 COMPLETE origin/t3/v7-fresh-resume-format exact15af100c28bb9c45a93c353d73d329e29859b061
GitHubverified. Testedcode6f0af6fc; manager verified empty productiondiff
totaildocscommit and all16trackedmanifestentries. Private V7 exact-format
identity/handlers preparation avoids discarded formatState; oldfullroute
retained. Ordinaryload/V2V3V6/schema33 unchanged claimed. Explicit PROOF.md
uses capture successful fullvalidation plus exact fullbyteSHA under existing
unkeyed/non-hostilecapsule model, no arbitraryauthenticationclaim. Restored
capsulefonttables/ident/interaction validated. Canonicaltrailingfooter required
newprivateentry; fullroute fallback retained. Candidate UNMERGED.
Suppliedloaded27/0,existing17/0,native573/0/53. Freshrelease tinyold91.513
new67.618ms paired.7383;1M91.191->68.279 paired.7482;everyoutputexactclaimed.
No managerperformance/sourceapproval yet, no general support/speedclaim.

One NEW coherentSolHIGH source/proof+evidence review launched:
node:delegated-task:command%3Amcp%3A1eab951e-db46-441f-b9ba-e96192e71699%3Adelegate-task%3A7788288d-b7c7-4cc6-9637-fdc99fb6c683
Exact15af100 vs7576a7a: legitimatecaptureprovenance/freshness/placeholderState
checks/identity/handler/warning/date effects, prepublicationfailureatomicity,
oldprofilefullroute no regression, actualfresh/negative tests and rawmath/
output provenance. Focused checks only/no suite108/timing/formats rerun.
Budget30–45min/cap55,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T15:07:35Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified before launch.
No activepaidengineer/duplicate review, completionwakes/no polling.
Currentmerged573/0/51/schema33 until review/integration.

## V7 preparation review HOLD F1; manager repair under verification

7788288d HIGH HOLD exact15af100: P2 prep identity/handlers/xprn published
before validation/append acquisition; failed append leftloadedflag true so
sameVMretry refused. /var/tmp/review-v7-15af100/REVIEW.md. No other blocker;
review accepted legitimatecapture/fullbyteformat provenance argument and
verified existing27loaded/17checkpoint controls, supplied573/0/53 and timing
math, with everytimedoutput equality only supplieddriver evidence (shared
sample dirs overwrite), not an independent28outputbyteaudit. Still UNMERGED.

Manager fixed this small review finding directly in clean finished engineer
checkout /home/philip/.t3/worktrees/latex-rs/t3-aa69a076-a6e4e4ac00b946da,
feature t3/v7-fresh-resume-format code d2ad7e9bd825f3824ff32224f965d69227958563.
Opaque local preparation with immutableVM access; precheckfreshness before
preparing; only publish afterallchecks/bothhandles, auxfilename checkmoved
prepublication. Explicit publishing helper cfg(test) only for reusecontrol.
Regression adds injectedauxfailure->unchangedformatflags/identity/handlers/
xprn/eqtb/buffer/freshmarkers/receipts/streams/guard/logaux->SAMEVMretry to
existing fresh/full/clean outputproof. Runtime RED on15af100production +new
test: failed acquisition publishedformatflag. GREEN loaded27/0, including
newretry exactoutputs; one finalnative suite nowrunning oncommittedrepair.
No paid engineer/reviewer active; no duplicate reviews/polling. Source not
integrated into managerbranch; currentmerged573/0/51/schema33. ActualUTC
first15:14:00Z Saturdayallowed; existing nextpauseMonday00:55 future.

Manager F1 repair complete/pushed own feature origin/t3/v7-fresh-resume-format
exact dbb9212c26af4f5ec64314a012bec3c7abbe1621, testedcode d2ad7e9bd825f3824ff32224f965d69227958563.
Final native24sections573/0/53, finalsameVMretry/full/clean1/0 exact. Loaded27/0
preceded final testwrapper cfg(test) restriction/commentcleanup (same test
configuration); finalsource positive rerun and fullsuite passed. No count
increase for extending existingtest. All11repairmanifestentries verified
from freshgitarchive; featureclean and actualGitHubSHAequal. No newtiming
campaign; earlierperformance remains pre-repairsource evidence. Current
manager engine unchanged573/0/51/schema33; wholecandidate UNMERGED.

One NEW coherentSolHIGH F1 recheck:
node:delegated-task:command%3Amcp%3A1eab951e-db46-441f-b9ba-e96192e71699%3Adelegate-task%3Aa85ee209-8c0b-4d52-9e0f-9b49674778f2
Exactdbb9212 vs15af100, localpreparation/immutableVM/earlyfreshness/allerrors
beforecommit preserveStateHostidentityhandlersguard, intendedIO->sameVM
retryexactoutputs and retainedreuse/refusals. Focusedchecks only/nofullsuite
108/timing/formatrerun. Budget20–35min/cap45,HARDSTOPMonday00:55inbrief.
ActualUTC2026-11-14T15:25:41Z Saturdayallowed; pause75b3d8e5 enabled/bound
managerc5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified before launch.
No activepaidengineer/duplicate review; completionwakes/no polling.

## V7 restart optimization and retry repair approved and merged

a85ee209 HIGH GO exactdbb9212c26af4f5ec64314a012bec3c7abbe1621 closesF1.
/var/tmp/review-v7-dbb9212/REVIEW.md: independent27loaded/17checkpoint,
organic sameVMfailure/retry exactoutputs, own dirtyentryrefusal (debugger
setsstartup_done thenverifies preparationnotreached), sourceownership proves
allprepublicationfields unchanged; runtimeassertions cover selectedfields,
not exhaustiveStateserialization. Actualartifactfull/fresh/retry/cleanlogPDF
aux exact; all11repairmanifestentries/count573/0/53/provenanceverified.
Mergedexactfeature --no-ff asbc72d81; stagedcrates/scripts/bench/Cargo/vendor
identicaltoapprovedhead. Manifest11reverified, no redundanttests/timing.
Current native573/0/53/schema33. Earlier restartperformance source15af100
remains pre-repair measurement, not freshdbb9212 timingclaim. PrivateV7
article/oneaux/prefirstshipout/closedresources only; no publiceditor/general
LaTeX support or conformance/performanceexit claim. Corpus106fullpasses+2
acceptedlimitations, font6scope unchanged. ActualUTC15:31:35Z Saturdayallowed.

Next bounded research: checkpoint readiness of representative package stacks
and a genuine second-pass article, rather than expanding API blindly. Capture
actual natural returned-to-main/pre-firstshipout boundary and enumerate exact
V7 refusal/runtime-state ownership. Distinguish serializable State guard-only
restrictions from missing Host/PDF/font runtime and effect ownership. No
production guard relaxation, no matrix-to-general-support inference. Identify
one concrete next safe implementation slice, preserving actual sources and
all current checks. Existing simple first-pass positive remains control.

One bounded DeepSeek package/multipass readiness research fromba82c1c:
node:delegated-task:command%3Amcp%3A1eab951e-db46-441f-b9ba-e96192e71699%3Adelegate-task%3Ab7c11477-754c-41e7-9a98-87ffb3eb03ae
Predeclare5fixturematrix: plainfirstpass control; geometry/amsmath/graphicx;
hyperref; microtype+hyperref; genuineplainsecondpass with own native aux.
Optionalonepinnedmemoir ifsetupcheap. Naturalfirstrealparagraph/pre-first
shipout returnedmain boundary; exact actualV7 refusals and runtime/Host/DTO
ownership classification, distinguish guard-onlyfromuncapturedstate. No
guardrelaxation/capsuleforging/sourceacceptance/supportclaim. Existingaux
postopenouttruncation limitation explicitlypreserved. One concrete nextsafe
implementation slice required; avoid grandgenericeditor redesign. Diagnostic
sourcepatch only/restore before docs-onlypush; no fullsuite108/timing/reference/
formatbuild. Ifvalidationpass, freshprocessactualeditexactproof stillneeded.
Budget25–40min/cap50/setup5–10min,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T15:32:42Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified beforelaunch. Disk35GiB
free, one own incremental0 target/jobs1/var/tmp, no cleanup. No other active
engineer/review orpolling; completionwakes. Current573/0/53/schema33.

## Package/multipass readiness measured; main-aux baseline next

b7c11477 COMPLETE docs-only607b403f04820c4720c8695190bd99ea9bfc52df GitHub
verified, all36 manifestentries checked, stagedproduction unchanged before
docs-onlymerge. Manager independentlyread row2clean/resumedlogPDFauxbyteequal
and capturedprefixes; no fullsuite rerun. Report wording corrected to avoid
claiming zero result length for filesize on a zero-byte file; ownershiprole
remains source-inferred, not directly observed. Original rawresults unchanged.
Fivefixturematrix allnativecompile. Plainfirstpasscontrolworks; geometry/
amsmath/graphicx exactfixture fresh editedresume works (PDF94bae6f7...,63,672B).
No broadpackage support/newcorpuscredit. Hyperref6refusals: livePDFdoc/object/
metadata/scalars plus .out rawobservations and secondstream; microtype adds
fontcodes/expansion/regex. Several independent uncapturedstores, no small
singlehyperreffix. Genuineplainpass2 Stateboundarypasses, but currentdisk
auxalreadytruncated0B vs retained3inputlines fromnativepass1(66B) causes
filehistoryrefusal; created_new=false wouldnextrefuse. Postopenoutlimitation,
not prevention. No guard-only refusal observed.

Next bounded implementation: separate private main-aux INPUT BASELINE versus
owned OUTPUT PREFIX profile, exact bytes/provenance captured at actualread
before truncation, raw-observation phase/ownership bound to appropriate
baseline, no disk reread/normalized-lines reconstruction pretendingrawproof.
Allowpreexistingoutput onlyexactcanonicalmainaux with actualinputbaseline;
allother guards/stores remain. Independent genuinepass1->pass2capture->edit
->freshresume vs cleaneditedpass2 using SAMEpass1aux required, plus failure
controls and oldprofile refusal. No ordinary tracking overhead/publicAPI.
Current573/0/53/schema33. ActualUTC2026-11-14T16:11:58Z Saturdayallowed;
nextMonday00:55pause enabled/bound/future verified, no otheractiveengineer
orreview aftercompletedresearch.

One DeepSeek bounded main-aux inputbaseline implementation from7c9fa2a0:
node:delegated-task:command%3Amcp%3Aba99582c-ba31-4d97-b8fb-001fd5294a6a%3Adelegate-task%3Af1a4179d-c961-4e09-9257-ca1597b1dbd9
Newprivateversionedprofile, actual read-time rawauxbaseline beforetruncation
versus ownoutputprefix, exactFileData/canonicalpath/stream/register binding.
Defaultordinaryskipprovenancework; explicittrackingbeforeexecution; no
normalizedlines reconstruction/currenttruncateddisk pretendinginputproof.
Rawutilities preopeninput vs postopenoutput roles recorded atactualevent,
externalreceipts unchanged. Preexistingmainaux allowedonlyboundactualinput;
allothercreatedoutputs/streams/PDF/font guards unchanged. V2V3V6V7/layout/
format33/ordinaryload/publicCLI unchanged. Genuinepass1->pass2capture->exit
->unreadsuffixedit->freshresume vs cleaneditedpass2 SAMEpass1aux exactlogPDF
allaux, no backups/replay; intendednegative/sameVMIOretry/late rollback.
Onefinalnative+focused actualcounts, no108/timing/reference/formatbuild.
Budget45–65min/cap80/setup5–10min,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T16:13:23Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified beforelaunch. Disk34GiB
free, one ownincremental0target/jobs1/var/tmp, no cleanup. No otheractive
engineer/review/polling. OnecoherentSolHIGH required afteractualdelta.
Current573/0/53/schema33 until reviewedimplementation; no multipasssupport
claim yet; existing106passes+2limitations/font6scope unchanged.

## V8 genuine second-pass candidate complete; independent HIGH pending

f1a4179d COMPLETE ownorigin/t3/loaded-aux-checkpoint-profile exact
7b80e1bff35d1083fa6aeb6cc59df41b0c777656 GitHubverified. Testedsource
50cf1211f470573af828e35707575deb3ba6f8f5; manager checkedemptycode taildiff
and all10manifestentries. SeparateV8family; tracking-only one-readrawaux
bytes/FileData/readmetadata/sequence and successfulopenoutevents, actual
inputbaseline vs newoutputprefix, creatednewfalseonlyboundmainaux. Input
phase rawreceiptsrecomputedfrombaseline; postopenownauxutilities deliberately
refused. Oldprofilelayouts/format33/ordinarypath claimedunchanged. Candidate
UNMERGED. Suppliednative573/0/56,loaded30/0,loaded_aux6/0. Genuinepass1aux66B
readseq0->openseq1/new8Bprefix, fresh suffixresume logPDFaux exactsamepass1
cleaneditedpass2. Utilitydatecontrol admitslogdifference frominitialmtime
copydifference; reviewer asked tocontrolmtimes and distinguishevidencegap.

One NEW coherentSolHIGH source+ownership review:
node:delegated-task:command%3Amcp%3A2e659130-81c0-41c0-9bd1-094a0a04fdc9%3Adelegate-task%3A172a90ae-dccb-456d-85fa-58ecd2a9882b
Exact7b80e1bf vs7c9fa2a0, actualread/open/rawreceiptphase/dedup/canonical
identity/lifetime and outputcollision/Stateassociation/rollback/sameVMretry,
oldprofile/ordinary behavior, genuine multipass exactoutputs andactualtests
provenance. Focusedindependentonly/nofullsuite108/reference/timing/format.
Budget40–55min/cap70/setup5–10min,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T17:02:30Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified beforelaunch. No
activepaidengineer/duplicate review/polling; completionwakes. Currentmerged
573/0/53/schema33; no newmultipass/generalpackage/API/performanceclaim.

## V8 review HOLD two receipt defects; manager scoped repair underway

172a90ae HOLD exact7b80e1bf, /var/tmp/review-v8-7b80e1b/REVIEW.md. F1P2
identicalpre/postopen rawreceipt dedup dropspostphase; F2P2 V8resume checks
historicalinputresult butomits originalrequest targetrevalidation, accepting
ownedauxaliasretarget. Review independent30loaded/17checkpoint, matchedmtime
utilities and genuinepass2exactoutputs pass; no otherblocker. StillUNMERGED.
Manager smallrepair directlyinfinishedfeaturecheckout t3-2b9ff0dd-f6421e52cd036191:
dedup key receipt+phase; reusecurrentrequesttarget validationbeforeresult
certification; add organicempty/nonemptycrossphase and aliaspositive/retarget/
missing regressions; fix oldutilitypositive initialmtimeinstead ofnormalizing
PRE-DATE. RuntimeRED onoriginalsource beingbuilt, thenonefinalnative+focused.
V8engineidentityr2 plannedtorejectr1capsules thatcannotcertifyfixedproducer
phase rule; frame/DTOlayoutunchanged, otherprofilesunchanged. No paidengineer
orrevieweractive, no polling; managerworking. ActualUTC17:10:36Z Saturday
allowed; nextpauseMonday00:55 remainsfuture. Managermerged573/0/53/schema33.

Manager V8repair code4eb5875871af75b4f06847c646a1557deea41904 committed on
finishedfeature t3/loaded-aux-checkpoint-profile, still notrootintegrated.
Phase computedBEFOREdedup, key observation+phase; originalrequest target
checkedatV8resume beforehistoricalresult. V8engine r2 rejectsoldr1captures
thatcannotcertifycorrectedproducer; no DTO/frame/schema/otherprofilechange.
Two newignored processregressions RUNTIME RED onoriginal7b80e1bfproduction
(acceptedcapture0vs20;acceptedaliasresume0vs40). Newtests fixedgreen: empty
and nonemptycrossphase refusals, unchangedaliasexactfulloutput, retarget/
missing refuse preserveprefix/externalbytes, oldr1IncompatibleEngine. Existing
fourutilitypositive nowhasmatchedinitialmtime andFULLlogPDFaux equality,
no PRE-DATE normalization. Whole32loadedcontrols running thenonefinalnative
suite. No activepaidengineer/reviewer orpolling; smallreviewrepairs manager
performs directly. ActualUTC17:17:09Z Saturdayallowed, nextpauseMonday00:55.
Rootcurrent573/0/53/schema33, V8candidateunmerged.

Manager V8 F1/F2 repair complete/pushedorigin/t3/loaded-aux-checkpoint-profile
exact803b913e93f58238de3de168f4711aa6f83a09f4, testedcode
4eb5875871af75b4f06847c646a1557deea41904; clean/GitHubSHAequal/emptycode taildiff.
RuntimeRED originalproduction+newtwo tests0passed2failed; fixedfinalsource
loaded32/0 and native24sections573/0/58 (2newignored). Manager separatelyread
actualmatchedmtimeutilitycomplete logPDFaux and unchangedaliasclean/resume
bytes equal. Originaltest PRE-DATE normalizationremoved, initialmtimebound.
Newrepairmanifest9entries freshgitarchiveverified. V8r2 produceridentity
rejectsoldr1capsules; oldprofile/layout/format33unchanged. Earlierreports
remainhistorical; no broadmultipass/generalpackage/API/performanceclaim.
Rootmergedengine573/0/53/schema33, wholeV8candidateUNMERGED.

One NEW independentSolHIGH F1/F2/r2 recheck:
node:delegated-task:command%3Amcp%3A2e659130-81c0-41c0-9bd1-094a0a04fdc9%3Adelegate-task%3A799132c3-4a48-471b-8270-cedeaf27c159
Exact803b913e vs7b80e1bf: phasebeforededup/receipt+phaseidentity, original
requesttargetrevalidation preservinghistoricalresult, actualempty/nonempty
producercontrols/aliasmissingretarget/unchangedpositive, sameVMretry/old
profiles/overflow/lifetime no regression. Focusedonly/nofullsuite108/reference/
format/timingrerun. Budget20–35min/cap45,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T17:22:31Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified beforelaunch. No active
paidengineer/duplicate review/polling; completionwakes.

## V8 genuine second-pass profile approved and merged

799132c3 HIGH GO exact803b913e93f58238de3de168f4711aa6f83a09f4 closesF1/F2.
/var/tmp/review-v8-803b913e/REVIEW.md: independent32loaded/17checkpoint and
organic equalempty/nonemptyphase refusals,1100samephaserepeatsdedup,1025
unique+duplicate stickyoverflow, unchangedalias/missingretargetrefusals,
matchedmtime utilities and trueeditedpass2exactlogPDFaux. All9repairmanifest
entries/count573/0/58/provenance verified; no newblocker. Mergedexactfeature
--no-ff6cf9b50e; stagedproduction/testtreebyteidentical toapprovedhead, all9
manifestentriesreverified. No redundantfullsuite/timing. Current573/0/58/
schema33. V8r2 privatearticle/oneaux/prefirstshipout/closedresources only;
postopenownauxutilitiesunsupported. No broadpackage/editor/API/performance
approval. OldV2V3V6V7 unchanged. Corpus106passes+2acceptedlimitations/font6
deferral unchanged. ActualUTC17:29:39Z Saturdayallowed.

Next bounded verification: genuine multipass package fixture derivedfrom
geometry/amsmath/graphicx readinesspositive, twoactual unreadsuffix edits
reusing ONEcapture with explicitcaller prefixreset outsideengine; compare
each with cleaneditedpass2 fromSAMEpass1aux. Onepinnedofficialmemoir example
attempt, honestboundary refusal ifblindtext shipsbefore returningmainfile.
No guardwidening/sourceacceptance/performanceclaim, no forcedpositive or
changedtypesetmaterial tofitprofile. Diagnosticcopies/markersmustbeexplicit
and ordinaryPDFaux equivalence checked. Docs/evidenceonly, no corpuscredit.

One DeepSeek docs-only multipass/repeatededitpilot from26d6cf24:
node:delegated-task:command%3Amcp%3A2e659130-81c0-41c0-9bd1-094a0a04fdc9%3Adelegate-task%3A9f71afb1-fe6a-4687-999c-a4e65dcd942c
Predeclare2cases: geometry/amsmath/graphicx fixture genuinepass1/pass2, ONE
immutablecapture reusedfor2actualsuffix edits vs eachcleaneditedpass2 SAME
pass1aux; explicitcaller prefixreset/PDFremoval outsideengine, no transaction/
speedinference. Nativeprefixresolvedref/savedstate/replay markers, fulloutput
byteunions. Onepinnedofficialmemoirtrims attempt; blindtext mayalreadyship
beforemainreturn, reporthonestrefusal/noforcedpositive. Markerdiagnosticcopy
nativePDFaux equivalence checked, originalsources/locks immutable. Prefer
retainedapprovede7a8b047debughelper/no build; no source/guard/profilechange,
fullsuite108/reference/timing/formatbuild, corpuscredit or broadsupportclaim.
Budget20–30min/cap40/setup5–10min,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T17:31:27Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified beforelaunch. Disk26GiB
free, no cleanup; oneowntargetincremental0/jobs1/var/tmponlyifnecessary. No
other activeengineer/review/polling; completionwakes. Current573/0/58/schema33.

## V8 package repeated-edit pilot consumed; horizontal boundary clarified

9f71afb1 COMPLETE docs-only104c07120e3b5fe38c873c9660d809b410e7a8fb, GitHub
verified/all69manifestentries. Mergea7665f13 stagedproductionunchanged. Manager
readcommitted actual2edits log/aux clean/resumebyteequality andcapsulecurrent
SHAconstant; actualfinaledit2PDFmatchescleanPDF. Edit1resumedPDFoverwritten
byedit2 insharedcapdir; its exactcomparison is supplieddriverbyteassertion/
hashrecord, not independentlyrecoverableoldresumedbytes. No overclaim.
Geometry/amsmath/graphicx generatedfixture normalpass1aux171B, pass2capture
baseline171B/new8Bprefix; same8,780,022Bcapsuleused2freshOSresumes, both
completecleaneditedpass2matches. Optionaledit1pass3converged. Bothedits text
only, auxremains171B: measuredgap foraux-changing suffix proof remains.

Pinnedmemoir ordinary4p/nativeaux245B matchesreferenceaux, markerneutral
PDF/aux verifiedactual. Atfirstblindtext marker NOshipout yet (0), but
mode102/horizontal/nest1 and currentparagraphstillopen. Earlierhypothesis
priorautomaticshipout disproved. V8honestrefusal, not compilerfailure. No
originalsource/textshortening/forcedpositive/profilechange. Current573/0/58/
schema33 unchanged; no corpuscredit/performance/referencecampaign.

Next bounded work: oneaux-changing unreadsuffixedit on samepackagefixture
to close narrowverificationgap; then measured ownership/State roundtrip spike
at memoir's actual main-file horizontal boundary BEFOREfirstshipout. No
production guardwidening. Identify whethercurrent pendingparagraph/nest state
and runtime alreadycaptureable, with serde-skippedlanguage/delimiterfields
explicitlyaudited, no unsafe assumptions. SameHostroundtrip is diagnosis
only, not independentrestart support; propose one concrete privateprofile
slice onlyafterevidence. ActualUTC17:56:16Z Saturdayallowed; Monday00:55
hardpause remainsenabled/bound/future, no otheractiveengineer/review.

One DeepSeek docs-only two-part bounded probe from72f1bca6:
node:delegated-task:command%3Amcp%3A2e659130-81c0-41c0-9bd1-094a0a04fdc9%3Adelegate-task%3A15d091c8-4a18-4256-9625-bc4713855168
A: oneaux-changing label/ref suffixedit packagefixture freshpass2resume vs
cleaneditedpass2 SAMEpass1aux, preserveactualPDFs separately/not overwrite.
B: actualmemoir HMODE102/nest1/prefirstshipout main-file boundary ownership
andFormatState->bincode->restore->SAMEVmHost continuation spike. Auditcurrent
and savednest clang/delim_ptr/skips/paragraph/runtime ownership; preserveand
reportrequiredskippedfields onlydiagnostically. No additionalpar/shortentext/
packagechange tofitV8, no productionguardwidening or supportedcapsule.
SameHostroundtripnotfreshrestart/editreuse. Concrete smallestprivateprofile
contractonlyaftermeasuredproof; missingruntimeblockerhonest. No fullsuite108/
reference/timing/formatbuild/sourceimplementation, no newcorpuscredit.
Budget30–45min/cap55/setup5–10min,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T17:57:59Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verified beforelaunch. Disk26GiB
free, retainedhelperforA/oneownincremental0target/jobs1/var/tmpforBifneeded,
no cleanup. Nootheractiveengineer/review/polling; completionwakes. Current
573/0/58/schema33 unchanged until future reviewedproductiondelta.

## Aux-changing reuse proof and pending paragraph State evidence consumed

15d091c8 COMPLETE docs-onlyea6cbf012ba0f00b2c006dbd316bebb7675c5bad, origin
verified/all53manifestentries. Manager read actualcompleteAclean/resume
logPDFauxequal; aux216Bwithnewlabel vsoriginal171B, closingmeasuredgap.
First self-referenceedit correctlyrefused newcmbx10lookup forbold??; scoped
to undeclaredfontinthisfixture, not a banonnewlabels. Correctedreport wording
and retainedFileData-records vs activeopenfiles; rehashedREPORTentryonly.
Bunaugmented andaugmentedState roundtrips actualall3outputsbaseline/target
exact, bothmarked/unmarkedPDFauxexact. No scalarwrongfield; cur/savedclang0
anddelimNone mean skippedfieldsnotexercisednondefault. FormatState10.114MB,
HMODE102/nest1 savedVMODEemptyheadtail, paragraphnodes2..669, pagecontents0/
topskip/pageheadtrue/totalpages0, Hostoneexistingaux/PDFfontstorespristine.
SameVmHost diagnosisONLY, notfreshrestart/editreuse. Docs-onlymerged, no
productiontreechange/suite108/reference/timing/formatbuild/corpuscredit.
Current573/0/58/schema33. ActualUTC18:24:39Z Saturdayallowed.

Next narrow implementation: separate private loaded open-paragraph profile
with exactmeasuredshape (positiveHMODE, onesavedemptyVMODEparent, empty/
topskip-page/pre-firstshipout, closedmaininput/no groups/scanners/math).
Capture/restore perlevelsemantic context or rejectnondefaultclang/delim;
explicit rejectpendingPDFwhatsits/geometry/image/import/nonpristineruntime.
ReuseV8r2 mainauxinput/outputphaseownership and V7 localformatprep without
weakeningolderprofileguards. Mustprove independentfreshVmHost memoir
continuation AND unreadsuffixedit exactcleanpass2 and meaningfulnegative
cases; State roundtrip alone insufficient. No aftershipout/PDFtransaction/
publicAPI/arbitraryHmode scope. OnecoherentHIGHreviewafteractualdelta.

One DeepSeek separateprivateopenparagraph profileimplementation from42c77632:
node:delegated-task:command%3Amcp%3A2e659130-81c0-41c0-9bd1-094a0a04fdc9%3Adelegate-task%3A2358de57-a74f-4a0d-82f5-c4006dda8415
Newfamily(e.g.V9) positiveHMODE/onesavedemptyVMODEparent/pendingparagraph,
empty-topskip-page/pre-firstshipout, closedreturnedmain/no groups/math/input
frames; perlevelsemanticcontext captured/checked, firstslice refuseany
nonzero clang orSomedelim. Explicit pendingPDFwhatsit/image/import/runtime
refusals. ReuseV8r2mainauxinput/output/rawphaseownership andV7localformatprep;
olderprofileguards/layouts/schema33/ordinaryCLI unchanged. Independentfresh
VmHost memoir nativepass1/pass2capture->resume AND unreadsuffix textappended
tostillopenfirstparagraph beforeimplicitpar mustmatchcleaneditedpass2exact.
No additionalpar/shortening/package/sourcechanges toforceV8. Actualruntime
missingstateblocker preservedifprooffails. Meaningfulnegative/retry/rollback
controls andonefinalnative+focused actualcounts; no timing108/reference/
formatbuild. OnecoherentSolHIGH afteractualdelta, no selfGO.
Budget55–75min/cap90/setup5–10min,HARDSTOPMonday00:55inbrief. ActualUTC
2026-11-14T18:27:39Z Saturdayallowed; pause75b3d8e5 enabled/bound manager
c5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verifiedbeforelaunch. Disk25GiB
free, oneownincremental0target/jobs1/var/tmp, no cleanup/retainedoverwrites.
No otheractiveengineer/review/polling; completionwakes. Current573/0/58/
schema33, no openparagraph/freshrestart supportclaim untilproof/review.

## V9 openparagraph candidate complete; independent HIGH pending

2358de57 COMPLETE origin/t3/loaded-open-paragraph-checkpoint exact
fc2b56bb0dec64256f9558ac356dda8643da0d7b verified, tested9665a9152d9a390dc1ff9f53a441009d7e18ec23.
All30manifestentries/emptycodetaildiffchecked. Managerreadactualoriginal/
fresh and editedclean/fresh all6logPDFauxpairs exact; PDForiginal!=edited.
SeparateV9 positiveHmode/nest1emptyVmodeparent/pagecontents0/prefirstshipout,
perlevelcontext/paragraphgraphdigest/defaultclangdelim/pristineruntime/PDF
whatsitrejections. V8r2auxbaseline/phaseownership/rawprefix/localformatprep
reused. Sharedformatidentityfactored, oldguardsclaimedunchanged. Native
573/0/60 supplied,16freshnegatives/V8affectedcontrol/retry/rollback. UNMERGED.

Importantvariantqualification: diagnosticmemoir preloads cmtt8BEFOREcapture
because laterquarkmarksusesTT8. Withoutit unknownfontguardrefusescmtt8 then
nullfont. Nativeunmarked/preloadmarkedPDFauxequalclaimed, but notuntouched
memoirresourceavailabilityproof. No resumeexemption orclosedguardwidening.
No broadmemoir/arbitraryHmode/API/performanceclaim, schema33unchanged.
PotentialP3reportcapsulephraseconfusesevidencenotcommittedwithruntimecapsule
required; reviewer askedclarification. No sourceintegrationbeforeGO.

One NEW coherentSolHIGH V9review:
node:delegated-task:command%3Amcp%3A030bf3ad-6220-4dca-b6e1-078f9c2fa4cc%3Adelegate-task%3A3d8114db-988f-4b2a-a565-4d1fca74594c
Exactfc2b56bb vs42c77632: actualState/nestedparagraph/graph/skip/runtime
ownership,freshVmHost auxphase/prefix/format/handlepublication/retry/rollback,
oldprofilechecksunchanged, actualneutralpreloadvariant/dependencytruth and
negativeproof/data/countprovenance. Focusedonly/no fullsuite108/reference/
format/timingcampaign. Budget40–55min/cap70,HARDSTOPMonday00:55inbrief.
ActualUTC2026-11-14T19:09:17Z Saturdayallowed; pause75b3d8e5 enabled/bound
managerc5ec5f34.../nextRunAt2026-11-16T00:55:00.000Z verifiedbeforelaunch.
No activepaidengineer/duplicate review/polling; completionwakes. Current
merged573/0/58/schema33/corpus106passes+2limitations/font6unchanged.

## V9 review completed HOLD; manager repairing actual-State PDF validation

Actual UTC 2026-11-14T20:08Z, Saturday allowed. Original HIGH reviewer resumed
after quota reset and completed; no replacement or duplicate review launched.
Exact fc2b56bb is HOLD: restore checks fresh placeholder PDF State, then accepts
nonempty persistent object State from a correctly re-encoded capsule. Reviewer
reproduced accepted reserved Raw object and output change. Capture already
refuses that live State. Report /var/tmp/review-v9-fc2b56bb/REVIEW.md.
Independent 34 loaded +17 checkpoint controls passed; own actual after-capture
suffix edit matches clean edited output in disclosed cmtt8-preloaded variant.
P3: committed edited test captures already-edited source; fix actual ordering.
Correct historical fixture sizes, capsule hash, runtime capsule requirement and
shared-validator extraction description; preserve all old raw evidence.

Manager making small coherent fix directly in completed engineer checkout
t3-353dc698-68b4ca7e6c3bd8e8 on same feature branch, root stays unmerged. Shared
State-only PDF object/image/counter/cache/import predicate at capture+restore,
serialized forbidden-table preflight before restore can reopen image paths.
Correctly reframed unchanged-report negative regressions, actual edit-after-
capture test, one own incremental=0 target /var/tmp/v9-state-repair-target,
red/green and one final native suite. Disk23GiB free; preserve original target,
binaries, formats and evidence. Next boundary: push tested repair/evidence,
then one NEW scoped HIGH recheck; no merge before GO. No performance/108/format
build, no new support/waiver. Merged573/0/58 and schema33 unchanged.

## V9 manager repair verified and pushed; one focused HIGH recheck running

Actual UTC 2026-11-14T20:21:07Z, Saturday allowed. Held fc2b56bb repaired
directly on completed feature checkout; source/test commit
9585e9cb7fda397ddad62cea83c8bc677c5e4561. Pushed feature head
503ffba2361050c56e300b9e61a57d1e0f52d518, origin SHA verified; clean tree.
Later commits are docs/evidence only; engine tree identical to9585e9cb.
Shared State-only validator now rejects actual objects, images/counters, image
bytes and import cache at capture/restore. Serialized tables rejected BEFORE
generic restore can reopen image files. Separate Vm-runtime checks retained;
older profiles/ordinary path/schema33 unchanged. No V9 merge before GO.

Red on held production plus new tests: unit fails object refusal; correctly
framed unchanged-report reserved-object capsule resumes exit0/writes29883B PDF
instead of refusal40. Green: one State unit plus34 loaded controls pass;
eight added capsule cases and24 total V9 refusal checks. Final native suite
574 passed/0 failed/60 ignored,24 sections (573/0/60 plus new unit). Actual
original/resume and clean-edited/edited-resume complete log/PDF/aux bytes equal,
original vs edited PDF/aux differ. Test now captures original, OS exits, writes
real suffix edit, resumes identical capsule and asserts capsule unchanged.
Retained original helper77676ac8 and genuine format a527f09a unchanged.
New helper /var/tmp/v9-state-repair-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
83856088B SHA57e06c76df8e0f8e652e276456e58d1aea1e108b9a1630bd2c1ababb4766a412.

Report docs/trial/v9-restored-pdf-state-repair-2026-11-14/REPORT.md + summary.
New33-entry and historical30-entry manifests verified from fresh git archive
503ffba2. Ignored evidence paths were explicitly force-added before final
archive verification. Old raw evidence untouched; metadata/ordering wording
corrected, full capsule bytes explicitly required at runtime. Raw944-entry
self-excluded manifest verified, /var/tmp/v9-state-repair-2026-11-14/
raw-sha256.txt SHA cf3d2a5ebb94308ed90c0655766520ae5d434f2b81810ed0fb342f983d74cdd7.
Non-UTF8 fixture filename preserved via byte-correct GNU checksum format.
One own incremental=0 target; disk20GiB free. No retained cleanup/format build/
108/performance run or support claim. Root remains573/0/58 until reviewed merge.

One NEW scoped Sol HIGH recheck, original review completed and no duplicate:
node:delegated-task:command%3Amcp%3Ad9c52044-2d13-4f98-8995-1be56ae33e30%3Adelegate-task%3Abd06443a-f30b-4f73-b444-b2362f8ddc0d
Review exact503ffba2 vs heldfc2b56bb; actual State PDF validation before image
restore/append/publication, image counters/cache coverage, correctly framed
State negatives, actual post-capture edit ordering, old guards and metadata.
Focused independent checks only, no full suite108/reference/format/timing
campaign. Budget20–35min/cap45/setup5; HARD STOP Monday2026-11-16T00:55Z.
Pause75b3d8e5 verified this turn enabled/bound managerc5ec5f34.../futureMonday.
Capabilities refreshed once after prior quota error, Codex Sol HIGH available.
Completion wakes: end turn, no running-task polling/waits/replacement/provider
fallback. Next boundary consume recheck; if GO merge exact reviewed source with
staged production identity check, preserve notes, push trial without redundant
full-suite repetition. If HOLD, manager fixes small finding then one recheck.
Corpus106 verified passes + two accepted limitations; font-six scope unchanged.

## V9 independent GO consumed and exact source merged

Actual UTC 2026-11-14T20:27:57Z, Saturday allowed. Review bd06443a COMPLETE
GO for exact503ffba2361050c56e300b9e61a57d1e0f52d518; standalone
/var/tmp/review-v9-503ffba2/REVIEW.md read in full. F1 closed and P3 adequate.
Independent34 loaded +1 State unit pass using retained helpers (no independent
compile); identical reserved-object capsule is accepted by held production and
refused by repair before effects. Negative counters, actual after-capture edit,
no-preload refusal/rollback and both manifests/all944 raw entries checked.
Supplied574/0/60 suite accounting verified, not redundantly repeated.

Merged --no-ff as a3323011ba9597672493ed301707ab1417315ec0. Staged and final
crates/scripts/bench/Cargo/vendor/.cargo tree equals exact reviewed503ffba2;
manager notes preserved. Current native574 passed/0 failed/60 ignored, schema33.
V9 remains private closed-resource positive-HMODE/one empty VMODE parent,
default clang/delim, pre-first-shipout oneaux. Memoir diagnostic preloads cmtt8;
no untouched memoir/general HMODE/API/performance claim. Corpus106 verified
passes plus accepted14505 compatibility and08149 verification limitations;
font-six deferral unchanged. No active review/engineer remains.

Next bounded work: pre-first-shipout PDF runtime ownership/snapshot diagnostic
toward the measured hyperref blocker. Reuse prior v7-package-readiness row3,
not another broad package matrix. Measure current genuine hyperref boundary
and isolate equivalent PDF primitive runtime with one aux; test-only byte
roundtrip of State PLUS actually live object buffers/document config/metadata
into reconstructed stores, compared with uninterrupted output. State-only
negative control must truly reset missing runtime, not retain original stores.
If scope cannot reconstruct runtime within budget, report first actual missing
owner/invariant, not a guessed green result. Same-process is diagnostic only;
no fresh-process support inferred. Hyperref second .out stream/raw receipts
remain a separate required ownership slice. No production guards/profile/schema/
format/API change, no full suite108/reference/timing campaign. Restore scratch
source before committing report/fixtures/diagnostic patch. Concrete smallest
next private profile contract only after evidence.

## Active bounded PDF runtime snapshot research

One DeepSeek research task from dab571c5 (merged engine a3323011 / exact
reviewed503ffba2):
node:delegated-task:command%3Amcp%3Ad9c52044-2d13-4f98-8995-1be56ae33e30%3Adelegate-task%3A25cb49a8-dc98-4c99-a1c6-1f8677c3eab1
Measure existing hyperref row3 once at genuine pre-first-shipout boundary; audit
all actual PdfDocument/ObjectStore buffer/metadata/config/scalar owners and
PDF file effects. Isolate equivalent generic PDF primitive subset with oneaux.
If feasible, test-only serialize/drop/reconstruct State PLUS real live PDF
runtime and continue vs uninterrupted byte-equal log/PDF/all aux. State-only
contrast must reset runtime, not retain originals. Same-Host proof explicitly
not independent restart. If blocked, record first actual owner/invariant and
smallest runnable contract. No arbitrary store omission or guard weakening.
Hyperref second out stream/input-output receipts remain separate Host slice;
no claim this research unlocks hyperref or filesystem/PDF transactions.

One own incremental=0 target/jobs1/var/tmp if instrumentation build needed;
all temporary source restored, docs/fixtures/diagnostic patch/results only at
handoff. No full suite108/reference/format/timing campaign, child/review/PR or
main/trial/sibling push. Only own feature pushed, SHA/clean/archive-manifest
verified, including force-added intended ignored evidence. Preserve retained
helpers/formats/evidence; disk19GiB free at launch, no cleanup/release build.
Budget40–55min/cap70/setup5–10min. ActualUTC2026-11-14T20:30:21Z Saturday
allowed, pause75b3d8e5 reverified enabled/bound managerc5ec5f34.../nextMonday
2026-11-16T00:55:00Z BEFORE launch; hard stop in brief. No other engineer or
review active. Completion wakes: end turn, no polling/waits/provider fallback.
Next boundary consume evidence and choose one genuinely small implementation
only after ownership proof. Merged574/0/60/schema33/corpus limits unchanged.

## PDF runtime spike consumed; private fresh-restart slice selected

Actual UTC 2026-11-14T20:57:49Z, Saturday allowed. Research25cb49a8 COMPLETE
10e30dc65cf7cc4d850eab4bbd77b5a9aa4756d6 on own branch, remote verified.
Docs-only merged d7b38b2d; production/test/harness/Cargo/vendor unchanged.
Manager verified fresh-archive24 entries, actual complete native/full outputs
equal, State-only PDF/log differ/aux equal, both retained8,096,463B snapshots
byte-identical SHA09b17b386875638f1c5b2bd675dee671718ac5866a6bd8f4016cef18b8f552eb.
SameVm/sameHost serialized/rebuilt-State+runtime proof ONLY, not restart.
PDF-shell config/freeze flags, object bodies/used/OS-member order and active
container, catalog/openaction, last_link and image config need capture. Actual
hyperref2 streams/out receipts remain blocked; zero pages/PDF files at boundary.

Manager caught fixture qualification: generic raw OpenAction lacks outer PDF
dictionary; MuPDF object1 is name/Subtype, so raw-byte ownership proof valid but
not functional-action acceptance. Correct log2493B and generic rawbody56B
metadata, preserve raw outputs and original fixture, add explicit qualification.
Next implementation must use valid action dictionary and inspect PDF semantics.
Diagnostic apply helper validates length only; cannot promote blindly.

Next smallest implementation: separate private loaded-format pre-first-shipout
PDF-shell family, unchanged source only, positive stable VMODE, one created-new
main aux using reviewed V6 ownership. Capture owned PDF DTO with complete
persistent-object/runtime/token association and full shape validation, no pages/
fonts/images/imports/outlines/dest-name tables/completed streams/second output.
Restore into fresh Vm/Host in separate OS process with exact format/source/
history/resources/receipts/log/aux binding, all runtime constructed/validated
locally before append/publication; failure/retry/rollback invariants retained.
New profile alone accepts declared PDF-shell subset; older pristine guards
remain intact, no message-based failure filtering. Required valid-action/link
fixture fresh restart plus semantic negatives, original State-only red retained.
No suffix-edit/second-pass/second-output/public/PDF transaction claim in this
first runtime ownership slice. Hyperref .out ownership remains later required.
Merged574/0/60/schema33/corpus limitations unchanged until reviewed code.

## Active V10 private PDF-shell fresh-restart implementation

One DeepSeek implementation task from75ec3df6 (enginea3323011):
node:delegated-task:command%3Amcp%3Ad9c52044-2d13-4f98-8995-1be56ae33e30%3Adelegate-task%3A29c1cb9b-787b-409e-b8c9-9b7ddbe3108b
Separate private family/profile, unchanged source, positive stable VMODE, ONE
CREATED-NEW mainaux, pre-first-shipout PDF shell. Full owned runtime/token/
object association and semantic checks; no message-based guard filtering or
blind promotion of length-only diagnostic helper. Older profiles/pristine
guards/layouts/schema33/ordinary path unchanged. Reject forbidden image tables
before State restore reopens files; validate actual restored State+runtime, not
fresh placeholder. Local format/runtime construction and append acquisition
before publication; retry/late-lookup rollback unchanged. Normal-stack proof
required; prior64MiB test-harness workaround is not production acceptance.

NEW valid OpenAction dictionary/link fixture must run separate native, capture
OS exit and fresh tracked Vm/Host resume, complete log/PDF/all aux exact plus
actual PDF dictionary/link semantics. Correctly framed actual-runtime/State
negatives, failure atomicity, compatible old controls, one final native suite
with actual counts. State-only red retained. No suffix edits/second pass/second
output/hyperref/public/general PDF or filesystem transaction/performance claim.
Hyperref .out and dual-input/output receipt/alias/append ownership remain later
required Host slice. No full108/format/release/reference corpus campaign.

One own incremental=0 target/jobs1/TMPDIRvar/tmp; disk18GiB free, preserve all
retained targets/helpers/format/evidence, no cleanup. Small source then evidence
commits, only own branch push; complete tracked/archive-verified manifest. No
child/review/PR/main/sibling push or manager/PLAN edits, no selfGO; one coherent
HIGH only after actual delta. Budget60–80min/cap100/setup5–10min. ActualUTC
2026-11-14T21:02:00Z Saturday allowed; pause75b3d8e5 reverified enabled/bound
managerc5ec5f34.../nextRunAtMonday2026-11-16T00:55Z BEFORE launch. HARD STOP in
brief, no running-task polling/waits/provider fallback; completion wakes.
Next boundary inspect exact code/proof and request one HIGH review, or consume
concrete UNVERIFIED blocker instead of broadening scope. Current merged
574/0/60/schema33/corpus106 passes+two limitations/font-six scope unchanged.

## V10 candidate consumed; initial coherent HIGH review running

Actual UTC 2026-11-14T22:04:11Z, Saturday allowed. Implementation29c1cb9b
COMPLETE feature t3/pdf-runtime-checkpoint, exact origin
c6f24c85b54cf8b80f50978bc61078f2437ebe68, clean engineer checkout
t3-44a65405-255dcb858b50cbe2. Source/test1e7924e6; later docs-only tail
verified empty for code/scripts/harness/Cargo/vendor. UNMERGED.
SeparateV10 frameLRSCKFRA/capsuleLRSCKPTA, unchanged-source loaded VMODE,
created-new oneaux/pre-firstshipout PDF shell. Runtime/token/object association
and geometry checks, image preflight, local owners/format prep and append
publication; old default guards extracted with typed helper decomposition.
Source delta7files about3468added/119removed includes object/document APIs,
TokenTable read-only accessors, new loaded_pdf module1502lines and tests1195.
One coherent full-delta review required, not only new module.

Manager verified all28 compact manifest entries from fresh git archive, exact
remote, candidate576/0/62 full-suite accounting24sections, actual archived native
and final log/aux equality. Baseline PDF18662B SHA91eb41adf2cb4c4870ea9db89c0e4e3b69a7d91624293bfbb4674cf41101b8da
parsed: OpenAction1 is real URI dictionary; page Link annotation3 URI valid.
Evidence limit: final resumed PDF not archived/currently recoverable there;
its full-load/prepared-format equality is supplied driver/console assertion.
Reviewer explicitly asked own fresh-process reproduction and actual PDF reads.
Minor prose says fixture differs only OpenAction, but includes saved macro/
register/prefix instrumentation too; reviewer asked precise qualification.
Default stack claimed and no RUST_MIN_STACK; one-pass no unresolvedref.
Retained testhelper /var/tmp/v10-pdf-shell-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
85913800B SHA bbf0fb2730c7e3aa560902807a7ff6d6bf28b3945fb31d183ac20492f6e181c2.
Format a527f09a and V9helper57e06c76 unchanged supplied; read-only inputs.
Report docs/evidence/pdf-shell-checkpoint-2026-11-14/REPORT.md, no results.json;
actual results in loaded-pdf-shell/RESULTS.txt and negativeRESULTS text/logs.

One NEW coherent Sol HIGH initial V10 review:
node:delegated-task:command%3Amcp%3A4267b7e5-c3c0-4276-a5a1-497c90d6f54c%3Adelegate-task%3A9e3b2c37-d173-4e2c-ae2d-6c44c212ee1e
Exact c6f24c85 vs75ec3df6. Actual State/runtime/ref/token/body/container/member
checks before effects, ordinary backend/old profile behavior, normal-stack
independent OS proof, valid PDF semantics, local publication/retry/rollback
and evidence provenance. Relevant focused tests/crosscases only; no fullsuite
108/reference/format/timing repetition. Own evidence root; own focused compile
if practical or disclose retained-helper execution. Disk16GiB free, one own
incremental=0 target/jobs1/TMPDIRvar/tmp; no retained overwrites/cleanup.
Budget50–70min/cap85/setup5–10; actualUTC22:05:24 Saturday allowed. Pause
75b3d8e5 reverified enabled/bound managerc5ec5f34.../nextMonday2026-11-16T00:55Z
BEFORE launch; hard stop in brief. Completion wakes; end turn/no polling or
duplicate/provider fallback. Next boundary consume GO/HOLD, fix small findings
manager-side or merge exact reviewed tree only after GO. Current merged
574/0/60/schema33 and106passes+two acceptedlimitations/font-six scope unchanged.

## V10 review service failure; clarified same-model correctness review running

Actual UTC2026-11-14T22:09:41Z Saturday allowed; notes read first. Initial
review9e3b2c37 failed with automated possible-cybersecurity content flag, not a
source GO/HOLD. Read failed thread: preliminary UTC/notes/source inspection
occurred, no final findings/verdict. It was not an unstarted request, and no
code acceptance can be inferred. task_cancel called on the replaced failed
task, terminal status remained failed. No duplicate active review retained.
Capabilities refreshed once after this orchestration error; same Codex
gpt-6.1-sol/high remains available. No provider fallback.

One NEW review request explicitly clarifies ordinary local TeX serialization/
continuation correctness, unchanged exactc6f24c85/source1e7924e6, same full-delta
scope and approval criteria, no reduced validators or source changes:
node:delegated-task:command%3Amcp%3A4267b7e5-c3c0-4276-a5a1-497c90d6f54c%3Adelegate-task%3Aa632e6c4-3ef6-423a-a540-e4dab47f8904
Actual restored-State/object/token/layout correctness, separate OS restart,
valid PDF dictionaries/links, output-preserving refusals, append retry/lookup
rollback, ordinary path and old-profile behavior, evidence limits all retained.
Budget50–70min/cap85/setup5–10; hard stopMonday2026-11-16T00:55Z in brief;
future pause verified earlier this session. Fresh own evidence, no retained
writes/fullsuite108/reference/format/performance repetition. Completion wakes;
end turn/no polling. If service blocks again, preserve UNMERGED pending review
and report service constraint, no repeated automatic requests/provider switch.
User informed of automated content classification, no claim of code defect.
Current merged574/0/60/schema33, candidate576/0/62 supplied, corpus limits
unchanged. Next boundary consume completed correctness review before merge.

## Completed V10 review HOLD; manager repairing F1/F2/F3

Actual UTC2026-11-14T23:07:04Z Saturday allowed; notes and completed report
/var/tmp/review-v10-c6f24c85/REVIEW.md read fully. Clarified T3 review reported
quota untilNov21; a subsequent completed review50cc2d05 supplied actual HOLD
and independent execution. No replacement review launched while repairing.
F1/P1: State-owned pending Link tokens can name unknown CsId; catalog-only
check misses them. F2/P1: pending Link/Annot can claim active object-stream
container. Both independently produce damaged PDFs, exit0. F3/P2: page-only
scan misses PDF whatsits in retained boxes; boxed literal resumes although
explicitly unsupported. Need actual token owner audit plus joint writer roles
and comprehensive root coverage or explicit non-page root refusal.

Manager making small coherent fix directly in completed engineer checkout
t3-44a65405-255dcb858b50cbe2 on same feature, root remains unmerged. All live
PDF-node token lists and raw object definitions captured via existing typed
snapshot seams and checked against actual eqtb; catalog check retained.
Pending writer cannot claim active container or share object with other writer.
V10 conservatively refuses PDF nodes outside unshipped page, ordinary non-PDF
boxes remain allowed. Framed semantic negatives cover action/attr/annot/dest/raw
tokens, Link/Annot container claims, duplicate writers/non-page node, plus legal
boxed-literal native/capture refusal. One own incremental=0 target/jobs1/var/tmp
/v10-review-fix-target; preserve all retained binaries/evidence. Disk15GiB free.
Next boundary final native+affected focused proof, feature push/archive evidence,
then one scoped HIGH recheck if model available; no provider fallback.
Merged574/0/60, candidate576/0/62 prior supplied; schema33/corpus limits unchanged.

## V10 F1/F2/F3 manager repair tested and pushed; focused recheck active

Actual UTC2026-11-14T23:18:45Z Saturday allowed. Manager source/test commit
209cc8acf07e0d132855185fad1e225323ef04e0, feature head
434e4a9770bf9d3ddebac05d20126e3f8994fa96 pushed origin/t3/pdf-runtime-checkpoint
remote identical/clean. Tail after209cc8ac docs only. Still UNMERGED.
State PDF-owned token audit uses existing Node.capture_format and object
capture_table seams, covering every pending action/attr/data/name/file/raw
list, checked against actual eqtb on capture and restore. Shared pending writer
role audit forbids container claims and duplicate object owners. Bounded page
walk records node set; ANY live PDF node outside page explicitly refused,
including retained box roots; ordinary non-PDF boxes allowed. Not general
boxed-PDF support. No old-profile/backend/schema/ordinary-path changes.

Final native577/0/62 in24sections (576+newunit), focused3units +negative/retry/
rollback +positive OS restart all pass, normal stack. Nine added framed cases
cover action/attr/annot/dest/raw tokens, Link/Annot container claims, non-page
node and duplicate writers; all32 semantic cases refuse before resume effects.
Genuine boxed-literal fixture native compiles then capture refuses intended
root reason without capsule/PDF. Original independent red failures retained.
Manager actual complete native/prepared-resumed log/PDF/aux equality and URI
OpenAction/Link parsed. Both6 complete output files committed, closing original
resumed-PDF archive gap. Full-load route also byte-asserted by driver before
reset/prepared rerun; do not claim its overwritten intermediate separately
retained. Original helperbbf0fb27 and format a527f09a unchanged.
New helper /var/tmp/v10-review-fix-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
86104224B SHA9a6d173dc5ccd8dd4325fe116204bbdb249a469670f641f2b385314361d9461f.
New report docs/evidence/pdf-shell-review-repair-2026-11-14/REPORT.md +summary;
fresh git archive434e4a97 verified old28/new22 entries, intended ignored files
force-added. Original raw evidence untouched, historical prose qualified.
Raw311-entry self-excluded /var/tmp/v10-review-repair-2026-11-14/raw-sha256.txt
verified SHA f7614f7bd2c1878586ee35543f25d0c3b8c83a393d224f4dac100dd9cf5346db.
One own incremental0 target/jobs1/var/tmp, no retained cleanup, disk~14GiB.

One NEW scoped Sol HIGH recheck:
node:delegated-task:command%3Amcp%3Ab8f6ab88-e2b7-4f5d-905b-88ec35ccd9de%3Adelegate-task%3A9917a718-e94e-42b9-95ba-40326f024b7b
Exact434e4a97 vsHOLDc6f24c85, source209cc8ac. All3 findings, broad actual
typed-token owner coverage, joint writer roles, conservative non-page-root
refusal, intended data-refusal cases and legal neighboring fixtures; meaningful
positive/atomicity/rollback controls. No fullsuite108/reference/format/timing
repetition. Same Codex SolHIGH only, capabilities refreshed after earlierquota
error; no provider fallback. Prior quota-faileda632e6c4 task_cancel called to
prevent stale later continuation, status terminalfailed. Completed review
50cc2d05 HOLD consumed; no duplicate running reviews.
Budget25–40min/cap55/setup5–10. Pause75b3d8e5 reverified enabled/bound manager
c5ec5f34.../next2026-11-16T00:55Z BEFORE launch; hard stop in brief. Completion
wakes: end turn/no polling/waits/replacement. If service fails, preserve pending
review/unmerged rather than switch provider or silently waive review. Next
boundary consume actual GO/HOLD; merge only exact reviewed tree if GO.
Root remains574/0/60/schema33, corpus106passes+2acceptedlimitations, font-six
scope unchanged. Candidate577/0/62 is not a full108/performance claim.
