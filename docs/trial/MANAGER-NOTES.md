# latex-rs manager handoff

Current state only. Direction: [PLAN.md](PLAN.md).
Historical decisions, model lessons and task records are preserved in
[the archived manager notes](manager-history/MANAGER-NOTES-THROUGH-2026-11-14T232216Z.md).
Read that archive only when a specific historical question requires it.

## Latest user direction and GPT budget

2026-11-14: user reports exhausting Codex allowance in about24h, only two more
resets available. User explicitly approved reducing GPT use and emphasized that
DeepSeek is approximately unlimited: push DeepSeek hard.

- DeepSeek owns substantial implementation, routine research, comprehensive
  regression testing, evidence preparation and a demanding pre-review pass.
  Use an independent DeepSeek pre-reviewer when useful, within authorized
  delegation/pricing rules. Fix its findings before asking GPT to review.
- Batch related work into a coherent feature on its own branch. Do not request
  a separate GPT review for each small intermediate checkpoint/profile slice.
- GPT handles direction, material architectural decisions, final independent
  Sol HIGH review and concise handoffs. Repair rechecks inspect changed code
  and affected invariants, reusing verified evidence. No redundant campaigns.
- Preserve the independent final review gate. Do not merge unreviewed code or
  lower reasoning/model settings. Small review fixes remain manager-owned per
  orchestration instructions; use DeepSeek for their routine verification.
- Keep briefs and THIS handoff compact; reports hold details. No repeated
  full-history reads or long status essays. No speculative quota estimates.
- V10 focused review is complete/merged. Do not repeat its verified campaigns.
- Questions from the user steer the task; they do not pause authorized work.

## One-off Fable 5.2 research authorization — UNUSED

2026-11-15T01:53Z: user explicitly authorized ONE Fable5.2 research subagent
when useful. Reserve it until DeepSeek has fresh matched warm-compile profiles,
allocation counts and a concise evidence/source bundle. Current hyperref task
continues unchanged; do not interrupt it or benchmark amid competing builds.
Then use that single pass to challenge assumptions and rank optimisation
experiments by expected benefit, correctness risk and concrete validation.
DeepSeek does preparation and subsequent implementation; this is a research
second opinion, not a replacement for the final independent review gate.
User clarified Fable5.2 is available through CURSOR. At launch discover its
exact Cursor model ID/options with capabilities; if unavailable report it, no
automatic model/provider substitution. Record task/result
and mark this authorization used immediately when launched; no recurring Fable
reviews or extra calls inferred. No fixed-time automation requested.

## Current reviewed trial

Checkout /home/philip/.t3/worktrees/latex-rs/t3-6c15f86e, tex-engine-trial.
Reviewed V10 merged as52453ff69b7953d39e8a7967ee28bfd930465bed; code exactly
434e4a9770bf9d3ddebac05d20126e3f8994fa96 / tested209cc8ac. Native577 passed,
0 failed,62 ignored; schema33. Checked staged source identity; no redundant
suite run. V9 remains the separate reviewed open-paragraph profile.
V10 is private unchanged-source positive VMODE, created-new oneaux,
pre-first-shipout PDF shell; no hyperref/secondpass/secondoutput/edit/API claim.

Corpus:106 verified full passes + accepted14505 compatibility limitation +
accepted08149 verification limitation, all108 compile/all292-pass aux exact.
Keep actual14505 FAIL (confirmed reference-memory bug) and08149 NOVERDICT
(unchanged form budget). No literal108/108 or universal100% claim. Font-six-only
ignored RED deferral remains confined to font-six. No further allocator/history
reproduction work for14505. Details: USER-ACCEPTED-CORPUS-LIMITATIONS-2026-11-14.md
and CORPUS-CURRENT-108-READINESS-2026-11-13.md. No new waiver.

## Completed V10 review and next coherent feature

Focused review9917a718 GO exact434e4a97. Report
/var/tmp/review-v10-434e4a97/REVIEW.md read fully2026-11-14T23:25:08Z.
F1/F2/F3 closed: State PDF-owned tokens checked against actual eqtb; pending
writers cannot claim container/share objects; all outside-page PDF nodes
explicitly refused. Independent original examples now refuse with unchanged
outputs. Units,32 semantic cases, extra token owners/ordinary boxes/multiple
links, atomic retry/rollback and fresh OS positives pass. Retained helper
execution, no independent compilation; supplied577/0/62 accounting verified.
No active GPT review. Evidence/source reports under docs/evidence/pdf-shell-
review-repair-2026-11-14 and pdf-shell-checkpoint-2026-11-14; old28/new22
archive manifests plus311 raw entries verified. Corpus scope unchanged.

Next work is ONE coherent DeepSeek-owned hyperref checkpoint feature, not a
sequence of micro-profiles each triggering GPT review. Aim actual first and
genuine second-pass pre-first-shipout fresh-process restart of unchanged article
with hyperref, nonempty bookmark/out data and two owned outputs. DeepSeek owns
source audit, ownership design, implementation, extensive functional/refusal
checks, evidence and an independent DeepSeek pre-review/repair pass. GPT final
review only when the complete feature/pre-review is ready. Source edits,
post-shipout, microtype/import/images/public API/performance remain separate.
Preserve older profiles/schema33/ordinary path. Keep feature isolated/unmerged
until final independent Sol HIGH approval. Active task recorded below.

## V11 complete candidate; final binding repair verification active

Lead b64e7942 COMPLETE: origin/t3/hyperref-two-pass-checkpoint d80265c7,
source372702dd. Real first+second-pass hyperref native/full/prepared outputs
all actual log/PDF/aux/out pairs equal; manager checked fresh archive54 entries,
source tail, helperhash30b17d58, suite579/0/66/24. Aux/out462/251 advance632/367;
MuPDF confirms2-entry outline and resolved links/destinations. Unmerged.
Independent DeepSeek pre-review and its one recheck were HOLD; final lead repair
was self-verified, not independently approved. Reports/PRE-REVIEW under
engineer t3-deec0d84-e8bbd2db6018a55f/docs/evidence/
hyperref-two-output-checkpoint-2026-11-14. No GPT final review spent yet.

Manager caught residual before GPT: capsule register_name itself remained
trusted, permitting retarget to unrelated primitive or=4 while @outlinefile=3.
Small fix source3a3f4ab713f0077d2d62e42ba1bc6f1808826b9b pushed on same feature:
require canonical @mainaux/@outlinefile per output kind BEFORE lookup, require
CHAR_GIVEN+Char write-register meaning, add name+value+id retarget regression
on both passes (pass2 baseline.open_stream also4). UNVERIFIED pending task.

Active DeepSeek routine verification (no code repair/review child):
node:delegated-task:command%3Amcp%3A36717337-a1db-4833-ad59-29d7e1e7a5d6%3Adelegate-task%3A07318d2f-f973-4eac-bd64-503e8d8501ab
Own checkout exact3a3f4ab7. Old production+new tests runtime RED, restored exact
source GREEN, four V11 focused tests/old controls/one final native suite, retain
all final bytes/semantics, evidence provenance and fresh archive. Docs-only
verification branch pushed; no production/test edits, children or Sol reviews.
Budget35–55min/cap75/setup5–10. ActualUTC2026-11-15T03:02:24Z Sunday allowed;
pause75b3d8e5 reverified enabled/bound/futureMonday00:55 BEFORE launch, hardstop
in brief. Disk7.6GiB free, one own incremental0 target/jobs1/var/tmp; preserve
retained artifacts, report low-disk blocker rather than broad cleanup.
Completion wakes; no polls/waits. Next boundary consume verified repair and
request ONE coherent final Sol HIGH for complete V11, or actual blocker.
Root reviewed remainsV10 577/0/62/schema33/corpus limits unchanged. Fable
one-off remains UNUSED until fresh uncontended performance evidence is ready.

## Retained artifacts and storage

Format (unchanged, no rebuild):
/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
11326570B SHA a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea.
Repaired V10 helper /var/tmp/v10-review-fix-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
86104224B SHA9a6d173dc5ccd8dd4325fe116204bbdb249a469670f641f2b385314361d9461f.
Original V10 helper /var/tmp/v10-pdf-shell-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
SHA bbf0fb2730c7e3aa560902807a7ff6d6bf28b3945fb31d183ac20492f6e181c2.
V9 helper /var/tmp/v9-state-repair-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
SHA57e06c76df8e0f8e652e276456e58d1aea1e108b9a1630bd2c1ababb4766a412.
Raw repair evidence /var/tmp/v10-review-repair-2026-11-14/,311-entry self-excluded
raw-sha256.txt SHA f7614f7bd2c1878586ee35543f25d0c3b8c83a393d224f4dac100dd9cf5346db.

User authorized storage cleanup; prior maintenance preserved source/history/
binaries/formats/evidence and removed only inactive incremental caches. About
7.6GiB free last checked. Preserve retained targets/artifacts. New builds normally
CARGO_INCREMENTAL=0, jobs1, TMPDIR=/var/tmp. No redundant release/full targets.
PATH /home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux.
Evidence manifests self-exclude; force-add intended ignored logs/PDF/aux and
verify a fresh git archive. Keep every-pass aux schedules honest.

## Pricing and operating rules — unchanged

FIRST actual UTC and these notes every resume/launch. Paid OpenCode Go DeepSeek
NEVER Mon–Fri[01:00,04:00) or[06:00,10:00) UTC; stop5min early. Approximate
unlimited quota does NOT waive the pricing guard. Buffers start00:55/05:55.
Same one-time guard scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be,
enabled/bound managerc5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47,
next2026-11-16T00:55:00Z; verified2026-11-15T03:02:24Z. Verify enabled/bound/
future pause before paid launch; include hard stop in every brief.
At pause recover active paid taskIds, task_cancel (never thread interrupt),
preserve/push WIP yourself UNVERIFIED; no paid checkpoint/provider bypass.
Reuse guard for one-time future04:00/10:00 resume in same manager thread, then
schedule next pause. Weekdays00:55->04->05:55->10->nextweekday00:55;
Friday10->Monday00:55. Small bounded opencode/deepseek-v4.1-flash-free allowed
in pauses, scarce quota, no automatic fallback.

Use tool-prepared isolated feature worktrees; no shell-created worktrees.
DeepSeek opencode-go/deepseek-v4.1-flash variantmax for engineering; Sol HIGH
final independent review. New review is a new delegate task, never restart a
finished thread. Do not poll running children; completion wakes/end turn.
No PR/main/master/history rewrite. Root trial pushes authorized. No history
publication without fresh snapshot/rehearsal/final user approval. Actions remain
disabled. Author Philip Howard <161447541+philip-how@users.noreply.github.com>.
