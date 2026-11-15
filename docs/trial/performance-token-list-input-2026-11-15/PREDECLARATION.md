# Predeclared contract — token-list `get_next` common fast path, 2026-11-15

Written before any engine source change and before the first timed sample.
This file fixes the accept/fallback matrix, side-effect order, measurement
matrix, guards, keep criteria and replication rule.  It is not edited after
timing starts.  The only permitted source change is one common-token fast path
in the existing `Vm::get_next` token-list branch, with the existing general
path as the sole fallback.

## Launch and scope

* Actual UTC at the first shell: **2026-11-15T07:54:48Z Sunday**, outside the
  paid Mon–Fri `[01:00,04:00)` and `[06:00,10:00)` UTC guards.
* Hard stop: **2026-11-16T00:55Z**.  Manager-bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next 2026-11-16T00:55:00Z) was
  supplied as verified enabled/bound/future immediately before launch.
* Work budget 75–110 min, cap 135 min.  No PR, no main/trial/sibling push, no
  Fable or other-model implementation, no shell-created worktree, no
  additional optimisation, no format/schema/tracking/gate change.
* One independent DeepSeek pre-review child is permitted only after a stable
  candidate, initial tests and a measured keep-or-reject result.  It is
  read/focused-check only, cannot spawn children or edit code.  Sol HIGH
  remains the manager gate; this task does not self-GO.
* Base: **`68d690d71e9c661e2149c60ff9bf5328839aea9e`** (docs merge of the
  reviewed-current research; engine source exact `55508c37`, approved
  source/tests `c25ecb10`).  Own branch `t3/token-list-get-next`, prepared
  feature checkout only.

## Source contract

One coherent production change in `crates/lrs-vm/src/input.rs::get_next`,
token-list branch.  No new public API, no new field, no runtime flag, no
schema/format/wire/representation/tracking/dependency change, no unsafe,
no raw token-bit arithmetic outside the existing typed `Token` API, and no
change to `TokenList` ownership.  The general path remains the only fallback
and remains source-traceable; no other function is optimised.

### Accept matrix (fast path may complete)

All of the following must hold: top level `state == LexState::TokenList`;
`backed_up_token.is_none()`; `loc < list.len()`; and the token is either

1. `TokenKind::Char(cat, byte)` — any character token.  Set
   `cur_cmd = cat`, `cur_chr = byte`; adjust `align_state` by `+1` for
   `LEFT_BRACE`, `-1` for `RIGHT_BRACE`, otherwise unchanged; or
2. `TokenKind::Cs(cs)` whose current `eqtb.eq_type(cs)` is `< OUTER_CALL`.
   Set `cur_cs = cs`, `cur_cmd = eq_type`, `cur_chr = equiv`.

Both accept cases advance `loc` once, leave `cur_cs = CsId::NONE` for Char
(the `'restart` reset already did it), perform the same
`primitive_payload = None` function prologue, and then execute the unchanged
shared alignment-delimiter/`\<v_j>` template tail (`cur_cmd` in
`TAB_MARK..=CAR_RET` and `align_state == 0` → `insert_v_template` and
`continue 'restart`).

### Fallback matrix (must take the original general path)

Anything not in the accept matrix: backed-up token; `loc >= len` end of list;
`Param`; `Match`/`EndMatch`; a `Cs` meaning `>= OUTER_CALL`, including
`DONT_EXPAND` and all outer/protected meanings.  The fallback is the existing
unchanged `token_list_len`/`token_list_get`/`expect` code including
`check_outer_validity`, the `\noexpand` lookahead, `param_stack` copy and
`begin_token_list`, `end_token_list`, diagnostics and `'restart`.  Eligibility
testing is read-only, so a rejected candidate leaves cursor and all state
unchanged; the general path then performs its original single consume.

### Side-effect order to preserve

1. function entry: `primitive_payload = None`;
2. restart: `cur_cs = CsId::NONE`;
3. read the top level token-list position;
4. if accepted: read the token once, advance `loc` once, set
   `cur_cs`/`cur_cmd`/`cur_chr`, apply brace `align_state` effects;
5. if rejected: no state change, then the existing general path performs
   steps 3–4 with its original semantics (including rejected-token special
   cases and errors);
6. shared tail: alignment template insertion and restart, otherwise return.

No double consume, no second `back_input`, no reordered diagnostics, no
skipped `check_outer_validity`, no skipped invalid-token/error ordering, no
EOF/`\everyeof`/`\everypar`/`\read`/input-level change.

## Frozen artifacts and inputs

| Item | Path | Pin |
|---|---|---|
| Ordinary baseline (timed comparator) | `/home/philip/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate` | 4,161,040 B, SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96` |
| Genuine format (no rebuild) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex` | 2,405,736 B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| pdfTeX format | `~/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` | 2,314,253 B, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Corpus seed | `~/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13` | immutable read-only input |

The new candidate is built from the exact base with
`CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, in the inactive canonical
target `/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial reuse.
Its final ordinary byte hash is recorded.  The previous frozen binary and
format are never rebuilt or replaced.

## Primary measurement matrix

Paired **baseline `31ba09` vs new candidate**, same format, fresh process per
sample, warm page cache, converged pass-3 aux for the two real papers, CPU 3,
alternating engine order by repetition, 2 warmups per engine/case then n=7
timed samples.  Frozen env: `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`,
`-interaction=batchmode`, `-no-shell-escape`, `-progname=pdflatex`, absolute
`-fmt=`.

| Row | Work | Pages | n | Warmups | Timeout |
|---|---|---:|---:|---:|---:|
| `startup` | start + full format load | none | 7 | 2 | 60 s |
| `macro-csname` | 1,000,000 `\csname` | none | 7 | 2 | 180 s |
| `macro-ifx` | 1,000,000 `\ifx` | none | 7 | 2 | 180 s |
| `hello` | one-page article | 1 | 7 | 2 | 60 s |
| `long` | 55-page article | 55 | 7 | 2 | 180 s |
| `gx` | xcolor+graphicx+hyperref | 1 | 7 | 2 | 120 s |
| `arxiv-2611.14493` | warm-aux one-pass | 10 | 7 | 2 | 180 s |
| `arxiv-2401.02010` | warm-aux one-pass | 27 | 7 | 2 | 180 s |

All warmup and timed records are retained individually in raw JSON/CSV with
command, cwd, wall/CPU/RSS, exit, pages, PDF/log/aux/input hashes and
before/after interference snapshots.  No retry, no discard-and-continue, no
bin removed.  A sample is invalid on timeout, nonzero exit, any `!` log line,
missing/wrong-page PDF, visible competing build/engine (`cargo`, `rustc`,
`cc1`, `cc1plus`, `ld`, `lrs-vm`, `pdftex`, `perf`, `lrsprof`), or load1
above 2.0; the same guard applies to warmups.  The first invalid record stops
the campaign and exits nonzero.

## Statistics and predeclared KEEP

Primary statistic is the median of same-index paired ratios
`new_wall / baseline_wall`; ratio of medians and full arrays are reported
separately.  No old median is spliced, no earlier ratio multiplied.

**KEEP only if all of these hold in the primary campaign:**

1. every correctness gate passes (bench guards, strict PDF/aux/status,
   trace/oracle/state tests, no unexplained output change);
2. targeted family improvement: paired median **≥2.0 % faster on BOTH real
   papers** (`2611.14493` and `02010`), **or ≥3.0 % faster on BOTH macro
   controls** (`macro-csname` and `macro-ifx`);
3. no control row (`startup`, `hello`, `long`, `gx`) has a paired median more
   than **1.5 % slower**;
4. the qualifying targeted family replicates once in a fresh, same-method
   n=7 campaign with the same threshold (≥2 % both real or ≥3 % both macro)
   and no control >1.5 % slower.

If no family meets its threshold, or any correctness check fails, or a
control exceeds +1.5 %, the production change is reverted and the result is
delivered as a negative experiment with the measured arrays.  There is no
threshold loosening, bin retry, sample removal or rescue run.  Complexity is
not kept for sub-threshold noise.  The replication is run once only for the
qualifying family; no other build/profile runs while timing.

## Untimed correctness plan

* Full test suite once on final source: `cargo test -j1 -p lrs-vm -p lrs-kpse`;
  expected baseline 581 passed / 0 failed / 66 ignored plus the new tests,
  with actual counts recorded.
* Targeted state/unit tests for fast accept (plain Char, braces, plain Cs,
  alignment tail) and every fallback boundary (backed-up, end, Param,
  DONT_EXPAND, outer validity, Match/EndMatch) asserting cursor/state.
* Fresh independent candidate-vs-baseline-vs-oracle probes: nested macros and
  parameters, multiple input levels/empty lists, inline backed-up token,
  repeated backup, `\noexpand` marker/lookahead, outer-validity scanner
  states, active/high-byte/control-sequence aliases, brace and `align_state`
  boundary crossing, halign/vtemplate/endtemplate, EOF/`\everyeof`,
  runaway/error recovery/pseudoprint and tracing.
* Full trace-log + format-reload equivalence via the repository trace suite.
* Relevant `TokenCapture`/snapshot/checkpoint V2–V11 guards and representative
  ignored positives on the retained format if stack behaviour is affected;
  no checkpoint-latency benchmark.
* Representative actual PDF bytes vs baseline and strict oracle: hello 1/1,
  long 55/55, gx 1/1, 2611.14493 10/10, 02010 27/27; text, font inventory
  after subset-prefix stripping, decoded `ToUnicode`/CMaps; full 11-suffix aux
  union; status probe; two-pass gx.  No corpus-108/reference campaign and no
  format build.

## Instrumentation

A tiny untimed branch counter is built only after the primary campaign in a
separate binary: accepted Char/Cs counts; rejection reasons (backed-up, end,
Param, Match/EndMatch, CS outer, DONT_EXPAND, alignment insertion); fallback
consumption; and total token-list iterations.  It is never timed.  The
complete module plus a from-correct-base patch and reproduction commands are
retained; production source is fully restored and the final ordinary
candidate byte hash recorded.  No runtime per-token diagnostic flag in the
production binary.  A test-only differential harness is optional only if it
adds zero production hook and no public capsule change.

## Storage

Own cache `/home/philip/.cache/latex-rs-perf-token-list-input-2026-11-15`.
New net footprint target ≤600 MiB; stop before free space <1.5 GiB.  Reuse
the inactive canonical target serially for release/test/counter builds; do
not delete old helpers, formats, evidence or the active canonical target.
Preserve raw arrays and representative artifacts compactly; no huge corpus
duplicates.
