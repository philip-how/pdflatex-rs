# Manager notes (handoff, 2026-11-11)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## Resumed at allowed boundary

Actual UTC2026-11-11T10:00:12Z verified allowed. User budget pause is lifted.
Next pricing pause verified enabled/bound to this manager thread at
2026-11-12T00:55:00.000Z, task75b3d8e5-e3ff-45ee-bf56-ee5278c612be.
Preserved UNMERGED origin/t3/fix-font-cache-identity8628d0c/schema27,
203PDFtests/308gates reportedgreen. Independent review passes wrong-face
fixes and keys but reports one SourceDocument/InObj release/reset mismatch
after normal format reload; /tmp/pdf-rereview-8628/REVIEW.md. Implement
source document lifetime/refcount+resource-map boundary, preserving actual
descriptor/program sharing; no unconditional per-inclusion clearing. No
merge until verified. Keep next review focused, not broad/repeated.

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
  **Resumed2026-11-11T10:00:12Z:** allowed UTC window verified.
  Next ONE-TIME pause verified enabled/bound:2026-11-12T00:55:00.000Z,
  task `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`.
  Include that hard stop in every paid brief; no launch without verification.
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
3. **PDF import lifecycle candidate NOT merged:** origin/recheckT3rename
   6f8bd89f91c75ff8a42de74103f723bcee8a4322 (actual pushed feature name).
   Based on8628d0c+6b8a1c3, schema27unchanged. Reports fullsuiteGREEN,
   206PDFtests/143lib/308gates; /tmp/opencode/lifecycle-full-tests.log.
   Source occurrence/read/write/INI-delete/releasedDocument/stat-change
   lifecycle now explicit; per-source InObj map clears only at source last
   release, while parsed file may be retained and global descriptor/program
   caches survive. reset-minimal partition and all open/direct/INI controls
   reportedly match; /tmp/opencode/source-pdf-lifecycle/partition-check.txt.
   Retained fmt27/realgraphicxPDFarticle checks pass. Pending ONE narrow
   Sol-high lifecycle re-review; do not merge yet. Start it AFTER current
   benchmark finishes to avoid extra compilation during timing.
4. **Benchmark complete, no speedup demonstrated:** reproducible report
   docs/trial/PERFORMANCE-2026-11-11.md and benchmark-2026-11-11 raw/scripts.
   Measured reviewed engine sourcefe45ab1/schema26 via6b8a1c3 RELEASE, not
   unmerged PDFimport. i5-1135G7, pinnedCPU3,warmcache,alternatingfreshprocess,
   7–15samples, quietCPU; two runs agree. lrs/pdfTeX medians: startup1.11,
   csname1.65,ifx1.48,hello1.14,55pagearticle6.68,packageimages1.40.
   Long853.73ms vs127.76ms; startup45.41ms vs40.76ms. All PDF pages media/
   streams/text/fonts/CMap/144dpi rasters match, aux matches. RSSlrs~46.6MB
   vspdfTeX~25–28MB. Full Type1 embedding makes PDFs bigger; no fullfilebyte
   parity claim. No engine changes or optimization. Future performance work
   should PROFILE long document first; cause not yet established. User
   explicitly prioritized investigating the gap at2026-11-11T11:16UTC.
5. **Performance investigation now authorized/prioritized:** DeepSeek
   profiles exact benchmark55-page source on reviewed merged engine first,
   sampling/call counts/scaling evidence before edits. If a small safe
   bottleneck is demonstrated, implement isolated fix and compare same
   release workloads with exact output gates. No input-specific shortcuts,
   disabled hyphenation/linebreaking or changed compression/font policy.
   Preserve baseline raw data and source hashes. Code changes get one
   focused correctness/performance review; read-only profiling needs none.
   Main performance source is schema26; lifecycle candidate schema27 review
   remains independent/unmerged. Integrate only after both are verified.
6. Later: threads/structure destinations, output object streams, general
   specials, font formats/maps/subsetting, microtype and broad conformance.
   PLAN.md governs order. No PRs/Actions; local checks only. Manager brief,
   DeepSeek implementation, batched GPT reviews.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates). Fresh release
  benchmark: csname1.65x/ifx1.48x slower, long typeset document6.68x slower;
  PERFORMANCE-2026-11-11.md. M5 profiling needed, no promised speedup.
- Realformat candidate:11.3MB lfmt vs2.31MB pdfTeXfmt; measuredreloads vary
  bybuild/machine(about28/59ms release/review,377msdebug). No controlled
  head-to-head benchmark yet; size/load dedup/performance remain M5 work.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
