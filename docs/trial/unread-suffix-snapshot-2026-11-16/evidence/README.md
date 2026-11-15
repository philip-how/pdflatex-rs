# Evidence records — unread-suffix snapshot experiment

All values are raw release-build records from the gated tests retained in
`../instrumentation/`. Warmups are not written. No measured row was discarded.
`verify_evidence.py` recomputes every retained byte length/hash and every
exactness digest from the bytes actually stored here; it writes
`verification.txt`.

- `campaign-meta.txt` — actual UTC process/run scope for the three final
  campaign runs.
- `actual-test-inventory.txt` / `actual-test-list.txt` — the actual libtest
  executable path, byte length, SHA-256 and its full named-test list.
- `baseline.tsv` — per case/boundary immutable baseline inventory:
  relative path, byte length, mtime in ns, SHA-256. The corresponding bytes are
  retained under `baselines/<case>/<boundary>/`; a fresh run copy was verified
  against this inventory before execution.
- `observations.tsv` — declared external observations collected from the
  captured attempt journal: relative path, length, mtime and SHA-256. The
  controlled fixture admission checks these again before the branch resumes.
- `exactness.tsv` — four rows (2 cases × 2 boundaries): original, clean edit1,
  resumed edit1 and second-edit artifact digests; PDF semantic summary;
  boundary state (pages, object slots, images, image bytes, imported documents,
  fonts, live nodes, buffer, endlinechar, pending token, current input,
  FileLayer prefix/buffer summary); cursor and admission line counts; prefix
  continuity count; observation count; no-replay/snapshot-stable/no-capture
  flags.
- `timing.tsv` — 5 measured rows per case/boundary after two warmups.
  `capture_ms` is live VM → retained snapshot; `edit_ms` is the test-only
  admission plus `FileData.lines` replacement; `instantiate_ms` is retained
  snapshot → independent branch; `continuation_ms` is branch resume → finished
  attempt; `clean_setup_ms`/`clean_run_ms` are a clean edited session compile
  from the same exact baseline. `edit_ms` is not a production edit cost.
- `memory.tsv` — one capture per case/boundary; process `VmRSS` with 1, 2, 3,
  4, 5 and 8 retained deep copies, first/sustained clone time, the
  allocator-reuse-sensitive `(RSS8−RSS1)/7` marginal, and typed owner counts
  (`group`, `metric`, `value`). Typed counts are not allocator heap bytes.
- `artifacts.tsv` — representative original/clean/resumed/second-edit named
  output union with length and SHA-256 computed together from the retained
  bytes; PDF rows carry the semantic summary.
- `artifacts/` — the representative bytes themselves, per case/boundary and
  variant. These are the bytes verified by `verify_evidence.py`.
- `refusals.tsv` — targeted negative categories; each row records the refusal
  and that the negative produced no branch/output effects. Mutated copies are
  private inputs, not attempt outputs.
- `isolation.tsv` — actual nonempty image bytes/import entry/`CharInfoStore`
  mutation in a branch, the shared-alias check, retained-snapshot stability and
  a later exact branch.
- `settling.tsv` — pass-2 and pass-3 PDF outline titles and the pass-3 PDF
  semantic summary, showing natural hyperref bookmark settling.
- `negatives-summary.tsv` — the original attempt directory was unchanged by
  all negatives.
- `verification.txt` — machine-generated verification summary from the retained
  bytes (created by `../verify_evidence.py`).

Reproduce with `../commands.sh`. The script applies the retained patch to a
clean protected tree, builds the libtest executable serially in the canonical
target, runs the three gated campaigns into a scratch directory, restores only
its own source changes, and verifies the scratch evidence.

`baselines/` is intentionally a copy of the exact pass inputs (including pass-1
aux/out for case A) so `baseline.tsv` and `observations.tsv` can be checked
against actual bytes rather than a hand-assembled table.
