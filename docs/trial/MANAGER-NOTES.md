# Manager notes (handoff, 2026-11-12)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## Active work and pricing boundary

Cache repair completed `c68e411629d84e31a8e52f93312426670aeaeb3d`,
`t3/persistent-font-glue-cache`; manager published exact feature to GitHub.
UNMERGED pending one focused Sol HIGH cache/schema recheck. New persistent
per-font `FontInfo.font_glue` caches params2/3/4; writing fontdimen2..4 clears
only the named font, reads do not invalidate. New auto variants copy once;
real TFM starts empty; reuse preserves cache. Schema31 rejects0..30.
Full459passed/0failed/12ignored,173lib/240PDF/329gates, exact tested code
1f718e4 equals final crates/scripts/Cargo; log
/tmp/opencode/font-glue-cache-schema31/full-suite-final.log.
Original cache repro now source-exact OTHER-WRITE14.10005pt,
OWN-WRITE17.76672pt; pre-dump cache persistence, sentence-space/skip overrides
and stretch/shrink profiles match. Fresh31format
/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt11325970B,
SHA5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769.
Defaultmicrotype + expansion=false clean strict PDF/font/aux gates pass;
/tmp/opencode/font-glue-cache-schema31/{default,noexp}. No source merge yet.
UTC2026-11-12T14:10Z allowed; pricing pause verified enabled/bound root,
next2026-11-13T00:55:00.000Z task75b3d8e5. Focus recheck on cache lifecycle,
persistence and source-exact invalidation, not old expansion/PDF broad audit.

**Paid allowed resume verified2026-11-12T10:00:12Z.** Userbudgetpause lifted;
next hardstop2026-11-13T00:55:00.000Z, ONE-TIMEscheduled task75b3d8e5
updatedandreturned enabled/boundmanager/exactnextRunAt verifiedBEFORElaunch.
Atpausecancelpaidchildren(task_cancel), preserveWIPyourself, resume04:00Z.
Friday10:00nextpauseMonday00:55. DelayedwakeactualUTC governsalways.
Freeexceptionexplicit: opencode/deepseek-v4.1-flash-free permittedSMALLbounded
jobsduringpaidpauses, scarcequota, no automaticpaidfallbackorotherbypass.
Protrusion e609ce5 scopedHIGHreviewf959eb7e found1P2 finalright-edgebug.
Manager smallsourcefixe2b00a7 comparesnextlinktoendbeforeunwrapping, canonical
WEB34368. Cleanreviewrepro nowpermanentm313-protrusion-last-linePDForacle,
all3protrusionPDForaclespass. Negative-codedocwordingcorrected. Final-source
full437passed/0failed/12ignored,166lib/233PDF/320gates; log
/tmp/lrs-protrusion-corrected-full.log. Other scopedreviewchecks passed:
5freshtraces+5crosscases/runtimecodereset/MarginKernsnapshot/schema0..28reject.
Review /tmp/microtype-review-n27a_6q6. Mergecorrectedsourceunchanged.
Schema29 newMarginKernDTO, runtimeFontCodeStoreOUTSIDEState resetsbindings
ordinaryformatload (321/654/567 ->0/0/1000) whilegroupsglobal. Fresh29format
/tmp/lrs-vm-latex-fmt.kDJJpx/ours/pdflatex.lfmt11325373B,
SHA5b14bbae874417e959456288978bd48b0fbff7aed12fb0a2bb274d091b0ee3bf.
Microtype[expansion=false] cleanexit+strictPDF/font/auxgate; defaultcase09still
undefinedpdffontexpand. No fullmicrotype/expandedfont/copyfontparityclaim.
AutomaticType1expansion taska878af86 completede2793e0bcb54d2def95a4af3ec405e02ca0c81ee
on t3/automatic-type1-expansion. Workerlocal-originonly, managerpushedexact
featuretoGitHuborigin. UNMERGED: scopedHIGHreviewd473b907 foundtwoP2parameteridentitybugs.
Report /tmp/type1-scoped-review/REVIEW.md. copy_expand_params overwrites
preloadedrealTFMparams andrebindingreusedautofont; set_font_param infers
aliasfromruntimeblink whichresetsonload, losingpersistentparam_base sharing.
Repairtask e129bc1e completed0a305c04fbb40c79d4f024b0c6f5d384468a577b
on t3/persist-font-parameter-identity, pushedorigin/clean. Unmerged: focusedHIGH455eb60c confirmedoriginalidentitybugsFIXED butfound
oneP2per-fontinterwordgluecache missing. /tmp/param-review-crosscase/REVIEW.md.
Sharedpoolreadcannotbypassfont_glue[f]; onlyfontnamedbywritingfontdimen2..4
invalidatesitscache, otheraliasesretaincachedspacingdespitesharednewvalues.
Sourcefont_gluecopiesonnewautoFontandpersistsindumps (verifyexactsource).
NarrowDeepSeekrepair introducescorrectper-fontcache/invalidation/serialization,
schema31reservednewpersistentfield, rejects0..30 andfreshgenuineformat.
No sourcechangesmerged; prior240PDF455suitepass baselineonly. Afterrepair
onefocusedcache/schema recheck, notalloldexpansionmath/PDFreaudit. TypedFontParamTableId+Statepool
persistsactualtableidentity; FontInfo param_count separatelypreservessource
bounds. OnlynewautoExpandshare, realTFMfresh, reuseneverreparents. Runtime
cfg/codesstillreset. Schema30reject0..29inclactual29, typedinvalidhandle/count
errors. Full455passed0failed12ignored,172lib240PDF329gates;
/tmp/opencode/lrs-param-full-0a305c0.log. Sevennewtargetedregressions; all3
retainedreviewrepros source-exact /tmp/opencode/type1-param-proof/.
Freshgenuine30format /tmp/lrs-vm-latex-fmt.820ldl/ours/pdflatex.lfmt11325929B,
SHA1cd9dd62b7ab5064478cbec65d6ec230b98849d1b62cead0b834cacd702d3aa1.
Actualdefaultmicrotype+expansionfalsecontrol cleanstrictgateswithfreshformat,
/tmp/opencode/mtcase09-schema30. Recheckallparamconsumers/schemaidentity,
notwholeoldlinebreak/PDFmathreaudit; priorcorechecksotherwisepassed.
Testedcode
8df74ac5ddd20eee2ecc8fb672f02cf75fd60d90, allcrates/scripts/Cargo unchanged
vsfinaldocshead. Full448passed0failed12ignored,170lib239PDF329gates;
/tmp/opencode/lrs-expand-full-final4.log. Newconfig/runtimeFontExpandStore,
automaticmetrics, aliasbindings, level1/2break/hpack,PDFTm/basefontresources.
Schema29unchangedclaim mustbereviewedforserializedmetrics/runtimealiasreset.
Fresh29format /tmp/lrs-vm-latex-fmt.5i0lgT/ours/pdflatex.lfmt11325429B,
SHAda4497d44648ed6cdeb3330ce4618bd98eb16b8305f012dc0d5de5316a12baae.
Defaultunmodifiedcase09microtype exit0/noerrors/strictPDF-font-auxmatch,
/tmp/opencode/mtcase09-final2; expansion=falsecontrolpass. No wholemicrotype/
VF/TTF/PK/transform/tracking/copyfontclaim. Candidatefeatureformat/data source
oldfixturespreservation andfirstuse/paramsalias/reload/ratio math needreview;
no duplicatefullsuite/formatrebuildcampaign. NextafterGO broaderrealcorpus
readiness andremainingfontformats/conformance, evidence-driven.
Expansion study38bf4b1c completed499d8ae5 in4minutes, report+3oracleinputs
merged docs/trial/FONT-EXPANSION-CONTRACT.md (noenginechanges). Manager
verifiedconsequentialdumpclaimwithactualsource:INITEXBEFORE321/654/567,
reloadAFTER0/0/1000,bothexit0; /tmp/lrs-fontcode-dump-oracle-5yo8pm47.
Twoinputfixtures added; grouping-global isNOTformat-persistentbinding.
Originalprimarybrief incorrectlyaskedcodepersistence; correctedvia steer to
then-running0d00d149-44cf-4b96-ad4a-e632298a0158 withactualproof, ordinaryload
mustresetbindings/defaults. Structural snapshotcontractexplicit; schema29
stillrequirednewmargin-node/layout. Typedplacementchoice notdictated so long
asnormaldump/loadmatches. No polling/duplicatereview. Expansionfullcode
waitsforprotrusiontypedAPI toavoidcompetingfont/paragraphchanges. BatchSolHIGHaftercoherentimplementation;
no dummyassignmentstofakepackagecompat, nofullmicrotypeclaimbeforegates.
Currentengine correctedprotrusione2b00a7/schema29,233PDF/320gates.
Freeboundedresearch22d4ab18 completed in4minutes: d327d5a6 report
 docs/trial/MICROTYPE-NEXT-SLICE.md merged; noengineedits/builds/tests.
ManageralsopushedfeaturetoGitHub (workerlocal-originonly). Sourcepointers
andcandidateoracleinputs forlp/rp/ef, storage/global/clamps, margin-kern/
edge/total_pw consumers captured. This is PREPARATION notacceptedcode or
independentreview. Paidimplementermustverifyexactsource/probesbeforecoding.
Reportproposeslevel1firstslice; DEFAULTmicrotypeuseslevel2, requiringtotal_pw
linebreakcostintegration, so donotclaimmicrotype/protrusionparityfromonly
assignmenttables/level1insertion. Efcodeconsumer/expansion/copyfont remain
separatecoherentcontracts, no stubs. At10:00reportconsumed; paidimplementationauthorizedforlevel1+2
withinmeaningfulgatedslice. Freequota staysbounded;
no morefreetasksautomaticallychainedjusttokeepbusy, paidresumeunchanged.
Combinedalignment/PDFcandidate fa84b7f passed scoped SolHIGH556980d5,
no consequentialblockers. Rootmergesource equals tested8761494/fa84b7f;
onlydocs obsoleteunimplementedclaim corrected. Reviewrecord
/tmp/opencode/review-display-pdf-fa84b7f/REVIEW.txt:2units,3PDF,7livetraces,
fresh3newPDForacles and2mixedcustomcases pass, no fullsuite duplication.
Fullcombined424passed/0failed/12ignored,160lib/228PDF/313gates;
/tmp/opencode/integration-display-pdf-20261112/full-suite.log. Schema27,
retainedformat unchanged. All7combinedpackageprobescleanexit+strictgates.
Remaining nondefaultdirection/LR_box, expansion anddeeprecoverylimits explicit.
Next two independent probe blockers: genuine special whatsit semantics and
pdfmatch/pdflastmatch regex primitives needed bymicrotype. DeepSeekimplements,
batchreviewaftercoherentcompletion; nofont-expansion/protrusionclaim merely
becausemicrotypecanload. HARDSTOP05:55Z verified04:56UTC.
Regex taskae9bb77a completedeb1567357237afc1d5dfe6d3bed811b9ac17796e,
 t3/implement-pdfmatch-primitives. Worker pushedlocal-origin; manager also
pushedexactfeature toGitHuborigin afterverifyingnoexistingremotehead.
Bothprimitive trackscomplete, integrationnext. Speciald58336b7 completed
f0aed6b8a758287800bae70a00c3519ca89f70ab t3/tex-special-support,
full427passed/0failed/12ignored, live16-special-whatsittrace and2PDFs,
realcase05tables/case11memoir nowcleanexit+strictgates. Evidence
/tmp/opencode/special-probes-final3, /tmp/opencode/special-full-tests-final2.log.
ManagerfoundpersistentFormatWhatsit::Special gainslatebool: defaultserdefield
isNOTbincode-layoutmigration. CombinedintegrationMUST usefreshschema28,
reject0..27, freshgenuineformatwithbothnewprimitives. Do notpreserveshared27
justbecauseordinaryoldCLIformatscannotcontainSpecial; oldtypednodeexists.
Combinedspecial/regex9657acf5 passed scopedSolHIGHc44ef039, nofunctional
blockers. Managermerges testedsource8bf8fa6 unchanged, schema28. Review
/tmp/opencode/review-special-regex-5zbs3nkh:10tests,freshtraces andindependent
capture/backref/late-specialcase+PDFgatespass. Headerstatus504/50 wasstale;
correctedbyautomatedstatus-rowrecount505/49,total554. Fullrendererattempt
couldnotlocateworkerbinary; no claimofruntimeCLIregenerationinthismerge.
Full432passed/0failed/12ignored,230PDF/165lib/14format/315gates;
/tmp/opencode/combined-full-suite-final.log. Fresh combinedschema28format
/tmp/opencode/lrs-vm-latex-fmt.rcND9r/ours/pdflatex.lfmt11325247B,
SHAb448c7aaed485f79c8ff8e518abda1551fd64d4e63a4176764575cc49cd0287d.
Schemas0..27 rejected; actualold27rejected. Realcase05/case11 cleanexit+
strictPDF/font/aux/tocgates, runtimecapturesreset. No activepaidDeepSeektask.
No newlargeworknow:05:55pause,10:00resume. Nextprioritysource-backedfont
integercode/protrusion/expansionplanning; no dummyassignment/packageclaims.
Microtype nowloads butfails lpcode/rpcode atbegin-document; noPDF/noparity.
Nextgenuinecoregapassign_font_int +protrusion/expansion mustbesource-backed,
notdummyassignmentstofakepackagecompatibility. ReviewnewFFI/platform/locale
contract alongsidespecial ownership/schema; no broadoldsubsystemaudit.

Current integrated engine source9657acf5: schema28/230PDF/315gates.
User budget pause was lifted2026-11-11; this pause is pricing-only.
Cached-language optimization merged673584b after SolHIGH GO c938dc56;
long55pages~859ms ->~205ms vsreference~127.5ms, strict55page parity.
Native-first reorganization13624b5 merged; native source/Cargo.lock unchanged,
all five legacy crates are byte-for-byte moves to legacy/crates/. Default
build/test now selects lrs-vm + lrs-kpse; legacy source/assets/examples/docs/
bench/tools retained under legacy/. Fullnative387passed/legacy46passed;
workspace compile and realformatarticle gates pass. Manager found/fixed
legacy benchmark's shared target-directory path and smoke-ran its CLI flow;
checked defaultmembers and README links, no extraGPT needed for pure moves.
User reaffirmed autonomous continuation after manager mistakenly stopped at
a completed reorganization checkpoint. Do not treat a checkpoint as a user
pause: handle completed results and launch the next justified authorized
slice, unless pricing/budget/user pause or required input blocks it.
Type1 subsetting ae4f7e6 merged after scoped HIGH review identified one P1:
explicit Subr indices discarded. Manager fixed locally d64a2ac, added reverse/
sparse tests; reordered CMR10 now byte-exact with source/control (SHA6e63d0b3),
PDF/raster/font gates pass. Full final-source suite398passed/0failed/10ignored,
151unit/211PDF/308gates + formatreload; /tmp/type1-subr-index-full.log.
Schema27 unchanged. Other scoped review checks passed; /tmp/type1-scoped-review.
Runtime font-map work below is complete; display alignment is next.
User reminded parallel agents are authorized when useful. Parallel attribution preparation3a837178 completed899b189, now merged
docs/tools only. Offline bundle+rehearsal verified; no live history rewrite.
Runtime mapfile/mapline+byteplumbing881a90b merged. Scoped HIGH reviews
34430fcf/7024c0c6 found earlypin/lossyfilenames then search-order regression.
Earlypin andbyteidentity repaired cb0c76d, independently checked. Manager
small Host ordering fix881a90b delegates ASCII/UTF8 to existingresolver and
reserves byte-local suffix fallback for nonUTF8. Two new processregressions
and retained ASCII/UTF8map+pdfobj repros match source PDF/font/payload gates.
Full final-source suite419passed/0failed/10ignored:158lib/225PDF/308gates,
formatreload; /tmp/lrs-map-order-full.log. Rootmerge source must equal881a90b.
Schema27 unchanged; newgenuineformatwithmapprimitives
/tmp/lrs-vm-latex-fmt.dtYYSY/ours/pdflatex.lfmt11325103B. Prioractualmap+
article/import gates pass. NonUTF8local/relative/absolutefiles supported;
search-path-only rawbyte names remainexplicitresolverlimit. No broadparityclaim.
Package/class probes5527441 merged: docs/trial/package-probes-2026-11-12/.
Read-only probe sources/results, NOT100unmodifieddocumentcorpus acceptance.
Next priority display-math alignment: plain eqnarray + amsmath align/gather
produce wronglayout/nonzeroexit. Minimalcases diag-eqnarray.tex/min-align.tex;
sourceM2dalignmentdisplayintegration previouslydeclaredmissing. DeepSeeknext
sourcefaithfulfin_align/displayresume/rowlayout implementation, focusedoracles
andrealamsmathprobes, onebatchedHIGHreview. No arbitraryPDFfeaturegrowth.
Manager tiny MATH_COMP meaning fixprint.rs: UNDER_NOAD10 ->underline,
OVER_NOAD11 ->overline (previouscatchallmathinner), regressionmeaningtrace.
Verifieddebugbuild + new13-math-primitive-meaning live vm-diff PASS,
309gateslisted (newtracechecked, no duplicatefullsuite); schema27unchanged.
Realcase04amsthm nowexit0 withsamePDF/media/streams/144dpiraster/fonts/CMap
asoracle, /tmp/lrs-overline-meaning-proof. Prior225PDF/full419pass checkpoint
stillrecorded; no fullsuite rerun for two-lineprintingmapping correction.
Display alignment implementation launching at04:00allowedresume, hardstop05:55Z.
Parallel wide-move PDF investigation/fix uses independent content.rs scope. Otherprobeissues special/pdfmatch and
widehorizontalTJ/Td remainqueued; notallPDFmatchesarecleanexitpasses.
Attribution publishing stillrequires freshsnapshot+approval; livehistoryuntouched.
No competing build track or extraGPT review just for metadata preparation.
Next resume2026-11-12T10:00:00.000Z enabled/bound verified05:55UTC;
task75b3d8e5. ActualUTC and nextpause must be verified before paidlaunch.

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
