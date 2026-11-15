# Test accounting

Base: current reviewed native suite `585 passed / 0 failed / 66 ignored`
(engine/source `6c293add` / `7ecb5bf6`, schema 33).  This experiment adds two
unit tests in `crates/lrs-vm/src/nodes.rs`; no existing test is removed,
renamed, ignored or filtered.

## Final native suite (kept-only)

Command: `CARGO_INCREMENTAL=0 TMPDIR=/var/tmp cargo test -j1 -p lrs-vm -p lrs-kpse`
with `--target-dir /var/tmp/hyperref-canonical-role-2026-11-15/target`.

Aggregated from [full-suite.log](evidence/full-suite.log):

```
passed 587 failed 0 ignored 66
```

Delta: exactly **+2 passed**, `0` failed and `66` ignored unchanged.  The lib
unit test binary contributed `272 passed` (previously 270).  The rest of the
distribution (integration/trace/format/PDF/hermetic/kpse binaries) matches
the current suite's unchanged binaries; no test process failed.

## Frozen ACTUAL lib unit test helper

Selected from cargo JSON (`cargo test -p lrs-vm --lib --no-run
--message-format=json`), not guessed:

* path in cache: `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs_vm-libtest-flush`
* size: 91,102,104 bytes
* SHA-256: `cfdb34ad08ae6f49859123769e8c810e56e46b4153803bea0643a37a7b80708e`
* `--list`: 294 lines / 294 tests, exit 0
* new names present:
  * `nodes::tests::flush_visits_every_owned_child_in_source_order_and_reuses_slots`
  * `nodes::tests::flush_preserves_none_invalid_alias_and_already_freed_behaviour`
* existing names spot-checked:
  * `nodes::tests::arena_reuses_freed_slots`
  * `nodes::tests::copy_node_list_is_deep_and_flush_frees_all`
  * `nodes::tests::math_nodes_copy_and_flush_own_their_fields`

The prior zero-test helper lesson is addressed: this helper's `--list` is
non-zero and contains the expected new and existing test names before it is
labelled a unit helper.

## Focused evidence before the suite

* `cargo test --release -p lrs-vm --lib flush_` -> 5 passed, 0 failed
  ([test-focused.log](evidence/test-focused.log)).
* 14 `scripts/vm-diff.sh` traces -> all exit 0
  ([trace-summary.txt](evidence/trace-summary.txt)).
* Untimed PDF/aux/status verification -> PASS
  ([verify.log](evidence/verify.log),
  [verification-flush-node-clone.json](evidence/verification-flush-node-clone.json)).

## Helpers frozen before target reuse

| Helper | Bytes | SHA-256 |
|---|---:|---|
| ordinary candidate | 4,163,448 | `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a` |
| debug CLI | 65,079,568 | `26cd677b7f513e68ab9d5c7babe8c52caa57f9d6064f091952b695ce8916bbb7` |
| actual lib unit test | 91,102,104 | `cfdb34ad08ae6f49859123769e8c810e56e46b4153803bea0643a37a7b80708e` |
| counter base | 4,177,024 | `f203613ed44f1e8c87d5b195c7774d42279d66590832b5eb3cc5c410ca9b7bef` |
| counter candidate | 4,176,976 | `2ed6e10f2726a3c61f1248112aa60a21d621eb02ad246755063dc4fd313afbb8` |

No unchanged-source suite was rerun on a revert because the experiment was
kept.
