# Reproduction and provenance

No build was performed. All retained helper invocations are ordinary test
executable runs with an explicit role environment. Scratch paths under
`/tmp/hyperref-suffix-observation-2026-11-15` are not retained in this commit.

## 0. Verify the retained helper before use

```sh
H=~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs_vm-libtest-flush
sha256sum "$H"
# cfdb34ad08ae6f49859123769e8c810e56e46b4153803bea0643a37a7b80708e
"$H" --list | grep ': test' | wc -l
# 294
"$H" --list | grep -E 'loaded_two_output_(hyperref_first_and_second_pass_resume|negatives_are_fail_closed|append_failures_retry_and_late_lookup_rollback|outline_attr_is_owned_end_to_end)'
```

Also verified:

```sh
sha256sum ~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate
# 04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a
sha256sum ~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs-vm-debug
# 26cd677b7f513e68ab9d5c7babe8c52caa57f9d6064f091952b695ce8916bbb7
sha256sum ~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
# a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
```

The brief's `actualhelpers/` directory does not exist in the freeze; the
hash-matching retained helper is `helpers/lrs_vm-libtest-flush`. The debug
helper basename is `lrs-vm-debug`.

## 1. Existing V11 positive/boundary test

```sh
H=~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs_vm-libtest-flush
LRS_CHECKPOINT_EVIDENCE_ROOT=/tmp/hyperref-suffix-observation-2026-11-15/v11test \
SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 \
  "$H" --exact checkpoint::tests::loaded_two_output_hyperref_first_and_second_pass_resume \
  --ignored --nocapture --test-threads=1
```

Expected: `1 passed; 0 failed; 0 ignored` (~20 s), with the pass-1/pass-2
aux/out/PDF hashes in [OBSERVATIONS.md](OBSERVATIONS.md).

## 2. Manual V11 capture / clean edited pass / old refusal

The fixture files are committed at
[fixture/article-original.tex](fixture/article-original.tex) and
[fixture/article-edited.tex](fixture/article-edited.tex). In a scratch job
directory, place `article.tex` containing the original fixture and run:

```sh
H=~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs_vm-libtest-flush
FMT=~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
ROLE=run SOURCE=$PWD/article.tex \
LRS_LOADED_ROLE=$ROLE LRS_LOADED_SOURCE=$SOURCE LRS_LOADED_FORMAT=$FMT \
SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 \
  "$H" --exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture --test-threads=1
```

This is native pass 1. Save its aux/out. Then remove the PDF/log and put those
same aux/out back, and capture pass 2:

```sh
ROLE=capture-two-output-loaded CAP=$PWD/pass2.cap
LRS_LOADED_ROLE=$ROLE LRS_LOADED_SOURCE=$PWD/article.tex LRS_LOADED_FORMAT=$FMT \
LRS_LOADED_CAPSULE=$CAP SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 \
  "$H" --exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture --test-threads=1
```

Save the captured `article.log`, `article.aux`, `article.out` (the prefixes).
For the clean edited pass 2, restore the **same pass-1 aux/out**, write
`article.tex` from `fixture/article-edited.tex`, and run role `run` again. For
the old V11 refusal, restore the captured pass-2 log/aux/out prefixes, keep the
edited source, remove any PDF, and run:

```sh
LRS_LOADED_ROLE=resume-two-output-loaded-fresh LRS_LOADED_SOURCE=$PWD/article.tex \
LRS_LOADED_FORMAT=$FMT LRS_LOADED_CAPSULE=$CAP \
SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 \
  "$H" --exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture --test-threads=1
```

Expected actual: exit 40 and
`SourceMismatch ... captured 597 B / f53c... found 669 B / cd9b...`; no PDF,
prefixes unchanged. This is the **old V11** behavior, not a V12 edit.

## 3. What is deliberately not reproduced here

No V12 helper exists in the retained binary. The V12 positive, negatives,
append-failure/retry and late-lookup obligations in
[NEGATIVE-PLAN.md](NEGATIVE-PLAN.md) require the implementation build and are
not claimed as executed. No `cargo build`, `cargo test --no-run`, new target,
full suite, corpus, reference, format build or timing campaign was run in this
slice.
