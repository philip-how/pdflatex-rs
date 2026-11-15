# latex-rs: strategic research direction for the next phase

Arena advisory session, 2026-11-16 (local date; the brief is dated 2026-11-15).
I read the docs at trial `HEAD 878868d3` and the V12 report on the unmerged
branch (`bf1831eb`). This was reading only: no builds, tests, benchmarks,
code changes, commits, subagents or follow-up sessions. The routed model and
the spend are not reliably exposed to me, so I report neither.

Read selectively: `docs/trial/PLAN.md`; the reviewed-current performance report
(2026-11-15); the V7 suffix-edit, restart-diagnosis and resume-format-prep
reports; the V12 report; the macro-runtime STOP summary; the checkpoint-spike
and live-checkpoint-foundation design heads; and the `State`/`Vm`/`Eqtb`/
`CsTable`/`NodeArena`/`Host` definitions.

I did not review V12's code. My view of V12 below rests on its report and
its place in the architecture.

---

## 1. Executive recommendation

**Change the incremental architecture, not the tuning.** The current line of work
is the V7→V12 family of serialized, versioned, narrowly profiled, pre-first-shipout
capsules, each resumed in a fresh process. It is well engineered and proves that
exact prefix reuse can work. As a route to near-real-time editing, though, it is
structurally capped:

1. **Fixed cost.** A fresh-process resume measured ~92 ms wall. That is *more*
   than a clean full compile of a small article (78 ms). About 50 ms of it is
   process start, kpse setup and format load, paid on every edit.
2. **Capture cost.** Each capture costs roughly one full run plus ~12 ms to
   encode an 8 MB capsule. So a one-edit session is always slower (1.25×–2.5×).
3. **Scaling.** Every new feature boundary (aux, paragraph, PDF, hyperref
   two-output…) needs a new versioned profile with its own ownership proofs and
   negative tests. Checkpoint code is already ~24.7k lines (~13.5k non-test) of
   a ~89.7k-line engine. After all that, it covers *article-like documents
   before the first shipout*. Nothing so far shows that this path can ever
   cover a body edit on page 7 of a 20-page paper.

The proposed change is a **persistent editing session that holds the whole VM
in memory, with page-granular whole-VM snapshots and exact read-set validation**:

- **Session daemon (format loaded once).** Each edit starts from an in-memory
  pristine post-format VM, or from a later snapshot. No process start, no kpse
  setup, no format decode on the edit path.
- **Virtualized host I/O.** Every environment read is journaled: file content
  hash, consumed-line prefix, negative lookups, size/date queries. Every write
  (log, aux, out, toc, …) goes to in-memory buffers, committed only at the end.
  The PDF is already assembled in memory and written at finish
  (`pdf/mod.rs:876`), which favours this design.
- **Whole-VM snapshots.** Take them at every shipout boundary, at the end of
  the preamble and adaptively (about every 20–30 ms of execution). "Whole VM"
  means all of `Vm`, not the format DTO. The capture is then complete because
  the type system says so (`Clone`), instead of "DTO plus an assertion that
  every other store is at its default". This removes the stable-vmode / no-group
  / no-conditional / pre-shipout restrictions the DTO forced.
- **Reuse rule.** Reuse the newest snapshot whose journaled read-set is still
  valid, and patch in the new unconsumed source lines. V12's "derive an
  ephemeral capsule by changing only source/history/`files[0].lines`" is
  exactly this operation in miniature. If the read-set is complete, the result
  is **exact by construction**: TeX is deterministic given its state and
  future input.
- **Visible-page-first, cancellable continuation,** with a preview stream per
  shipped page. Later, exact *convergence splicing*: if the edited run's VM
  state equals the old run's state at a later boundary, reuse the old suffix
  pages.

**Ordinary-compile speed:** stop interpreter micro-seam campaigns. The
`get_next` fast path measured 0.991/0.998 on real papers, and macro-runtime
research returned STOP. Spend on structural levers instead:

- startup: kpse cache plus a format representation built for fast loading;
- back end off the critical path: threaded and/or faster deflate, parallel
  font subsetting;
- reuse inside a build: in-process passes with preamble-snapshot reuse.

The first two make one-pass compiles of small and medium documents faster than
pdfTeX. The third makes multi-pass builds clearly faster. Single-pass parity on
interpreter-heavy real papers stays hard. Only guarded accelerators, chosen from
macro-level evidence, are likely to go clearly past it.

---

## 2. Evidence: what is proven vs hypothesis

### Proven (measured, retained evidence)

| Fact | Source |
|---|---|
| Current ordinary lrs/pdfTeX ratios: startup 1.168, hello 1.154, long 1.350, gx 1.279, 14493 1.094, 02010 1.301, `\csname` 1.371, `\ifx` 1.445 (one machine, warm cache, before the last two small wins). | reviewed-current REPORT |
| lrs startup 48.8 ms = kpse init 17.3 + format load 24.8 (read 3.5, bincode decode 15.8, restore 3.7, scrub 1.5) + ~6 ms process/runtime. pdfTeX's whole startup is 41.8 ms. | reviewed-current phase table |
| Interpreter time is spread out. The broadest fast path (`get_next`) was implemented and rejected (real 0.991/0.998). Macro-runtime research found no seam above 1.5 % with an exact count. | macro-runtime STOP report |
| Compression is a visible leaf: miniz 8.8 % on 14493, 2.2 % on 02010, 2.6 % on long. | reviewed-current profile |
| Exact prefix reuse works: resumed log/PDF/aux matched a clean edited run byte for byte (V7 fixtures; V12 hyperref two-output pass 2, prototype). | V7 suffix-edit, V12 |
| A fresh-process resume costs ~92 ms and does not depend on prefix size. That is 18.9 ms VM/host, 33.4 ms format load, 14.6 ms capsule read/decode and 16.2 ms validate/restore/continue (of which 6 ms is real suffix work). | V7 restart diagnosis |
| Capture costs 1.06–1.33× a full run. Break-even is 6.3 edits at a 100k-loop prefix and 1.3 edits at a 1M-loop prefix. A tiny prefix never wins. | V7 suffix-edit |
| A page boundary *after* shipout fails with DTO capture: PDF object bodies, used flags and the write log are not in the DTO. | checkpoint spike |

### Upper bounds derived from proven numbers (not measured per page)

- Per-page time, ignoring preamble: long ≤ (173−49)/55 ≈ **2.3 ms/page**;
  02010 ≤ (356−49)/27 ≈ **11 ms/page**; 14493 ≤ (929−49)/10 ≈ **88 ms/page**.
  The 14493 figure includes its preamble and is almost certainly much lower
  per body page.
- A small document recompiled inside a daemon ≈ wall minus ~45 ms of
  startup/format work: hello ≈ **20–25 ms**, the V7 tiny article ≈ **30 ms**.

### Hypotheses (need the experiments in §5)

- H1. The preamble is a large share of real-paper time (my guess: 30–70 %).
- H2. A whole-VM snapshot can be taken in ≤ 5 ms and ≤ 5–10 MB marginal memory
  once the format baseline is shared and large tables use chunked
  copy-on-write. A naive deep clone may cost 10–30 ms: `CsTable` is a
  `HashMap<Vec<u8>, CsId>` plus a `Vec<Option<Vec<u8>>>`, and the node arena is
  a `Vec<Option<NodeSlot>>`.
- H3. Edit-to-visible-page p50 ≤ 100 ms is reachable on typical corpus papers
  with page snapshots. Heavy pages (TikZ, large tables) will dominate p95.
- H4. Exact convergence (equal VM state at a later boundary) happens within 1–2
  pages for most in-line edits that do not change the line count. Edits that
  add or remove lines differ at least in line-number state.
- H5. Startup ≤ 20 ms is reachable with a kpse index cache (ls-R is only 541 KB;
  17 ms means the four `HashMap<String,…>` builds dominate) plus a mostly
  zero-copy format.

---

## 3. Realistic targets (i5-1135G7 class laptop, warm cache)

| Tier | Mechanism | Target | Confidence |
|---|---|---|---|
| A | Daemon, full in-process recompile | small docs (1–3 simple pages) **20–40 ms** | high (derived) |
| B | + preamble snapshot | body-only recompile; real papers likely **150–600 ms** | medium (H1) |
| C | + page snapshots, visible page first, cancellation | edit→visible page **p50 ≤ 100 ms, p95 ≤ 250 ms** on corpus-median papers; rest of document in background | medium (H2, H3) |
| D | + exact convergence splice | background "whole doc consistent" bounded by pages-to-convergence, often **< 2 pages** of work | low–medium (H4) |
| Ordinary single pass | startup + back-end offload | hello ≈ **0.6–0.7×** pdfTeX, long ≈ 1.05–1.15×, real papers ≈ 0.95–1.15× | medium |
| Ordinary build (2–3 passes) | in-process passes + preamble reuse | **0.6–0.8×** pdfTeX+latexmk-equivalent if H1 holds | medium |

Hard limits worth stating:

- A page has to be typeset at least once, so heavy pages put a floor under
  latency.
- An edit that changes page breaks invalidates everything up to convergence.
- Cross-references need another pass by definition. The editor shows the
  exact one-pass result with the previous aux, which is what pdfTeX would
  produce for that pass, and settles in the background.

---

## 4. Ranked roadmap

### Rank 1: Decisive measurement sprint (do first, ~2–4 engineer-days)

Run the experiments in §5 (E1–E4). They settle the main choices (snapshot
mechanism, granularity, what convergence is worth) before code gets committed.
No production change except a reversible diagnostic hook.

### Rank 2: Session daemon plus virtualized host I/O (foundation, both goals)

- A long-lived process with the format loaded once. Each compile begins from
  a pristine post-format VM clone. In the first slice this can be the existing
  loaded `State` re-materialized from the in-memory decoded `FormatState`, if
  `Vm: Clone` isn't ready yet.
- Host layer: a read journal recording, for each observation, path, kind
  (open/lookup/size/date/negative), content hash and the *consumed* line
  prefix for line-read files. Writes go to in-memory `Vec<u8>` per stream, with
  commit/rollback at the end. Editor buffers act as a virtual-file overlay, so
  unsaved text can be compiled.
- The existing raw receipts, negative-lookup checks and append-ownership logic
  in `checkpoint/*` are the specification for this journal. Port the
  *knowledge*, not the per-profile code.
- Acceptance: corpus outputs (PDF gate, aux bytes, log) unchanged in daemon
  mode; N sequential compiles in one daemon give identical results.
- Payoff: Tier A immediately. It also enables in-process multi-pass for
  ordinary builds.

### Rank 3: Whole-VM snapshots with exact read-set reuse

- Make `Vm` (state, host journal, `pdf_doc`, every runtime store) `Clone`,
  with OS resources virtualized away. If a field cannot be cloned, it is a
  compile error, not a silent gap. This replaces the "assert every uncaptured
  store is at its default" lists.
- Sharing: format-baseline token lists are already `Rc`. Put large tables
  (`CsTable`, `meanings`, node-arena slots, font info) behind chunked
  copy-on-write vectors or persistent maps behind their existing typed APIs.
  Do this only where E2 shows it is needed.
- Snapshot points: the top of `main_control` at any state. The DTO-era
  restrictions (vmode, no groups, pre-shipout) are not needed for in-memory
  whole-VM snapshots. Policy: end of preamble, every shipout, and adaptively
  by elapsed time, under an LRU memory budget.
- Reuse: the newest snapshot whose journal is still valid. Replace the
  unconsumed lines of edited files (generalizing V12's ephemeral derivation),
  then continue. Lookahead (`\@ifnextchar` reading the next line) is
  consumption, so it is covered conservatively.
- Oracle: corpus-scale differential testing (E3 promoted to CI). For each doc,
  random edits at random positions must give incremental == clean, byte for
  byte for log/aux and gate+bytes for the PDF. Add adversarial journal tests
  (file changed underneath, file appears or disappears, size/date queries).
  This replaces most hand-written per-profile negative proofs.

### Rank 4: Preview pipeline, scheduling and cancellation

- At each shipout, emit a per-page display list: glyph/font/position, rules,
  images, link rectangles. It is derived from the shipped box exactly as the
  PDF writer sees it. The editor renders it (or a per-page PDF with full,
  non-subset fonts).
- Final PDF font subsets depend on the whole document, so the *exact final
  PDF* is produced at settle time, not per keystroke. This contract
  distinction is deliberate: preview pages are exact in geometry, the final
  file is exact per PLAN's gate.
- A cooperative cancellation check in the main loop. Keystroke coalescing.
  Typeset visible pages first, background to the end.

### Rank 5 (parallel track, ordinary speed): structural levers only

1. **Startup to ≤ 20 ms.**
   - A binary kpse index cache, keyed by the ls-R/texmf.cnf mtimes and hashes
     and fully validated, or simply a faster parse with an arena and FxHash.
   - Then format load: drop bincode-of-owned-structures for a flat,
     mostly-borrowed layout (mmap, lazy font/hyph sections, token bodies in one
     contiguous arena).
   - `.lfmt` is ours, so the schema change is allowed. Keep the reload-trace
     test.
   - Biggest relative win on small/medium docs (startup is 71 % of hello).
2. **Back end off the critical path.** Compress page/content streams on a
   worker thread, subset fonts in parallel at finish, and consider a faster
   deflate (libdeflate/zlib-rs class) at the same level.
   - PLAN §"Same PDF" explicitly does not gate compression bytes. Faster
     deflate *does* change PDF bytes and breaks the byte-hash continuity checks
     used in reports.
   - Move those checks to the gate comparer and get explicit user sign-off.
   - Threading alone keeps bytes identical.
3. **In-process multi-pass builds** with preamble-snapshot reuse, validated by
   the same read journal: exact, and a large win for real builds.
4. **Guarded accelerators (PLAN M5)**, only after a *macro-level* profile
   (time per macro meaning across the corpus) identifies a few hot kernel,
   expl3 or keyval macros worth ≥ 3 % each. Fall back to interpretation under
   tracing, exactly as PLAN requires. Expect real-paper wins only from here or
   from a token-representation redesign, not from more micro-seams.

### Rank 6: Exact convergence splicing (after Rank 3–4 work)

- At each boundary of the edited run, compare its VM state with the old run's
  snapshot at the same page index. Exclude the content of already-consumed
  input lines; everything else counts, including line counters and PDF
  object counters. If equal and the future input is equal, reuse the old
  suffix outputs. This stays exact.
- Cheap equality needs structural sharing: pointer-equality shortcuts on
  shared chunks, plus incremental digests. Build it only if E4 shows enough
  convergence.
- **Rejected for the exact tier:** "convergence modulo line numbers". It would
  change log line numbers and any `\inputlineno`-dependent output. Allow it, if
  ever, only as a speculative preview that the background run verifies.

---

## 5. Experiments that should settle the major choices

All are cheap and diagnostic: one instrumented run per corpus doc, no
campaign-grade timing. Use fail-closed scripts, but skip predeclaration
ceremony for exploratory numbers. Keep it for claims.

- **E1. Preamble share and per-page cost distribution.** Timestamp the end of
  `\begin{document}` (after the aux read) and each shipout, across the 106
  passing corpus docs, in one process each.
  *Decides:* if the preamble share median is ≥ 50 % and the body median is
  ≤ 150 ms, Tier B covers most papers and page snapshots can wait. Otherwise
  page snapshots are mandatory. It also gives per-page cost distributions,
  which set H3 targets per document class.
- **E2. Snapshot mechanism cost.** Two throwaway prototypes on 3–4 corpus docs.
  - (a) `fork()` at each shipout, with outputs redirected to memory. Measure
    fork latency, COW page growth per snapshot and resume-to-next-shipout
    latency. This is the "free completeness, near-zero capture" ceiling.
  - (b) A naive deep clone or in-memory DTO round-trip of `State` at each
    shipout. Measure ms and bytes, broken down by component (CsTable,
    meanings, nodes, fonts, hyph, PDF doc).
  *Decides:* fork-zygote vs in-process `Clone`, and which tables need chunked
  COW. My prior: `Clone` for the product (memory accounting, convergence
  equality, portability) and fork for the measurement. Fork-zygote is a
  legitimate Linux/macOS product option if (b) is much worse and Windows is out
  of scope.
- **E3. Exactness oracle at corpus scale.** Using the E2(a) prototype, restore
  every snapshot with *unchanged* source and continue; all must match
  byte-identically. Then make 5–10 random word edits per doc and resume from
  the newest valid snapshot, comparing against a clean run with the same aux.
  *Decides:* whether the read-set journal is complete. Any mismatch is a
  missing observation class. This is the general-correctness gate the V-series
  lacked.
- **E4. Convergence frequency.** For the same edits, digest the VM state
  (excluding consumed-line content) at the following boundaries of old and
  new runs. Record the pages until equality and the share of edits that never
  converge.
  *Decides:* whether Rank 6 is worth building, and how much structural sharing
  to invest in.
- **E5 (ordinary track).** Phase-time a kpse index cache prototype and a
  format-section lazy-load prototype on startup alone. Separately, measure a
  thread-offloaded compressor on 14493 with bytes unchanged.
  *Decides:* the order of the Rank 5 items.

---

## 6. Stop / defer

- **Stop** new versioned capsule profiles (V13+), new fresh-process resume
  optimizations and new per-profile ownership proofs. Freeze V2–V12 as
  reference and test fixtures. Once the daemon/journal path passes E3-style
  differential tests on the same fixtures, retire them from the support path.
- **V12:** a competent prototype. Its report shows serious negative testing
  and a pre-review blocker that was fixed. But it deepens the capped path:
  pre-first-shipout only, canonical-LF only, ~90 ms floor, no latency claim.
  Do not spend Sol HIGH review budget to merge it as support. Keep the branch
  and harvest its fixtures (hyperref two-output pass 2, the 28 refusal cases)
  as journal/differential tests. If you want it merged as an archival
  prototype, review it to a "private, no claim, no maintenance promise" bar.
- **Stop** interpreter micro-seam campaigns with < 2 % ceilings. Node
  access/clone (≤ 1–2 % long) is deferred.
- **Defer** physical-word (14505) compatibility, the 08149 comparer budget and
  further corpus breadth beyond regression protection. Keep the 106 passes
  green as the guard for every change above.
- **Defer** after-shipout DTO/PDF-transaction work. Whole-VM snapshots with
  an in-memory PDF document make it unnecessary.
- **Reduce process overhead** on exploratory work. Campaign-grade
  predeclaration and manifests are right for claims, but they have dominated
  the cost of small, low-ceiling experiments.

---

## 7. Architectural risks and compatibility tradeoffs

| Risk | Impact | Mitigation |
|---|---|---|
| Read-journal incompleteness (some observation not recorded) | Silent stale reuse; breaks exactness | E3 differential fuzzing on the corpus; journal every `Host`/kpse entry point by construction (single choke point); refuse reuse on any unknown observation kind |
| Snapshot memory (RSS 47–64 MB per VM today) | 30 naive snapshots ≈ 1.5–2 GB | Shared format baseline, chunked COW, LRU budget, coarser snapshots on long docs |
| `Clone` refactor touches many types; some runtime stores hold OS/lopdf resources | Engineering cost; risk of semantic drift | Virtualize the resources; derive `Clone` mechanically; run the corpus before/after; E2 decides which tables need sharing |
| Nondeterminism (`\pdfelapsedtime`, real time without SOURCE_DATE_EPOCH, random seeds) | Resume differs from clean run | Already state or environment; journal environment/time observations; pdfTeX itself is nondeterministic for elapsed time, so document the exception |
| Format redesign for startup changes token storage | Interacts with interpreter performance and snapshot sharing | Do the kpse cache and lazy sections first; redesign token storage only if E2/E5 both point to it |
| Faster deflate | PDF bytes change (allowed by PLAN; breaks hash-continuity reports) | User sign-off; gate-based continuity; or threading only |
| Preview ≠ final PDF bytes (display list or non-subset fonts) | A contract difference in the *preview* artifact only | State it explicitly. Final settle output keeps the full pdfTeX contract |
| Line-count-changing edits never converge exactly | Background work up to the end of the document | Acceptable: visible page first; the background completes asynchronously |
| Rc-based state is `!Send` | One document per thread | Fine for an editor; parallelism comes from the back end and background passes |

**Contract statement.** Everything in Ranks 2–4 and Rank 6 (exact form) keeps
the pinned pdfTeX contract for every *committed* output. The only deliberate
change is that interactive preview pages may come from a display list (exact
geometry) instead of the final subsetted PDF bytes, and that multi-pass
reference convergence settles in the background. Faster deflate is an optional,
PLAN-permitted byte change that needs explicit sign-off.

---

## 8. Suggested next three tasks

1. E1 + E2(a) + E3 (unchanged-source part) as one diagnostic slice: reversible
   hook, corpus-wide, about 1–2 days.
2. Session daemon + virtualized host I/O, Rank 2. Ordinary-mode corpus
   regression must stay green.
3. In parallel, low risk: the kpse index cache (E5 → Rank 5.1), giving the
   first startup win for ordinary compiles.

Decision gate after task 1: choose fork-zygote vs `Clone`, and preamble-only
vs page-granular for the first editor milestone, based on E1/E2 numbers rather
than on this report's priors.
