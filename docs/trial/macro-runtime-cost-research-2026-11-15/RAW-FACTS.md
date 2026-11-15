# Raw facts extracted from retained artifacts

This file is an extract, not a new measurement.  Every row is copied or
derived from the retained files named below.  Nothing was timed by this task.

## Pins

| Item | Value |
|---|---|
| Base / branch | `23ca798b5453ecb02f46229e1b60f100cff76fb5`, `t3/macro-runtime-cost-research` |
| Reviewed engine / source | `fac9153f` / `8efa96c0` |
| Supplied suite | 587 passed / 0 failed / 66 ignored, schema 33 |
| Current ordinary binary | `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate`, 4,163,448 B, `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a` |
| Format | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Profile binary | `~/.cache/latex-rs-perf-reviewed-current-2026-11-15/bin/lrs-vm-profile`, 23,361,840 B, `d9b146c58de71d6e5e9bf38ddbbdee67aa07358069f0af1edf7f7c6247a769a3`, source `55508c37` |
| Sampler | `~/.cache/latex-rs-perf-reviewed-current-2026-11-15/bin/lrsprof.so`, 16,520 B, `815b3d460d9ac12d25c03bd418ed1bfb878fc201a4ca54e55563ee77379e1759` |
| Profile runs | `docs/trial/performance-reviewed-current-2026-11-15/profile/profile-runs.json` (startup 10, long 6, csname 3, ifx 3, 14493 3, 02010 3; 8,449 samples) |

`git diff 55508c37..8efa96c0 -- crates/lrs-vm/src/{input,cond,eqtb,token,expand}.rs`
is empty; the following files changed: `assign.rs`, `lib.rs`, `nodes.rs`,
`scan.rs`.  Line attribution from the profile is therefore valid for the five
identical files, but code addresses are not interchangeable.

## `\ifx` fixture counters (`55508c37`, exact branch/site definitions)

Source `docs/trial/performance-reviewed-current-2026-11-15/raw/getnext-counters.json`
and `completeinstrumentation/getnext-counters.json`.

| case | get_next | iterations | token-list | Char | Cs | Param | backed-up | end | file |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| long | 2,479,055 | 2,776,747 | 2,607,520 | 1,785,226 | 524,606 | 105,715 | 109,307 | 191,973 | 169,227 |
| macro-csname | 36,005,239 | 38,006,302 | 38,006,214 | 25,003,445 | 11,001,706 | 445 | 5,000,276 | 2,000,618 | 88 |
| macro-ifx | 46,005,256 | 47,006,319 | 47,006,214 | 32,003,445 | 14,001,706 | 445 | 3,000,276 | 1,000,618 | 105 |
| 2611.14493 | 43,899,558 | 49,864,588 | 48,954,601 | 29,902,300 | 13,088,023 | 2,169,479 | 2,069,670 | 3,794,799 | 909,987 |
| 2401.02010 | 13,838,167 | 15,837,648 | 15,559,761 | 9,531,753 | 4,029,281 | 685,920 | 715,827 | 1,312,807 | 277,887 |

`macro-ifx` per 1,000,000 loop iterations: 47.006 token-list entries, 32.003
Char, 14.002 Cs, 3.000 backed-up, 1.001 end-of-list, 0 outer, 0 alignment.

Outer-call Cs fallbacks: 35,960 (14493), 14,575 (02010), 1,072 (long), 0
(csname/ifx).  `\noexpand`/DONT_EXPAND: 35,353 / 13,494 / 1,072 / 0 / 0.
Alignment-template insertions: 607 / 690 / 0 / 0 / 0.

## `TokenList` construction counters (`55508c37` snapshot)

Source `docs/trial/performance-reviewed-current-2026-11-15/raw/token-list-counters.json`.
These are the **pre-assignment-scan** split; the later reviewed buffer reuse
moved assignment sites from `new` to `from_slice` but the retained total list
counts are identical (2,348,625 / 828,634 / 143,131).  Do not present this
split as the current source's constructor split.

| case | new calls | new tokens | new bytes | from_slice calls | from_slice tokens | total lists | total token bytes | max len |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| long | 45,175 | 603,112 | 2,412,448 | 97,956 | 1,125,179 | 143,131 | 6,913,164 | 1,784 |
| macro-csname | 19,456 | 375,198 | 1,500,792 | 378 | 3,006 | 19,834 | 1,512,816 | 1,784 |
| macro-ifx | 19,458 | 375,213 | 1,500,852 | 378 | 3,006 | 19,836 | 1,512,876 | 1,784 |
| 2611.14493 | 687,936 | 12,854,811 | 51,419,244 | 1,660,689 | 15,675,050 | 2,348,625 | 114,119,444 | 20,915 |
| 2401.02010 | 249,823 | 3,336,386 | 13,345,544 | 578,811 | 5,521,186 | 828,634 | 35,430,288 | 2,190 |

The `get_next` fast-path candidate later reported paired ratios vs the frozen
baseline: 14493 0.9910, 02010 0.9976, csname 0.9613, ifx 0.9984; the family
keep rule required both real ≥2 % or both controls ≥3 %, so it was reverted.
This is why no branch-equivalent retry is proposed.

## Back-list call-site histogram (`343260f4` snapshot, unchanged sites)

Source `docs/trial/token-list-ownership-research-2026-11-15/raw/tl-site-summary-*.tsv`
and `raw/derived-site-counts.json`; instrumentation
`instrumentation/tl-site-histogram.patch`.

| site (old source line) | 2611.14493 calls / tokens | 2401.02010 calls / tokens | interpretation |
|---|---:|---:|---|
| `scan.rs:1034` | 60,638 / 607,984 | 26,904 / 188,819 | `ins_the_toks`: `the_toks().as_slice().to_vec()` then `back_list` |
| `scan.rs:1044` | 19,842 / 352,512 | 8,252 / 155,242 | `\expanded`: owning `scan_toks` Vec then `back_list` |
| `scan.rs:1050` | 4,853 / 18,496 | 2,340 / 3,715 | pdf-convert: `string_tokens(...).as_slice().to_vec()` then `back_list` |
| `scan.rs:1095` | 87,959 / 507,648 | 36,675 / 136,816 | ordinary `conv_toks`: `str_toks` Vec then `back_list` |
| `assign.rs:917` | 6,008 / 73,689 | 22 / 877 | assignment-site back list |
| `scan.rs:249` | 2,053 / 2,053 | 2,521 / 2,521 | failed `scan_keyword` prefix |
| total `back_list` | 181,353 / 1,562,382 | 76,714 / 487,990 | |

The two double-copy sites are `scan.rs:1034` and `scan.rs:1050`: 65,491
calls / 626,480 tokens on 2611.14493 and 29,244 / 192,534 on 2401.02010.
`scan.rs:1044` has 845,296 B / 395,312 B capacity slack; `scan_general_text`
(`expand.rs:175`) has 80,242 calls / 1,262,841 tokens / 2,146,668 B slack on
2611.14493 and 34,720 / 429,523 / 828,708 B on 02010.  Derived growth model
(not allocator events): about 146k + 56k = 202k growth events and 6.7–9.6 MB
realloc copy on 2611.14493; about 56k + 22k = 78k and 2.9–3.7 MB on 02010.

## Macro-call / argument counters (exact)

Source `docs/trial/performance-macro-argument-copy-2026-11-15/evidence/counters/after-*.counters.txt`.

| case | MACRO_CALLS | MACRO_ARGS | PARAM_TOKENS | PSTACK_PUSHES | ARG_ALLOCS | TOKEN_LIST_NEW_CALLS |
|---|---:|---:|---:|---:|---:|---:|
| 2611.14493 | 1,390,840 | 1,660,689 | 15,675,050 | 1,660,689 | 1,660,689 | 687,936 |
| 2401.02010 | 533,621 | 578,811 | 5,521,186 | 578,811 | 578,811 | 249,823 |
| long | 85,851 | 97,956 | 1,125,179 | 97,956 | 97,956 | 45,175 |
| hello | 34,291 | 45,746 | 463,701 | 45,746 | 45,746 | 34,529 |
| gx | 297,119 | 402,798 | 3,623,306 | 402,798 | 402,798 | 178,511 |
| macro-ifx | 1,000,298 | 378 | 3,006 | 378 | 378 | 19,458 |
| macro-csname | 1,000,298 | 378 | 3,006 | 378 | 378 | 19,456 |

The exact number of calls with `n > 0`, and the number/capacity of `pstack`
allocations, are **not** in the retained counters.  The profile cannot isolate
the `pstack` allocation: its direct `malloc <- macro_call` sample is the
`TokenList::default()` allocation from `Option::unwrap_or_default()` at
`expand.rs:210`, not the `Vec` push at 252/417.

Provenance: these counters were built at the post-macro-argument source
`2a9aa33e`.  `git diff 2a9aa33e..8efa96c0 -- crates/lrs-vm/src/expand.rs`
changes only `do_cs_name`; `macro_call` is byte-identical, so the counts apply
to the current reviewed source.  They are not a new measurement.

## Real-paper profile leaf shares (`55508c37`)

Source `docs/trial/performance-reviewed-current-2026-11-15/profile/*-symbolized.txt`.
Sampling shares; inclusive shares overlap and are not additive.

| owner | 2611.14493 | 2401.02010 | macro-ifx | macro-csname |
|---|---:|---:|---:|---:|
| `get_next` | 19.60 % | 17.04 % | 29.19 % | 26.46 % |
| `Token::kind` | 5.40 % | 3.52 % | 8.34 % | 6.45 % |
| `Payload::as_value` | 3.13 % | 2.13 % | 6.54 % | 4.68 % |
| `Rc<[Token]>::drop` | 1.88 % | 1.76 % | 1.15 % | 2.24 % |
| `Vec<InputState>::as_slice` | 1.78 % | 1.02 % | 1.94 % | 2.04 % |
| `macro_call` | 1.36 % | 1.02 % | 0.86 % | 0.86 % |
| `malloc` | 2.54 % | 2.69 % | 1.58 % | 1.83 % |
| `__libc_free` | 1.95 % | 1.67 % | 0.93 % | 1.29 % |
| `external` | 7.83 % | 13.43 % | 3.67 % | 4.95 % |
| `input_state` `push_input` | 0.49 % | — | 0.65 % | 0.65 % |
| `end_token_list` | 0.84 % | 0.65 % | 0.65 % | 1.56 % |

Inclusive: 2611.14493 `scan_toks` 25.83 %, `macro_call` 24.68 %,
`get_x_token` 51.83 %, `expand` 32.68 %; 02010 `scan_toks` 31.94 %,
`macro_call` 24.26 %, `conv_toks` 21.11 %, `back_list` 18.15 % (inline
attribution).  `TokenList::new` 25.0 %/31.9 % is also inline attribution.

## Disassembly facts

From `objdump -d -C` and `addr2line` on the retained profile binary:

* `get_next` starts at `0x192be0`, size about 0x2e5e bytes.  The token-list
  branch at `input.rs:469` loads `loc`, `token_list_len`, `token_list_get`,
  advances `loc`, and checks `Token::kind`'s CS flag inline; the `Token::kind`
  line 120 and `token_list_len` line 120 symbols elsewhere are other callers.
* `macro_call` starts at `0x1b7c80`.  Its first allocation site is
  `0x1b7d06` (`malloc(0x10)`) reached from
  `Payload::macro_list`/`Option::unwrap_or_default` when the payload is not
  `Macro`/`ProtectedMacro`; the `pstack` push path calls
  `Vec<TokenList>::push_mut` and an indirect `RawVec` grow at `0x1b8bed`,
  not the direct `malloc` symbol.
* `macro_argument` is a separate symbol (`0x34b3e0`); the body handle clone is
  an `Rc` refcount increment at `0x1b7ce3`, not a token copy.
* `begin_token_list`'s `push_input` clone and the `InputState` field writes
  are at `0x1b8cfe` region; the overwrite sequence matches the source contract.

## Free-space / guard context

* First shell `date -u` for this task was `2026-11-15T10:54:29Z` Sunday.
  Guard `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` supplied verified
  enabled/bound to manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next hard
  stop `2026-11-16T00:55:00Z`.  No paid-window bypass.
* Free space at analysis time: 1.5 GiB (`df -h /home /var/tmp`); the task's
  hard line is <1.3 GiB and net-new ≤150 MiB.  No build was made.

## Caveats

* All profile shares are sampling shares from one machine/session; inclusive
  shares are not wall savings and contain inline/external bias.
* Counters are exact for their definitions but were produced by diagnostic
  binaries, never used for timed numbers.
* The `55508c37` ratios are an older matched snapshot.  No current ratio is
  claimed after the reviewed assignment-scan and flush wins, and no medians
  were spliced.
* The `pstack` allocation count, calls-with-arguments distribution and the
  empty-default `macro_call` path remain open facts.
