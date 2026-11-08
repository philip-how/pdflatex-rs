# Manager notes (handoff, 2026-11-08)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## Operating lessons

- **Pricing guard (UTC):** never run `opencode-go` DeepSeek Monday-Friday
  during [01:00, 04:00) or [06:00, 10:00). Check UTC before every launch
  or resume. Stop active paid delegates five minutes before each window
  with `task_cancel`; preserve uncommitted WIP in their worktrees and resume
  only after the window ends. Pause implementation instead of switching
  providers or using the free tier to bypass the pause. Keep the next pricing
  boundary scheduled in this manager thread using explicit UTC timestamps;
  recheck the time on delivery (a delayed wake may land in another window).
  Initial pause: 2026-11-09 00:55 UTC; scheduled task
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` chains later boundaries.
- Delegates: DeepSeek V4.1 Flash on `opencode-go` (variant max) writes all
  code.  `opencode/deepseek-v4.1-flash-free` for small jobs (daily limit).
  **Reviews default to GPT-6.1 Sol through available Codex, explicitly
  reasoningEffort=high.** User prefers Sol most of the time because Terra
  can leave reviews incomplete; reserve Terra for a specific reason. Both
  must use explicit high effort, never inherited/default effort. User
  reported Grok balance **25%** on 2026-11-08 and explicitly requested
  switching from now on; no new Grok reviews, regardless of prior 10% guard.
  Gemini 3.8 Flash High is authorized as an optional backup/limited trial,
  not a default. Verify any Gemini finding independently before relying
  on it; judge usefulness by reproducible findings, not confident prose.
  No account quota meter is exposed: never claim to monitor balance or
  infer it from task counts. Earlier personal Codex provider is disabled;
  current available Codex provider can review. Verify reviewer findings,
  especially consequential or disputed decisions. Reviews are read-only,
  capped, file:line + verified repros. Keep one after each merged milestone
  chunk and before every fan-out. Historical Grok reviews used explicit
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
- Verify every hand-off yourself before merging: `cargo test -p lrs-vm
  -p lrs-kpse`, `wc -l crates/lrs-vm/tests/trace/PASSING`, and spot-check
  claims.  Agents' scores were honest so far, but merges broke things twice.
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

1. **Review fixes complete:** original 11 plus scanner/reload-test fixes
   and explicit snapshot DTO (schema 3), reviewed by Grok and merged at
   `f9637c0`. Local VM/kpse tests green. Follow-up fixes the octal dimension
   bound in attach_fraction; PASSING=155 after its regression trace.
2. **M1 diagnostics + format checkpoint merged:** candidate `3f51d7d`
   Grok re-review at256k found no blockers. Small manager edge fixes at
   `550b553`: negative tracing levels suppress arguments, readable-file
   lookup via access R_OK (no device/FIFO open), splitlines semantics retained
   by streaming normalizer. Primitive table refreshed. Full VM/kpse/driver
   suite green; negative-level trace matches live pdfTeX, PASSING=177.
   Mode-000 file lookup and all Python splitlines separator fixtures verified.
   Merged source exactly matches tested candidate; combined snapshot schema5.
   Format still incomplete: reviewed source passesfontmath and reaches
   latex.ltx22348/22349,newmarks missing. No format/reload acceptance;
   partokencontext horizontalfinish implemented, other sites remain.
   Earlier suspected noexpand-unless display mismatch was not reproduced
   by Grok re-review (both engines trace relax); don't treat it as a blocker.
3. **M2a first packing slice merged:** recovery `d1de4bb` plus Sol review
   fixes `98b7f91` (defer infinite-shrink repair until after breakpoint
   decision; print ending diagnostic line). VM/kpse tests green, PASSING=164,
   new split regression independently matches live pdfTeX, API repro prints
   both line endpoints. Merged source exactly matches tested candidate.
   Sol found ownership/API coherent; M2-PACKING.md is the downstream contract.
   M2b first paragraph slice merged at `d1a1355`, review fixes045a150:
   negative demerit threshold uses wide capped arithmetic, language>255 maps0,
   showlists diagnostic limits initialized. VM/kpse green, main PASSING201,
   schema7. Everyhbox/everyvbox and partokencontext horizontal finish are
   implemented here; more contexts and microtype/display remain outstanding.
   INITEX-only fixture markers reviewed appropriate, not reload hyphenation
   coverage. API/gaps in M2B-PARAGRAPHS.md.
   Math corrected standalone195 at a6f472b included seven Grok fixes and
   small Sol-high followups (no vertical error retryloop, failedfetch clears
   nucleus, ligature byte printer). Superseded by combined candidate below.
   **Combined paragraph/math merged from971d1d2:** manager independent
   VM/kpse suite green, PASSING221; selected live crosscases equal pdfTeX.
   Sol explicitlyHIGH completed integration review (no blockers): parent
   fixture/oracle preservation, arena ownership, full snapshot aliases/nests,
   scanner/dispatch and independent crosscases. Schema8 rejects5/6/7.
   Reviewed source exactly matches merged crates/scripts. Snapshot tests
   establish structural restoration, not mid-formula execution continuation.
   Debug format run hit45s cap; release independently stops at mathaccent
   fontmath.ltx410 in8s and exits3 honestly. NoM1acceptance/dump/reload.
   Next tracks running, isolated DeepSeekmax, atmost2building:
   - Math constructions merged from290bc374 + reviewfix9622360.
     SolHIGH completed review, found nested eqno direction clobber and
     vcenter bypassing paragraph token hook. Small fixes use nested transient
     direction stack and existingpartoken_box_close. Two new oracle regressions
     matchbothnested directions andcontexts1/0/explicitpar. Full VM/kpse/
     trace/reload green, PASSING258; merged code equals tested candidate.
     Schema9 unchanged (ordinarydump rejects open mathgroups; structural
     snapshots are not midformula executioncontinuation). API/gaps in M2-MATH.md.
     Realformat now reachesnewmarks atlatex.ltx22348/22349; boundedrelease
     driver exits3(engineexit1), notacceptance. M2e owns genuine eTeXmarkclasses.
     Coretext merged fromd0cc3c9 + reviewfix4278381. SolHIGH found2bugs:
     version9 accepted obsolete immediate meanings; accentdo_assignments
     allowed forbidden setbox. New format10 rejects actualold9aliasfixture;
     setbox interlock/recovery matchesliveoracle, thenlegalsetbox stillworks.
     Full independent VM/kpse/trace/reload GREEN, mainPASSING265. Main source
     matches tested candidate. Newtext primitives accent/setlanguage and
     mathindent nowreal; API/gaps in M2B-PARAGRAPHS.md/M2-MATH.md.
   - M2d first alignment slice merged from5aaefc9 + reviewfix33eb9cd.
     SolHIGH completed review, found2aux-state defects. Entry now preserves
     spacefactor; exit transfers updatedprev_depth/spacefactor. Three exact
     liveoracle regressions pass, full VM/kpse suite green, PASSING236.
     Source after merge matches tested candidate. Schema9, API/gaps in
     M2-ALIGNMENT.md. Prior snapshot fields/ownership reviewed without other
     verified blocker; displayalign/pageoutput/leaders/microtype still gaps.
   M2e candidate75fe849, origin/t3/dbbf88eb (localt3/m2e-page-builder),
   worktree t3-dbbf88eb. Schema12 rejects5..11 incl obsoleteextension11.
   Manager independent VM/kpse/trace/reload GREEN, PASSING286=265+21;
   seven live page/output/insert/mark crosscases equalpdfTeX. Unstubbedrelease
   driver exits3 at pdfglyphtounicode, firstdiff957 (9.2s VM). StillUNMERGED
   pending SolHIGH:
   `node:delegated-task:command%3Amcp%3Ae342b003-4f2f-4f65-86a5-f3f0445faa10%3Adelegate-task%3A84f05515-ce08-401a-8299-0458f0b5a115`.
   Actualmarks/classes nowreal, nextUNSTUBBEDformatgap pdfglyphtounicode.
   Temporaryno-opglyphinputprobe is NON-GATING, not formatacceptance; source
   checked no registeredglyphstub. Shipout trulyundefined, defaultoutput
   explicitfatalM3dependency. API/gaps in M2-PAGES.md; review output token
   wrapping/recovery, insertion/mark stateownership andsnapshotcompleteness.
   M3audit steered to genuineglyphmapping storage/persistence/ToUnicode
   contract; no backendcode until designreview. Keep atmost2building.
   Each candidate gets independentchecks and Sol explicitlyHIGHreview.
   Next useful preparation: M3 PDF design/reuse audit only, before code;
   M2e still owns marks/output/page construction.
   Reconcile shared dispatch/nodes additively and snapshotlayoutversions.
   While 2 runs, **start M2 groundwork in parallel** (disjoint modules,
   oracle = `\showbox`/`\showlists` traces, corpus prefixes 11-15):
   - M2a box packing: full hpack/vpack §649-679 with badness, over/underfull
     diagnostics, leaders, `\vsplit`, `\lastbox`, `\unhbox`/`\unvbox`,
     `\raise`/`\moveleft`, `\vtop`, rules, kerns, `\showlists` page/contrib.
   - M2b line breaking §813-890 (+ hyphenation hook, already exposed by
     `hyph.rs`) and pdfTeX expansion/protrusion; needs M2a's hpack.
   - M2c math mlist_to_hlist §680-767 (noads, styles, fractions, radicals,
     delimiters from TFM extensibles).
   - M2d alignment §768-812.
   - M2e page builder §980-1028 + `\output`, inserts, marks, `\vsplit`.
   Order: M2a first (alone, it defines packing APIs), then b/c/d in
   parallel, then e.  Get a strong-model review of M2a's APIs before b-e.
4. **TRIP/e-TRIP** harness: deferred until missing math/alignment/page/output
   machinery makes it useful. User authorizes effective parallelism but not
   agents merely to fill slots; no third harness task was launched. Track
   complete-pass, not rate, when it becomes the next useful conformance step.
5. **M3 PDF design/reuse audit running, not implementation:** DeepSeek
   research task `node:delegated-task:command%3Amcp%3Ae342b003-4f2f-4f65-86a5-f3f0445faa10%3Adelegate-task%3A818b371a-bb48-4cca-9185-0d38a3fccf26`.
   Writes M3-PDF-DESIGN.md only: lossless shipout API, integer positioning,
   font/image/object/compression reuse matrix with verified file:line evidence,
   probes/smoke oracles and unresolved page interface questions. No backend
   code or oldDocument-model routing. Get Sol explicitlyHIGH designreview
   before assigning M3 implementation; M2e still owns page/output/marks.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates); measured
  ~1.4x slower than pdfTeX on \csname/\ifx.  M5, but don't let it get worse.
- `.lfmt` of the real LaTeX format: size/load time unknown until 2 lands;
  target << pdfTeX's fmt load.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
