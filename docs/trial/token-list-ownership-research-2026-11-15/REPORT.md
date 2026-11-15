# Token-list construction ownership: call-site map and one narrow reuse seam

Read-only research.  No production, test, script, bench, Cargo or vendor change
is retained.  One temporary instrumented build, one constructor/call-site
histogram run on each real paper, and one safe-Rust representative
construction/clone/read/drop probe.  No engine timing campaign, full suite,
corpus run, format build, PR to `main`/trial or representation change.

## Recommendation in one paragraph

Do **not** change `TokenList`'s representation.  `Rc<Vec<Token>>` saves the
`new(Vec)` copy but adds an allocation to every `from_slice` argument and a
second indirection to every token-list read; the measured probe shows it loses
on construction+read+drop.  A hybrid enum keeps the 16-byte handle (measured)
but also loses once clone/read/drop and retained capacity are counted, while
adding variant identity/serde complexity.  The only worthwhile measured seam
is narrower: **reuse the temporary `scan_toks` buffer at the two owning
assignment sites** (`assign_def`, `assign_toks`).  On arXiv:2611.14493 that
removes about **683k-690k Vec growth/reallocation events and 45.8 MB of
reallocation copy**, with at most ~84 KB retained buffer and no token-list,
identity, snapshot or read-path change.  Estimated ceiling is **1.2-2.0 % on
2611.14493 and 0.4-0.7 % on 02010**, so the next engine experiment must be
strictly predeclared and may legitimately stop below 1.5 %.

## Launch, scope and pins

* First shell `date -u` was `2026-11-15T08:30Z` Sunday, inside the paid window.
  The manager-bound pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` is
  enabled/bound to manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`; next pause
  `2026-11-16T00:55:00Z` is the hard stop.  No pricing-window bypass.
* Prepared feature checkout at `7ede41cbb50f1b8de5d2a52af78502f7d947c93d`,
  branch `t3/token-list-ownership-research`.  Production source is the
  reviewed `343260f4` / source `c25ecb10` tree; `git diff 343260f4 HEAD --
  crates scripts bench Cargo.toml Cargo.lock vendor .cargo` was empty before
  and after this task.  `MANAGER-NOTES.md` and `PLAN.md` are unchanged.
* Current reviewed facts remain: full 581/0/66, schema 33, format
  `a527f09a…`, ordinary binary `31ba0903…`, corpus 106 verified passes plus
  accepted 14505 FAIL and 08149 NO VERDICT.  Long-layout and font-six work
  are untouched.
* Budget 35-55 min, cap 70.  Work completed inside the budget; no timed sample
  or broad suite was taken.

## Method and validation

The retained complete counters in
`docs/trial/performance-reviewed-current-2026-11-15/` have exact totals but
not per-call-site detail.  Temporary instrumentation therefore added
`#[track_caller]` call-site/length/capacity recording to
`TokenList::new`/`from_slice` and to `back_list`, plus a one-shot size probe.
The patch is [instrumentation/tl-site-histogram.patch](instrumentation/tl-site-histogram.patch);
the binary was built once in the inactive canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target` with
`CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`; no other target was made.
It was never timed.

The source was restored afterwards (`git status` clean; `git apply --check`
passes on the patch), and the recorded site totals reproduce the retained
counters **exactly**:

| Case | `new` calls/tokens | `from_slice` calls/tokens | `back_list` calls/tokens |
|---|---:|---:|---:|
| 2611.14493 | 687,936 / 12,854,811 | 1,660,689 / 15,675,050 | 181,353 / 1,562,382 |
| 2401.02010 | 249,823 / 3,336,386 | 578,811 / 5,521,186 | 76,714 / 487,990 |

All runs exited 0 with no `!` log line and the expected 10/27 pages.  Raw
per-site records are in [raw/](raw/); `derive_counts.py` turns the length
histograms into allocation/copy bounds.  The histogram adds recording overhead
and is **not** a timing source.

Measured sizes (`raw/tlsize.txt`): `Token` 4 B, current `TokenList` 16 B,
`Rc<Vec<Token>>` 8 B, hybrid enum **16 B** (contrary to the naive expectation
that it would enlarge every handle), `Payload` 24 B, `Meaning` 32 B,
`InputState` 80 B.

## Exact ownership map

`TokenList` is `Rc<[Token]>`.  `new(Vec)` allocates one `Rc` payload and copies
the Vec's tokens into it, then frees the Vec.  `from_slice(&[Token])`
allocates one `Rc` payload and copies the borrowed slice.  Both create a
fresh address per call, so independently created equal lists are never
`ptr_eq`; `TokenCapture` keys on the `Rc` data address and keeps handles alive;
the format wire writes each table list once as a token sequence and restores
one handle per table entry.

The measured constructor sites split cleanly:

| Site | Kind | Calls | Tokens | Lifetime / owner |
|---|---|---:|---:|---|
| `expand.rs:25` (`macro_argument`, brace stripped) | `from_slice` | 833,941 | 11,972,851 | argument list copied out of reusable `temp_head`; handles moved to `param_stack`, cloned into input levels |
| `expand.rs:30` (`macro_argument`, whole) | `from_slice` | 826,748 | 3,702,199 | same |
| `assign.rs:133` (`assign_def`) |`new` | 240,255 | 7,928,572 | `scan_toks` owning Vec → `Payload::Macro` in eqtb; persistent until redefined |
| `assign.rs:744` (`\toks` assignment) | `new` | 41,281 | 737,216 | `scan_toks` owning Vec → toks register/param; persistent |
| `expand.rs:175` (`scan_general_text`, `\unexpanded`) | `new` | 80,242 | 1,262,841 | local Vec → transient input list |
| `scan.rs:986` (`the_toks`, `\detokenize`) | `new` | 35,938 | 529,031 | `str_toks` Vec → transient |
| `scan.rs:1015` (`the_toks`, ordinary string) | `new` | 26,244 | 48,748 | `str_toks` Vec → transient |
| `expand.rs:490` (`\noexpand`) | `new` | 35,353 | 70,706 | two-token local Vec → input level |
| `TokenTable::deserialize` (function.rs) | `new` | 19,378 | 374,693 | one-time format load (`map(TokenList::new)` at `ids.rs:110`); fixed cost |
| `pdfext` escape/action/attr sites | `new` | small | small | transient or PDF metadata |
| `scan.rs:258` (`back_list`) | `new` | 181,353 | 1,562,382 | caller Vec → `BACKED_UP` input list |

The `back_list` total splits into 87,959 calls from `conv_toks`' owned
`str_toks` Vec, 60,638 from `ins_the_toks` (`the_toks().as_slice().to_vec()`),
19,842 from `\expanded`'s owning `scan_toks` Vec, 6,008 from `assign.rs:917`,
4,853 from `conv_toks`' `string_tokens(...).as_slice().to_vec()`, and 2,053
from a failed `scan_keyword`.  The two `as_slice().to_vec()` sites therefore
copy twice (Vec then Rc): 65,491 calls / 626,480 tokens on 2611.14493.  That is
a real but small separate seam (~131k allocations, ~5 MB copies).

Length/capacity shape matters:

* Macro-definition bodies have **no empty** lists, 12,135 one-token, 33,450
  two-token, 40,069 three/four-token, then a long tail up to 20,915; final Vec
  capacity is 11,473,504 slots (45.9 MB) for 7,928,572 tokens (31.7 MB), i.e.
  **14.18 MB of capacity slack**.  The `\toks` site adds 348,507 slack slots.
* Macro arguments include 59,362 empty and 143,962 one-token brace-stripped
  arguments; their `from_slice` source is the reusable `temp_head`, so they
  have zero capacity slack and must be copied once.
* The 99,977-token argument maximum is one outlier; normal arguments are
  short.  Small lists dominate call count at both owning and borrowed sites.
* Format-loaded lists are fixed 19,378 / 374,693 tokens on every run and
  should stay on the slice path.

## Representation alternatives: rejected

### Global `Rc<Vec<Token>>`

It removes the `new(Vec)` token copy (51.4 MB on 2611.14493) and shrinks the
handle to 8 B, but `from_slice` would then allocate a `Vec` *and* an `Rc` box
and still copy: +1,660,689 allocations on 2611.14493, exactly at the path the
reviewed macro-argument change optimized.  Reads also gain an indirection:
there are 48.95 M token-list entries on 2611.14493 and 15.56 M on 02010.

Representative safe-Rust probe ([microbench/token_list_repr.rs](microbench/token_list_repr.rs),
measured length histograms, three fresh-process runs, all safe std only):

| Workload | Phase | current `Rc<[Token]>` | global `Rc<Vec>` | hybrid enum |
|---|---|---:|---:|---:|
| def bodies, 240,255 lists / 7.93 M tokens | construct | 33.07 ms | 29.04 ms | 30.88 ms |
| | read | 2.53 ms | 3.54 ms | 3.90 ms |
| | clone | 2.22 ms | 2.09 ms | 2.46 ms |
| | drop | 7.16 ms | 12.30 ms | 12.52 ms |
| `\toks`, 41,281 / 0.74 M | construct+drop | 3.91 ms | 4.12 ms | 4.13 ms |
| macro args, 1,660,689 / 16.67 M | construct | 50.85 ms | 77.96 ms | 36.94 ms* |
| | read | 7.15 ms | 10.62 ms | 7.37 ms |
| | drop | 37.46 ms | 69.74 ms | 32.94 ms* |

\*The hybrid slice variant allocates exactly like the current one; the apparent
construct/drop difference is allocator/order state in a probe that runs after
the `Rc<Vec>` pass.  It is not claimed as a hybrid win.  The global variant's
loss is unambiguous: it adds the allocation on the dominant argument path and
raises read/drop cost.

Conclusion: global `Rc<Vec>` is analytically and empirically negative.  It
would likely undo the reviewed macro-argument gain.

### Hybrid enum (slice for borrowed, Vec for owned)

The measured handle is still 16 B, so `Payload` (24 B), `Meaning` (32 B) and
`InputState` (80 B) do **not** grow.  `from_slice` can stay on the slice
variant, so the avoided copy is the 51.4 MB `new` path.  But:

* The probe's owned-def lifecycle is still slower: construct saves ~2.2 ms but
  read costs +1.4 ms and drop +5.3 ms; `\toks` is slightly worse.
* Retaining the Vec keeps the measured 14.18 MB def-body capacity slack (plus
  1.39 MB at `\toks`) live; 2611.14493 peak RSS is already 64.5 MB vs
  pdfTeX's 41.8 MB, and the predeclared construction direction allows only
  +10 %.
* Every read pays a variant test (or a hoisted slice extraction), and every
  clone/drop/`ptr_eq`/`PartialEq`/capture key needs variant-aware handling.
  Deserialization must canonicalise to one variant or the format would make
  every loaded macro body use the slower Vec read.
* Independently created equal lists and shared clones can be preserved, but
  the format identity/capture logic and macro-alias snapshots would need new
  tests.  This is not a narrow slice, and the probe does not show a win.

Conclusion: reject the hybrid for this next experiment.  These two rejected
alternatives are the only representation changes worth naming.

## Chosen narrow seam: reusable `scan_toks` buffer at assignment sites

**Exact source seam.**  `crates/lrs-vm/src/scan.rs::scan_toks` (entry/exit
ownership) plus `crates/lrs-vm/src/assign.rs::assign_def` (line ~132) and
`assign_toks` (line ~732).  Add a `scan_toks_with(work: Vec<Token>)` entry
path (or an equivalent private helper) that, after taking the saved outer
`scan_toks_head`, installs a cleared `work` buffer as the scan buffer.  The
normal exits already return that buffer; the caller builds
`TokenList::from_slice(&list)` and stores the buffer back in a runtime-only
`Vm` spare field.  `assign_def` and the non-output `assign_toks` branch switch
to this path.  The existing `scan_toks` remains a `Vec::new()` wrapper, and
`scan_toks_head`'s diagnostic/checkpoint meaning is unchanged.

**Saved work (measured).**

| Case | Calls | Tokens | Vec growth events | Reallocation copy | Future Rc copy (unchanged) |
|---|---:|---:|---:|---:|---:|
| 2611.14493 | 281,536 | 8,665,788 | **683k-690k** | **45.81 MB** | 34.70 MB |
| 2401.02010 | 67,554 | 1,740,815 | **140k-141k** | **8.81 MB** | 6.96 MB |

The growth count assumes the measured `Vec` behaviour (first capacity 4 for a
4-byte token, doubling); wide length buckets make it a range.  The
reallocation-copy figure is the sum of old capacities over growths, i.e. bytes
copied inside `Vec`, not allocator-request totals.  The final `Rc` copy and
all token bytes remain; this is an allocation/reallocation saving, not a new
token representation.

**Countervailing costs / risks.**

* One retained `Vec` per VM: at most the largest measured body, 20,915 tokens
  = **83.7 KB** on 2611.14493 and 8.8 KB on 02010 (capacity may be up to the
  doubling rounded size, so keep the bound conservative: < 128 KB).  Peak RSS
  impact is far below the 10 % gate.
* No `TokenList` API, handle size, `ptr_eq`, capture key, wire format or token
  order changes.  Independently created equal lists and shared clones behave
  exactly as today.
* Nested scans and every error exit must preserve the existing save/restore
  semantics; on the rare early-error exits the working buffer may be dropped
  (one lost allocation, no semantic effect), because the returned list must
  remain empty.  Add focused nested/`\def`/missing-brace/runaway/checkpoint
  checks.
* The gain depends on allocator/realloc behaviour; if realloc extends in
  place, less than the capacity count suggests.  That is why an engine
  experiment, not this microbench, is the gate.

**Estimated ceiling.**  The representative probe's reused-buffer construction
is 12.88 ms vs 33.07 ms for the def workload and 1.10 ms vs 3.41 ms for
`\toks`: 22.50 ms of 929.4 ms 2611.14493 wall = 2.42 % in a tight construction
loop.  Discounting for engine allocation/cache behaviour and the unchanged Rc
copy, the realistic range is **1.2-2.0 % on 2611.14493**, **0.4-0.7 % on
02010** and well under 0.2 % on long/controls.  This is a ceiling, not a
promise.

## Strict predeclared next experiment

1. Build one candidate from the current reviewed base; keep the ordinary
   frozen binary untouched.  No representation, schema, public API, dependency
   or unsafe change.
2. Instrument the assignment-scan site in a separate diagnostic binary and
   verify on 2611.14493/02010 that assignment `Vec` growth events fall by at
   least 600k/125k and that all emitted token sequences are unchanged.  If the
   counter shows less, stop before timing.
3. Correctness first: exact trace/oracle fixtures including nested
   definitions, `\toks`, `\output` brace wrapping, missing-right-brace,
   runaway and checkpoint-mid-scan refusal; then the representative strict
   PDF/aux/status gates (hello 1/1, long 55/55, gx 1/1, 2611.14493 10/10,
   02010 27/27) and the full native suite.  Any difference stops the slice.
4. Matched fresh-process n=7, CPU 3, warm cache, same fail-closed guards,
   alternating engine order, rows 2611.14493, 02010, startup, `\csname`,
   `\ifx`, hello, long, gx.
5. **Accept only if**: 2611.14493 paired median ≤ **0.985** (≥1.5 % faster),
   02010 paired median ≤ **0.995** (≥0.5 % faster), no control row more than
   1.5 % slower, peak RSS increase ≤10 %, and every correctness gate exact.
6. **Stop** if 2611.14493 is >0.985, if 02010 is >0.995, if any gate fails, or
   if the allocation counter does not show the expected drop.  Do not retry,
   discard bins or move the threshold.  A stop is a valid result; do not fall
   back to a representation change to rescue it.

## Ranked fallback if the manager declines this experiment

1. **Direct `begin_token_list` for already-owned lists** at
   `scan.rs::ins_the_toks` and the `conv_toks` string branch: 65,491 calls /
   626,480 tokens on 2611.14493 currently do `as_slice().to_vec()` and then a
   second `Rc` copy.  Reusing the existing `TokenList` handle removes both
   copies and ~131k allocations, ceiling ~0.2-0.4 %.  It is simpler but below
   the 1.5 % construction threshold.
2. **Long-layout node access/clone** (prior Direction 3), unchanged.

Global/hybrid `TokenList` representations are not fallbacks; they are rejected
for this slice.

## Limits

One machine, one pinned CPU, warm cache, one instrumented diagnostic build and
one real-paper pass per case.  Histograms are exact for their definitions but
carry instrumentation overhead and are not wall-time attribution.  The
microbenchmark is a synthetic safe-Rust construction/clone/read/drop probe
derived from measured length histograms, not the engine; its absolute
nanoseconds are not engine percentages.  No engine timing, full suite, corpus
campaign, format rebuild, checkpoint benchmark or absolute-performance claim
was made.  No production source, test, `MANAGER-NOTES.md` or `PLAN.md` was
changed.

## Artifacts and reproduction

Committed here: this report, [SOURCE-CONTRACT.md](SOURCE-CONTRACT.md),
[REPRO.md](REPRO.md), [commands.sh](commands.sh),
[run_tl_site_histogram.py](run_tl_site_histogram.py),
[derive_counts.py](derive_counts.py), [raw/](raw/), [microbench/](microbench/),
[instrumentation/](instrumentation/) and a self-excluding `MANIFEST.sha256`
verified from a fresh `git archive`.  The instrumented binary is preserved
outside Git at
`~/.cache/latex-rs-token-list-ownership-2026-11-15/bin/lrs-vm-tl-site-counter`
(SHA-256 `66bec21d…`).  The canonical target's last `release/lrs-vm` is that
diagnostic binary, not a production or timed artifact.
