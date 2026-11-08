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
  **Budget policy (2026-11-09): DeepSeek handles routine independent reviews
  and oracle checks as well as implementation. Batch findings into coherent
  slices. Reserve GPT-6.1 Sol for occasional, narrowly scoped consequential
  design/integration checks or disputed findings; do not automatically launch
  a GPT review for every slice, fix or fan-out. Keep manager turns brief and
  avoid substantive manager engineering or duplicate verification work.**
  When GPT review is justified, prefer Sol because Terra can leave reviews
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

1. **Reviewed main:** leaders merge456a24f with Sol-high identity fixes
   151c530; PASSING302, format13. Full VM/kpse/trace/reload green, merged
   source equals tested candidate. Negation/expression new_spec nowclear
   canonicalzero, alignmentnullification uses canonicalzero. All earlier
   packing/paragraph/math/alignment/text/page slices reviewed and merged.
2. **M1 genuine format breakthrough is candidate-only:** glyph-map candidate
   cfac2c4 + diagnosticfix0c221c5 on origin/t3/pdfglyphtounicode-persistence,
   worktree t3-ebf968d3. SolHIGH parser/storage/realpersistence review complete;
   warninghistory/prefix/truncation + print_cs0 fixes nowverified. Full checks
   GREEN, PASSING294 (290+4), schema14. Unstubbedrealformat bothenginesexit0,
   lfmt11317622bytes; comparisonexit1 on dumpstatistics tail, nofullM1acceptance.
   Manager independently loaded actualfile:5617unique(5404numeric,213raw),
   953tfmkeys,0undefined. Debugload376.935ms; earlierrelease/reviewloadtimes
   separate measurements, no comparativebenchmark claim. Never stubglyphinput.
3. **Rules-only PDF candidate:** 087823d + SolHIGH reviewfixf08c414 on
   origin/t3/rules-only-pdf-shipout, worktree t3-434ab916, schema16. Full checks
   GREEN,290traces+24PDFtests. Manager14freshlivePDFs match media/streams/raster;
   new15thoracle coverslate magrecovery. Fivefixes: frozenconfig fatalguards,
   laterpagesattr unsupported, prepare_mag restoration, IO fatalexit, actual
   MediaBox coordinates independent of CropBox. Shared VMdefault/explicit
   shipout consumesonce; fonts/leaderreplication stillunsupported. NoPDFparity.
4. **Active integration:** DeepSeek task
   `node:delegated-task:command%3Amcp%3A2a893cca-eeb5-450d-ae49-9d3f73834a16%3Adelegate-task%3A03ec044d-d00f-4d56-977a-ffe3e8bab469`
   merges mainleaders13 + correctedglyphmap14 + correctedPDF16 on isolated
   featurebranch; freshcombinedformat17, exhaustiveDTO and
   commandseam LEADER_SHIP99shipout vs100..102leaders. Allparentoracles preserved,
   actualrealformat/reload andfreshPDFcrosschecks. Get SolHIGH focusedcombined
   review beforemainmerge/fanout. NarrowM3.1design now approved andmerged in
   M3-PDF-DESIGN.md, after finalhugecheckordering/defaultBox255 corrections.
   Pricing pause scheduledtask75b3 verified enabled next2026-11-09T00:55Z;
   integrationagent told self-stop+checkpoint beforedeadline evenifmanager
   quotablocked. CurrentSol review launches succeeded, noquotameter claimed.
   Nextimplementationafterreviewedintegration is M3.2 Type1 glyph/fonts/
   ToUnicode, then linebrokentext andlaterleadersrendering. No oldDocument
   route/calibration; runtimePDFobjects/caches outsideformatstate.
5. Keep implementation parallelism tied to independent useful work (normally
   two writers, at most two/three building agents). TRIP/e-TRIP harness remains
   deferred until missing output machinery makes it useful; no harness task
   was launched just to fill a slot. Judge complete-pass, not pass rate.
6. Residual work includes leaders rendering, pdfTeX font expansion/protrusion,
   remaining recovery/paragraph-token contexts, real LaTeX float integration,
   full PDF primitives/resources and broad conformance. PLAN.md governs order;
   don't call first slices complete subsystem or document parity.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates); measured
  ~1.4x slower than pdfTeX on \csname/\ifx.  M5, but don't let it get worse.
- Realformat candidate:11.3MB lfmt vs2.31MB pdfTeXfmt; measuredreloads vary
  bybuild/machine(about28/59ms release/review,377msdebug). No controlled
  head-to-head benchmark yet; size/load dedup/performance remain M5 work.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
