# V12 reproduction and frozen artifacts

All paths below are outside git unless under `docs/trial/`. The final source is
commit `bf1831eb9f37b148c7b49f098113365fae458de9` on
`t3/v12-hyperref-suffix-edit`.

## Build / suite

```sh
export PATH=$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
cd <checkout>
CARGO_INCREMENTAL=0 \
CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
TMPDIR=/var/tmp \
  cargo test -j1 -p lrs-vm -p lrs-kpse
```

Result on final source: 590 passed / 0 failed / 68 ignored, 24 test binaries,
exit 0. No `RUST_MIN_STACK` override.

Frozen libtest executable:

```text
/var/tmp/hyperref-suffix-edit-v12-2026-11-15/frozen/helpers/lrs_vm-libtest-v12-bf1831eb
91,802,456 B
SHA-256 11b2b39ed5582cca8b5b6cec5725f4ab81bbd14e4a3767116071a0a995759615
```

`--list` verification:

```sh
/var/tmp/hyperref-suffix-edit-v12-2026-11-15/frozen/helpers/lrs_vm-libtest-v12-bf1831eb \
  --list
# 299 tests, 0 benchmarks
```

The list includes:

```text
checkpoint::loaded_two_output_edit::unit_tests::canonical_source_reconstruction_is_exact_lf_bytes
checkpoint::loaded_two_output_edit::unit_tests::two_output_edit_family_identity_is_distinct_and_header_roundtrips
checkpoint::loaded_two_output_edit::unit_tests::two_output_edit_header_rejects_prefix_and_inner_bound_violations
checkpoint::tests::loaded_two_output_edit_negatives_are_fail_closed
checkpoint::tests::loaded_two_output_edit_suffix_reuse_matches_clean_edited_pass2
checkpoint::tests::loaded_two_output_hyperref_first_and_second_pass_resume
checkpoint::tests::loaded_two_output_negatives_are_fail_closed
checkpoint::tests::loaded_two_output_append_failures_retry_and_late_lookup_rollback
checkpoint::tests::loaded_two_output_outline_attr_is_owned_end_to_end
checkpoint::tests::loaded_edit_suffix_reuse_matches_clean_edited_rebuild
checkpoint::tests::loaded_aux_second_pass_matches_clean_edited_rebuild
checkpoint::tests::loaded_para_open_paragraph_second_pass_edit
checkpoint::tests::loaded_pdf_shell_independent_process_resume
checkpoint::tests::loaded_format_article_independent_process_resume
```

## Positive proof

```sh
export LRS_CHECKPOINT_FORMAT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/hyperref-suffix-edit-v12-2026-11-15
export SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1
/var/tmp/hyperref-suffix-edit-v12-2026-11-15/frozen/helpers/lrs_vm-libtest-v12-bf1831eb \
  --exact checkpoint::tests::loaded_two_output_edit_suffix_reuse_matches_clean_edited_pass2 \
  --ignored --nocapture --test-threads=1
```

This is the ignored test; it runs native pass 1, V12 unchanged capture and both
resume modes, a genuine second pass from the same pass-1 aux/out, capture,
actual suffix edit, clean edited pass 2 from the same baselines, both V12 resume
modes, and a second actual edit reusing the immutable capsule. It also performs
the allowlist field-diff and PDF destination/TOC assertions. Summary:
`evidence/positive-RESULTS.txt`.

## Negative proof

```sh
export LRS_CHECKPOINT_FORMAT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/hyperref-suffix-edit-v12-2026-11-15
export SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1
/var/tmp/hyperref-suffix-edit-v12-2026-11-15/frozen/helpers/lrs_vm-libtest-v12-bf1831eb \
  --exact checkpoint::tests::loaded_two_output_edit_negatives_are_fail_closed \
  --ignored --nocapture --test-threads=1
```

Result: exit 0, 21 `V12-REFUSAL-OK` lines, 28 `V12-NEGATIVE-*` controls.
Full output: `evidence/negative-run.out`.

## Older profiles (final source)

The same executable/format/environment, one test at a time:

```text
checkpoint::tests::loaded_format_article_independent_process_resume
checkpoint::tests::loaded_edit_suffix_reuse_matches_clean_edited_rebuild
checkpoint::tests::loaded_aux_second_pass_matches_clean_edited_rebuild
checkpoint::tests::loaded_pdf_shell_independent_process_resume
checkpoint::tests::loaded_para_open_paragraph_second_pass_edit
checkpoint::tests::loaded_two_output_hyperref_first_and_second_pass_resume
checkpoint::tests::loaded_two_output_negatives_are_fail_closed
checkpoint::tests::loaded_two_output_append_failures_retry_and_late_lookup_rollback
checkpoint::tests::loaded_two_output_outline_attr_is_owned_end_to_end
```

All exit 0; logs are `evidence/final-loaded_*.out`.

## Frozen representative capsules

Under `/var/tmp/hyperref-suffix-edit-v12-2026-11-15/frozen/capsules/` with
`SHA256SUMS`:

| File | SHA-256 |
|---|---|
| `v12-pass1.cap` | `70ea665948130c65106dbab3b6c42983a8ba325be69425666fd1e7bf1f7485c5` |
| `v12-pass2.cap` | `6b6963000a07c9c9117bd0c52b3f0831ef417153b2f8008b13418d7dd0f67610` |
| `v12-pass1-inner-v11.cap` | `b5c1479312247d389636231b6b3dfd8a2e6bcf6871b68d759352d67e0009069c` |
| `v12-neg-pass2.cap` | see `SHA256SUMS` |
| `genuine-v11-crlf-hybrid.cap` | `52ed52bc5022e2118c585bd683d8948d0b682b78efb9ee4b599fcd716eb3d7ec` |

These are audit/intermediate capsules, not committed. The V12 pass-2 capsule
was 10,057,412 B; its nested V11 bytes 10,056,430 B.

## Format / hash checks

```sh
stat -c %s $LRS_CHECKPOINT_FORMAT   # 11326570
sha256sum $LRS_CHECKPOINT_FORMAT    # a527f09a...
```

No format rebuild was performed. The ordinary frozen binary and format from
the manager handoff were not modified.

## Pre-review

The independent DeepSeek child reviewed `2703e6e5` only; report is
[PRE-REVIEW.md](PRE-REVIEW.md). Fixes after that are in `bf1831eb` and are
listed in [PRE-REVIEW-FIXES.md](PRE-REVIEW-FIXES.md). No second independent
pre-review was run; root Sol HIGH remains the final gate.
