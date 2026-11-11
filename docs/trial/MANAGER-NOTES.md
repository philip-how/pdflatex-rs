# Manager notes (handoff, 2026-11-11)

Direction lives in `PLAN.md`; this file is how to run the work and what comes
next.  Keep it short; replace, don't append history.

## Active work and pricing boundary

User resumed2026-11-11 and prioritizes the measured long-document gap.
PDF import/lifetime6f8bd89 is merged09dc544, schema27/206PDFtests/308gates.
Profiling completed: feature t3/profile-latex-slowdown7b445e8, code c00c99b.
Per-word language tracking rescanned entire paragraphs (128,860,307 node visits).
Source-backed SemanticNest::clang removes the scan: 860.198ms -> 204.616ms,
4.20x faster; still1.60x pdfTeX. All55pages retain strict output parity.
Integrated candidate t3/integrate-measured-optimization bd837a2 is pushed,
unmerged. Current-main schema27 baseline859.105ms ->205.454/205.840ms,
reference127.3–127.9ms; full suite387passed/206PDF/308gates and retained
format/package checks green. Source delta includes structural recover_clang;
its post-unboxing snapshot inference boundary needs the focused review.
Next ONE SolHIGH review covers language lifecycle/snapshot/integration only,
not another broad PDF audit or full-suite duplication. Then reorganization.
User additionally authorizes making lrs-vm the repository focus and moving
the old pipeline under legacy/. Queue this AFTER current performance
integration; do not move paths underneath the running delegate.
Next pricing pause2026-11-12T00:55:00.000Z verified at12:06UTC enabled,
bound to this manager thread, task75b3d8e5. Include hard stop in each brief.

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

1. **Reviewed trial source:** PDF import/lifetime6f8bd89 merged09dc544,
   schema27/206PDFtests/308gates; final VM/kpse/trace/reload reportedGREEN
   /tmp/opencode/lifecycle-full-tests.log. Sol focused GO
   /tmp/pdf-lifetime-review-6f8bd89/REVIEW.md;3PDF+2cache tests,
   6freshoracle comparisons/retained-format load pass. Source per-document
   InObj lifetime/reset fixed while global descriptors/programs share.
   Existing observable query differences documented, no full-parity claim.
   Crates/scripts merge tree exactly equals tested candidate; no duplicate
   full tests/review. No further feature delegate until performance findings.
2. **Genuine format/package evidence:** retained schema27
   /tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt11325003bytes,
   5617glyphmap(5404Numeric,213Raw,953tfmkeys). Real graphicxPDFpages+
   xcolor/hyperref/nativeimages/form articles match scoped PDF/font/aux gates.
   Source-invalid freed-object typed recovery and remaining profile gaps
   remain explicit; no whole-M1/PDF parity, dump-statistics tail differs.
3. **Performance integration complete, review next:** bd837a21006fd76df9f028988f5415e8d2ae9d64
   on t3/integrate-measured-optimization; code b2d479c, base1cf2921.
   Main206PDF/308gates/retainedschema27/realpackage checks pass; all55pages
   match reference and baseline, aux exact. Current-source long859.105ms
   ->205.454/205.840ms, reference127.3–127.9ms. Full suite387passed.
   Four sourcefiles +121/-12; cached clang and recover_clang on structural
   restore. serde(skip) keeps ordinary format bytes compatible; explicit
   copied/unboxed whatsit snapshot boundary must be assessed in focused
   review. Report/raw in PERFORMANCE-PROFILE-2026-11-11.md and
   profiling-2026-11-11/current-integration/ on candidate. Do not merge before
   one SolHIGH review. No new performance campaign or broad conformance audit.
4. **Benchmark complete:** PERFORMANCE-2026-11-11.md + committedraw/harness.
   Reviewed enginefe45ab1/schema26, i5-1135G7 CPU3 warmcachepairedprocess,
   7–15samples/two consistent runs: ratioslrs/pdfTeX startup1.11,csname1.65,
   ifx1.48,hello1.14,long55pages6.68,packageimages1.40. Original long853.73msvs127.76ms,
   startup45.41msvs40.76ms; media/allpagecontentstreams/144dpi rasters/fonts/
   CMap/aux match. RSS~46.6vs25–28MB. New isolated profile candidate improves long case4.2x, pending integration
   and review. Output fullType1fonts larger.
5. **User-authorized repository reorganization (after performance work):**
   Make crates/lrs-vm + crates/lrs-kpse the primary workspace/default build.
   Move old lrs-tex/layout/pdf/engine/cli together under legacy/crates/;
   preserve package names, buildability and source. Keep one workspace unless
   evidence warrants otherwise; default-members should select native crates.
   Root README must describe native engine, genuine format/build/package
   workflow, scoped parity, GPL-vs-legacy licensing, current measured
   performance and honest limitations. Archive old README/benchmark claims
   with legacy rather than presenting old incremental results as native.
   Classify old bench/examples/docs/assets/scripts by actual consumers;
   relocate only legacy-only material, retain shared assets and native oracle
   harnesses. Fix Cargo paths, include_str!/assets paths, scripts, links and
   workflow references; leave Actions disabled. Preserve historical raw
   reports as historical evidence with clear labels. No engine semantic
   changes, crate renaming or history rewrite as part of this task.
   Verify native full checks + legacy cargo build/tests and path-sensitive
   smoke commands; report root/default workspace targets and moved paths.
   User request supersedes the older PLAN instruction against refactoring
   the old pipeline ONLY for this organizational relocation. Implementation
   via DeepSeek, batched focused review if substantive risks remain.
6. Later: threads/structure destinations, outputobjectstreams, generalspecials,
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
At a quiet checkpoint prepare a reversible metadata-only cleanup: backup full
refs/bundle, exact author+committer mapping, old/new SHA map and verification
that trees/messages/timestamps/merge topology remain unchanged. Explain changed
commit IDs and coordinated force-push requirements with concrete reviewable
result before publishing rewritten history. No rewrite/force-push performed.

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
