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
