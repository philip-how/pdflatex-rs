# Scope and source contract — token-list `get_next` experiment, 2026-11-15

This slice implemented one common token-list `get_next` fast path behind the
existing general fallback, measured it against the frozen ordinary baseline,
and **reverted production source** when the predeclared KEEP thresholds were
not met.  The final tracked tree contains documentation/evidence only.

## Final production tree

* Base commit `68d690d71e9c661e2149c60ff9bf5328839aea9e` (docs merge of the
  reviewed-current research; engine source exact `55508c37`, approved
  source/tests `c25ecb10`).
* `git diff --stat -- crates scripts bench Cargo.toml Cargo.lock vendor
  .cargo` is empty.  `git status --porcelain` over those paths is empty.
* No schema, format, wire, tracking, dependency, gate, corpus or public-API
  change.  No format rebuild.  The genuine format
  `a527f09a…` was used unchanged.
* The frozen baseline binary `31ba09…` was not rebuilt or replaced.
* Final full-suite actual count after the revert:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **581 passed / 0 failed /
  66 ignored**, matching the supplied baseline history.

## Candidate source (rejected, retained as evidence)

The candidate is the base plus one private enum and one fast-path branch in
`crates/lrs-vm/src/input.rs::get_next`, plus six targeted unit tests.  It was
built and measured, then removed.  Its exact source is retained outside the
production tree:

| Artifact | Path | SHA-256 |
|---|---|---|
| Candidate patch against base | `completeinstrumentation/token-list-fastpath.patch` | `61bf6e7bc070f1123ba2dc149800e1298d13769e8f550d2d1c175ed9c75f2ff5` |
| Candidate full `input.rs` snapshot | `completeinstrumentation/input-fastpath.rs` | `410d75134ecb0e54b32531e67e71fcc140862e17e5c90151dcc62485a0387a46` |
| Candidate ordinary binary | `~/.cache/latex-rs-perf-token-list-input-2026-11-15/bin/lrs-vm-token-list-candidate` | `c7743c12cc293e75abb86f3efc475f0104d4822a87304697b307e474c3aaf773` (4,161,440 B) |
| Candidate build log | `raw/build-candidate.log` | recorded in manifest |

The candidate patch applies with `git apply --check` against the clean base
(the file is generated with `git diff` from base).  It is not applied in the
final tree.

## Instrumentation source (rejected experiment, retained as evidence)

The untimed branch counter was built only into a separate binary:

| Artifact | Path | SHA-256 |
|---|---|---|
| Instrumented patch against base | `completeinstrumentation/token-list-fastpath-counters.patch` | `fed0bbb5c1a53d74ac24dc06a3e389d1c440a77e95353eb939515f24f56be2fb` |
| Counter module | `completeinstrumentation/token_list_counters.rs` | `2e9967df0451407799a71811da24d7e2c9a69fb969c8d7e46576586c167fe0fc` |
| Counter module source copy in tree | `crates/lrs-vm/src/token_list_counters.rs` (temporary only; removed) | same |
| Instrumented counter binary | `~/.cache/latex-rs-perf-token-list-input-2026-11-15/bin/lrs-vm-token-list-counter` | `7394b826506cae39beac3587b495e39cd93578f4a01dbfa1bc7d5f900fa934eb` (4,164,672 B) |
| Counter results | `completeinstrumentation/token-list-counters.json` | recorded in manifest |

The patch adds:
`crates/lrs-vm/src/lib.rs` → `pub mod token_list_counters;`;
`crates/lrs-vm/src/main.rs` → optional `LRS_TOKEN_LIST_COUNTERS` dump;
`crates/lrs-vm/src/input.rs` → read-only counter bumps in the fast-path
eligibility/accept/tail sites.  It also contains the complete candidate fast
path and tests, so it applies from the exact base.  Production source was
restored afterwards and its ordinary candidate hash is recorded above.

## Exact behavioural boundary

* Accept: plain token list, no backed-up token, in-range token, and either a
  `TokenKind::Char` or a `TokenKind::Cs` with current `eq_type < OUTER_CALL`.
  One slice read, one `loc` advance, same `cur_cs`/`cur_cmd`/`cur_chr`, same
  brace `align_state`, then the unchanged alignment-template tail.
* Fallback: backed-up token, end of list, `Param`, `Match`/`EndMatch`,
  `DONT_EXPAND`, all `eq_type >= OUTER_CALL`, errors, restarts.  The original
  general path remains source-equivalent.
* No double consume, second `back_input`, reordered diagnostic, skipped
  `check_outer_validity`, skipped `\noexpand` lookahead, skipped
  `param_stack`/input-level handling, or changed EOF/`\everyeof`/`\everypar`
  path.

The full matrix and side-effect order were frozen before coding in
[PREDECLARATION.md](PREDECLARATION.md).

## Correctness and evidence boundary

Verification used the retained campaign outputs plus a fresh independent
pinned pdfTeX oracle:

* all 144 campaign records valid; candidate vs baseline PDF and full 11-suffix
  aux union byte-identical for all eight workloads;
* strict `scripts/pdf-verify.py` on hello, long **55/55**, gx,
  2611.14493 **10/10**, 02010 **27/27**, with text/font/CMap comparison;
* retained fixed/real PDF hashes unchanged; two-pass gx and 11-marker status
  probe pass;
* candidate `cargo test -j1 -p lrs-vm` 574/0/66 including the new tests,
  `trace_logs` and `format_reload_equivalence`;
* three fresh differential probe documents (nested/parameters/input levels/
  empty lists/backed-up/`\futurelet`/`\noexpand`/outer/active/high-byte/
  align/halign/everyeof/runaway/tracing/error recovery) produced full-log and
  PDF byte equality with the baseline and passed the strict pdfTeX gate on
  their recovered outputs;
* no corpus-108, reference campaign, format build, new golden tolerance or
  checkpoint-latency benchmark.  Corpus 106 + accepted 14505 FAIL / 08149
  NO VERDICT and the font-six-only deferral are unchanged.

No independent pre-review child was launched: the task permits one only after
a stable candidate plus a measured win, and the measured result was negative.
No Fable call was made.  Sol HIGH remains the manager gate; this is not a
self-GO.
