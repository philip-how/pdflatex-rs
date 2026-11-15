# Complete instrumentation and candidate reproduction

All artifacts here are evidence for the rejected experiment.  They are not
applied in the production tree.

## Patches

* `token-list-fastpath.patch` — exact candidate against base
  `68d690d71e9c661e2149c60ff9bf5328839aea9e`: one private
  `CommonTokenListEntry` enum, the common token-list branch in
  `crates/lrs-vm/src/input.rs::get_next`, and six unit tests.  Applies with
  `git apply` from the clean base.  Candidate binary:
  4,161,440 B SHA-256
  `c7743c12cc293e75abb86f3efc475f0104d4822a87304697b307e474c3aaf773`.
* `token-list-fastpath-counters.patch` — the same candidate plus an untimed
  diagnostic module and counter bumps.  It adds
  `crates/lrs-vm/src/token_list_counters.rs` (full module retained as
  `token_list_counters.rs`), `pub mod token_list_counters;` in `lib.rs`, an
  optional `LRS_TOKEN_LIST_COUNTERS` dump in `main.rs`, and read-only
  increments in the fast-path eligibility/accept/template sites.  Applies
  with `git apply` from the clean base.  Counter binary: 4,164,672 B SHA-256
  `7394b826506cae39beac3587b495e39cd93578f4a01dbfa1bc7d5f900fa934eb`.
* `input-fastpath.rs` is a full copy of the candidate `input.rs` for
  traceability.

## Counter definitions

`token_list_counters.rs` exposes 13 relaxed atomics:

| Index | Name | Site |
|---:|---|---|
| 0 | `get_next_calls` | entry |
| 1 | `restart_iterations` | each `'restart` iteration |
| 2 | `token_list_iterations` | token-list branch |
| 3 | `fast_char` | accepted ordinary Char |
| 4 | `fast_cs` | accepted plain Cs |
| 5 | `fallback_backed_up` | top has inline backed-up token |
| 6 | `fallback_end` | plain list, no token at `loc` |
| 7 | `fallback_param` | `Param` marker |
| 8 | `fallback_other` | `Match`/`EndMatch` |
| 9 | `fallback_cs_outer` | Cs meaning `>= OUTER_CALL` |
| 10 | `fallback_dont_expand` | Cs meaning `DONT_EXPAND` |
| 11 | `fallback_general` | original general path entered |
| 12 | `alignment_template` | shared tail inserted the template |

Counter results are in `token-list-counters.json`; the eight runs were
`startup`, `long`, `macro-csname`, `macro-ifx`, `hello`, `gx`,
`arxiv-2611.14493`, `arxiv-2401.02010`.  All exited 0, had no `!` log line
and the expected page counts.  The counter binary was never used for timing.

## Reproduction

```sh
BASE=68d690d71e9c661e2149c60ff9bf5328839aea9e
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
CACHE="$HOME/.cache/latex-rs-perf-token-list-input-2026-11-15"
HERE=docs/trial/performance-token-list-input-2026-11-15

git apply "$HERE/completeinstrumentation/token-list-fastpath-counters.patch"
CARGO_INCREMENTAL=0 TMPDIR=/var/tmp cargo build -p lrs-vm --release \
  --target-dir "$TARGET" --jobs 1
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-token-list-counter"
python3 -u "$HERE/helpers/run_token_list_counters.py"
git checkout -- crates/lrs-vm/src/input.rs crates/lrs-vm/src/lib.rs \
  crates/lrs-vm/src/main.rs
rm -f crates/lrs-vm/src/token_list_counters.rs
```

The ordinary candidate is reproduced by applying
`token-list-fastpath.patch` instead, building the same way, and copying to
`lrs-vm-token-list-candidate`; the expected hash is recorded above.  The
production source is restored with `git checkout` and the final full suite is
run on that clean tree.  The complete campaign/verification sequence is in
`../repro/commands.sh`.
