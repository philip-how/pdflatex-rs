# Manager notes (handoff, 2026-11-11)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## User resumed — pricing pause until 10:00 UTC

User explicitly resumed on 2026-11-11. Actual UTC07:41:08 is inside the
weekday DeepSeek peak window; no paid implementation is running. Focused
Sol-high review of the preserved checkpoint is authorized now, not a
substitute implementation. No duplicate broad review or rerun needed.
Preserved UNMERGED feature origin/t3/fix-font-cache-identity,
8628d0cca262b01ea8a60dbbe220e54f2658a038, schema27; reported full suite
GREEN (203 PDF tests,308gates). Source-keyed descriptor/program caches and
PS first-link selection corrected. Evidence:
/tmp/opencode/fix-fontcache-final-head-tests.log and
/tmp/opencode/fix-fontcache-evidence/. Focused re-review completed NO-MERGE: wrong-face fixes pass; one source
resource-map release/reset mismatch remains after normal schema27 reload.
Evidence /tmp/pdf-rereview-8628/REVIEW.md; implementation waits until10:00UTC.
No duplicate broad review; preserve exact dictionary/resource identity checks. Pricing task75b3d8e5 re-enabled with ONE-TIME resume at
2026-11-11T10:00:00.000Z in this thread; verified enabled/bound/nextRunAt.
At that wake recheck UTC and schedule next pause before paidlaunch,
normally2026-11-12T00:55:00.000Z. Budget policy remains batching and
DeepSeek engineering with explicit Sol-high review.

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
  **2026-11-11T07:41:08Z check:** blocked pricing window, zero active
  paid delegates on enumeration. Next ONE-TIME allowed resume verified:
  2026-11-11T10:00:00.000Z, enabled and bound to this manager thread,
  task `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`.
  Next pause must be scheduled and verified BEFORE any paid launch.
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

1. **Reviewed trial source:** native images+CLI fe45ab1 merged, schema26,
   308tracegates/179PDFtests; final VM/kpse/trace/reload GREEN
   /tmp/lrs-images-header-full-tests.log. Ordinary-image/CLI focused review
   /tmp/image-review-09b5/REVIEW.md passed pixels/alpha/dimensions/rawJPEG/
   form-leader-reuse/format/package cases except initial extension priority;
   fixed with header-first detection, strict stored-type reload retained,
   new pinned opposite-extension PNG/JPEG regression. Missing ignored PDF
   boundary-test asset replaced by tracked rules PDF. CLI recovered errors
   now exit1 while preserving later PDF; warnings0, fataldiscard unchanged.
   Original broad review was stopped by automatic safeguard before findings;
   replacement scope excluded malformed/adversarial validation. No security
   validation claim. All prior native engine/PDF slices reviewed and merged.
2. **Genuine format/package evidence:** schema26 retained
   /tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt,11325003bytes,
   5617glyphmap(5404Numeric,213Raw,953tfmkeys). Real graphicx+xcolor+
   hyperref PNG/JPEG article width/height/angle/trim/clip two-pass clean,
   aux+PDF/raster/fonts match /tmp/opencode/gx. Older TikZ forms/metadata/
   link/active~ package proofs remain scoped evidence, not broad parity.
   Dump-statistics tail still differs; no whole-M1/PDF-parity claim.
3. **PDF import candidate NOT merged:** origin/t3/fix-font-cache-identity
   8628d0c, schema27/203PDFtests/308gates, reportedfullsuiteGREEN. Focused
   review /tmp/pdf-rereview-8628/REVIEW.md passes both wrong-face fixes and
   source cache key contracts. RemainingP2: after ordinary format reload,
   SourceDocument/InObj map retention over-shares imported dictionaries,
   Widths/Encoding/ToUnicode where source release clears that per-document
   identity map. Descriptor/program sharing must remain intact. Source
   pdftoepdf.cc1105–1126 free_in_obj_list; do NOT clear on every inclusion,
   reset-open/reset-released controls legitimately share. Minimal actual
   format reproducer /tmp/pdf-rereview-8628/reset-minimal/ with structural
   identities.json. Raster/font semantics pass, structural parity does not.
   Paid implementation waits for10:00UTC resume; no merge or new review yet.
4. Later: threads/structure destinations, output object streams, general
   specials, font formats/maps/subsetting, microtype and broad conformance.
   PLAN.md governs order. No PRs/Actions; local checks only. Manager brief,
   DeepSeek implementation, batched GPT reviews.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates); measured
  ~1.4x slower than pdfTeX on \csname/\ifx.  M5, but don't let it get worse.
- Realformat candidate:11.3MB lfmt vs2.31MB pdfTeXfmt; measuredreloads vary
  bybuild/machine(about28/59ms release/review,377msdebug). No controlled
  head-to-head benchmark yet; size/load dedup/performance remain M5 work.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
