# Token-list `get_next` common fast path — measured experiment and negative decision

**Decision: REJECT and REVERT.**  One common token-list `get_next` fast path
was implemented behind the existing general fallback, built, tested, measured
against the frozen ordinary baseline, and then removed from production source
because the predeclared KEEP thresholds were not met.  The final tracked tree
contains documentation/evidence only; `crates/`, `scripts/`, `bench/`,
`Cargo.toml`, `Cargo.lock`, `vendor/` and `.cargo/` are byte-identical to the
base.  This is not a performance win, not a source gate request and not a
self-GO.

## Result in one paragraph

On one pinned CPU, warm page cache, fresh process per sample, 2 warmups per
engine/case then n=7 timed samples with alternating order, the candidate was
faster on `\csname` (paired median ratio 0.9613, **3.87 %**) but essentially
neutral on `\ifx` (0.9984, 0.16 %), so the **both macro controls ≥3 %** family
failed.  The real papers improved only **0.90 %** (2611.14493, 0.9910) and
**0.24 %** (2401.02010, 0.9976), so the **both real papers ≥2 %** family also
failed.  No control row was slower at all (the closest to neutral was `gx` at
0.9957, i.e. 0.43 % faster).  All 144 campaign records were valid; candidate and baseline
PDFs/aux were byte-identical for every case; representative outputs matched a
fresh pinned pdfTeX through the strict all-page gate; the candidate passed the
full lrs-vm test suite including trace-log and format-reload equivalence.  The
failure is specifically the predeclared keep threshold, not a correctness or
control-regression failure.  The source change was reverted as required.

## Launch, base, guards and scope

* First shell `date -u`: **2026-11-15T07:54:48Z Sunday**, outside the paid
  Mon–Fri `[01:00,04:00)` and `[06:00,10:00)` UTC guards.
* Hard stop: **2026-11-16T00:55Z**.  Manager-bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next 2026-11-16T00:55:00Z) was
  supplied as verified enabled/bound/future before launch.
* Base `68d690d71e9c661e2149c60ff9bf5328839aea9e` (docs merge of the
  reviewed-current research; engine source exact `55508c37`, approved
  source/tests `c25ecb10`).  Own branch `t3/token-list-get-next`, prepared
  feature checkout.  Manager notes and `docs/trial/PLAN.md` were read first
  and left unchanged.
* Budget 75–110 min, cap 135.  No PR, no main/trial/sibling push, no Fable or
  other-model implementation, no shell-created worktree, no format build, no
  corpus-108/reference campaign, no checkpoint-latency benchmark, no extra
  optimisation.

## What was implemented

One source-only change in `crates/lrs-vm/src/input.rs::get_next`'s token-list
branch, with a private `CommonTokenListEntry` enum and the unchanged general
fallback:

* accept a plain token list (`backed_up_token.is_none()`), token in range, and
  either a `Char` token or a `Cs` token whose current `eq_type` is below
  `OUTER_CALL`;
* read the token once from the list slice, advance `loc` once, set the same
  `cur_cs`/`cur_cmd`/`cur_chr`, apply the same brace `align_state` effect, then
  fall through to the unchanged shared alignment-template tail;
* every other case (backed-up token, end, `Param`, `Match`/`EndMatch`,
  `DONT_EXPAND`, outer/protected meanings, errors, restarts) uses the original
  general path unchanged.  The eligibility test is read-only, so rejection
  cannot consume or reorder state.

No new public API, field, runtime flag, schema/format/wire change, dependency,
unsafe code, token representation or `TokenList` ownership change.  The
complete candidate and instrumented patches are retained under
`completeinstrumentation/`.

## Primary measurement

Paired **frozen baseline `31ba09` vs new candidate**, same genuine format,
fresh process per sample, warm page cache, converged pass-3 aux for the two
real papers, CPU 3, alternating engine order, 2 warmups/engine/case then n=7.
All warmup and timed records are retained in `raw/raw.json` and
`raw/samples.csv`; the fail-closed guard (timeout, nonzero exit, `!` log line,
missing/wrong-page PDF, competing build/engine, load1>2) observed zero invalid
records.  No retry or discard occurred.

Ratios are `new / baseline`; paired median is the median of same-repetition
pairs.

| Workload | n | baseline median ± MAD ms | candidate median ± MAD ms | Ratio of medians | Paired median | Improvement |
|---|---:|---:|---:|---:|---:|---:|
| startup + format load | 7 | 49.285 ± 0.155 | 49.025 ± 0.056 | 0.9947 | 0.9927 | 0.73 % |
| macro `\csname` ×10⁶ | 7 | 448.018 ± 0.902 | 430.677 ± 0.596 | 0.9613 | **0.9613** | **3.87 %** |
| macro `\ifx` ×10⁶ | 7 | 459.886 ± 0.672 | 462.892 ± 4.041 | 1.0065 | 0.9984 | 0.16 % |
| hello, 1 page | 7 | 69.259 ± 0.261 | 68.631 ± 0.229 | 0.9909 | 0.9873 | 1.27 % |
| long, 55 pages | 7 | 173.504 ± 0.162 | 173.233 ± 0.412 | 0.9984 | 0.9925 | 0.75 % |
| gx package/images, 1 page | 7 | 195.291 ± 0.514 | 194.293 ± 0.561 | 0.9949 | 0.9957 | 0.43 % |
| 2611.14493, 10 p, warm aux | 7 | 1038.771 ± 9.221 | 1029.669 ± 3.947 | 0.9912 | **0.9910** | **0.90 %** |
| 2401.02010, 27 p, warm aux | 7 | 488.797 ± 3.922 | 485.757 ± 2.409 | 0.9938 | **0.9976** | **0.24 %** |

Per-index paired ratios, in repetition order:

* startup `0.9977, 0.9886, 0.9927, 0.9948, 1.0180, 0.9788, 0.9862`
* `\csname` `0.9527, 0.9610, 0.9613, 0.9658, 0.9653, 0.9759, 0.9583`
* `\ifx` `0.9829, 1.0163, 0.9984, 0.9801, 0.9759, 1.0091, 1.0050`
* hello `0.9975, 1.0933, 0.9873, 0.9872, 0.9898, 0.9859, 0.9869`
* long `0.9985, 0.9924, 0.9969, 0.9925, 1.0040, 0.9856, 0.9900`
* gx `1.0060, 0.9966, 0.9889, 1.0035, 0.9909, 0.9957, 0.9868`
* 2611.14493 `0.9470, 0.9920, 0.9767, 0.9812, 0.9910, 0.9984, 0.9950`
* 02010 `1.0194, 0.9976, 0.9869, 1.0763, 1.0056, 0.9802, 0.9620`

The `\ifx` and 02010 rows have visible single-sample spread in both
directions; no sample was removed.  The predeclared rule is the median, and it
does not meet either family threshold.

### Predeclared KEEP evaluation

From `PREDECLARATION.md`:

1. all correctness gates pass — **yes** (see below);
2. paired median ≥2 % on BOTH real papers — **no** (0.90 %, 0.24 %);
3. OR paired median ≥3 % on BOTH macro controls — **no** (3.87 %, 0.16 %);
4. no control row more than 1.5 % slower — **yes** (no control was slower;
   the closest to neutral was `gx`, 0.43 % faster by paired median);
5. replicate the qualifying target family once — **not run**, because no
   family met its threshold.  No threshold was loosened and no bin was
   retried to rescue the result.

**Decision: reject.**  The candidate source was removed from production.
The 3.87 % `\csname` movement is reported as a targeted but insufficient
signal, not as a kept win.

## Why the fast path did not reach the threshold

The untimed branch counter (separate binary, never timed) shows the fast path
covered 83.5–93.6 % of token-list iterations, so coverage was not the limiting
factor:

| Case | token-list iterations | fast Char | fast Cs | fast share | backed-up | end | Param | Cs outer | `DONT_EXPAND` | template |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| startup | 6,210 | 3,373 | 1,624 | 80.5 % | 273 | 495 | 445 | 0 | 0 | 0 |
| long | 2,607,520 | 1,764,865 | 479,509 | 86.1 % | 109,307 | 147,052 | 105,715 | 1,072 | 1,072 | 0 |
| macro-csname | 38,006,214 | 24,003,373 | 9,001,624 | 86.8 % | 5,000,276 | 496 | 445 | 0 | 0 | 0 |
| macro-ifx | 47,006,214 | 31,003,373 | 13,001,624 | 93.6 % | 3,000,276 | 496 | 445 | 0 | 0 | 0 |
| hello | 1,035,895 | 669,791 | 211,948 | 85.1 % | 40,645 | 63,921 | 48,616 | 974 | 974 | 0 |
| gx | 9,512,544 | 5,765,680 | 2,173,971 | 83.5 % | 426,692 | 649,898 | 486,826 | 9,477 | 9,477 | 0 |
| 2611.14493 | 48,954,601 | 29,447,772 | 12,350,316 | 85.4 % | 2,069,670 | 2,881,404 | 2,169,479 | 35,960 | 35,353 | 607 |
| 02010 | 15,559,761 | 9,360,633 | 3,785,076 | 84.5 % | 715,827 | 997,730 | 685,920 | 14,575 | 13,494 | 690 |

`fallback_other` (Match/EndMatch) was zero on all eight runs.  The fallback
counters explain the residual: backed-up tokens, ordinary end-of-list,
parameters and outer/`\noexpand` cases remain general-path work by design.
The measured result also shows that high accept coverage does not translate
uniformly into wall gain: `\ifx` accepted 93.6 % yet moved only 0.16 %, while
`\csname` accepted 86.8 % and moved 3.87 %.  The experiment therefore does not
support keeping the added branch complexity for a sub-threshold aggregate.

## Untimed correctness evidence

`helpers/verify_token_list.py` returned **ALL_PASS**
(`verification/verification.json`):

* All 32 warmup and 112 timed records: exit 0, zero `!` log lines, expected
  pages, one input-tree digest per case, four warmup records per case and all
  seven timed reps per engine.
* Candidate PDF bytes and full auxiliary-suffix union equal the baseline for
  every case and every timed repetition (all 11 suffixes:
  `.aux .bbl .bcf .idx .ind .lof .lot .nav .out .snm .toc`).
* Fresh pinned pdfTeX oracle runs for hello 1/1, long **55/55**, gx 1/1,
  2611.14493 **10/10**, 02010 **27/27**: strict `scripts/pdf-verify.py` exit 0
  on every page; text, font inventory after subset-prefix stripping and
  decoded `ToUnicode`/CMaps equal; aux union equal.
* Retained hashes unchanged: hello `cd288fde…` 12,834 B, long `10899439…`,
  gx `a8e6df63…`; real candidate `8efeabda…` 585,407 B and `f929b9a3…`
  389,815 B; real pdfTeX references `8990b425…` and `7d66687a…`.
* Two-pass gx aux/PDF/semantic gate passes; genuine-format status probe has 11
  equal `STATUS-` markers and both engines exit 0.
* Candidate test run (`cargo test -j1 -p lrs-vm` with the candidate patch):
  **574 passed / 0 failed / 66 ignored**, including the six new fast/fallback
  unit tests plus `trace_logs` and `format_reload_equivalence`.
* Reverted final source: `cargo test -j1 -p lrs-vm -p lrs-kpse` actual
  **581 passed / 0 failed / 66 ignored** (baseline history reproduced).
* Fresh differential probes (`raw/probe-results.json`, logs/PDFs in
  `raw/probes/`) exercised nested macros/parameters, multiple input levels,
  empty lists, inline backed-up tokens/`\futurelet`, repeated backup,
  `\noexpand` lookahead, outer-validity scanner state, active/high-byte/
  control-sequence aliases, brace `align_state`, `halign`/`valign`/templates,
  `\everyeof`/`\everypar`, runaway recovery, pseudoprint/tracing and error
  recovery.  Candidate and baseline complete logs and PDFs were byte-identical
  in all three probe documents; each candidate PDF also passed the strict
  pinned-pdfTeX gate.  The probes intentionally include recovered errors, so
  both engines exit 1; their recovered text/PDF output is identical.
* Candidate source was reverted after these checks.  `git status --porcelain`
  under `crates scripts bench Cargo.toml Cargo.lock vendor .cargo` is empty.

## Artifacts and reproduction

Inside this directory:

* `PREDECLARATION.md` — predeclared matrix, accept/fallback matrix,
  side-effect order, guards, KEEP rule.
* `SOURCE-CONTRACT.md` — exact production/candidate/instrumentation boundary.
* `raw/raw.json`, `raw/samples.csv` — every warmup/timed record and summary.
* `raw/bench-primary.out`, `raw/build-*.log`, `raw/token-list-counters.out`.
* `completeinstrumentation/` — full candidate patch, instrumented patch,
  counter module, complete short-path source copy and counter JSON.
* `verification/verification.json`, `verification/verify.out`,
  `verification/cargo-test-*.log`.
* `helpers/` — benchmark, verification, counter and status-probe helpers.
* `repro/commands.sh` — exact reproduction commands.
* `pre-review/` — explicit no-review record; no pre-review child was launched
  because the predeclared measured win did not occur.
* `MANIFEST.sha256` — self-excluded evidence manifest.

Binary/run evidence stays outside Git under
`~/.cache/latex-rs-perf-token-list-input-2026-11-15/` (campaign run
directories, fresh oracle outputs, probe runs).  Candidate binary 4,161,440 B
SHA-256 `c7743c12cc293e75abb86f3efc475f0104d4822a87304697b307e474c3aaf773`;
instrumented counter binary 4,164,672 B SHA-256
`7394b826506cae39beac3587b495e39cd93578f4a01dbfa1bc7d5f900fa934eb`.
The frozen baseline and format hashes were rechecked after the campaign.

## Limits and honest disclosures

* One machine, one pinned CPU, `powersave`, warm page cache, one session.
  No cold-cache, thermal, editor/same-process restart, checkpoint-latency,
  incremental-edit or absolute-performance claim.
* The six fixed fixtures plus two warm-aux one-pass real papers are not a
  corpus; real cases use supplied converged pass-3 aux, not clean multi-pass
  totals.
* Counter shares are exact for their definitions, not wall percentages.
  `\ifx` sample spread is large enough that its paired median should not be
  read as a precise 0.16 % effect; it is clearly below the 3 % threshold.
* No full corpus/reference campaign, format build, schema change, new golden
  tolerance or gate change.  Root 581/0/66 was rerun only after the production
  revert; candidate 574/0/66 is the lrs-vm-only count with six new tests.
* No independent pre-review child was launched: the task allows one only
  after a stable candidate plus a measured win, and there was no measured win.
  No Fable call was made.  Sol HIGH remains the manager gate; this report is
  not a GO.
* Storage: free space ended at 1.7 GiB (above the 1.5 GiB stop line).  Reusing
  the inactive canonical target for release + test builds grew it by about
  0.7 GiB, slightly above the 600 MiB net target; no old helper, format,
  evidence, binary or active canonical target was deleted.  The candidate and
  counter binaries are 8.1 MiB in the task cache.
* The failed Fable attempt and the accepted 14505/08149/font-six-only corpus
  limitations are unchanged.

**Manager handoff in one line:** candidate rejected and reverted; primary
paired medians csname 0.9613, ifx 0.9984, 14493 0.9910, 02010 0.9976,
controls all within 1.5 %; correctness/evidence all pass, but neither
predeclared target family qualified, so no production token-list complexity is
retained.
