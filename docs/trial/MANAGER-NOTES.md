# Manager notes (handoff, 2026-11-13)

Direction lives in PLAN.md. Keep current work here; detailed history is in
trial reports and git, not a new engineering plan.

## Pricing boundary and active tasks

UTC checked 2026-11-13T12:31:23Z: Friday paid window OPEN. One-time pause
scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be is verified enabled=true,
boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47,
nextRunAt=2026-11-16T00:55:00.000Z (Monday). Friday10 runs through weekend.
Never paid OpenCode Go DeepSeek Mon–Fri [01:00,04:00) or [06:00,10:00) UTC;
stop five minutes early. Recheck actual UTC on delayed events. Before paid
launch schedule/verify NEXT pause and put hardstop in every brief. At pause
enumerate paid children, recover taskIds from delegation records, task_cancel
(never thread interrupt), preserve/push WIP yourself as UNVERIFIED, then reuse
same scheduled task for next allowed04:00/10:00 resume in THIS manager thread.
Weekday chain pause00:55->resume04->pause05:55->resume10->nextweekday00:55;
Friday10 nextMonday00:55. Small bounded opencode/deepseek-v4.1-flash-free
jobs explicitly allowed during paid pauses, scarce quota/no automatic fallback.

One active PAID engineer and one scoped SolHIGH review; completion wakes manager, do not poll:
- Letterspacing P2corrections: persistentcharacter-infoidentity acrossauto
  expandedaliases/dump-load +sourcevf_expand_local_fonts propagation for
  alreadyvirtualletterspacedfont. Launched d189909 at12:20:12,55–80mincap,
  mergesmanagerartifactbasec3709bf; schema bumpifpersistentlayoutchanges.
  node:delegated-task:command%3Amcp%3Aa574e436-a650-4e4f-84ac-ec7f7919451f%3Adelegate-task%3A99f4f4a6-6a79-49d0-b034-e1bdfefc3134
- Scoped SolHIGHreview of435ed218c799f06dcd514af75b27f2bbd6cc7564
  t3/aux-page-reference-mismatch; lastnodetype fallback/update/reset only,
  independentfocusedsourcetraces/tests+supplied523suite/14468proofinspection.
  node:delegated-task:command%3Amcp%3Aa574e436-a650-4e4f-84ac-ec7f7919451f%3Adelegate-task%3Add3a8bc4-4a5d-43bc-82ac-28f27bae91e8
HardstopMonday00:55, shorttaskbudgetcheckpoints earlier. Prior completed:
- Approved ligature integration a7fd24a8:503a774, mergedab32622. Verified
  exact paragraph1acef17/currentprecision/comparer union full511/0/21,
  4/4 affectedpapers gate+target+15/15EVERYPASSaux; 59pages. Parent verified
  12committed evidence hashes and exact source/tests. Font6oracle staysRED.
- Type1 HIGH15684e7d GO95cad1a; no blockers. Independent grammar/binarypayload,
  focusedPDF/minimal/freshfontprogramchecks; supplied512/0/19 inspected.
  /home/philip/.cache/latex-rs-review-95cad1a/REVIEW.md. Merged in verifiedunion960338a.
- Shell HIGHd70b3e6d NO-GO1111daf forprint_char controlbyteoutput, sticky
  restrictionflag discrepancy anddoccounts. Manager fixed smallfindings in
  completedreviewcheckout t3-fe26fe77, featurebb537e7 on
  t3/fix-shell-policy-review-findings. Sixprocess+3unit tests pass;40fresh
  referenceflagsequences:33supportedstatus/exitmatches,7explicitunsupported.
  BaselinecontrolbytesRED, corrected^^I/^^A/^^? diagnosticsreference-exact.
  Originalreview /var/tmp/lrs-shell-review-1111daf/REVIEW.md. No extra delegate
  forsmallfindings. Shell corrected candidate merged in verifiedunion960338a.
Uniontask51434afd completedee3771a/tested4f6b3cd, merged960338a. Parentverified
fulllog21d707d.../Pythonlog6e470a.../binarySHA and13stagedsource/testpaths
byte-exact to testedhead; paragraph/import/comparer unchanged. Full522/0/21,
Python69pass1skip; schema32default2/disabled0/glyphmap/runtime reset pass.
Combinedmathpazo+microtype+ligatures+disabledwrite18 strictgate+target+aux
passes. Actual14043 fullpass3/3aux;14032 gate+3/3aux buttarget34/39FAIL.
Knownfont6oracleRED preserved. No duplicate suite/review needed for exactmerge.
Report REVIEWED-REPAIRS-UNION-2026-11-13.md, rawHOMEcache/integration-4f6b3cd/.

14468 engineer92f6e635 COMPLETE435ed21, UNMERGEDawaitingreviewabove.
Firstwrongobservablelastnodetype native-1 vsreference1 afterpagebuilder
processedhlist; HyperrefHy@SaveLastskip insertsnobreak/penalty10000 onlynative,
blockssectiongluebreak untilafterheading, immediatecreflabelcaptures27 not28.
Ordinarylabelpagedeferredtoshipout28both, explainingPDFexact/auxonly.
SourceWEB§980 updateslast_node_type=type(p)+1 everycontribution; eTeX empty
externalverticalqueryfallback. Patchruntimeupdate/typehelper/clamp15/mode0-1/
freshpage+loadscrubreset; no schemachange. Newlastnodetypeprocesstest,
full523/0/21 /var/tmp/lrs-full-tests.log. Actual14468 pristine3passes30pages
nowgate+target+3/3auxpass,PDFSHA290f34e3b60ad1e1913c31b785f3cb7ae64af0d7a87310afb923e53397b57646.
Candidatebinary /var/tmp/lrs-diag-target/debug/lrs-vm SHA856f4031a5a89fe483dfc20f53632a32d742b70efae81c3507f3ddc50a0235ca.
No otherresidualpaperrechecked/same-rootclaimyet. Currentmainstill522below.

Currentresidualrecheck fb4690b0 COMPLETE08733f6, merged7533fb0. Parentverified
581raw hashes (manifest ae2af012.../selfexcluded) and7committedartifacts.
Actual0/5fullpasses: all5clean/valid196pages18passes; gate+target1/5(14468),
EVERYpassaux3/5(14511/14514/14140). Remaining14492page18refvs17native+PDF/
TOC/auxdiff;14468 PDFexactbutapp:implementation@cref page28refvs27native,
firstpass2auxline445/source2144;14511/14514destinationy+targets;14140same
fourp25xorigins -0.010925bp/rasterexact. Allstrictchecksretained; no source
rootclaimyet. Report STAGE3-RESIDUAL-RECHECK-2026-11-13.md. Nextengineerabove
isolates14468; no whole49/currentfullcorpuspassclaim.

Letterspacing HIGH4176fbd1 COMPLETED NO-GO4d077df for2ordinaryP2s:
1 tagcodebase/ex mutation doesn'tpropagate throughsource-sharedchar_base
  afterdump/load; actualffiwidth differs (ex8.50003 vsref9.06671pt).
2 declaringautoexpansiononsyntheticletterspacedfont doesn'tpropagateparams
  toexistingVFlocals; normal52ptparagraphdiesmissingcmr10-14 vsoraclePDF.
Report/repros /var/tmp/lrs-review-4d077df/REVIEW.md alias-load.py/minimize.py.
ManagerfixedSMALLartifactfinding:selfverified62probesandremovedonlymissing
./texput.logmanifestentry, appendedreviewstatus, pushed c3709bf on
origin/t3/letterspacing-review-base (completedreviewcheckoutt3-4c729ba3).
NO sourcechangeinthatpackagingcommit. NewP2sNOTcoveredbyfont6userdeferral;
featureUNMERGEDuntilbothfixed/rechecked. Targetedrecheckonlycoherentfixdelta.

Letterspacing engineer3113bf60 COMPLETE4d077dfc46abcbda010ca32609e46b1bef75ca72
origin/t3/tufte-letterspacing-tagcode, newtestedcode712a243; supplied529/0/21.
Freshgenuine32format11326232B SHAed02ff8361cf5326418ee58df20fc6fa35bd9668e0a9e009c8ef31b0c04c28cc;
old32loadstillworks/namesabsent. Both officialTuftecases now strictgate+target+
EVERYpassaux6/6: handout5pages/book42pages,0errors; reviewNO-GOabove, correctionsactive.
RuntimeVFpointsoriginalbase, freshTFMparams/widths, optionalnolig, tagcode
persistentCharInfo mutation; noextraPDFface. NewPRIMITIVES513implemented/
41missing. Report letterspacing-2026-11-13/LETTERSPACING-2026-11-13.md.
Potential identity/persistenceedgesare reviewscope, no fulltrackingclaim.

Letterspacing research bd7fd906 completed12b92af, mergedc8edb16;861word
LETTERSPACING-SOURCE-CONTRACT.md withtinyoracleprobes. letterspacefont uses
freshTFM read +fulltracking widthincrements +halftracking syntheticVFpacket
pointingtooriginalbase. tagcode directlymutatespersistentCharInfo.tag (not
runtimecodetable); maskclamps-7..0, globallyvisible, getter1/2/4/-1invalid.
RuntimeVFmappingresetsonload; sourceformatsretainname/width/tagbutcannot
shipoutsyntheticfaceafterload. FreshgenuineformatrequiredforNEWprimitive
names evenifschema32layoutunchanged; retainedformatmuststillload/no magic
newnames. FreshTFMidentitymustnotcloneMUTATEDbaseparams. Engineerowns
sourceoptionalnoligpathifpractical; fulltrackingkn/st/sh/beforeaftercodes
remainoutsideTuftepath. Implementedcandidate has suppliedTuftepasses above; not yet reviewed/merged.

Both repairs preserve32format and oldoracles. No subprocess execution added.
Corrected Tufte replay advancespast hardwrap butfailsletterspacefont/tagcode,
noTuftePDF/auxacceptance. Type1fix14032 now39p gate+allpassaux buttarget34/39
stillfailsTJgrouping. No wholecasepass for14032. Partialligature+Type1+shell nowallmerged960338a.
Class native pilot85c1bfa3 completed7bc2c32, merged781d231. Parent verified
102raw hashes and5repo artifact hashes. Three examples gate+target+6/6aux
pass; two Tufte cases exit1/noPDF in hardwrap pipe input. Engine hardcodes
pdfshellescape2, ignores explicit -no-shell-escape; reference explicitly has
that flag while native adapter omits it. Preserve original failed result;
repair truthful runtime policy AND matching invocations, no unconditional-zero
stub/package edit/pipe subprocess. External bbl/ind timing remains untested
natively because failures precede their install point. Consume completion,
then one scoped SolHIGH review of coherent code delta.

## Current verified engine and comparer

Main engine source4f6b3cd (verifiedfeatureee3771a merged960338a): approved
partialligature+Type1CR+correctedruntimeShellPolicy, schema32/full522/0/21. It includes reviewed ObjStm output plus parent
live member/flush compression repair cdad5a5, default Beamer31page proof.
Current public comparer e7ab953 merged06310e8, HIGH6981ab8f GO; Python exact
69passed1skipped. Direct resource cycle identity fix retains500000/depth guards,
all checked fields and executedDo checks; no tolerance/normalization weakening.

Current verified repair-union engine (do not overwrite):
/home/philip/.t3/worktrees/latex-rs/t3-a36c9ddf/target/debug/lrs-vm
SHA25672db51f270d17230ba5c49340f0ca964f05a096005902eb68cc24c14def12027.
Retained partial-ligature baseline (do not overwrite):
/home/philip/.t3/worktrees/latex-rs/t3-6444a827/target/debug/lrs-vm
SHA256371d268a85ccea54941a0a41ae55010142e56c6d2a6aa4940cceb44da868c665.
Retained pre-ligature baseline (do not overwrite):
/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm
SHA2563b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f.
Genuine schema32 format (no rebuild needed):
/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
SHA25632e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d.
Pinned oracle pdfTeX1.40.29/TL2026 ~/.TinyTeX/bin/x86_64-linux/pdftex,
SHA2561c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b.
CanonicalWEB /home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web,
SHA256a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6.
Complete matching reference source/build: /home/philip/.cache/latex-rs-font6-ref/.
Use HOME build/artifact caches, TMPDIR=/var/tmp (GS AppArmor blocks HOME temps),
not nearly full /tmp tmpfs. Jobs1, retain evidence, no security-setting changes.

Previously verified80page arxiv2611.14517 gate+target+3/3EVERYPASSaux VERIFIED, finalPDF
c18f53c4396dcbd4313ea1f3640bf0db811bd73541a8a28de39e9a4ae97d2217.
CORPUS-14517-AUX-ACCEPTANCE-2026-11-13.md; parent verified26rawhashes andPDF,
removed manifestselfentry. No repeat needed. Actual14515 25page strictpass
with Cfloat imported-pagebox narrowing;14333wholecase nowpasses after
approvedpartialligature, bothp8/p15targets verified.

## Approved partial ligature fix: integrate, retain known font-six gap

User explicitly approved on2026-11-13T10:54Z: "Oh sure then you can implement
 the partial fix and fix the remaining stuff later that’s fine lol who cares".
This authorizes the concrete incremental merge in FONT6-MERGE-DECISION.md,
not closure of the valid font-six issue or blanket scope exception.
Candidate t3/ligature-fix-known-font6-gap
1acef17d9ecc140e0370dadfdd864473f48b0dcd is MERGED via verified
integration503a774 at trialab32622. Runtime1eb8643, supplied509/0/20; corrected comments/docs
acknowledge font6 is valid. Previous normal-font HIGH reasoning stands;
user explicitly accepts deferring its remaining P2. No duplicate broad review.

Integrate exact feature with current reviewed precision/comparer main in
separate checkout: completed511/0/21 plus real14043/14480/14333 and
precision14515 strict gate+target+EVERYPASSaux allpass; actual counts only.
Track permanent font6 repro as known failing, unchanged strict comparator;
no guessed font6constant/neighbor shortcut or treating failed output as pass.
The source-layout issue remains open for later implementation.
Matching reference debug65c4f66 COMPLETE: stored interior996 reads live
node997=(6,0), another reads glue999; do not repeat reference debug build.
Review /home/philip/.cache/latex-rs-review-1eb8643/REVIEW.md, exact repro
font6-min/ref/main.tex, FONT6-REFERENCE-DEBUG-2026-11-13.md. Independent
shell/Type1 tasks keep their current source scope until manager union.

## Corpus breadth and next work

49 distinct REAL reference-ready documents:8 originalpapers+13stage1+12stage2
+5class examples+11stage3arxiv. Five generated smoke fixtures remain separate.
This is NOT49nativepasses, freshcombinedcorpus or100document acceptance.
Stage3 arxiv intake c9052018 completed d8502b831f9f428ca16b8801ea7674107ab32465,
merged0d8b703.20new IDs pinned,11ready/8unavailable/1XeLaTeXexcluded;
382pages/35passes, allnative_not_run at intake. Parent verified1251rawhashes,
no selfentry and stage2dedup.40metadata-only arxiv inventory entries remain.
Report CORPUS-EXPANSION-STAGE3-ARXIV-2026-11-13.md, locks/helpers under
corpus-expansion-stage3-arxiv-2026-11-13/, rawHOMEcache/corpus-stage3-arxiv-2026-11-13/.

Class intake12a44951 completed e86bff4, mergedd94db42. Five ready examples:
memoir-trims4p, tufte-handout5p, tufte-book42p, scrlttr2 letter1p, europecv2p;
54pages/12passes. Separate substantial handout/book sources/classes, not theme
variants. Three missing-package/language cases unavailable, exammanual only
inventory. Parent verified409rawhashes; locks/helper under
corpus-class-breadth-intake-2026-11-13/, rawHOMEcache/corpus-class-breadth-2026-11-13/.

Stage3 native pilot c0e869b0 completed f39f7c5, merged68f4c49. Parent verified
797raw hashes and6repo artifact hashes. Actual5/11 gate+target+EVERYPASSaux;
10valid PDFs/343pages, one14032 exit101/noPDF at Type1 header_with_count.
151byte mathpazo+math repro retained; without-math controls pass. Five other
cases differ:14492/14468 pagination/aux,14511/14514 destination y/targets,
14140 four glyph xorigins strict difference despite exact raster. No fixes
in this report, no freshcombined49acceptance. Root task above owns only
subset grammar source repair/tests and14032 replay; shell task disjoint.
Reports CORPUS-STAGE3-ARXIV-NATIVE-PILOT-2026-11-13.md and
CLASS-BREADTH-NATIVE-PILOT-2026-11-13.md preserve original measurements.

Consume active engineering completions; merge docs with hash/source checks,
no extra GPT review for read-only reports. Rank actual source-backed first
blockers for DeepSeek fixes, minimize before implementation, then ONE focused
batched SolHIGH per coherent code delta. No dummy assignments/package/document
patches/calibration/forcedbreaks/gate relaxation. Existing old13 campaign had
13gate/target+31passaux on reviewed earlier source; not a freshcurrent49run.
Stage2 had7initial passes; precision14515 and comparer14517 closed separately;
14043/14480/14333p8 improvements are approved for ligature integration. No combined
12case reacceptance until actually run. M1dump-statistics tail/TRIP-eTRIP,
less-common font primitives and milestone5 speed/incremental work remain.

Attribution proposal is offline only. No history forcepush/publication without
fresh snapshot/rehearsal and final user approval; ordinary engine work proceeds.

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
