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
  **Resumed at 2026-11-09T10:00:11Z:** UTC allowed window verified.
  Next ONE-TIME pause verified enabled and bound to this manager thread:
  2026-11-10T00:55:00.000Z, task
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`.
  Every paid brief must include that hard stop; at pause cancel active paid
  delegates and preserve WIP yourself, then schedule next allowed resume.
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

1. **Reviewed trial source:** d6a9f86 object/resource lifecycle merged,
   schema22,307tracegates,93PDFtests. Full final VM/kpse/trace/reload GREEN:
   /tmp/opencode/m37fix/full-tests-FINAL.log. Focused Sol-high re-review GO,
   no blockers: /tmp/review-m37-rereview/REVIEW.md. Raw dictionary bytes,
   expanded TokenList/CS identities with source write-time rendering and
   live raw-stream compression verified, including actual dump/load.
   Source written-before-dump crash independently reproduced; documented
   typed recovery retains real definition. No redundant full checks/review.
   All previous engine/page/font/text/leader/colour/graphics/savepos merged.
2. **Genuine format/package evidence:** fresh schema22 format
   /tmp/lrs-vm-latex-fmt.7TeHRs/ours/pdflatex.lfmt,11319138bytes;
   5617glyphmappings(5404Numeric,213Raw,953tfmkeys). Both engines exit0;
   comparison only known dump-statistics/filename/trailing-space tail,
   no M1-wide claim. Two-pass real zref PDF/aux/font/CMap passes:
   /tmp/opencode/m37fix/real-zref-FINAL.log. Previous clean color/xcolor,
   graphicx and one/two-page article proofs remain valid scoped evidence.
   Full Type1 embedding, no subsetting; nonzero object-compression/ID parity
   and source-invalid CLOBBERED/freed-token recovery explicitly bounded.
3. **Dest/link/annotations merged:** reviewed 8512740 + narrow tie-sort
   fix57f9f8d, schema23,118PDFtests/307gates. Full VM/kpse/trace/reload
   GREEN /tmp/lrs-m38-ties-full-tests.log. First geometry/name ordering
   repros passed Sol re-review; final blocker fixed with exact source midpoint
   quicksort swaps, not arbitrary unstable sort. Two/eight tied-name live
   oracles now full object-map regressions; every leader Rect compared.
   Review /tmp/review-m38-rereview/REVIEW.md also independently verified
   legal minimal dump/load/copy cases. Corrected false no-memory-dump claim:
   source DOES dump memory; compatibility is bounded by consumed shipped
   trees and unchanged surviving boxes, excludes future forms/internal
   arbitrary snapshots. Fresh format23 retained at
   /tmp/lrs-vm-latex-fmt.GIoAGx/ours/pdflatex.lfmt,5617glyphmap.
4. **Metadata candidate NOT merged:** origin/t3/pdf-catalog-info-outline
   9c8cc00 + narrow outline parent capture dec6091. Schema24/135PDFtests,
   full suite reported GREEN. Sol review /tmp/review-m39/REVIEW.md found
   nested child-list return loses parent (one-line fix committed, pending
   regression) and permissive SOURCE_DATE_EPOCH parsing now corrupts new
   Info/ID behavior: empty must be0, invalid/overflow fatal, not wall-clock.
   DeepSeek must implement source strtoull/presence/structured startup-error
   semantics and correct active-CS case shifting, the independently found
   core blocker (/tmp/opencode/m39-tilde2/uc.tex). Preserve metadata token/
   object lifetime and source defaults; add real nested outline regression.
   Fresh genuine format and hyperref article must test actual NBSP/active~
   without alias/input patches. One batched focused GPT review after this
   core/startup correction. Hardstop2026-11-10T00:55:00.000Z verified.
5. Later: forms/images/outlines/metadata, remaining pdfTeX primitives,
   object streams, font formats/maps/subsetting, microtype and broad
   conformance. PLAN.md governs order. No PRs or Actions; local checks only.
   Keep manager brief, DeepSeek implementation and batched GPT reviews.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates); measured
  ~1.4x slower than pdfTeX on \csname/\ifx.  M5, but don't let it get worse.
- Realformat candidate:11.3MB lfmt vs2.31MB pdfTeXfmt; measuredreloads vary
  bybuild/machine(about28/59ms release/review,377msdebug). No controlled
  head-to-head benchmark yet; size/load dedup/performance remain M5 work.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
