# Manager notes (handoff, 2026-11-12)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## Active work and pricing boundary

Actual UTC checked 2026-11-12T16:05:42Z: paid work allowed. Next ONE-TIME
pause verified enabled and bound to this manager thread:
2026-11-13T00:55:00.000Z, task75b3d8e5-e3ff-45ee-bf56-ee5278c612be.
At pause enumerate/cancel paid children with task_cancel, preserve WIP yourself,
schedule 04:00Z resume. Recheck actual UTC on delayed delivery. Small bounded
opencode/deepseek-v4.1-flash-free jobs are explicitly allowed during paid
pauses; no large jobs, automatic paid fallback or other provider bypass.

Automatic Type1 expansion plus persistent font parameter/cache corrections
are now merged from c68e411629d84e31a8e52f93312426670aeaeb3d. Merged engine
crates/scripts/Cargo tree is exactly the tested candidate. Schema31 requires
a new format; headers0..30 reject cleanly. Final suite459passed/0failed/
12ignored,173lib/240PDF/329gated traces. Log:
/tmp/opencode/font-glue-cache-schema31/full-suite-final.log.

Review chain: initial expansion d473b907 found two parameter identity bugs;
parameter repair0a305c0 fixed these, confirmed by HIGH455eb60c, which found
missing per-font font_glue caching. Cache repairc68e411 passed focused HIGH
ca4d45df, /tmp/cache-review-c68e411/REVIEW.md. Independently passed23format,
5expansion units,1snapshot, genuine31load/actual30rejection and four ordinary
source differential crosscases. No remaining verified blocker from this chain;
no new broad audit or duplicate full-suite campaign. Canonical WEB does dump
dynamic memory; parameter ownership and font_glue are persistent, while
fontcode/expansion configuration bindings reset on ordinary format load.

Implemented: genuine pdffontexpand, automatic metric variants, level1 hpack
and level2 breaking, efcode consumer, PDF Tm/base-resource sharing, persistent
FontParamTableId pool with per-font param_count, per-font lazy spacing cache
and source-exact invalidation only for writes to named fontdimen2..4. Real
TFM/reused variants retain own table/cache; newly synthesized auto variants
share parameter table and copy existing cache once. Sentence extra-space7 is
live; spaceskip/xspaceskip bypass cache. Previous protrusion final-edge fix
and all old parent fixtures remain intact.

Fresh genuine schema31 format:
/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt,11325970bytes,
SHA2565e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769.
Map5617 entries (5404numeric,213raw,953tfm). Default unmodified case09microtype
and expansion=false control clean exit0, strict media/streams/144dpi/font/CMap
and byte-equal aux pass; /tmp/opencode/font-glue-cache-schema31/{default,noexp}.
Known genuine format log difference remains dump-statistics tail, not fullM1.
No whole microtype-option/corpus/VF/TTF/PK/copyfont/tracking parity claim.

Existing-corpus diagnostic7ef1ae9: all13 references compile; original main
4/13strictgate+target,6/13aux. Actual main source still00df138 (expansion/cache
and small runtime-date reset); following font/math source features UNMERGED
pending integration and ONE batched SolHIGH review. No active paid children
at this checkpoint; next DeepSeek integrates the two exact completed heads.

Font track16822db916bc0749518cbbe29c8a6c0cdd8bed4d,
t3/fix-imported-font-encoding, includes VF34042c7602de94c15e3ececc50da808ee1781018
and latesttrialac5efbc. Typed runtimeVfStore/sourcepacketinterpreter handles
installedTimes/Helvetica/nested/rules/specials/forms/leaders and genuine
VF-localautomaticexpansion. Physicalfont fe_tree sharedencunion. Typed
FaceLoadPolicy separates native-mapenc from importedreplacement sourceenc;
Adam no longerrequires unrelatedmissinggroff.enc. Native missingencstillfatal.
Schema31unchanged; before/after-first-use VFdump/load gates andretainedformat
pass. Full474passed0failed12ignored,180lib247PDF24format329gates;
/tmp/opencode/imported-font-encoding-final/full-suite.log. ActualAdam15pages
andGAN9pages strictgate+target+PER-PASSaux allpass; raw
/tmp/opencode/imported-font-encoding-final/{adam,gan}/. Timesoneword/form/
VFexpansion/nested/sharedenc tests pass. Otherpaperbounds: attention margin
convertersmissing; resnet misplacedcr; higgs builtinEncodingvariant; bert
text/destinations. NotallfiveVFpaperspass, no fullcorpusclaim.

Math track3303aace7bb2d0d622b53c9c09f72aaeb7e4a8f6,
t3/operator-limits-dimensions, includes arraye58a716 andquotedhyphenation
b8e71feb99755cf7bb0e2aba20eff4464ac4b6ae. VRULE legalmathmode perWEB1074;
seekfirstwordletter skipsnonletterquotes perWEB894/897; OP_NOADlimits updates
max_h/max_d perWEB22542-22544 withoutdoubleconversion. Allthree rootcauses
ordinaryengineflow, no paper-specificfixes. Full462passed0failed16ignored,
173lib243PDF332gates; /home/philip/Developer/latex-rs-artifacts/
operator-limits-2026-11-13/tests/oplimit-full-suite.log. ActualunmodifiedShor
28pages strictgate+target+ALL3PASSaux pass, zeroTeXerrors. Priorp2/3hyphenation
andp17/20delimiter failures closed. Source extracts+newtraces/PDForacles pass.
Rootdate00df138 independentlyvalidatedlayout+ricci strict2/2gate+target+aux;
/home/philip/Developer/latex-rs-artifacts/array-rules-2026-11-12/date-cases/.

Integrationb1cee42f completed6ed607609c6e2d3226a787d2ae60c6de0f16b345,
t3/integrate-engine-tracks, UNMERGED pending ONE batched SolHIGH review.
Testedsource97f1a6d; finalheadonlyadds75linedocsrecord. Bothfont16822db and
math3303aac ancestors; sourcefilesbyteidentical torespectiveparent. Only
pdf_shipout.rs testadditions conflicted, resolvedadditively; no newenginefix.
Final477passed0failed16ignored,180lib250PDF24format332gates, exactunion.
Evidence /tmp/opencode/integration-engine-tracks-2026-11-13/ andversioned
INTEGRATION-2026-11-13.md. Retained31realmap/runtimeformatgates pass.
FivepagecombinedTimesVF+quotedhyph+oplimits+mathvrulecrosscase strictgate/
target/font/aux pass. ActualAdam15p/GAN9p/Shor28p strictgate+target+EVERYPASSaux
pass; layout+ricci strict2/2pass. Nobroadcorpus/benchmarkcampaign repeated.
Next batchedHIGHreview newVF parser/executor/sourceencodingunion/importpolicy
plus narrowarray/hyph/opdimension lifecycle, sourceexactintegers/IDs/reset.
Do notrerunwhole477suite orpaper campaign; targetedindependentoracles suffice.
No activepaidDeepSeekchildren; reviewnext, noimplementationstubs/bypass.
No full100-document/corpus/benchmarkclaim; existing13case campaign isbounded.
After reviewedmerge fixgenuine remainingcorpusblockers (attention margin-kern
queries, resnet alignment, higgs physicalEncodingvariant, bert differences).
No attribution publication withoutfreshsnapshot/rehearsal+finalapproval.
User budget pause lifted; no new pause requested. Continue autonomously from
completed results. Attribution offline tools already merged; no publication
without fresh snapshot/rehearsal and final user approval.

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
