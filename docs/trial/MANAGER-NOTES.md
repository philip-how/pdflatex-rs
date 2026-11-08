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

1. **Reviewed main checkpoint:** source merge `f6eda68`, page fixes
   `a98bd44`; main **PASSING=290**, format version **12**. Packing,
   paragraph/hyphenation, first math + constructions/display, alignment,
   text accent/language/math-indent, and first page/output/mark/insert slice
   merged after independent checks and Sol-high reviews. Small verified
   review fixes covered by live oracle regressions; merged source exactly
   matches tested candidates. API/gaps: M2-PACKING.md, M2B-PARAGRAPHS.md,
   M2-MATH.md, M2-ALIGNMENT.md, M2-PAGES.md. Full M2 is not claimed.
2. **M1 acceptance still incomplete.** Genuine unstubbed format driver now
   passes fontmath and e-TeX mark allocations, fails at pdfglyphtounicode
   (normalized first diff957, release driver exit3/engineexit1). No real
   format dump/reload/article acceptance. A temporary no-op glyph-input
   diagnostic probe is NON-GATING and never a production workaround.
   Shipout remains genuinely undefined; default output reports the M3 gap.
3. **Active DeepSeek tasks:**
   - Leaders candidate3b9a0dee, origin/t3/bounded-leader-semantics,
     worktree t3-be38198b. Sourceincludes GlueSpec.shared_zero identity,
     BoxContextLeader, format13. Manager independent fullchecks GREEN,
     PASSING301(290+11); five critical livefixtures equalpdfTeX. StillUNMERGED
     pending SolHIGH, especially canonicalzero metadata/equality/snapshots:
     `node:delegated-task:command%3Amcp%3Ae342b003-4f2f-4f65-86a5-f3f0445faa10%3Adelegate-task%3Affd79dfc-e09c-4ae9-b69e-2cfcca251590`.
   - M3 design10c0ba84 SolHIGH review completed. M3.0 GO onlywithcorrected
     contract; scalar/Vec<u16> rejected. Exactbytekeys + Numeric(u32)/RawHex
     bytes/Undefined, global+persistent, invalidrawpreservesold, out-of-range
     numericreplacesUndefined. Actualnumeric-vs-raw andsurrogates matter.
     Genuineglyphmapping implementation running (reserve14):
     `node:delegated-task:command%3Amcp%3Ae342b003-4f2f-4f65-86a5-f3f0445faa10%3Adelegate-task%3A14deef90-ee3e-4ff6-9eda-8a694f01a652`.
     Rununstubbedformat+persistedtablereload, noM1acceptanceuntilgatesreal.
   - Corrected M3 design merged from4a1beb6 (source doc only). SolHIGH
     conditional approval completed; manager fixed final huge-page check
     BEFORE traversal/per-shipout init and defaultBox255 ownership entry.
     Global first-PDF config initialization remains before huge check per
     pinnedsource; per-box object/page initialization does not. Rejected
     hugeboxes execute NO deferred writes, issue deletedbox diagnostic when
     tracingoutput<=0, then common cleanup resetsdc andflushesonce.
     Narrow M3.1 rules-only contract is approved; M3.2font/text later.
     M3.1 rules-only implementation now running alongsideglyphmapping:
     `node:delegated-task:command%3Amcp%3Ae342b003-4f2f-4f65-86a5-f3f0445faa10%3Adelegate-task%3A051a7ee7-6d7d-4bdc-9f47-4ddd67e3cf09`.
     ActualPDFmedia/rules/streams/rasteroracles required, defaultBox255hook
     included, fatalunsupportedfonts alloweduntilM3.2. Leadersreviewpending.
     No fullPDF/M1acceptanceclaimed.
4. **Next gate:** M3.0 code and M3.1 rules-only code each need independent
   oracle/PDF checks and SolHIGH implementation reviews. Approved design is
   docs/trial/M3-PDF-DESIGN.md. No oldDocument/LayoutResult route, no calibration.
   Versions13leaders,14glyphmapping,15combined if needed; shipout mayreserve16
   for its own layout andfresh17 onlatercombined changes. Keepmeaning/layout
   compatibility explicit; runtimePDFobjects/caches are not formatstate.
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
- `.lfmt` of the real LaTeX format: size/load time unknown until 2 lands;
  target << pdfTeX's fmt load.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
