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
  **Reviews now use GPT-6.1 Sol/Terra through available Codex, explicitly
  reasoningEffort=high.** Never rely on inherited/default effort. User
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
   Format still incomplete: candidate reaches fontmath.ltx:189, missing actual
   math-class primitives (M2c below). No format/reload acceptance;
   partokencontext awaits horizontal finish (M2b below).
   Earlier suspected noexpand-unless display mismatch was not reproduced
   by Grok re-review (both engines trace relax); don't treat it as a blocker.
3. **M2a first packing slice merged:** recovery `d1de4bb` plus Sol review
   fixes `98b7f91` (defer infinite-shrink repair until after breakpoint
   decision; print ending diagnostic line). VM/kpse tests green, PASSING=164,
   new split regression independently matches live pdfTeX, API repro prints
   both line endpoints. Merged source exactly matches tested candidate.
   Sol found ownership/API coherent; M2-PACKING.md is the downstream contract.
   Remaining inherited everyhbox/everyvbox hooks need implementation before
   M1 acceptance; partokencontext applies only when box close ends horizontal
   mode. No unconditional insertion on an already vertical list.
   M1/packing combined tree now uses schema5 and matching header assertions.
   Subsequent serialized changes require a new version; reconcile collisions
   when integrating independently developed schemas.
   M2b candidate `c85050c` (source `2490ba5`), origin/t3/paragraph-linebreaking,
   worktree t3-0b9680f1. Reported PASSING199, schema7 (distinct from unmerged
   math6). API/gaps in M2B-PARAGRAPHS.md. Manager independent VM/kpse
   checks green, PASSING199; live partokencontext/hyphenation/emergency/
   every-hooks comparisons match pdfTeX. Prior fixture inputs retained;
   INITEX-only marker addition is also under reviewer scrutiny.
   Includes real hooks, vbox horizontal finish/partokencontext, character
   ligatures/kerns, Knuth-Plass and hyphenation/reconstitution. Keep unmerged
   pending Codex Terra review:
   `node:delegated-task:command%3Amcp%3Acb7e974c-92dd-4e17-8832-fd651a6b4fe9%3Adelegate-task%3A0277e79c-f3c0-44c2-a98e-b4bd59974d16`.
   Review explicitly checks changed prior fixtures preserve original coverage.
   M2c first math candidate `a01fa21e`, origin/t3/a7cb26b6 (local branch
   t3/m2c-math-slice), worktree t3-a7cb26b6. Reported PASSING187,
   schema6. API/gaps in M2-MATH.md. Manager VM/kpse suite independently
   green, PASSING187; live scripts/ligatures/limits traces match. Manager
   bounded driver none independently exits3 at missing mathaccent, no pass.
   Grok review at256k found SEVEN verified blockers, do not merge:
   make_ord kern index needs op_byte-128; textchar assignment before no-lig
   early return; active-math cur_cs; char_num current char; scan_math char_num
   active expansion/reswitch; missing main-loop CHAR_GIVEN; mu signs plus
   mskip/mkern mode guard. Schema6/ownership accepted. New isolated DeepSeek
   correction task owns all seven and oracle regressions:
   `node:delegated-task:command%3Amcp%3Acb7e974c-92dd-4e17-8832-fd651a6b4fe9%3Adelegate-task%3A1a742df1-a59d-4b84-a711-655f9d9eb6e3`.
   M2b was steered to avoid math/scanner overlap. Get fresh strong review
   after corrections; accents/fractions/delimiters wait until this passes.
   Candidate real-format now stops at fontmath.ltx410, undefined mathaccent;
   no acceptance or real-format dump/reload. No fake primitive meanings.
   Both implementations started from reviewed packing/main. Diagnostics
   are now reviewed/merged: merge latest main before handoff; reconcile schemas.
   M2d alignment not started yet (keep compiling agents to two/three).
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
4. **TRIP/e-TRIP** harness once M2 has packing + line breaking: it is the
   most complete fidelity check available.  Track as complete-pass, not rate.
5. M3 PDF back end: start with a design review (lossless shipout interface,
   what of `lrs-pdf` is reusable after audit) before any code.

## Known debts

- Hot-path allocation (macro args cloned, back_input allocates); measured
  ~1.4x slower than pdfTeX on \csname/\ifx.  M5, but don't let it get worse.
- `.lfmt` of the real LaTeX format: size/load time unknown until 2 lands;
  target << pdfTeX's fmt load.
- `docs/trial/PRIMITIVES.md` status regenerates from `lrs-vm
  --list-primitives` (`scripts/primitives/`); regenerate on each merge.
