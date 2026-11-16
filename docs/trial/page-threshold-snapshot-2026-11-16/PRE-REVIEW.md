# Independent pre-review and owner dispositions

One DeepSeek pre-review child was used, as explicitly authorized. It ran in its
own prepared worktree, same provider/model (`opencode` /
`opencode-go/deepseek-v4.1-flash`, variant max), read-only: no edits, build,
cargo/test run, campaign, Arena or grandchildren. It reviewed source/docs HEAD
`de49a3c826e094c2e231c3ab1f163e50accbabc9` (source `8bb805fa`, contract
`de49a3c8`) with clean status and base `a8e40130`. It independently checked the
source scope, the checked-positive construction, the `>=` predicate, all old
boundaries, beyond-end path, and the focused log/TSV/helper pins by reading
only.

## Findings

- **P0: none.**
- **P1: multiple-shipout overshoot unproven/unlabelled.** The child noted that
  the exact-count 02010 rows do not exercise `actual > requested` and that the
  fallback label required by the contract was missing.
- **P2: hyperref imported-PDF coverage weaker than claimed.** The generic PDF
  helper counts images/annotations but not the imported PDF Form XObject.
- **P2: pending token/reswitch only indirectly covered.** The later-page rows
  compared pages and cursor, but not pending `cur_tok`/`cur_cmd`/`cur_chr`,
  `after_token`, `reswitch` or input state directly.
- Evidence note: `owner-original` was recorded without an
  `expected-original` row for cross-checking.

## Owner repairs in final source delta `cfcd31a0`

- `expect_pause` now compares the captured and live pending token, command,
  char, `after_token`, `reswitch`, input cursor/depth/stack, file cursors and
  input buffer for every new target row.
- The hyperref control now independently asserts the imported PDF is open at
  the page-1 checkpoint, that the output contains `PTEX.FileName` /
  `imported.pdf`, and that a Form XObject exists, in addition to the two image
  objects and annotation/link checks.
- Evidence now records an `expected-original` row paired with
  `owner-original`; the verifier checks both pairs.
- The contract and test comment explicitly label multiple-shipout overshoot as
  **untested**. Two legal synthetic attempts were made by the owner: nested
  explicit `\shipout` inside a box, and a custom `\output` routine shipping two
  boxes per invocation. Both still paused page-by-page because each shipout is
  exposed at the existing top-of-loop boundary. The production predicate
  remains `actual >= requested`; no exact-count or inside-shipout claim is
  made.

The final test-only delta was re-run by the owner in the focused six-test proof
and the final full native suite (693/0/66). It was **not** independently
re-reviewed because the brief authorized exactly one pre-review child; the root
final Sol HIGH gate remains the merge gate. This document is not a GO.
