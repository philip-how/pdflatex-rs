# Flat token pool replay

**Go for a gated native prototype.** The replay and the native CPU profile imply roughly **3–6%** lower clean-process time on arXiv 2401.02010 and **1–3%** on the one-page article after allowing for ownership and lifetime management. Measure the scanner in the engine before extending the work to preview snapshots. The paired replay saves 15.64 ms on the paper and 0.88 ms on the article under its own workload.

## Trace

The engine baseline was origin/master at `3fcfd766`. Both jobs ran their first pass from clean generated files using the retained schema-34 format. The feature-off and trace-capture executables produced byte-identical PDFs for both jobs, with 27 pages and one page respectively. The timing-probe build also matched those PDFs. The final feature-off executable's `.text` section is byte-identical to the baseline's.

| Work captured | 2401.02010 | One-page article |
| --- | ---: | ---: |
| Macro calls | 591,982 | 34,291 |
| Macro body frames pushed | 560,345 | 33,444 |
| Other list frames pushed | 44,348 | 2,187 |
| Out-parameter markers read | 711,939 | 48,616 |
| Parameter frames pushed | 673,969 | 46,294 |
| File frames pushed | 64 | 5 |
| Calls to `back_input` | 432,969 | 23,621 |
| Inline backup pushes, including helpers | 397,238 | 22,829 |
| Inline backup rearms | 51,617 | 2,115 |
| Frames popped, including fast pops | 1,675,964 | 104,759 |
| Ordinary raw token fetches, including out-parameter markers | 7,349,368 | 374,806 |
| Tokens read by the macro group fast scan | 4,900,664 | 409,664 |
| Tokens read by conditional skipping, token assignment and name fast scans | 2,876,071 | 168,574 |
| Tokens delivered by file lexing | 271,324 | 10,234 |
| Inline noexpand words, including synthetic markers | 26,988 | 1,948 |
| **Total recorded token words** | **15,424,415** | **965,226** |
| Arguments staged for a second copy | 266,359 | 21,070 |
| Final arguments copied directly into the parameter arena | 330,719 | 24,676 |
| Tokens in all committed arguments | 5,697,821 | 463,723 |
| Largest committed argument | 2,182 tokens | 692 tokens |
| Peak input depth in replay | 73 | 37 |

The capture preserves chronological pushes, pops, and raw cursor advances, including the direct span loops. It records the actual list contents and preserves sharing by capture-local allocation identity. It also records meaning-table updates, final and intermediate argument lengths, and the absolute span of each parameter push. Removing file tokens and synthetic inline noexpand markers from the paper count yields exactly 15,139,597 list-source tokens, and its macro call count matches the independent census. [Interpreter performance and macro shape census](../INTERPRETER-PERFORMANCE.md)

The traces are 81,048,828 and 5,092,956 bytes. The raw streams are in `/var/tmp/pdflatex-rs-pool-results/{paper,article}.trace` on the measurement host. The hashes and the capture instructions below allow regeneration from the tracked source and format.

## Standalone replay

The current model uses the same 80-byte frame layout, source discriminants, `Rc<[Token]>` clone and drop operations, inline backups, separate parameter spans and token storage, and reusable argument matching scratch. Its exhausted ordinary lists take an outlined restart and its inline backup and parameter levels have a cheap pop path. The flat model keeps the top cursor beside a 16-byte frame, addresses immutable lists by `u32` ID, and handles end, file, noexpand and parameter words in the fetch loop. Macro arguments and inline backups occupy a transient suffix of the same token vector and are truncated with their owner frame. Both models use the meaning table recorded from the engine.

Both replay passes reproduced the input-token digest, the argument digest and actual parameter-push and pop counts. The replay follows recorded delimiter and argument boundaries, uses prelexed file tokens, and replays the results of exceptional engine paths such as alignment insertion. It preloads both representations of the immutable lists and maintains macro scratch copies, braces, logical stack effects, and bulk span work in both timed loops. In the flat model the permanent-list region retains every captured allocation for the replay. The paper touches 80,732 distinct lists with 1,973,176 token words, or 7.84 MiB with one sentinel per list. The article touches 4,915 lists with 92,123 words, or 0.37 MiB with sentinels. Both totals are cumulative touched storage for a single compile.

### Measured time

Two campaigns of 40 alternating pairs per document, each after four warm-up pairs, pinned to CPU 2 on an Intel i5-1135G7. The replay performs setup and trace decoding before timing. Time per token includes the surrounding replay operations. The amortized time per macro call divides that same replay time by the number of calls. The separate inclusive column samples the interval from macro entry through argument scanning and body-frame installation, including the input reads in that interval.

| Input | Model | Replay median | ns per token | Amortized ns per macro call | Inclusive ns per macro call |
| --- | --- | ---: | ---: | ---: | ---: |
| 2401.02010 | Current | 93.722 ms | 6.076 | 158.32 | 101.55 |
| 2401.02010 | Flat | 78.106 ms | 5.064 | 131.94 | 93.95 |
| One-page article | Current | 5.526 ms | 5.725 | 161.16 | 120.98 |
| One-page article | Flat | 4.650 ms | 4.818 | 135.61 | 113.15 |

The final timing campaigns compile the checksum and stack-count verification out of the measured loop. The paper's median paired reduction is 16.70% (middle half 16.02–17.65%). The article's median is 15.89% (middle half 15.43–16.62%). Inclusive macro timing uses the median of 24 per-offset means across the two campaigns with one call sampled every 97 calls and a measured clock-cost subtraction. [Paper replay](flat-token-pool-evidence/paper.replay.txt), [paper repeat](flat-token-pool-evidence/paper.repeat-replay.txt), [article replay](flat-token-pool-evidence/article.replay.txt), [article repeat](flat-token-pool-evidence/article.repeat-replay.txt)

### Native cross-check

The CPU profile samples a separate feature-off build with line tables, across 70 fresh processes per input. Macro and scanner buckets are disjoint leaf samples. The scanner bucket includes getter and expansion dispatch overhead around the cursor, while the macro bucket includes delimiter matching and argument handling. File lexing has its own bucket. The profiled CPU median was within 1.2% of the corresponding unprofiled median on both inputs.

| Input | Native wall | Native CPU | Scanner CPU share | Macro CPU share | Estimated scanner + macro CPU | Current replay |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2401.02010 | 229.77 ms | 229.47 ms | 26.56% | 15.91% | 97.46 ms | 93.72 ms |
| One-page article | 23.53 ms | 23.28 ms | 16.31% | 10.31% | 6.20 ms | 5.53 ms |

The broad native buckets imply 6.32 and 6.42 ns per recorded word. The current replay is 3.8% below the paper's sampled budget and 10.8% below the article's. This is a check of the scale of the model. Dispatch in the replay and native implementation differs, and the profile buckets cover work outside the token pool. [Paper native profile](flat-token-pool-evidence/paper.profile.txt), [article native profile](flat-token-pool-evidence/article.profile.txt)

A separate native clock probe using the same sampling period and 24 offsets measured 123.58 ns per inclusive macro call on the paper and 150.06 ns on the article. The current replay undercounts this interval by 17.8% and 19.4% respectively. It carries out the argument copies and source reads while taking delimiter decisions and file tokens from the trace. The inclusive macro result overlaps the scanner result and contributes no separate addend to the projection. [Paper native macro samples](flat-token-pool-evidence/paper.macro.txt), [article native macro samples](flat-token-pool-evidence/article.macro.txt)

## End-to-end projection

Applying the median paired replay reduction to the native scanner-plus-macro share gives 7.1% on the paper and 4.2% on the article. Dividing the absolute paired replay delta by native wall time gives 6.8% and 3.7%. Take the smaller value as the optimistic planning limit for each input. The historical preamble and body shares also put scanner and macro work near this scale once normalized to the entire paper process. [Historical interpreter profile](../INTERPRETER-PERFORMANCE.md)

The model gives the flat format free retention of persistent lists and a minimal hot frame. Charging an illustrative 4–16 ns in aggregate per persistent list frame pushed and retired gives a cost of 2.42–9.68 ms for 604,693 such frames on the paper and 0.14–0.57 ms for 35,631 frames on the article. Applied to the optimistic savings, this leaves about **6.0–13.2 ms (3–6%)** and **0.31–0.74 ms (1–3%)**. The charge is a sensitivity calculation for ownership bookkeeping and cold-frame updates. Persisting formats, reclaiming dead definitions, and retaining preview branches have additional costs that require a native measurement. A design that spends the full budget on those paths can erase the gain.

## Compatibility and lifetime costs

- **Format schema.** Schema 34 already uses a disk token-list table with `TokenRef` values. `TokenCapture` keys them on the shared allocation and `TokenResolver` restores that sharing. Keep the wire table and translate live list IDs to logical table entries, strip sentinels when serializing, and encode them when reconstructing the pool. This permits using the existing schema and installed formats. Writing raw pool offsets or internal opcodes into the payload would require a new schema and a regenerated format.
- **Checkpoint and preview state.** `FormatInputState` normalizes inline backups, noexpand pairs and parameter spans to lists and preserves source positions. In-process preview snapshots currently clone the input stack and parameter storage while sharing list allocations through `Rc`. A pool-backed snapshot needs a stable view of its storage and a way to fork, remap or retain IDs when the live VM allocates after capture. Include the cached top cursor, suspended parents, parameter ownership marks, file/line state, and EOF and alignment bookkeeping in capture and restore. Copying the entire pool per page snapshot would increase both retention and fork cost.
- **Identity and text.** Preserve distinct definition IDs for separately defined equal bodies. `Payload::equiv` uses definition identity for `eq_define` and save/restore behavior. Macro `\ifx` takes an identity shortcut and falls back to token-for-token equality, with the ordinary and protected meanings kept distinct. `\meaning` displays the logical parameter and replacement text and the existing prefixes. Stable logical IDs can support all three operations while allowing physical offsets to move.
- **Reclamation.** Live meanings, token registers, group save entries, input and alignment frames, deferred writes, and retained preview snapshots can keep lists alive after a redefinition. Current `Rc` ownership frees an allocation when its last owner drops. Rewind a transient argument region only at its ownership boundary. Give persistent ranges stable handles and reclaim or compact at a point that accounts for every active offset, including the cached top cursor. A purely append-only pool accumulates dead definitions and rewritten lists over a long editing session.
- **Tracing and exceptional input.** Restore logical list offsets and names for `\tracingmacros`, argument tracing, `\show` and error context. Preserve the visibility of an exhausted frame at TeX's diagnostic boundaries. Cover `\noexpand`, `\everyeof`, pseudo-files, `\read`, skipped conditions, and alignment templates. In particular, the end of a macro trims its arguments and the end of a U template changes alignment state. The sentinels need corresponding actions before resuming the parent.

## Staged go decision

Each step is sized for one agent and leaves a separately testable branch.

1. Introduce a typed runtime list ID and an adapter between the existing token-list table and the pool. Build and load the same schema-34 format. Verify aliases, separately defined equal bodies, nested saves, and diagnostics before changing the scanner.
2. Implement the cached cursor, small frame and sentinel dispatch behind an experimental feature. Cover all list reads, including bulk spans and parameter substitution. Use the captured stream for differential validation and compare fresh native binaries from both benchmarks. Continue if the paper improves by at least 5% and the article by at least 2% across repeat paired runs. These are proposed thresholds above the earlier noise floor.
3. Implement live ownership and reclamation for persistent ranges. Exercise redefinitions, group restores, token register updates, deferred writes and long preview-session workloads. Record live and peak bytes alongside timing and repeat the native timing gate with ownership enabled.
4. Integrate checkpoint capture, VM forks and preview rollback, then run the trace oracle, format reload and PDF parity suites. Include repeated edit/revert sequences and snapshots with active input and parameter frames. Measure retained bytes and resume time across a long session before enabling the design by default.

## Reproduce

All Cargo builds used default job count with `CARGO_TARGET_DIR=/var/tmp/pdflatex-rs-target-pool`, `CARGO_INCREMENTAL=0`, and `TMPDIR=/var/tmp`. Compiler was rustc 1.99.1 with LLVM 23.1.1. Measurements used a warm page cache, CPU 2 and TinyTeX's x86-64 tools. The retained format SHA-256 is `c14592502f209f181e5db24b33c7f1d374922445a4231313e80a8673ef4883a3`. Read it from `/home/philip/.cache/latex-rs-build-tmp/schema34/pdflatex.lfmt`.

- Build the engine with `cargo build --release -p pdflatex-rs --bin pdflatex-rs` and copy the executable to the scratch directory. Build again with `--features pool-trace` for capture, saving that executable under a separate name. Build `--features pool-macro-timing` for the optional native macro probe. For the profile executable, build with both features off and `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=false`.
- Copy the tracked [paper source](unread-suffix-snapshot-2026-11-16/evidence/baselines/arxiv-2401.02010/end-preamble/main.tex) to a disposable directory as `main.tex`. Its SHA-256 is `8ecf590fbc2a202da305f93a9a7ccf9a6157493095ef45a68764929fb46e4375`. The article is four lines, each with a trailing newline, in `hello.tex`.

  ```tex
  \documentclass{article}
  \begin{document}
  Hello, world!
  \end{document}
  ```

- Set `SOURCE_DATE_EPOCH=1794748800`, `FORCE_SOURCE_DATE=1`, and `PDFLATEX_RS_TINYTEX_BIN=/home/philip/.TinyTeX/bin/x86_64-linux`. Use `taskset -c 2` and engine flags `-fmt=<retained-format> -progname=pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error`. Delete `.aux`, `.out`, `.log`, `.pdf`, and `.toc` from the disposable job directory before each run. Set `PDFLATEX_RS_POOL_TRACE=/absolute/path/to/case.trace` for the capture executable. Use `PDFLATEX_RS_POOL_SAMPLE_SHIFT=0` through `23` for the macro probe. Its stderr line gives sample count, total interval ns and per-interval clock overhead.
- Build the replay with `rustc --edition 2024 -C opt-level=3 -C codegen-units=1 -C panic=abort bench/flat-token-pool/main.rs -o /var/tmp/pool-replay`. Run `taskset -c 2 /var/tmp/pool-replay /absolute/path/to/case.trace 40`. Build the sampler with `cc -O2 -shared -fPIC bench/flat-token-pool/sample.c -o /var/tmp/pool-sampler.so`. Run `python3 bench/flat-token-pool/profile.py PROFILE_ENGINE FORMAT DISPOSABLE_SOURCE /var/tmp/pool-sampler.so --timing-engine RELEASE_ENGINE --runs 70`.

| Trace | SHA-256 | Token digest | Argument digest |
| --- | --- | --- | --- |
| Paper | `8d64903cd8b8c0e355de0e07c8126f2f41d4d5a8998c6614f18d397f534b153b` | `c418aa396c517d29` | `6318e27c5577dfa8` |
| Article | `3f4676a321a117910704df1949e4cfd69feaef482f61fc768a7bb01fe7bda365` | `e85b3448e44cd4c4` | `1661e2321705beaa` |

## Manager decision (2026-12-13)

Not pursued for now. The measured 3-6% (paper) and 1-3% (article) does not justify a 1,500-2,000 line refactor touching the format schema, checkpoints, the preview session and token identity semantics, especially with the replay model understating native macro cost by 18-19% and a ~1% benchmark noise floor. Revisit if a later profile shows token fetch and macro-call overhead growing as a share of time.
