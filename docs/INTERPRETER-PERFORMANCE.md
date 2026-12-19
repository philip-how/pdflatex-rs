# Interpreter performance on arXiv 2401.02010

Baseline is origin/master at `e6f46b2b`. The paper has 27 pages. The CPU profile aggregates 80 fresh processes pinned to CPU 2, using a retained LaTeX format and deleting generated files between runs. A monotonic timestamp on each SIGPROF sample aligns its leaf program counter with phase markers. The body starts immediately after `\begin{document}` completes. Nested file lookup, font work, and PDF generation are counted separately. Leaf samples include inlined work.

| Function | Preamble samples | Body samples | Work |
| --- | ---: | ---: | --- |
| `macro_call` | 21.05% | 16.22% | Parameter matching, brace groups, argument copies, token list handle and input frame management |
| `get_token` | 10.75% | 7.18% | Fetch and decode tokens, look up control sequence meanings, reassemble the current token |
| `get_x_token` | 8.45% | 11.18% | Fetch/decode and dispatch expansions until a non-expandable command |
| `get_next_slow` | 6.80% | 5.29% | Restart through exhausted frames, file scanning and exceptional tokens |
| `copy_node_list` | | 5.62% | Recursively duplicate boxes and their lists |
| `get_next` | 3.02% | 4.55% | Fetch and decode without packing a new token |
| `get_next_from_file` | 3.68% | | Lex input bytes using category codes and intern names |
| `pass_text` | 3.33% | 3.54% | Walk tokens in skipped branches, checking nesting and special tokens |
| `flush_node_list` | | 3.47% | Recursively release nodes and return slots to the free list |
| `scan_toks_with` | 2.94% | 3.43% | Scan balanced token lists and replacement text |
| `finish_non_cs_token_slow` | 3.15% | 2.21% | Handle parameter references and exceptional character tokens |
| Control sequence hash lookup | 3.04% | 1.11% | Hash the name bytes and probe the name table |

Preamble median was 67.891 ms (5,468 samples). Body median was 130.089 ms (10,477 samples). Both phases spent more sampled CPU time scanning and expanding tokens than looking names up. The ordinary scanner already uses packed tokens and inline one-token backup. Allocator entry points accounted for 2.38% of preamble samples and 1.56% of body samples (malloc and free). Refcount traffic and bounds checks are inlined, so the leaf profile does not assign them separate percentages. The line-break loop accounted for 1.12% of body samples and the main command dispatcher for 0.94%.

Instruction samples in the macro path cluster around the first-token test and the balanced-group scan. The former follows the meaning and its reference-counted token list before it can test the marker. The token getters spend samples loading the input frame, selecting its source, and reading the compact meaning table. In the box-copy loop the hottest instructions move the node record through stack and arena storage.

Phase markers and the SIGPROF collector were adapted from the cold-profile harness. Raw samples, build and run scripts, and timing CSVs are in `.tools/interpreter-profile` in the implementation worktree.

## Measured changes

Subsequent experiments used `6cbbc0d5` as the baseline with the same schema-34 LaTeX format for both engines. Each row compares the change with the preceding retained engine build. Timed processes alternated execution order on CPU 2 after four warm-up pairs. The page cache was warm and generated files were removed between runs. The percentage is the median of the candidate-to-comparison time ratios for the individual pairs.

| Change | Pairs per input | Paper candidate / previous | Paper paired change | Article candidate / previous | Article paired change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reuse the original packed token when the scanner can return it unchanged (`7df0116c`) | 30 | 242.665 / 249.964 ms | −2.81% | 24.911 / 25.332 ms | −1.66% |
| Copy glyph, kern and common glue fields directly (`e4c016ce`) | 24 | 240.260 / 242.878 ms | −1.06% | 25.006 / 24.961 ms | +0.23% |
| Consume literal name spans in `\csname` and `\ifcsname` (`a797157b`) | 24 | 238.286 / 240.716 ms | −1.09% | 24.757 / 24.908 ms | −0.64% |

| Visit child lists directly before freeing nodes (`ec962d9c`) | 24 | 236.833 / 238.232 ms | −0.52% | 24.720 / 24.823 ms | −0.36% |

The production callers of `copy_node_list` implement TeX's `\copy`, `\unhcopy`, and `\unvcopy`. Node allocation and recursive copy order are preserved. The sampled copy work includes temporary node-record moves and the generic clone dispatch for simple leaf types. The packed-token scanner avoids reconstructing a token from the VM's three current-token fields after normal reads. The name scanner reads runs of literal bytes and leaves each expansion or other token type to the ordinary scanner.

The zero-parameter macro split was effectively neutral (+0.21% paper, −0.09% article, schema 33). Batching braced macro argument copies (+0.78%, +0.79%) and eliminating the duplicate restart decoder (+2.41%, +1.44%) were slower. Caching the zero-parameter marker in the fast meaning was neutral on the paper (−0.13%, −0.61%). Outlining macro diagnostics was also neutral (−0.07%, −0.17%). These experiments were dropped.

## Final compile times

Each comparison used 30 alternating fresh-process pairs. Both native engines used schema 34 for the comparison with merged master. The original master at `e6f46b2b` used the retained schema-33 format. The pdfTeX reference was TeX Live 2026, pdfTeX 1.40.29.

| Comparison | Paper candidate / comparison | Paper paired change | Article candidate / comparison | Article paired change |
| --- | ---: | ---: | ---: | ---: |
| Merged master `6cbbc0d5` | 236.495 / 249.531 ms | −5.25% | 24.768 / 25.345 ms | −2.20% |
| Original master `e6f46b2b` | 236.744 / 256.611 ms | −7.76% | 24.768 / 32.692 ms | −24.21% |
| pdfTeX | 236.727 / 283.757 ms | −16.51% | 24.726 / 57.453 ms | −56.97% |

The candidate produced byte-identical PDFs to merged master for both benchmark inputs. Both also matched pdfTeX on media boxes, normalized drawing streams, and 144 DPI raster output. The interpreter changes fell short of the 20% paper target.

## Correctness

- The trace oracle passed all 346 gated fixtures. One ungated trace, `15-page-tracingoutput`, has the same normalized log on merged master and the candidate.
- The format reload test matched the INITEX transcript for all 339 eligible fixtures. The format suite passed 25 regular and two installed-format tests.
- All 274 PDF shipout cases and 13 installed-LaTeX PDF parity cases passed.
- All 11 compatibility papers had byte-identical native PDFs after two passes. They matched the retained pdfTeX references on media boxes, normalized drawing streams, and 144 DPI rasters across 198 pages.

## Further opportunities

1. Reduce macro argument copying and token-list ownership traffic. A representation that retains immutable argument spans could avoid copies when a whole argument already lives in one list. Measure frame pushes, reference counts and copied tokens by source before changing lifetimes.
2. Reduce the cost of selecting a source and moving through exhausted frames in the scanner. Profile how often the scanner crosses list boundaries before changing the input frame layout. The tested restart refactor was slower.
3. Improve node-arena density for common leaf types. The production copies are required by TeX. The profile suggests measuring bytes moved and cache misses in the arena before changing its representation.

## Follow-up from `41074fdb`

Both engines used the same schema-34 LaTeX format. Each change was timed with 24 alternating fresh-process pairs on CPU 2 after four warm-up pairs. A negative percentage means the candidate took less time. Percentages use the median of the within-pair time ratios.

| Change | Paper candidate / previous | Paired change | Article candidate / previous | Paired change |
| --- | ---: | ---: | ---: | ---: |
| Retire exhausted backup and parameter frames directly in the scanner (`6918d7ef`) | 236.469 / 237.586 ms | −0.31% | 24.736 / 25.028 ms | −1.09% |
| Reuse a consumed inline backup when it is the only level to unwind (`4f9e70c9`) | 235.669 / 237.418 ms | −0.45% | 24.685 / 24.705 ms | −0.05% |

Frame retirement is restricted to inline backups and parameter levels that own no macro arguments and no alignment templates. Backup reuse preserves the inherited file context and the brace adjustment. The old top frame is still visible until TeX would pop it.

| Rejected change | Paper candidate / previous | Paired change | Article candidate / previous | Paired change |
| --- | ---: | ---: | ---: | ---: |
| Retain a reference-counted window into the original list (`a86e16ca`) | 250.200 / 237.146 ms | +5.70% | 25.607 / 25.017 ms | +2.17% |
| Recycle any final exhausted token-list frame (`74a0ce9d`) | 240.176 / 237.026 ms | +1.28% | 25.031 / 25.005 ms | +0.33% |
| Share parameter arena spans in braced forwarding (`927f3a80`) | 239.164 / 237.138 ms | +0.87% | 24.835 / 24.981 ms | −0.64% |
| Transfer the argument through an exact tail call, checked on macro entry (`ddc061f0`) | 238.011 / 236.676 ms | +0.48% | 24.612 / 24.640 ms | −0.11% |
| Transfer the argument after the group scanner encounters the parameter token (`ee9fdca1`) | 241.394 / 240.079 ms | +0.42% | 24.935 / 24.916 ms | −0.03% |

The last row is a repeat after a concurrent Rust build affected the first campaign. The alternate argument representations all increased the paper’s compile time, so the follow-up retains the two input-frame changes.

The final candidate used 30 alternating fresh-process pairs per comparison.

| Comparison | Paper candidate / comparison | Paired change | Article candidate / comparison | Paired change |
| --- | ---: | ---: | ---: | ---: |
| Master `41074fdb` | 235.677 / 236.756 ms | −0.57% | 25.029 / 25.268 ms | −1.19% |
| pdfTeX 1.40.29 | 235.538 / 283.618 ms | −16.95% | 25.001 / 57.865 ms | −56.86% |

Both benchmark PDFs were byte-identical to master and passed the pdfTeX PDF checks. Raw benchmark samples and gate logs are in `.tools/macro-arguments` in the implementation worktree.

The follow-up passed 346 gated traces, 339 format-reload comparisons, 27 format tests, 274 PDF shipout cases, 13 installed-LaTeX PDF parity tests, and 32 expansion, input, and node unit tests. The candidate and master produce the same normalized log for the one ungated trace mismatch. All 11 compatibility papers produced byte-identical native PDFs and matched the retained pdfTeX references on page boxes, normalized streams, and 144 DPI rasters across 198 pages.

## Node layout and interpreter probes from `ea217dc4`

Each row uses 24 alternating fresh-process pairs on CPU 2 after four warm-up
pairs, with a warm page cache and the same schema-34 LaTeX format. Generated
files were removed before each process. Candidate and comparison columns give
medians in milliseconds. The percentage is the median of the within-pair time
ratios. Negative percentages favor the candidate.

| Probe | Compared with | Paper candidate / comparison | Paper paired change | Article candidate / comparison | Article paired change | Decision on `ea217dc4` |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Box `UnsetNode`, `NoadNode` and `PdfWhatsit` (`601eb63d`) | `ea217dc4` | 240.028 / 241.579 | −0.38% | 25.280 / 25.477 | −1.02% | Keep |
| Repeat the 56-byte node layout | `ea217dc4` | 237.272 / 238.434 | −0.56% | 24.741 / 24.943 | −0.73% | Confirmed |
| Also box horizontal and vertical box records and insertion split-top glue (`4507fb76`) | 56-byte layout | 237.313 / 235.798 | +0.58% | 24.701 / 24.727 | −0.30% | Drop |
| Read macro parameter references in the fast scanner (`82debf63`) | 56-byte layout | 236.139 / 237.554 | −0.72% | 24.588 / 24.706 | −0.58% | Keep |
| Reuse character and ligature-stack scratch buffers (`ba9ad177`) | Fast parameter scanner | 239.550 / 237.845 | +0.61% | 25.189 / 25.102 | +0.32% | Drop |
| Statically dispatch conditional, noexpand and expandafter primitives and skip safe scanner-state saves (`5bbd6065`) | Fast parameter scanner | 238.325 / 234.319 | +1.64% | 24.863 / 24.527 | +1.44% | Drop |
| Expand consecutive `\expandafter` commands iteratively (`29d8d228`) | Fast parameter scanner | 237.258 / 237.325 | −0.22% | 28.479 / 28.595 | −0.67% | Repeated |
| Repeat iterative `\expandafter` | Fast parameter scanner | 234.951 / 234.483 | +0.20% | 24.636 / 24.637 | −0.22% | Drop |

On x86-64, `size_of::<Option<NodeSlot>>()` was 112, 56 and 48 bytes
in the original and the two prototypes, respectively. The runtime
`Node` shrank from 104 to 48 bytes in the first prototype.
The boxed payloads are reconstructed from the same format records
on load. The parameter scanner pushes the existing parameter span
and continues reading in the same call. It preserves the original
stack handling on exhausted macro bodies, alignment templates and
exceptional tokens.

The static dispatch row uses the repeat after a concurrent PDF test run
inflated the first campaign's run times. Iteration used four inline slots
for postponed tokens with overflow storage for longer runs. Its repeat
found no clear win. The nested-conditional and nine-token spill traces
matched the preceding engine.

### Timing recheck after the upstream merge

The final timing reference was a fresh build of `881a5da7`, which includes
the font loading, Type 1 subsetting and PDF writer changes. Each row
again compares 24 alternating fresh-process pairs per input, with the
same format and CPU affinity. The three recheck rows wait for Rust
builds to finish and repeat pairs affected by CPU contention.

| Candidate vs. `881a5da7` | Paper candidate / baseline | Paper paired change | Article candidate / baseline | Article paired change |
| --- | ---: | ---: | ---: | ---: |
| Both provisional changes, initial post-merge comparison | 253.623 / 250.908 ms | +0.35% | 29.777 / 29.702 ms | +0.44% |
| Both provisional changes, quiet repeat | 230.790 / 229.906 ms | +0.32% | 23.682 / 23.842 ms | −0.72% |
| 56-byte node slots alone | 235.114 / 234.106 ms | −0.12% | 24.384 / 24.519 ms | −0.49% |
| Fast parameter scanner alone | 247.130 / 244.334 ms | +0.78% | 30.327 / 29.884 ms | −0.24% |

The node layout's individual timings were inconclusive on both inputs.
The parameter scanner alone slowed the paper, and the combined build
also slowed it in both comparisons. The final branch reverts both
provisional changes. The working tree's production sources match
`881a5da7`.

### Macro shape census

The counter build used `ea217dc4` and the same schema-34 format. It compiled
2401.02010 from clean generated files and 2611.14493 with the prepared ACM
source, bibliography and warm auxiliary files. The two output PDFs were
byte-identical to the uninstrumented engine's 27- and 10-page PDFs. The
temporary instrumentation is on `t3/probe-interpreter-macro-shapes` at
`e4bca538`.

A call is attributed to the control sequence and its definition shape at
entry. `Empty` and `SingleToken` take no parameters. `Gobble(n)` discards
`n` undelimited arguments and `Select(n)` expands to just one of them.
`Undelimited(n)` includes the remaining macros with `n` undelimited
parameters, including zero. A conditional selector has a leading
conditional and a balanced outer `\if...\else...\fi` whose two branches
end in opposite `\expandafter\@firstoftwo` and
`\expandafter\@secondoftwo` selectors. Classification uses the current
command meanings at macro entry.

Source reads count the replacement and substituted parameter tokens
consumed from a macro's input frames. The denominator includes all tokens
consumed from lists, inline backups and parameter frames, including the
bulk scans for arguments, token assignments, skipped branches and control
sequence names. Argument scan reads count the same underlying stream from
the receiving macro's point of view. The two read shares can overlap.

| Shape | 2401.02010 calls | Source reads | Argument scan reads | 2611.14493 calls | Source reads | Argument scan reads |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Empty | 31,637 (5.34%) | 0 | 0 | 39,245 (2.82%) | 0 | 0 |
| SingleToken | 39,803 (6.72%) | 39,803 (0.26%) | 0 | 47,852 (3.44%) | 47,852 (0.11%) | 0 |
| Gobble | 29,747 (5.02%) | 0 | 404,662 (2.67%) | 54,442 (3.91%) | 0 | 975,742 (2.16%) |
| Select | 43,452 (7.34%) | 792,181 (5.23%) | 1,524,344 (10.07%) | 96,550 (6.94%) | 2,496,532 (5.53%) | 4,441,016 (9.83%) |
| Undelimited | 376,334 (63.57%) | 11,115,566 (73.42%) | 3,137,796 (20.73%) | 901,470 (64.81%) | 29,475,755 (65.27%) | 7,110,224 (15.74%) |
| Conditional selector | 1,501 (0.25%) | 68,055 (0.45%) | 9,533 (0.06%) | 15,945 (1.15%) | 381,749 (0.85%) | 116,174 (0.26%) |
| Other | 69,508 (11.74%) | 2,125,118 (14.04%) | 1,635,925 (10.81%) | 235,336 (16.92%) | 9,879,204 (21.88%) | 5,606,144 (12.41%) |
| **Requested shapes** | **522,474 (88.26%)** | **12,015,605 (79.37%)** | **5,076,335 (33.53%)** | **1,155,504 (83.08%)** | **32,401,888 (71.75%)** | **12,643,156 (28.00%)** |

The first paper made 591,982 calls to 3,625 distinct control sequences and
consumed 15,139,597 tokens from input lists. The second made 1,390,840
calls to 7,000 distinct control sequences and consumed 45,159,874 such tokens.
`Undelimited(0)` contributed 174,518 calls and 3,238,829 source reads on the
first paper and 411,727 calls and 10,806,644 source reads on the second.
`Gobble(1)` and `Select(2)` were the most common arities in their
respective classes on both inputs. `\use_none:n` led the call counts on
2401.02010 with 18,095 calls, and `\iterate` led on 2611.14493 with
35,915 calls. The per-macro TSVs and per-arity counts are in
`.tools/interpreter-probes` in the implementation worktree.

<details>
<summary>Counts by arity</summary>

Each pair of counts is 2401.02010 / 2611.14493.

| Arity | Gobble calls | Select calls | Select source reads | Undelimited calls | Undelimited source reads |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 / 0 | 0 / 0 | 0 / 0 | 174,518 / 411,727 | 3,238,829 / 10,806,644 |
| 1 | 22,305 / 43,210 | 6,505 / 14,518 | 213,038 / 467,060 | 115,223 / 236,991 | 3,705,988 / 7,509,199 |
| 2 | 6,660 / 6,961 | 34,687 / 78,510 | 558,029 / 1,842,283 | 55,895 / 166,678 | 2,231,939 / 6,128,840 |
| 3 | 336 / 3,749 | 2,097 / 2,693 | 20,344 / 183,367 | 19,827 / 65,264 | 826,519 / 3,489,681 |
| 4 | 412 / 217 | 163 / 738 | 770 / 3,636 | 5,237 / 14,910 | 425,044 / 1,119,540 |
| 5 | 0 / 0 | 0 / 91 | 0 / 186 | 2,676 / 2,975 | 343,597 / 307,939 |
| 6 | 3 / 25 | 0 / 0 | 0 / 0 | 1,837 / 892 | 202,098 / 61,271 |
| 7 | 30 / 262 | 0 / 0 | 0 / 0 | 221 / 364 | 93,279 / 21,940 |
| 8 | 1 / 1 | 0 / 0 | 0 / 0 | 239 / 351 | 24,293 / 5,531 |
| 9 | 0 / 17 | 0 / 0 | 0 / 0 | 661 / 1,318 | 23,980 / 25,170 |

</details>

### Correctness gates

The combined provisional build and the final branch each passed all 346
gated trace fixtures, 339 format-reload comparisons, 27 format tests,
274 PDF shipout tests, 13 installed-LaTeX PDF parity tests, and 32
expansion, input and node unit tests. The existing ungated
`15-page-tracingoutput` mismatch reproduced identically on the final
branch and `881a5da7`.

Each build produced byte-identical PDFs to `881a5da7` on all 11
compatibility papers after two passes. All 198 pages matched the
retained pdfTeX references on media boxes, normalized streams and
144 DPI rasters. The final branch also matched both benchmark PDFs
byte for byte and passed their pdfTeX checks. The independently
built release executables for the final branch and `881a5da7` were
byte-identical.

Raw timing pairs, per-macro counts, build commands and gate logs are
in `.tools/interpreter-probes` in the implementation worktree.

## Distribution build with PGO

All three builds use the engine source from `881a5da7`, Rust 1.99.1 and
LLVM 23.1.1. The PGO build trains on two passes of the five texbench smoke
fixtures, the Beamer/PGF transparency fixture, Ricci, and BERT. The arXiv
2401.02010 paper and the one-page Hello World article are held out for timing.
The script keeps each merged profile under `pgo/profiles/` by SHA-256 because
repeated training can produce slightly different counters. This run used
`77a25ad5b17f8737ac46987ab779a6c3402514f4009641b00d0a5775aeaf6e04`.

Run from the repository root with a matching schema-34 format and the same
TeX Live tree for all three builds. These are the exact benchmark inputs used
in the measurements.

```sh
export CARGO_TARGET_DIR=/var/tmp/pdflatex-rs-target-pgo CARGO_INCREMENTAL=0 TMPDIR=/var/tmp
format="$HOME/.cache/latex-rs-build-tmp/schema34/pdflatex.lfmt"
paper=docs/trial/unread-suffix-snapshot-2026-11-16/evidence/baselines/arxiv-2401.02010/after-first-shipout/main.tex
article=docs/trial/benchmark-2026-11-11/fixtures/hello.tex

cargo build --locked --release --bin pdflatex-rs
cargo build --locked --profile dist --bin pdflatex-rs
scripts/build-pgo.sh "$format"
taskset -c 3 python3 bench/benchmark-pgo.py \
  --format "$format" --paper "$paper" --article "$article" --pairs 42 > pgo-timings.csv
```

Each comparison uses 42 alternating fresh-process pairs after four warm-up
pairs. The comparison order rotates between rounds. All runs were pinned to
logical CPU 3 on an Intel Core i5-1135G7 and used the same format and a clean
job directory for each process. Percentage changes use the median within-pair
time ratio.

| Candidate / comparison | arXiv 2401.02010 medians | Paired change | One-page article medians | Paired change |
| --- | ---: | ---: | ---: | ---: |
| Fat LTO / release | 252.923 / 298.854 ms | −2.06% | 24.464 / 24.823 ms | −1.45% |
| Fat LTO + PGO / release | 255.960 / 275.543 ms | −7.46% | 22.952 / 24.849 ms | −7.65% |
| Fat LTO + PGO / fat LTO | 244.454 / 277.402 ms | −5.41% | 22.957 / 24.452 ms | −6.01% |

Concurrent work affected the absolute paper timings. The paired results were
similar in the preceding campaign on the same binaries, where PGO reduced
median paired time versus release by 7.28% on the paper and 7.46% on the article.

Use fat LTO with PGO for published cold-compile numbers. Record the profile and
toolchain version with the results.

Clean `release` and `dist` builds took 86.95 s and 104.25 s, respectively.
GNU `time` reported maximum RSS of 1.12 GiB for each build. The fat-LTO build
completed with Cargo's default job count on a machine with 6,720 MiB of RAM.
The instrumented build took 141 s. The resumed script reused that build and
completed retraining and the optimized rebuild in 76.49 s at 1.12 GiB peak RSS.

PGO produced byte-identical PDFs to release on all 11 compatibility papers
after two passes and matched the retained pdfTeX reference on all 198 pages.
Both held-out PDFs matched byte for byte across all three builds. The PGO CLI
passed all 346 gated trace fixtures and the format reload equivalence test.
Release and PGO both reported the same ungated `15-page-tracingoutput` failure.

## Unmerged layout probes from `3e1cab74` (negative result)

Two follow-up layout-shrinking experiments on `t3/shrink-node-layout` were
evaluated against `3e1cab74` using 16 alternating fresh-process pairs after 2
warm-up pairs, pinned to a single logical CPU (`taskset -c 7`), with the same
schema-34 format and byte-identical PDF, log, stdout, and stderr verified per
pair (local receipts in `/var/tmp/pdflatex-neon4-bench/*-timing.json`):

| Unmerged probe vs. `3e1cab74` | `article` | `2401.02010` | `higgs` | `attention` | Decision |
| --- | ---: | ---: | ---: | ---: | --- |
| Shrink `Node` 120→48 bytes by boxing `Whatsit`, `Unset`, and `Noad` (`1efff53c`) | +0.3% (18.93 → 18.88 ms) | −0.9% (199.97 → 198.40 ms) | −1.6% (359.40 → 353.80 ms) | +0.2% (467.81 → 468.69 ms) | Unmerged |
| Combined with `InputState` 80→48 bytes WIP (`03a478a0`) | +0.8% (19.46 → 19.74 ms) | +0.1% (200.48 → 200.29 ms) | −1.0% (359.43 → 355.47 ms) | +0.3% (468.38 → 471.02 ms) | Unmerged |

Percentages are the median change across the 16 within-pair time ratios
(negative favors the candidate). The times in milliseconds are the separate
median for each build, so their difference can have the opposite sign. Shrinking `Node` from 120 to 48 bytes gave only modest, workload-dependent
gains (−1.6% on box-heavy `higgs`, −0.9% on `2401.02010`, slightly slower on
`article` and `attention`), and stacking the `InputState` 80→48 WIP regressed
all four workloads relative to `1efff53c` alone (+0.2%, +0.8%, +0.8%, +0.3%).
Neither commit was merged.
