# Manager notes (handoff, 2026-11-12)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## Active work and pricing boundary

Actual UTC checked 2026-11-12T18:35:17Z: paid work allowed. Next one-time
pause is enabled and bound to this manager thread:
2026-11-13T00:55:00.000Z, scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be.
At pause enumerate paid child tasks, cancel via task_cancel, preserve WIP
without a paid checkpoint launch, then schedule 04:00Z resume. Recalculate
from actual UTC on delayed delivery. Small bounded Flash-free tasks are
explicitly allowed during pricing pauses; scarce quota, no automatic paid
fallback or another provider as bypass. User budget pause remains lifted.

Verified font/math integration is now merged from corrected candidate
`d14bc8b` (tested source `2385fa1`, integration base `6ed6076`/`97f1a6d`).
Merged crates/scripts/Cargo tree equals the tested candidate exactly.
Schema 31 unchanged. Final full suite: 478 passed, 0 failed, 16 ignored;
180 library, 251 PDF, 24 format tests, all 332 gated traces.
Evidence: /home/philip/Developer/latex-rs-artifacts/vf-local-fixes-2026-11-12/.

Batched Sol HIGH review c5b0d5e8 covered the complete new VF parser/packet
interpreter, native shared encoding union, imported face policy and narrow
array/hyphenation/math corrections. Report /tmp/latex-review-6ed6076/REPORT.md
found two P2 valid-VF failures: area/name length order and fontless rule
packets. Manager fixed both in2385fa1, with a new two-page pinned oracle
covering both plus empty/absent packets. Both original repros and their
controls independently pass cleanly against pdfTeX at media/streams/144dpi/
fonts/CMap gates. Other scoped review checks passed, including 11 tests and
independent packet/state and mixed math/VF comparisons. No extra GPT review
was spawned for these small corrections. Review's fresh /tmp build ran out
of tmpfs; final manager build/tests succeeded using a disk-backed TMPDIR.
Keep TMPDIR=/home/philip/.cache/latex-rs-build-tmp for further builds/tests;
/tmp is nearly full. Do not delete retained evidence to make room.

New merged behavior: genuine VF packets and nested physical Type1 output,
VF-local automatic expansion, source fe_tree shared encoding union, and
imported replacements use source Encoding/Widths/ToUnicode without requiring
unrelated native map.enc. Native missing map encoding still fails. Ordinary
math vrule is legal; first-word scanning skips nonletter quote ligatures;
operator limits contribute height/depth before extensible delimiter sizing.
All source behavior follows pinned WEB/C, no paper-specific handling.

Combined candidate papers Adam15p, GAN9p and Shor28p pass strict gate,
normalized streams and EVERY PASS aux. Layout and Ricci also pass after
manager date-load fix00df138. Evidence and integration record:
/tmp/opencode/integration-engine-tracks-2026-11-13/;
docs/trial/INTEGRATION-2026-11-13.md. No claim that all13 or100 documents pass;
remaining four cases need fresh final-source triage. Earlier original13case
report docs/trial/CORPUS-READINESS-2026-11-12.md is a historical baseline.

Retained genuine schema31 format (still valid, no new primitive/layout):
/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt,11325970bytes,
SHA2565e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769.
Map5617 (5404numeric,213raw,953tfm). Parameter-pool identities and per-font
spacing cache persist; fontcode/expansion/VF runtime bindings reset on load.
Default small microtype probe had passed, not every microtype option.
Known format-log dump-statistics tail difference remains, not full M1.

Margin-kern queries task21daa6d4 completed b8660ac5e795021624003250c57ec593cfecd41a,
t3/margin-kern-queries, UNMERGED pending batch review. Genuine convert16/17,
source box scan/fatals/head-tail walks, read-only signedwidth output; shared
NodeArena cp_skipable/prev_rightmost used by LineBreaker. Full481passed,
0failed16ignored,335gates; +3typedtests/+3traces. Real microtype+varwidth
probe strictPDF/font/aux pass, actualAttentionnowcleanexit15pages+everypassaux.
RemainingAttentionp12 rawUTF8 Täckström rendersmojibake; escapedaccentcontrol
correct. Existing VFbase alsoreproduces. Next independentcorebyte/token fix
on top of querycandidate, nottranscoding shortcut orpackagepatch; actualrepro
/home/philip/Developer/latex-rs-artifacts/margin-kern-2026-11-13/unicode-repro/u.tex.
Fresh genuine31format withnewquerymeanings (oldformatloadablebutnamesabsent):
/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.Ei1oCt/ours/pdflatex.lfmt,
11326088B,SHA5ab957250d8199b9fb55aa614110a432915c941957b52cab80d32543ea3ec058.
UsefreshformatforAttention/newqueries, retainold31backcompatchecks.

Higgs physicalEncoding task78501078 completed515f1d60e90686e69e074d2685016bfc531a0c84,
t3/type1-builtin-encoding, UNMERGED pendingbatchHIGH. Sourcewritet1 builtinenc
adjacentdup0/Gamma,dupdup/copy/getinterval/def/unknownwords/error semantics;
actualfont102txsy parserfailureclosed. Newinstalledcmr10+txsyoracle+2units,
full481passed0failed16ignored182lib252PDF24format332gates;
/home/philip/.cache/latex-rs-build-tmp/type1-final-suite2.log. Schema31same.
Higgs progresses through39shippedpages, then Missingfontidentifier at
atlas_authlist.tex3127 afterfontsize9.79/11.72 selectfont, math@fonts/glb@settings.
Longrecoveryhangcaused1200stimeout; do not repeat. Nextboundedsource-level
NFSSfont-selection diagnosis/fix atop515f1d6, withshort30stimeouts andminimal
sourceextraction beforefullpaper. No Type1errorprecedescurrentcorefailure.
Evidence /home/philip/Developer/latex-rs-artifacts/type1-encoding-2026-11-13/
raw/higgs-final/. UTF8taska8a907bc completed443bfc3d569f8a746575df6a52443f32635c8afa,
t3/repair-utf8-token-handling (includesqueryb8660ac), UNMERGED pendingHIGH.
Rootmissingmain_control everyjobinsertion: LaTeXclobbersUTF8macrosbeforeDump
andrestoresviaeveryjob. No nativeUTF8transcoder/packagepatch. Schema32adds
256bitprintablefooter tosamebincodepayload; legacy31 loadsASCIIdefault.
This explicitversioncompatibility/printability/sourcepoolcontract needsreview;
do notassumebincodedefaultmigration. Full482passed0failed17ignored335gates.
Fresh32format /home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/
ours/pdflatex.lfmt11326128B,SHA32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d.
Raw/escapedT1/OT1/controlbytes/writes strictpass. ActualAttentionall15streams
andEVERYPASSauxmatch; p13-15rasters stillfailfromimportedExtGStatealpha
0.019607vs0.019608. Existingcopy_real alreadyusesCsourceEPSILON/floor, so
mustderiveinputprecisionloss beforealteringformatter (lopdf ObjectRealf32).
PDFprecisionb5ae5b0e completed5911884bd48f4deaffd13ea900c095283aa0252d,
t3/preserve-pdf-real-precision (includes443bfc3/queryb8660ac), UNMERGED.
Actualsourcealpha0.0196075 lostprecisioninlopdfReal(f32), notcopy_real.
MITlopdf0.38 vendored1.6MB95files with3semanticf64changes androotCargo patch;
reviewmustverifyupstreamchecksum/narrowdiff/API-blastradius/license.
Formatterunchanged, noepsiloncalibration. Full484passed0failed17ignored335gates,
legacytests pass. Attentionall15streams/EVERYPASSaux/144dpirasters nowexact.
Harnessfalsepositive identified: MuPDFimage.size is compressedstoragebytes,
PLANexplicitlyexcludescompression. ManagerexcludesONLYthisfield, retains
pixelhash/dimensions/transforms/colorspace/resources/exact144dpiraster andall
othergates. Newregression identical256x256pixels Flate0vs9 failsbeforefix,
passesafter; one-bitpixelchangestillfails. Fulltexbench63testsOK1skipped.
CachedAttentioncomparison rerun undercorrectedgate: see
/home/philip/Developer/latex-rs-artifacts/pdf-real-precision-2026-11-13/
attention-harness-recheck/comparison.json. No engine rerun/newsourcepaperpatch.
Red/greenharnesslogs /home/philip/.cache/latex-rs-build-tmp/image-compression-*.log.
ResNetcurrent-uniontaska56bd648-10da-468d-8d84-72b6a53c3fc8 remainsactive;
do notpoll/duplicate. Itsbasecombinesquery/UTF8/NFSS/Type1grammar, numericpatch
stillseparate. Nextintegrateallcompletedtracks thenONEbatchedHIGHscope review
incl everyjob/footercompat/frozenfontslotmap/f64vendorpatch/harnesscontract.
NFSSd44b206b completed80a94765d70044fe1e711959eb14fc6613c5743c,
t3/fix-nfss-font-selection, includesType1grammar515f1d6, UNMERGED pendingHIGH.
FONT_ID_BASE onlyreserved256slots; highFontIdwritinghashedCSregion overwrote
NFSSnames. <=255permanentslotsretained, higherfrozenCs appendedoutsidehash,
FontIdmapreconstructedonload; FormatEqtb/schema31unchangedclaimrequiresreview
inclhigh-IDdump/reload/aliasstability. Full483passed0failed16ignored;
/home/philip/.cache/latex-rs-build-tmp/nfss-full-suite.log. Higgsall3passes
exit0/noerrors41pages; strictPDF/auxstilldifferfrompreexistingfloatplacement
andUTF8NBSP(oldformatstartup), no paperacceptance. Newunit+highIDPDFgate.
PDFprecisiontaskb5ae5b0e-3a95-4267-9c66-2c494527c51f active, nopoll/duplicate.
Next independent ResNet rerun+boundedalignmentrootrepair on combined
UTF8443bfc3+NFSS80a9476 sofirstcauseiscurrent, notstaleformat/startup.
No broadfloatpolicy/corpusgrowth; onebatchHIGHafterallcoherenttracksready. Othertriage:
ResNet nestedarraytable fails onlysurroundingfloatcontext Misplacedcr249;
BERTwronglinebreakfirstpage6 experiment.tex29, finalauxequal/pass1labeldiff.
No fixesforResNet/BERT yet. Noall13/100docparityclaim; diagnosticsreport
M3-MARGIN-KERN-QUERIES.md preserves exactscope. NextUTF8core+Higgsfonttracks
stayindependent,checkpoint5min,hardstop2026-11-13T00:55Z; onebatchedHIGHwhenready.
No PRs/Actions. Attribution remains offline preparation; fresh snapshot and
concrete publication approval required before history rewrite.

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
