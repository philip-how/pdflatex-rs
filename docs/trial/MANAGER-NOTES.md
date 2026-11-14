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
- Let the current V10 focused review finish. Do not duplicate/interrupt/poll it.
- Questions from the user steer the task; they do not pause authorized work.

## Current reviewed trial

Checkout /home/philip/.t3/worktrees/latex-rs/t3-6c15f86e, tex-engine-trial.
Reviewed V9 merged as a3323011ba9597672493ed301707ab1417315ec0; code exactly
503ffba2361050c56e300b9e61a57d1e0f52d518 / tested9585e9cb. Native574 passed,
0 failed,60 ignored; schema33. Later root commits are manager/evidence docs.
V9 is private closed-resource positive HMODE/one empty VMODE parent, default
clang/delim, pre-first-shipout oneaux. Memoir diagnostic preloads cmtt8: no
untouched memoir/general HMODE/API/performance claim.

Corpus:106 verified full passes + accepted14505 compatibility limitation +
accepted08149 verification limitation, all108 compile/all292-pass aux exact.
Keep actual14505 FAIL (confirmed reference-memory bug) and08149 NOVERDICT
(unchanged form budget). No literal108/108 or universal100% claim. Font-six-only
ignored RED deferral remains confined to font-six. No further allocator/history
reproduction work for14505. Details: USER-ACCEPTED-CORPUS-LIMITATIONS-2026-11-14.md
and CORPUS-CURRENT-108-READINESS-2026-11-13.md. No new waiver.

## Active V10 review — do not merge yet

Candidate origin/t3/pdf-runtime-checkpoint:
434e4a9770bf9d3ddebac05d20126e3f8994fa96, tested source
209cc8acf07e0d132855185fad1e225323ef04e0; docs-only tail. UNMERGED.
Engineer checkout /home/philip/.t3/worktrees/latex-rs/t3-44a65405-255dcb858b50cbe2.
Private unchanged-source VMODE, created-new oneaux, pre-first-shipout PDF shell;
no suffix edits/secondpass/secondoutput/hyperref/API/PDF transaction claim.

Original c6f24c85 HOLD report /var/tmp/review-v10-c6f24c85/REVIEW.md:
F1 State PDF-owned tokens missed unknown CsIds; F2 pending Link/Annot could
claim active object-stream container; F3 page-only checks missed boxed PDF nodes.
Manager repair audits all PDF-node/raw token owners using typed capture seams,
checks actual eqtb, rejects container/duplicate writer claims, explicitly
refuses ANY live PDF node outside the page (ordinary non-PDF boxes remain).
Nine new cases +original23 =32 semantic negatives; genuine boxed-literal native
works then capture refuses. Same-Vm append retry and late lookup rollback pass.
Candidate native577/0/62,24 sections; focused3units+positive+negative pass.
Complete actual native/prepared-resumed log/PDF/aux equal and retained under
primary/ in docs/evidence/pdf-shell-review-repair-2026-11-14/. URI action/link
parsed. Full-load equality additionally driver-asserted; its overwritten earlier
PDF is not independently retained. Fresh archive old28/new22 manifests verified.

Active task (one Sol HIGH recheck):
node:delegated-task:command%3Amcp%3Ab8f6ab88-e2b7-4f5d-905b-88ec35ccd9de%3Adelegate-task%3A9917a718-e94e-42b9-95ba-40326f024b7b
Budget25–40min/cap55, launched2026-11-14T23:18:45Z. All3 findings and affected
controls, no broad suite/reference/performance rerun. Completion wakes; no
polling/waits/provider fallback. Earlier service content/quota failures and a
completed independent HOLD are in archive; no code verdict from service errors.
If review service fails, keep pending/unmerged; do not silently change provider.
Next boundary: consume actual GO/HOLD. Merge exact reviewed tree only after GO,
checking staged source identity; no redundant full-suite run of identical tree.
Then use the leaner DeepSeek-heavy, coherent-feature workflow above.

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
14GiB free last checked. Preserve retained targets/artifacts. New builds normally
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
next2026-11-16T00:55:00Z; verified2026-11-14T23:18:45Z. Verify enabled/bound/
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
