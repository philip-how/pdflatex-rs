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

## One-off Fable 5.2 attempt FAILED; proceed without it

CursorFable5.2 attempt47da9098 hit monthlyquota2026-11-15T05:00:27Z; provider
says reset2026-11-18. It DID run ~11min source/stackanalysis, but no finished
report/recommendation/commit/approval. Threadread confirmsfailed/noactiveRun.
Untracked partialscript preserved in finished checkoutt3-69d4e26a-be53fd5c32710f73
under docs/trial/fable-performance-direction-2026-11-15/reanalyze_stacks.py;
/tmp/fable-*.txt partialoutputs may exist. Do not treat unfinishedanalysis as
validated direction or overwrite it. No productionchange fromattempt.
User objected to choosingmax; manager acknowledged badbudgetjudgment. User then
explicitly says go withoutFable. NO retries/reschedule/provider/modelsubstitution
or extraFable calls. Attempt authorization USED; newcall needs fresh explicit
userinstruction. Premium 'smart one-off' does not implymax; respectdefault/high.
Existing DeepSeek max/unlimited engineering and Sol HIGH finalgate remain as
already authorized. Continue normalproject, no replacementresearch delegate.

## Current reviewed trial

Checkout /home/philip/.t3/worktrees/latex-rs/t3-6c15f86e, tex-engine-trial.
Reviewed V11 merged as7517ed63859e9cd1526ae6af9767ef31b6c05fac, exact engine/
test tree4795a8091d719e92ae9e071e290a9b899878c6a2 / source0e4502b4. Staged
crates/scripts/bench/Cargo/vendor/.cargo hashes matched candidate; PLAN and
manager notes preserved. Clean merge, no redundant identical-source suite.
Private unchanged-source article+hyperref first/genuine second-pass, two owned
outputs, pre-first-shipout PDF/outlines/destinations. No editor/API/edit/HMODE/
microtype/images/imports/post-shipout/performance claim. Older profiles remain.
Last full579/0/66/24 was pre-graph-repair source3a3f4ab7; exact repaired source
library247/0/41 +fourV11/fiveoldprofiles and independent recheck passed. No new
full-suite count inferred. Schema33/genuine format unchanged. V10 predecessor
52453ff6/source434e4a97 had577/0/62 and remains historical, not current count.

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

## V11 final reviews and merged evidence

Complete Sol HIGH7f9e6df6 HOLDed05c697 found missing destination association and
unrooted outline cycles. Manager directfix0e4502b4 requires allpersistent named
Dest entries (numeric exempt), root ends +complete iterative forest/parent/
visited checks; 2units/4framed negatives. DeepSeekb4be12f7 verified exact code,
new helperc390e645, library247/0/41,fourV11 tests/50refusals,fiveoldpositives,
all8 native/full/prepared log/PDF/aux/out triples exact. Original reviewer
mutations REDold/GREENnew; old historical artifacts preserved. New evidence
under docs/evidence/hyperref-two-output-graph-repair-2026-11-15;91-entry archive
verified; docs-only4795a809 pushed/remote equal/source tail empty.

Focused Sol HIGHf5f87d2d GOexact4795a809; report read fully04:07:35Z:
/var/tmp/review-v11-graph-4795a809/REVIEW.md. BothP2 closed/no actionableissues.
Independent4units,fresh realfirst/secondpositive,50refusals,7fresh semantic
probes+2legalneighbors pass; eightartifacttriples exact. Retained hash-verified
helper execution/no independentcompile. Original whole-feature report
/var/tmp/review-v11-ed05c697/REVIEW.md, prior canonical-role reports preserved.
Merged7517ed63 and pushed; code/test identity exact beforecommit. Raw evidence
whitespace left byte-exact (gitdiffcheck source clean; rawlogs/aux expected spaces).
New helper /var/tmp/hyperref-graph-repair-2026-11-15/helpers/lrs_vm-graph-0e4502b4,
91159640B SHA c390e64576930e363b761e89deab938f678f857968dca7a0f42f443f6c97d901.
No outstanding review/featurefix. Do not repeat these campaigns.

## Current warm-compile research complete

DeepSeek2380b195 COMPLETE, docs-only0b83ca64c6ea0d9d890e203fb417f26288d616ed
origin/t3/warm-compile-research-bundle; source exact7517ed63. Manager checked
remote/source+manager/PLANtail empty/62manifestentries. Merged docs as c640da1d,
no engine/tests/scripts/bench/Cargo/vendor change. Bundle now under
 docs/trial/performance-current-warm-2026-11-15/{REPORT.md,FABLE-BRIEF.md,
 PREDECLARATION.md,evidence/}. No fullsuite/corpus/formatbuild/perfexit claim.
Current matched freshprocess/warmcache/convergedaux/CPU3/n7/0discards:
startup49.410vs42.355ms;csname500.207vs325.088;ifx454.480vs322.150;
hello70.941vs59.771;long55p178.317vs128.231;gx212.112vs151.843;
14493(10p)1019.912vs852.298;02010(27p)382.773vs272.213.
Ratios1.167/1.539/1.411/1.187/1.391/1.397/1.197/1.406.
Allrepresentative strictPDF/font/CMap/fullauxunion/all55longpages exact, actual
realPDF hashes tiedretained. Fontclone/back_input wins remain. temp_head.clone+
TokenList::new49%alloccalls/32%bytes real14493,43%/27%02010; not wall percentages.
Real14493late2/7CPUtail kept, same-sessionreplica not reproduced. No binshidden.
Longlayout/nodeblock remains,macrocontrol mostlyinterpreter. Normaltrackingoff.

Fable attempt FAILED as recorded above; no finished report. Root warmbundle
remains evidence, not endorsed Fable direction. ScratchVm startup10–20ms claim
remains suspect (prior secondVm only0.253ms vs firstHost18.568ms); do not pursue
without direct phase proof. No source/policy change justified bypartials.

## Active normal DeepSeek macro-argument ownership optimization

node:delegated-task:command%3Amcp%3A47c9bba0-a3ef-4265-8779-90bd1c331bae%3Adelegate-task%3A724da212-1835-4b81-a40b-00a7f589cd2e
Provideropencode/modelopencode-go/deepseek-v4.1-flash variantmax, ownprepared
worktree root37e6e42b (engine7517ed63). User says proceed withoutFable; this is
ordinary authorized engineering, not a replacementresearchopinion. Budget
55–85min/cap110, nochildren/reviews/othermodels. Narrowonewin: macro_call
currently clones temp_head toVecs, trims withanothercopy, thenRc lists. Explore
one finalTokenList directlyfromselectedslice, pstack owningTokenLists andmove
toparam_stack while REUSING temp_headcapacity. Avoidnaive mem::take causing
perargumentgrowth. No TokenListrepresentation/schema/ordinarytracking/checkpoint/
get_next/hash/PNG/startup changes. Allstrip/delimiter/tracing/runaway/long/outer/
identity/snapshot semantics exact. If no realwin revertproduction/reporthonest.

Counterbeforeafter separateuntimedbinary; pairedrelease frozen59453d72 vsnew,
CPU3/warmcache/freshprocess/convergedaux/2warmups/n7eightcontrols, equalpaired
samples retained/anomalies disclosed. Correctness traces/formatreload/actualPDF/
fonts/CMap/fullauxunion+all55longpages, relevantcheckpointstate, ONEfullnative
suiteonfinalcode. No repeatedcorpus/reference/formatbuild. Own demanding pre-
review; no selfGO, onecoherentSolHIGH final gate only ifworthkeeping.
Storage1.9GiB: reuse inactive canonicaltest/perf-current-warmtargetsserially,
keepfrozenhelpers/formats/evidence; incremental0/jobs1/var/tmp, netnew~600MiBcap
andstopbefore<1GiB. No pre-existingcleanup. Candidateuninstrelease frozenownpath;
no build/profile whiletiming. New docs/trial/performance-macro-argument-copy-
2026-11-15/, source/test then evidencecommits/ownbranchpush/archiveverified.
Manager/PLAN untouched. Corpus106+twoacceptedlimits/font6-only unchanged.

ActualUTC05:03:30Z Sunday allowed; pause75b3d8e5 reverifiedenabled/boundmanager/
futureMonday2026-11-16T00:55Z BEFOREpaidlaunch; hardstopinbrief. Completion
wakes, no polls. Next consume measuredwin/correctness/sourcereport and oneSolHIGH
review ifjustified; don'trepeatFable/research/fullcampaigns or inventwin.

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
1.9GiB free last checked. Preserve retained targets/artifacts. New builds normally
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
next2026-11-16T00:55:00Z; verified2026-11-15T05:03:30Z. Verify enabled/bound/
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
