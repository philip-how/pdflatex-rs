# Long-document performance profile, 2026-11-11

Read-only profiling first, then one isolated source correction.  This report
starts from the benchmark in `docs/trial/PERFORMANCE-2026-11-11.md`; that
report and its raw data are unchanged.

## Revision and artifacts

| Item | Value |
|---|---|
| Base | `origin/tex-engine-trial` = `0e3faf3b3a2000431a4d68bbdc372aafe564c5ce` |
| Engine source | identical to reviewed `fe45ab10fb4062babb5ee5aa20a553b6f644455b`; `0e3faf3` adds docs only |
| Format | retained schema 26 `/tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt`, 11,325,003 B, sha256 `d50eb157b371b872805efac6e65e3b6f417dc1a21dd96837ba469ef96866de98` |
| Baseline binary | `target/release/lrs-vm`, 3,047,840 B, sha256 `5c2ec5c62235ca39832d4349ece815bb3c70ee75f18f7c181add7dad3c19ecef` |
| Toolchain | cargo/rustc 1.99.1; `cargo build --release -p lrs-vm -j 1`; opt-level 3, thin LTO, codegen-units 1, panic abort, strip |
| Machine | i5-1135G7, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic; CPU 3 pinned; `powersave` governor; warm page cache |
| Fixture | committed `docs/trial/benchmark-2026-11-11/fixtures/long.tex` (55 pages, 23,033 source words) |

The baseline binary reproduced the benchmark binary byte for byte
(`5c2ec5…`).  The benchmark harness (`bench.py long`) reproduced the
long-document baseline on the exact committed fixture and retained format:

| Run | lrs median (MAD) | pdfTeX median (MAD) | ratio | RSS lrs/pdfTeX |
|---|---:|---:|---:|---:|
| this reproduction, n=7 | 860.198 (19.105) ms | 127.467 (0.562) ms | 6.748 (paired median 6.693) | 46,592 / 27,492 kB |

Raw data: `raw/baseline-long.json`, `raw/baseline-long-samples.csv`.

## Profiling method

`perf record` is not permitted on this host: `kernel.perf_event_paranoid=4`
and the user has no `CAP_PERFMON`/`CAP_SYS_PTRACE`; valgrind/callgrind is not
installed.  No kernel or security setting was changed.  Instead:

1. A separate **profile-only** build used the same release profile plus
   `CARGO_PROFILE_RELEASE_DEBUG=1`, `CARGO_PROFILE_RELEASE_STRIP=false` and
   `RUSTFLAGS=-C force-frame-pointers=yes` (target dir separate from the
   benchmark binary).
2. `tools/lrsprof.c` is an `LD_PRELOAD` SIGPROF sampler (500 µs
   `ITIMER_PROF`) that records the interrupted RIP and walks the forced
   frame-pointer chain.  It was used only for attribution; every timing
   conclusion below uses the uninstrumented release binary.
3. `tools/symbolize.py` resolves the sampled offsets with `addr2line -f -C`
   and aggregates leaf and inclusive functions.  Three fresh long runs gave
   2,622 samples (`profile-leaves.txt`).
4. Exact scan call/visit counts came from temporary counters in
   `fix_language_if_needed`, enabled only by `LRS_LANG_STATS=1`; they were
   removed before the code commit (`raw/langstats.txt`).

The sampler's overhead and extra debuginfo are why profile percentages are
used only for ranking, never as benchmark numbers.

## Profile result

Long document, 2,622 samples (three runs):

| Frame / phase | Share | Meaning |
|---|---:|---|
| `Vm::fix_language_if_needed` inclusive | 75.5% | called from `Vm::main_loop` |
| `NodeArena::get` / `Option<NodeSlot>::as_ref` leaf | 58.2% | the list scan inside `fix_language_if_needed` |
| `Vm::main_loop` inclusive | 76.8% | character-run loop |
| `Vm::vlist_out` inclusive | 19.6% | page/list output |
| `Vm::expand` inclusive | 9.3% | macro expansion |
| `Vm::leader_ship` / `ship_out_box` / `ship_out_inner` | 8.5 / 8.0 / 7.6% | shipout and PDF emission |
| `Vm::hlist_out` inclusive | 6.9% | box traversal |
| `Vm::pdf_font_for` inclusive | 5.3% | PDF font resources |
| `miniz_oxide` compression leaf | ~0.8% | page-stream Flate |

Exact counter run (`raw/langstats.txt`):

```
LANGSTATS calls=23030 visits=128860307
```

`fix_language_if_needed` is called 23,030 times (once per source word/run).
The generated long article has no blank lines between its 380 paragraphs, so
its 25 `\section` commands create only 25 large paragraphs (~1,500 words
each).  Each call rescans the current horizontal list from `cur_list.head` to
the tail looking for the last language whatsit, so the 23,030 calls perform
**128.9 million node visits**.  Average list length at a call is ~5,586
nodes; total work grows quadratically with paragraph length.  The measured
sampling share of 58% leaf time in that exact loop matches the counter-based
diagnosis: about 0.49 s of the 0.86 s long-document run is removed by making
this check O(1).

The source location is
`crates/lrs-vm/src/paragraph.rs::fix_language_if_needed` (the loop over
`cur_list.head`); it runs before every character run in `Vm::main_loop`.
The reference algorithm (`pdftex.web` §1054 and the `\setlanguage`
implementation) keeps `clang` as the `aux.hh.rh` field of the current
semantic-nest level and compares the requested language with it; it does not
rescan the list.  This port had reconstructed `clang` by scanning because
`SemanticNest` had no `clang` field.

## Correctness constraints for the correction

* Keep format schema 26 byte-compatible: the retained `.lfmt` must load.
  `clang` is runtime word-list state (pdfTeX's `aux`), and the loader already
  discards `cur_list`/`nest` in `scrub_loaded_state`; a non-serialized field
  is therefore sufficient and does not alter dumped bytes.
* Preserve per-level save/restore: `push_nest` does not change `aux`, so a
  new level inherits the current `clang`; `pop_nest` restores the enclosing
  level's value.  `new_graf` and `resume_after_display` initialize it from
  the normalized `\language` value, `\setlanguage` updates it with its
  normalized argument, and `fix_language` updates it when it appends a
  language whatsit.
* No output change: the same language whatsits must be appended in the same
  order with the same minima; only the repeated list scan is removed.
