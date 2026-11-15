# Macro-runtime cost: `\ifx`, conditional, input and meaning dispatch — STOP

Read-only research.  No production, test, script, bench, Cargo or vendor change;
no build, no new timing campaign, no format rebuild, no full suite, no corpus
run, no checkpoint benchmark, no PR to `main`/trial.  The deliverable is this
documentation/evidence bundle plus a STOP handoff.

## Result

**STOP.**  No single narrow semantic-preserving source seam has both an exact
removable-work count and a credible **≥1.5 %** real-paper wall ceiling.

The `\ifx` synthetic row is not evidence that `\ifx` itself dominates.  The
fixture executes about **47 tokens per iteration**; only three are the
`\ifx\a\b` operands, and the profile's large conditional shares are mostly the
synthetic loop's `\ifnum`/`\advance`/skipped-`\else` branch, not meaning
comparison.  On the two real papers the cost is distributed across the token
interpreter (`get_next` 19.6 %/17.0 % leaf), `Token::kind` (5.4 %/3.5 %),
`Payload::as_value` (3.1 %/2.1 %), Rc drops (1.9 %/1.8 %), macro-call/argument
construction and compression.  The one broad lever in that block — the
token-list `get_next` common fast path — was already measured and rejected
(real 0.9910/0.9976; controls 0.9613/0.9984).  The remaining safe micro-seams
each have a ceiling below 1 %, or lack an exact count.  Per the task rule, they
are recorded and stopped rather than forced into a low-value experiment.

This is **not** a performance exit, source approval, corpus promotion, or a
claim that the following ratios are current after the last two reviewed wins.

## Pins, scope and attribution boundary

* Base `23ca798b5453ecb02f46229e1b60f100cff76fb5`; own branch
  `t3/macro-runtime-cost-research`; reviewed engine `fac9153f` / source
  `8efa96c0`.  Supplied current accounting: **587 passed / 0 failed / 66
  ignored**, schema 33.  Not rerun here.
* Current frozen ordinary binary
  `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate`,
  4,163,448 B, SHA-256
  `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a`.
* Format
  `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`,
  unchanged.
* Retained profile binary
  `~/.cache/latex-rs-perf-reviewed-current-2026-11-15/bin/lrs-vm-profile`,
  23,361,840 B, SHA-256
  `d9b146c58de71d6e5e9bf38ddbbdee67aa07358069f0af1edf7f7c6247a769a3`,
  built from source `55508c37`.  The retained sampler is `lrsprof.so`,
  SHA-256 `815b3d460d9ac12d25c03bd418ed1bfb878fc201a4ca54e55563ee77379e1759`.
* `git diff 55508c37..8efa96c0 -- crates/lrs-vm/src/{input,cond,eqtb,token,expand}.rs`
  is empty.  Those five files are byte-identical, so the profile's line
  mapping is valid for them.  The later reviewed changes are in
  `assign.rs`, `scan.rs`, `nodes.rs` and `lib.rs`; **code addresses are not
  interchangeable** between the profile binary and the current ordinary
  binary.  All profile percentages below are the older `55508c37` snapshot.
* The matched ratios quoted from that snapshot are csname 1.371, ifx 1.445,
  2611.14493 1.094 and 02010 1.301.  They are **not** current ratios after
  the reviewed assignment-scan and clone-free flush wins.  No median was
  spliced and no per-change gain was multiplied.
* Work was confined to retained profiles/counters/source/disassembly.  No new
  diagnostic build was made: the candidate sites failed the evidence/ceiling
  test before a count would change the decision, and the free-space headroom
  was 1.5 GiB (hard stop before <1.3 GiB, net-new ≤150 MiB).  No source,
  binary, format or target was modified.

## What the `\ifx` fixture actually executes

`docs/trial/benchmark-2026-11-11/fixtures/macro-ifx.tex`:

```tex
\count0=0
\def\a{A}
\def\b{A}
\def\bench{%
  \ifx\a\b\else\errmessage{ifx mismatch}\fi
  \advance\count0 by 1
  \ifnum\count0<1000000 \expandafter\bench\fi}
\bench
\message{IFX-COUNT=\the\count0}
\csname @@end\endcsname
```

The retained `get_next` counters for 1,000,000 loop iterations are

| metric | value | per iteration |
|---|---:|---:|
| `get_next` calls | 46,005,256 | 46.0 |
| input/restart iterations | 47,006,319 | 47.0 |
| token-list entries | 47,006,214 | 47.0 |
| Char tokens | 32,003,445 | 32.0 |
| Cs tokens | 14,001,706 | 14.0 |
| Param tokens | 445 | ~0 |
| backed-up path | 3,000,276 | 3.0 |
| end-of-list | 1,000,618 | 1.0 |
| outer-call Cs fallback | 0 | 0 |
| alignment-template insertion | 0 | 0 |

The actual `\ifx\a\b` comparison consumes **three tokens** (two Cs operands and
the primitive) and two `get_next` calls.  The rest of the 47-token iteration is:

* the skipped `\else\errmessage{ifx mismatch}\fi` branch — about 14 tokens read
  through `pass_text` (`pass_text` inclusive 14.0 %);
* `\advance\count0 by 1` — `assign_register_command` inclusive 19.9 %,
  `scan_int` inclusive 32.1 %, with `scan::token_digit`/`Token::is_other` and
  register lookup;
* `\ifnum\count0<1000000` — `conditional` inclusive 27.5 % and `test_relation`
  inclusive 24.1 % (this is the `\ifnum`, not `\ifx`);
* `\expandafter\bench` and the parameterless `\bench` macro expansion —
  `expand` inclusive 51.0 %, `macro_call` 1,000,298 calls but only 378 macro
  arguments;
* file/diagnostic tails.

Profile leaf/inclusive for this row: `get_next` 29.2 % leaf / 51.7 %
inclusive; `Token::kind` 8.3 %; `Payload::as_value` 6.5 %;
`get_x_token` 4.6 %; `scan_int` 3.2 %; `token_list_len` 3.0 %;
`pass_text` 1.7 % leaf / 14.0 % inclusive; `macro_call` 0.86 % leaf.
`test_ifx` is not a separate top inclusive symbol (it is inlined/attributed
into `conditional`); its meaning comparison is not the leading block.

**Conclusion.**  The 1.445 ifx ratio is mostly the synthetic loop's scanner,
`\ifnum`, `\advance`, branch skipping and macro loop.  Optimising only the
`\ifx` comparison cannot close that row.

## `test_ifx` source audit: handle clones, not deep copies

`crates/lrs-vm/src/cond.rs:473-530`:

* `ifx_payload()` clones `primitive_payload` or the current `Meaning` payload.
  For a macro this is an `Rc<[Token]>` handle clone, not a token-body copy.
* `first_macro` and `second_macro` are produced by
  `Payload::macro_list()` (`eqtb.rs:818-823`), which clones the `Rc` handle for
  `Macro`/`ProtectedMacro` and returns `None` otherwise.  In `test_ifx` the
  `Some` values are used **only** as `is_some()` guards before the real
  comparison.
* `Payload::ifx_equiv` (`eqtb.rs:850-859`) compares the token slices
  (`a.as_slice() == b.as_slice()`) for same-kind macros and uses `Payload`
  equality otherwise.  That content comparison is required by TeX's `\ifx`
  contract; it is not a removable copy.
* `Payload::equiv` (`eqtb.rs:837-848`) is the separate assignment-target
  identity check (`ptr_eq` for macros) and is not the `\ifx` content compare.

A contract-preserving micro-seam exists: replace the two `macro_list()` calls
with direct payload-kind matches, avoiding two `Rc` refcount inc/dec pairs per
`\ifx`.  It is **not** proposed: the real-paper profiles do not place `\ifx`
or `test_ifx` in the leading inclusive block, and the work is only handle
clones.  This is synthetic-only benefit, not a real-paper seam.

## Real-paper profile facts

Leaf shares from the retained `55508c37` profiles (sampling shares, not wall
percentages; inclusive shares overlap and must not be summed):

| leaf owner | 2611.14493 | 2401.02010 | macro-ifx | macro-csname |
|---|---:|---:|---:|---:|
| `Vm::get_next` | 19.60 % | 17.04 % | 29.19 % | 26.46 % |
| `Token::kind` | 5.40 % | 3.52 % | 8.34 % | 6.45 % |
| `Payload::as_value` | 3.13 % | 2.13 % | 6.54 % | 4.68 % |
| `Rc<[Token]>::drop` | 1.88 % | 1.76 % | 1.15 % | 2.24 % |
| `Vec<InputState>::as_slice` | 1.78 % | 1.02 % | 1.94 % | 2.04 % |
| `macro_call` | 1.36 % | 1.02 % | 0.86 % | 0.86 % |
| `scan_toks` | 1.08 % | — | — | — |
| `miniz find_match` | 6.75 % | 2.22 % | — | — |
| `miniz compress_normal` | 2.09 % | — | — | — |
| `malloc` | 2.54 % | 2.69 % | 1.58 % | 1.83 % |
| `__libc_free` | 1.95 % | 1.67 % | 0.93 % | 1.29 % |
| `external` | 7.83 % | 13.43 % | 3.67 % | 4.95 % |

Selected inclusive shares (overlapping, inline-biased): on 2611.14493
`scan_toks` 25.83 %, `macro_call` 24.68 %, `get_x_token` 51.83 %,
`expand` 32.68 %; on 02010 `scan_toks` 31.94 %, `macro_call` 24.26 %,
`conv_toks` 21.11 %, `back_list` 18.15 % (the last is an inlined-frame
attribution, not a function).  `TokenList::new` 25.0 %/31.9 % is likewise an
inline-frame attribution, not a wall share.

The profile binary's disassembly confirms that the token-list branch of
`get_next` inlines `token_list_len`, `token_list_get`, the first `Token::kind`
check and the `loc += 1` step; the separately symbolized `Token::kind`,
`token_list_len` and `as_slice` leaves are largely other call sites.  The
`macro_call` entry was also inspected: the direct `malloc` under `macro_call`
is the `TokenList::default()` allocation of `Option::unwrap_or_default()` for a
non-macro payload, not the `pstack` `Vec` (the `pstack` growth goes through the
`RawVec` path).  This distinction is why a naive “malloc under macro_call =
pstack” reading would be wrong.

## Candidate seams and disposition

| # | Exact site | Measured / exact removable work | Countervailing cost | Realistic ceiling | Verdict |
|---|---|---|---|---|---|
| 1 | `cond.rs::test_ifx` (`macro_list()` at 491/508) | two `Rc` handle clones per `\ifx`; no deep body copy | extra branch for direct kind match; content compare stays | <0.1 % real; synthetic-only | **reject** |
| 2 | `eqtb.rs::Payload::as_value` / `token.rs::Token::kind` inlining | leaf 3.1 %+5.4 % (14493), 2.1 %+3.5 % (02010), 6.5 %+8.3 % (ifx) | code-size/I-cache risk in the already-rejected `get_next` hot path; no exact removable proof | ~1 % but not separable; retries rejected area | **reject** |
| 3 | `input.rs::begin_token_list` + `lib.rs::push_input` | redundant `InputState` clone and `Rc` handle inc/dec per token-list push; `push_input` 0.49 % leaf overall, 0.96 % under `macro_call` on 14493 | direct construction must preserve inherited `name`/`line`/`eof_seen` and all overwrite/order paths | <0.5–1 % | **reject** |
| 4 | `scan.rs::ins_the_toks` 1027 and `conv_toks` 1043 (`as_slice().to_vec()`) | exact 65,491 calls / 626,480 tokens on 14493; 29,244 / 192,534 on 02010 (retained site histogram) | existing list handle becomes the `BACKED_UP` level; identity/lifetime capture proof | ~0.3–0.5 % | **reject** |
| 5 | `expand.rs::scan_general_text` 154 and `conv_toks` `\expanded` 1036 | ~202k growth events / 7–10 MB realloc copy on 14493; ~78k / 3–4 MB on 02010 (derived from retained length histograms) | reuse must preserve nested diagnostic buffer, all exits, bounded spare | ~0.5–1 % | **reject** |
| 6 | `expand.rs::macro_call` `pstack` 213/252/417/443 | exact `MACRO_CALLS` 1,390,840 and `PSTACK_PUSHES` 1,660,689 (14493); 533,621 / 578,811 (02010), but **calls-with-arguments and `pstack` allocations are not counted**; profile does not isolate the `Vec` allocation | spare/handle lifetime, nested calls, error exits, order/tracing, max-nine parameters | potentially ~1–1.5 % but **unproven** | **not GO** |
| 7 | `expand.rs::macro_call` 206-210 `unwrap_or_default()` | observed direct `malloc` 0.98 % leaf on 14493, but this is the empty `TokenList::default()` for a non-macro payload | defensive path; changing/removing it could hide an invalid-state assumption; identity semantics need proof | not safely attributable | **reject** |
| 8 | `get_next` common fast path | measured rejected experiment: 14493 0.9910, 02010 0.9976; csname 0.9613, ifx 0.9984 | none acceptable | 0.9 %/0.24 % | **do not retry** |

No candidate reaches the previous real-paper experiment bar (14493 ≤0.985 and
02010 ≤0.995) with exact evidence.  The strongest construction candidates
(#4/#5) are real-paper useful but below 1 %; #6 cannot be justified without one
focused counter run, and even its optimistic ceiling is marginal.

## Why no build was made

The task allowed one focused diagnostic build if a crucial count was missing.
For #6 the missing count is exactly “how many macro calls have at least one
argument and how many `pstack` allocations/growths occur.”  A counter build
would settle it, but it would not change the structural conclusion: the
existing profile does not isolate the allocation, the confident ceiling is
≤1.5 %, and free space was 1.5 GiB against a hard stop before <1.3 GiB.  The
better decision is to stop and leave the count as the first gate of any future
experiment, rather than spend the remaining headroom on a marginal target.

## Future experiment gates (only if the manager reopens this area)

1. Instrument exactly `macro_call` calls with `n > 0`, `pstack` allocations and
   growth events; run one untimed pass on 14493 and 02010.  Require a saved
   count ≥500k/200k before any timing build.  If below, STOP without timing.
2. If a candidate is built, use paired fresh-process n=7, CPU 3, warm cache,
   converged pass-3 aux, alternating order, fail-closed guards.
3. Keep primary **and** one replication: 2611.14493 ≤0.990, 02010 ≤0.995,
   no control >1.015, peak RSS ≤1.10×, all strict PDF/aux/status/trace gates.
4. Stop on <1 % on either real paper, any correctness failure, any control
   regression >1.5 %, or any RSS/identity failure.  No threshold adjustment,
   bin retry or rescue branch.
5. Do not retry the `get_next` fast path, a TokenList/arena representation
   change, compression-level change, or format/startup rewrite in this slice.

## Limits

* Profile percentages are sampling shares from one machine/session; inclusive
  shares overlap and are biased by inlining and 3.7–32 % unresolved external
  frames.  They are not wall-time savings.
* The counters are exact for their definitions (branch/site counts) but the
  profile/counter binaries are not the frozen ordinary binary and were never
  used for timed numbers.
* The ratio snapshot is `55508c37`; later reviewed wins changed the source and
  are not multiplied into it.  No current ratio is claimed.
* No full suite, corpus, reference, format build, checkpoint or benchmark
  campaign was run.  The supplied 587/0/66 and 106+2 corpus status remain the
  authority.
* The `pstack` allocation count, calls-with-arguments distribution and the
  empty-default `macro_call` path are not fully explained; they are recorded
  as open facts, not used for a GO.

## Evidence locations

Retained, unchanged:

* `docs/trial/performance-reviewed-current-2026-11-15/REPORT.md`,
  `HANDOFF.md`, `NEXT-EXPERIMENT.md`, `profile/`, `diagnosticpatch/`,
  `completeinstrumentation/`, `raw/`.
* `docs/trial/performance-token-list-input-2026-11-15/REPORT.md` and
  `completeinstrumentation/` (the rejected `get_next` fast path).
* `docs/trial/token-list-ownership-research-2026-11-15/REPORT.md`,
  `raw/derived-site-counts.json`, `raw/tl-site-summary-*.tsv`,
  `instrumentation/tl-site-histogram.patch`.
* `docs/trial/performance-macro-argument-copy-2026-11-15/REPORT.md` and
  `evidence/counters/` (exact `MACRO_CALLS`/`PSTACK_PUSHES`).
* `docs/trial/performance-assignment-scan-reuse-2026-11-15/REPORT.md`
  (the retained scanner-buffer win and its gate arithmetic).
* `docs/trial/benchmark-2026-11-11/fixtures/macro-ifx.tex`.

This bundle adds only the analysis, the source contract and the raw-fact
extract.  It does not modify any retained artifact.
