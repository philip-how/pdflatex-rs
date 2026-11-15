# FABLE-BRIEF — warm-compile research handoff (preparation only)

This brief feeds the **one** authorized Fable5.2/Cursor research consultation.
That authorization is **UNUSED**; this file is not a Fable answer and spends
nothing.  It contains the current measured facts, ownership seams, and five
ranked testable directions.  All ceilings are **estimates**, not results.

## Architecture and hard constraints

* Engine: Rust `crates/lrs-vm`, a primitive-level TeX82/e-TeX/pdfTeX
  interpreter.  State is plain serializable data; node lists live in an arena
  with `u32` handles; the `.lfmt` is a schema-33 startup snapshot, not an
  incremental-edit checkpoint.  Ordinary compilation path is
  `Vm::new` → `load_format` → `run`.
* Current base `7517ed63859e9cd1526ae6af9767ef31b6c05fac` (merged reviewed V11
  correctness repair); engine/test/script/bench/Cargo/vendor tree must remain
  unchanged by research.  V11 is a correctness feature, **not** a speed claim.
* No public mid-document/same-process resume; warm-aux one-pass is a fresh
  process.  Do not turn format-load time into “editing latency”.
* Measurement contract: one pinned CPU, fresh process/directory per sample,
  warm page cache, identical source/flags/format/aux, `-no-shell-escape`, no
  external programs, alternating engine order, two warmups, n=7.  Report
  medians/MAD and per-index paired ratios; never splice old medians.
* Current ordinary release: 4,163,120 B, SHA-256
  `59453d72c6fb47088108c08d6cd2f632f2881e6b06a2146eb73737fc1d1ae8eb`.
  Format: 11,326,570 B, SHA-256 `a527f09a…fa78eaea`.  pdfTeX oracle:
  `1c5ff711…b600bc40b`.  Full report and raw data:
  [REPORT.md](REPORT.md), [PREDECLARATION.md](PREDECLARATION.md).
* No production optimization, checkpoint widening, format rebuild, corpus/
  reference rerun or full-suite rerun is authorized by this bundle.

## Current matched picture (fresh process, warm cache, n=7)

| Workload | lrs ms median ± MAD | pdfTeX ms median ± MAD | ratio | paired |
|---|---:|---:|---:|---:|
| startup + format load | 49.410 ± 0.265 | 42.355 ± 0.537 | 1.167 | 1.158 |
| `\csname` ×10⁶ | 500.207 ± 2.008 | 325.088 ± 1.570 | 1.539 | 1.541 |
| `\ifx` ×10⁶ | 454.480 ± 0.314 | 322.150 ± 1.832 | 1.411 | 1.410 |
| hello, 1 p | 70.941 ± 0.319 | 59.771 ± 0.299 | 1.187 | 1.183 |
| long, 55 p | 178.317 ± 0.247 | 128.231 ± 0.625 | 1.391 | 1.391 |
| gx package/images, 1 p | 212.112 ± 0.380 | 151.843 ± 0.687 | 1.397 | 1.397 |
| 2611.14493, 10 p warm aux | 1019.912 ± 5.869 | 852.298 ± 4.534 | 1.197 | 1.197 |
| 2401.02010, 27 p warm aux | 382.773 ± 1.421 | 272.213 ± 0.865 | 1.406 | 1.405 |

Direction versus the 2026-11-14 baseline ratios: long 1.684→1.391, 02010
1.522→1.406, `\csname` 1.662→1.539, `\ifx` 1.498→1.411; startup/hello flat.
Cross-session directional only, not a controlled attribution.  Warm compiles
are improving on page-producing workloads; `\csname` is still worst.

## Current hotpaths and ownership seams

1. **Macro arguments and token lists — the dominant real-case allocation
   block.**  Profile inclusive: `scan_toks` 28.5 % and `TokenList::new` 27.5 %
   on 2611.14493; 32.3 %/33.3 % on 02010; `macro_call` 22.6 %/20.9 %;
   `back_list` 18.7 % on 02010.  Counters: `temp_head.clone()` +
   `TokenList::new` = **49.3 % of allocation calls / 32.1 % of bytes** on
   2611.14493 and **43.3 % / 27.4 %** on 02010.  Long is lower (20.1 % / 8.9 %);
   `\csname` is negligible (0.46 % / 1.52 %).
   * `macro_call`/`temp_head`/`pstack`/`param_stack`:
     [expand.rs:186](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/expand.rs:186),
     clone sites
     [expand.rs:235](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/expand.rs:235),
     [expand.rs:408](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/expand.rs:408)
   * `TokenList` is `Rc<[Token]>`:
     [ids.rs:171](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/ids.rs:171)
   * `scan_toks`:
     [scan.rs:1095](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/scan.rs:1095);
     `back_list` [scan.rs:257](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/scan.rs:257);
     `conv_toks` [scan.rs:1032](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/scan.rs:1032).
2. **Interpreter token acquisition — worst synthetic control and broad
   overhead.**  `get_next` is 40.0 % inclusive / 24.4 % leaf on `\csname`,
   34.3 %/17.9 % on 2611.14493, 30.9 %/16.9 % on 02010, 6.3 % leaf on long.
   `get_x_token`/`expand`/`dispatch` dominate the stack.
   [input.rs:259](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/input.rs:259),
   [input.rs:835](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/input.rs:835),
   [expand.rs:21](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/expand.rs:21),
   [dispatch.rs:36](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/dispatch.rs:36).
3. **Long-document layout/shipout/node traffic.**  Long profile:
   `leader_ship` 20.6 %, `ship_out_box` 18.2 %, `line_break` 17.4 %,
   `vlist_out`/`hlist_out` 11.9/11.5 %; leaves `Option<NodeSlot>::as_ref` 5.0 %,
   `Node::clone` 4.3 %, `divide_scaled` 3.3 %, `try_break_inner` 3.0 %,
   malloc+free 5.4 %.  Counters: 710,993 logical node allocations;
   `copy_node_list` 123,773 calls/419,760 visits; `flush_node_list` 196,922
   calls/691,300 visits; 55 shipouts.
   [nodes.rs:1453](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/nodes.rs:1453),
   [nodes.rs:1615](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/nodes.rs:1615),
   [nodes.rs:1692](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/nodes.rs:1692),
   [paragraph.rs:1098](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/paragraph.rs:1098),
   [shipout.rs:298](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/pdf/shipout.rs:298),
   [shipout.rs:1384](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/pdf/shipout.rs:1384),
   [shipout.rs:1568](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/pdf/shipout.rs:1568).
4. **Startup/format load.**  49.4 ms, 27.7 % of long; startup profile
   `load_format` 52.8 %, `Vm::new` 38.9 %, kpse init 37.6 %; leaves bincode
   `read_exact` 5.0 %, SipHash 4.4 %, copy 3.7 %.  `load_format` performs a
   scratch `Vm::new` only to take `scratch.handlers`:
   [dump.rs:229](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/dump.rs:229),
   scratch at
   [dump.rs:299](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/dump.rs:299),
   handler copy
   [dump.rs:390](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/dump.rs:390).
   Ordinary load does **not** hash the format: tracking identity is `None`
   unless the crate-private tracked constructor is used.

## Wins and failed assumptions to carry forward

* **Confirmed win — per-glyph `FontInfo` clone removed.**  Long 135,498
  `pdf_font_for` calls, 135,496 resource hits/2 misses, 23 clone allocations /
  7,877 B (prior: 270,996 calls, 614,086,100 clone-alloc B).  14493: 37,158
  calls, 37,136 hits/22 misses, 225 allocations / 72,123 B (prior: 74,316 calls
  / 165,915,414 B).  Font lookup is no longer the top owner.
  [shipout.rs:659](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/pdf/shipout.rs:659).
* **Confirmed win — inline backed-up token.**  `\csname` 3,000,154
  `back_input` calls with **0** allocations; `\ifx` 2,000,154 with 0; long 65,458
  with 2; 2611.14493 1,191,628 with 3.  Prior macro report: 6,000,308 /
  4,000,308 allocation calls.
  [input.rs:644](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/input.rs:644).
* **Confirmed win — opt-in tracking.**  Ordinary `Vm::new` path pays no format
  SHA-256, canonicalisation or utility receipt ledger.  Startup is still 49 ms
  but profile points at bincode/restore + scratch `Vm::new`/kpse, not hashing.
* **Failed/limited assumptions.**  Profile leaf alone understated
  allocator/free/memcpy traffic; `TokenList::new` Rc construction was not
  separately bracketed in the earlier reports; old absolute medians are not
  current; `ScannedValue` drop inclusive shares are not self time; startup
  subtraction is not cycle attribution.
* **Do not discard:** `\csname` bimodality/regression remains unexplained
  (current ratio 1.539; replica 1.528, one low pdfTeX-related ratio).  A late
  2611.14493 primary tail (2/7 samples 25–30 % slower CPU, no detected process)
  did not reproduce in the n=7 replica; both are retained.  Do not calibrate
  them away.
* **No same-process/editor/incremental restart measurement** exists; no
  checkpoint latency claim.  Do not compare `.lfmt` load to incremental edit.

## Ranked directions (testable; ceilings are estimates)

### 1. Remove the scratch `Vm::new` from ordinary format load (startup / all fresh processes)

`load_format` constructs a full `Vm::new` just to take `scratch.handlers`
([dump.rs:299](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/dump.rs:299) →
[:390](/home/philip/.t3/worktrees/latex-rs/t3-be6ab91f-b84f36353b20173f/crates/lrs-vm/src/dump.rs:390)).
That path initializes kpse and all startup state.  A lightweight handler-table
constructor, or reusing the current VM’s handlers before commit, could remove
most of it while preserving the “rebuild handlers before committing restored
state” invariant.

* **Settle it:** phase-timed diagnostic (`Instant` around read / bincode /
  restore / validate+scrub / scratch `Vm::new` / handler install) on the
  retained format, then a paired release build with the scratch removed.
  Measure startup n=15–21 and long/14493/02010 n=7; verify format load
  success/failure, exact PDFs/aux and ordinary no-tracking behaviour.
* **Estimated ceiling:** ~10–20 ms of the 49.4 ms startup (20–40 %), ~4–10 %
  long, ~1–2 % 2611.14493, ~3–5 % 02010.  Depends on how much of `Vm::new` is
  genuinely needed for handler registration.  Low/medium risk; correctness
  seam is handler-table identity.

### 2. Remove per-argument `temp_head.clone` and per-parameter token-list churn

`macro_call` collects each argument in `self.temp_head`, clones it into
`pstack`, then constructs a `TokenList` per parameter at the end.  Counters:
1.66 M clones / 2.38 M allocs / 117 MB on 2611.14493; 0.58 M / 0.85 M / 42 MB
on 02010; 98 k / 141 k / 9 MB on long.  `TokenList::new` adds 2.35 M / 157 MB
and 0.83 M / 51 MB on the real cases.

* **Settle it:** replace the clone with a move/`mem::take` and reuse one
  contiguous parameter buffer (ranges into it) or an owned `Vec<Token>` moved
  into `TokenList`; add counters for allocations and paired n=7 on
  2611.14493/02010/long plus `\csname`/`\ifx` and hello/gx controls.  Check
  argument token order, `#`/brace trimming, `\showmacro`/tracing output,
  backed-up-token interaction, format capture/restore, PDF/aux equality.
* **Estimated ceiling:** up to ~20–30 % of allocation calls / ~15–20 % of
  bytes on real cases; plausible **3–8 % wall on 2611.14493/02010**, 1–3 % on
  long, near-neutral controls.  Medium risk; do not change token-list identity
  semantics without the trace suite.

### 3. Make `scan_toks` / `TokenList` construction cheaper

`scan_toks` returns a `Vec<Token>`, which `TokenList::new` converts to
`Rc<[Token]>`; profile inclusive 28–33 % on real cases and counters 2.35 M
allocs / 157 MB (2611.14493), 0.83 M / 51 MB (02010).  Candidate shapes: build
the final `TokenList` directly from scanner storage, reserve exact capacity, or
change the handle representation to avoid the `Vec`→`Rc<[T]>` copy (for example
`Rc<Vec<Token>>`/boxed slice) while preserving capture/serialization and
`TokenRef` identity.

* **Settle it:** a separate counter for `scan_toks`-internal allocations and a
  representation prototype; paired n=7 on both real cases, long, and
  `\csname`/`\ifx`; full trace corpus + format reload + PDF/aux gates.  Reject
  if it only moves bytes between sites or changes token sharing.
* **Estimated ceiling:** 5–12 % wall on real cases, 2–5 % on long; high risk
  because token lists are shared handles, serialized by `TokenRef`, and used by
  diagnostics/backed-up input.

### 4. Reduce node copy/flush and shipout work in the long path

Long profile leaves: `Option<NodeSlot>::as_ref` 5.0 %, `Node::clone` 4.3 %,
malloc+free 5.4 %, `divide_scaled` 3.3 %, line-break 3.0 %; 710,993 logical
node allocations, 123,773/196,922 copy/flush calls, 419,760/691,300 visits.
`copy_node_list` clones the whole `Node`/`NodeSlot`; `flush_node_list` clones a
slot before freeing.  Test moving/taking slots and reducing accidental deep
clones, and separately profile content-number formatting/compression.

* **Settle it:** node-site counters (copy bytes, slot clone, flush visits) and
  paired n=7 on long (55/55 gate), hello/gx, 2611.14493; verify box traces/
  `\showbox`, PDF gate and aux union.
* **Estimated ceiling:** 3–6 % on long, 1–3 % on real cases; low/medium risk,
  bounded to node ownership.  Shipout/PDF formatting is likely a smaller
  1–3 % increment, not the main gap.

### 5. Fast-path `get_next` / input-stack token acquisition

`get_next` is the top leaf on `\csname` (24.4 %) and 16.9–17.9 % leaf on both
real cases; inclusive `get_x_token` is 50 % on real cases.  The control still
costs 1.539× pdfTeX.  Candidate: specialize the `LexState::TokenList` path,
reduce repeated `cur_input()` bounds/slice access, and inline token-list
accessors without changing locations/`BACKED_UP`/pseudoprint semantics.

* **Settle it:** bracket the token-list branch counters (calls, tokens,
  input-level switches), profile before/after, paired n=7 on
  `\csname`/`\ifx`/hello/14493/02010; trace suite and error-recovery fixtures.
* **Estimated ceiling:** 3–8 % of macro-control wall, 1–3 % of page docs;
  medium risk because this is the interpreter’s most central loop.  This is a
  broad fallback, not a single small fix; do not start here if #1/#2 are
  available.

## Experiment ranking rationale

For fresh-process warm compiles, #1 is the only direction that helps every
workload (startup is 27.7 % of long; real 2611.14493 is only 4.8 % startup).
For macro-heavy real papers, #2 and #3 address the largest measured allocation
and profile block; #2 is narrower and lower risk than #3.  For the 55-page
case, #4 is the only layout/shipout-specific block left after the font-clone
win.  #5 is the main explanation for `\csname` but has the broadest blast
radius and should follow a profile-guided fast-path experiment, not a guess.

## Source/profile pointers

* Full report: [REPORT.md](REPORT.md).
* Raw measurements: `evidence/raw/raw-current.json`, `samples-current.csv`;
  anomaly replica `evidence/raw/raw-replica-anomaly.json`.
* Verification: `evidence/verification/verification-current.json`
  (`ALL_PASS`, real candidate/reference hashes exact, long 55/55).
* Profiles: `evidence/profile/{startup,long,macro-csname,arxiv-2611.14493,
  arxiv-2401.02010}-symbolized.txt`; raw stacks under
  `evidence/profile/raw/`.
* Counters: `evidence/counters/`, `evidence/counters2/`;
  instrumentation patch `evidence/diagnostic.patch`.
* Representative PDFs: `evidence/artifacts/` (both engines, last complete
  pair).
* Build/profile/counter binaries and logs are outside git under
  `/home/philip/.cache/latex-rs-perf-current-warm-2026-11-15/`; hashes are in
  REPORT.md and the self-excluding manifest.
