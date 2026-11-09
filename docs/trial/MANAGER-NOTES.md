# Manager notes (handoff, 2026-11-09)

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
  Maintain ONE-TIME alternating events: weekday 00:55Z pause -> 04:00Z
  resume -> 05:55Z pause -> 10:00Z resume -> next weekday 00:55Z pause.
  Friday 10:00Z resumes through the weekend; next pause is Monday 00:55Z.
  On delayed delivery use actual UTC, never resume inside a blocked window
  or its five-minute-early buffer; recreate the next future boundary.
  Before each paid launch verify an enabled scheduled pause exists and put
  its hard stop in the brief. At pause enumerate active child tasks, recover
  taskIds from delegation records and cancel paid DeepSeek with task_cancel;
  checkpoint any remaining WIP yourself as unverified, not via a paid agent.
  **Paused at 2026-11-09T05:55:06Z:** active-task enumeration found no
  paid DeepSeek delegates; only the independent Sol-high savepos review is
  running. Savepos worktree t3-1c29952a is clean at ecbd527, identical to
  origin/t3/native-pdf-savepos. No cancellation or WIP checkpoint required.
  Engineering stays paused; no provider/free-tier bypass.
  **Next event verified:** one-time 2026-11-09T10:00:00.000Z resume,
  enabled and bound to this manager thread, task
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`.
  Recheck actual UTC at resume, schedule and verify the next pause BEFORE
  paid work (normally 2026-11-10T00:55:00.000Z; recalculate if delayed).
- Delegates: DeepSeek V4.1 Flash on `opencode-go` (variant max) writes all
  code.  `opencode/deepseek-v4.1-flash-free` for small jobs (daily limit).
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

1. **Reviewed trial source:** bef08af, fast-forwarded from the combined
   leaders/glyph-map/rules-PDF/Type1/text stack. Schema17, PASSING307,
   51 PDF integration tests. Full VM/kpse/trace/reload suite GREEN after
   final review fixes; live trace28 matches pinned pdfTeX. Evidence:
   /tmp/lrs-final-review-full-tests.log and /tmp/lrs-final-review-pdf-tests.log.
   Final Sol-high review of 4e69c7e found only removal help-line selection
   and an undefined eject in the custom-output fixture; bef08af fixes both,
   adds clean-error assertions to S3 fixtures and regenerates live oracles.
   Previous font panic/size-switch/quantized-width/CMap fixes verified.
2. **Genuine format/articles:** schema17 format builds without stubs,
   11,318,462 bytes; 5,617 mappings (5,404 Numeric, 213 RawHex, 953 tfm keys).
   Fresh format includes real unskip/unkern/unpenalty meanings. One- and
   two-page articles exit cleanly and match media/streams/144dpi/font/CMap
   gates. Sol independently verified a two-page article with four math
   families. Retained format: /tmp/opencode/m3newfmt/pdflatex.lfmt.
   Log banner/map-open and dump-statistics differences remain; no full M1
   or broad document/PDF-parity claim. Full Type1 embedding, not subsetting.
3. **M3.3b leaders merged:** reviewed f82d39b merged at allowed resume;
   source tree equals reviewed candidate (only manager policy docs differ).
   Schema17, 307 traces, 54 PDF tests; full suite GREEN in implementation.
   Sol-high GO, independent source/live cross-checks across 227 pages and
   all three fresh oracles passed. Evidence:
   /tmp/leader-independent-review/REVIEW.md. No redundant review/test rerun.
4. **M3.4 literal/colour merged:** source 1d358e4 includes reviewed
   35261ac plus saved-colour C-string NUL-prefix correction. Full VM/kpse/
   trace/reload GREEN, 63 PDF tests, 307 traces, schema18. Sol review found
   only that saved-state issue; original set/push emission remains full.
   New live four-page NUL oracle covers init/set/push/current/pop/page replay.
   Evidence /tmp/m34-independent-review/REVIEW.md and
   /tmp/lrs-m34-nul-full-tests.log. Thin-rule rounding fixed and covered.
   Fresh genuine schema18 format retained at
   /tmp/opencode/m34fmt-final/pdflatex.lfmt; clean two-page xcolor article
   independently matches media/streams/raster/font/CMap, maps remain5617.
5. **Graphics state merged:** reviewed 2c1d627 plus narrow parser fixes
   3b19b92. Source schema19, 307 gates, 70 PDF tests; final full VM/kpse/
   trace/reload GREEN (/tmp/lrs-m35-parser-full-tests.log). Sol review
   verified all rendering/state/format/graphicx crosscases and found only
   NUL termination and NaN-payload syntax. Fixed, live NUL oracle added and
   malformed NaN cases explicitly fatal; original emission remains intact.
   No repeated broad review. Genuine schema19 format retained at
   /tmp/lrs-vm-latex-fmt.EH82S6/ours/pdflatex.lfmt; graphicx+xcolor articles
   independently verified error-free with exact PDF/font gates.
6. **Savepos candidate (not merged):** origin/t3/native-pdf-savepos
   ecbd527, clean/pushed worktree t3-1c29952a, schema20/71 PDF tests,
   full VM/kpse/trace/reload GREEN (/tmp/lrs-savepos-full-tests.log).
   Real pdfsavepos and lastxpos/lastypos quantities update exact shipout
   positions, including leaders; live three-page PDF/aux oracle matches.
   Sol-high review completed NO-MERGE: print.rs meaning for pdfsavepos and
   aliases incorrectly prints extension; shipout.rs unchecked y-coordinate
   subtraction panics on legal dimensions (oracle exits cleanly). Evidence:
   /tmp/savepos-independent-review/REVIEW.md and retained bounded repros.
   Other scoped ownership/schema/position/leader checks passed. No fixes
   during pricing pause. After allowed resume: correct these source-backed
   findings with focused regressions, build genuine fresh schema20 format,
   run real zref-savepos probe, then merge verified candidate. Existing
   schema19 formats must remain rejected; no patched/fake meanings.
7. Later: resources/links/colour, images/forms/metadata, remaining pdfTeX
   primitives, font formats/transformations/map updates, microtype and
   broader conformance. PLAN.md governs order. No PRs, no Actions; local
   verification only. Avoid speculative parallel tracks or repeated broad
   reviews. Manager directs, DeepSeek implements, GPT reviews batched work.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates); measured
  ~1.4x slower than pdfTeX on \csname/\ifx.  M5, but don't let it get worse.
- Realformat candidate:11.3MB lfmt vs2.31MB pdfTeXfmt; measuredreloads vary
  bybuild/machine(about28/59ms release/review,377msdebug). No controlled
  head-to-head benchmark yet; size/load dedup/performance remain M5 work.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
