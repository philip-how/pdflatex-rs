# Private V12 two-output hyperref suffix-edit checkpoint

Status: implementation + positive/negative evidence complete; **root Sol HIGH
review pending**. This is not a public editor/API and makes no latency claim.

## Exact source

| Item | Value |
|---|---|
| Feature branch | `t3/v12-hyperref-suffix-edit` |
| Base | `3445eb59b105c36aa24c733d029d8e8b3340abf2` |
| Initial implementation | `2703e6e58c2882b8f7dae0b62536737e65bf3cac` |
| **Final source/test commit** | `bf1831eb9f37b148c7b49f098113365fae458de9` |
| Docs commits | `c47f3ae62a1dfb70a33f53652db9a6b1fcfa7e97`, `084a44301aaccc2961e97c9b91a301ed6c5856ed` |
| Remote branch | `origin/t3/v12-hyperref-suffix-edit` (source commit verified equal before this final docs metadata update) |
| Source tree digest (`git ls-tree -r <commit> -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo \| sha256sum`) | `d39dbd01b89b42852a67b457c1b522fc9d3d3af907ec820f54b0b0b789e043b6` |
| Base tree digest, same command | `e38081a658c02f6fe3984858e4b7da52671ccaf00fb4f91e6a906a2afe967fd5` |
| New module | `crates/lrs-vm/src/checkpoint/loaded_two_output_edit.rs` (SHA-256 `e4988818c8ddd3f964a9d20bd5e55aec75665322bb980af73ebba313a8d5a89f`) |
| Tests | `crates/lrs-vm/src/checkpoint/tests.rs` (SHA-256 `37dfd11b4d6ae596ec91388bd2c9b3f297c39d80c1a95c259c8272cafa86fba8`) |
| Checkpoint hook | `crates/lrs-vm/src/checkpoint.rs` (SHA-256 `e02f3f886ad71f2a7a95613e90a5ae2b9cd9dd87083c351d577a853bf761a724`) |
| V11 unchanged | `git diff 3445eb59 bf1831eb -- loaded_two_output.rs loaded_edit.rs loaded.rs dump.rs snapshot.rs lib.rs` is empty |
| Format (unchanged) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` 11,326,570 B SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Schema | 33, unchanged |

## What was implemented

A separate crate-private V12 family:

- Magic `LRSCKPTC`, frame `LRSCKFRC`, version 12, profile
  `loaded-format-stable-vmode-latex-article-two-output-outline-edit` v1,
  engine identity `.../checkpoint-v12-loaded-format-two-output-outline-edit-r1`.
- Outer envelope stores the **exact encoded V11 bytes**, their SHA-256, the V7
  `EditPrefixIdentity`, the original full `SourceIdentity`, and the exact
  immutable raw prefix bytes.
- V12 capture admission runs before V11 consumes `State`: V7
  `validate_profile_host` + `capture_prefix`, canonical-source admission,
  prefix/source/main-line/cursor/endlinechar association.
- V12 admits only canonical LF sources: every physical line is LF-terminated
  and equal to its translated bytes (identity xord, no CR-before-LF, no
  trailing spaces, no final partial line). This makes the original full source
  uniquely reconstructible from the nested V11 lines, so the raw prefix is
  bound exactly to the original `SourceIdentity` without storing the editable
  suffix or adding authentication. Non-canonical sources are refused at
  capture.
- After V11 capture, the nested V11 source row is rebound to the same
  prechecked read, so a concurrent source rewrite cannot create a late typed
  refusal. Remaining post-capture failures are internal serialization/storage
  errors, not admission refusals.
- Resume validates the outer header, exact inner bytes/SHA, inner V11
  header/identity, original source/prefix reconstruction, current edited
  prefix/current buffered line/cursor/endlinechar, and the unread suffix.
- It derives an **ephemeral** V11 capsule by changing only:
  `source.len/sha256`, `file_history[0].len/sha256/lines_sha256`, and
  `state.files[0].lines`. `FormatState.files` is mutated directly; there is no
  restore+recapture, so serde-skipped context is not dropped.
- The derived V11 capsule is never written to disk or returned as an ordinary
  V11 capsule. The original nested bytes remain the audit record.
- Resume then calls the unchanged V11 full-load/prepared-format entry points,
  so V11 remains the single owner of both aux/out input baselines, raw
  receipts/phases, named write registers, destination/outline/token
  ownership, append acquisition, same-VM retry and late-lookup rollback.
- No V11 allow-edit flag, no public CLI/API/primitive/dispatch hook, no
  schema/lfmt change, no duplicated rollback, no post-shipout/PDF transaction,
  image, font-runtime or microtype support.

## Positive proof (independent processes, normal stack)

Test: `checkpoint::tests::loaded_two_output_edit_suffix_reuse_matches_clean_edited_pass2`.
Frozen libtest executable `11b2b39ed5582cca8b5b6cec5725f4ab81bbd14e4a3767116071a0a995759615`.

Fixture: the reviewed V11 hyperref article plus
`\everyjob={\message{REPLAYED-EVERYJOB}}`; original 597 B
`f53c6239...`, prefix 512 B/14 physical lines
`365e1dbe...`, edited 669 B `cd9bf88d...`.

Proof performed:

1. Native pass 1 original; unchanged V12 capture at the `|` marker and both
   full-load and prepared-format resumes reproduced all four pass-1 artifacts
   byte-for-byte.
2. Genuine pass 2 from the **same** pass-1 aux/out (462 B `1f22ecfb...`,
   251 B `467ae792...`); capture at the marker. Captured pass-2 prefixes:
   aux 138 B `c11b9095...`, out 0 B, log 7902 B.
3. Actual suffix edit; clean edited pass 2 from the **same** pass-1 aux/out;
   all four artifacts differ from unedited pass 2. PDF `c32b0cdc...` 50,513 B,
   aux `8b5c7a98...` 827 B, out `55f80647...` 517 B exactly match the declared
   fixture. The log hash is path-dependent; the test compares the same absolute
   job directory, not a hard-coded log hash.
4. Restore captured prefixes, remove PDF, fresh full-load and prepared-format
   V12 resumes; all four outputs equal the clean edited pass 2 exactly.
   `HYPERREF-PREFIX-ONCE` occurs once, `This is lrs-vm` once,
   `REPLAYED-EVERYJOB` zero times.
5. A second actual suffix edit reuses the immutable capsule bytes; a fresh V12
   resume again equals the clean second-edit pass 2 and the capsule hash is
   unchanged.
6. PDF semantics: one page, named destinations include `Doc-Start`, `page.1`,
   `section.1`, `section.2`, `subsection.1.1`, `subsection.2.1`; GoTo and URI
   links resolve. The PDF `/Outlines` tree stays exactly the reviewed two
   entries. The new `.out` bookmark exists but is **not** claimed visible in
   the pass-2 PDF outline; it appears on the next natural pass as documented.
7. Field-diff: re-encoding the derived V11 capsule with only
   `source.len/sha`, `file_history[0].len/sha/lines_sha`, and
   `state.files[0].lines` reverted is byte-identical to the original nested V11
   bytes. Source path, history rows `1..`, file rows `1..`, outputs, receipts,
   PDF, format, host and log are unchanged.

`evidence/positive-RESULTS.txt` is the test's own summary.

## Negative proof

Test: `checkpoint::tests::loaded_two_output_edit_negatives_are_fail_closed`
(`evidence/negative-run.out`, exit 0, 28 named controls/refusals).

Covered before effects:

- B1 consumed LF, B2 buffered `|`, B3 trailing space in a prefix line, B4 byte
  0, B6 no unread suffix; all captured prefixes unchanged, no PDF.
- B5 current buffered line, buffer byte, `loc`, `first`/cursor and outer
  `\endlinechar` mismatches.
- B7 normalized-equal/raw-different pair: V12 CRLF capture is refused; a
  genuine V11 CRLF inner capsule paired with the outer prefix **and** the
  outer original identity is refused by canonical source reconstruction.
- B8 inner bytes changed without updating the bound inner SHA.
- B9 duplicate stream id; B10 register retarget; B11 aux input baseline byte
  change (V11 file-history/baseline refusal); B12 raw receipt phase.
- B13 main-source `\pdffilesize{\jobname.tex}`: V11 re-observes the current
  edited file and refuses; no main-source path exemption.
- B14 format SHA, TCX environment and alternate source path (output directory
  remains V11-owned).
- B15 non-main history digest; B16 cyclic outline graph with refreshed digest;
  B17 empty PDF token table; B18 log bytes.
- B19/B24 suffix `\input{lookup-late.tex}` after `\immediate` writes to
  **both** `\@mainaux` and `\@outlinefile`: unrecorded-lookup refusal restores
  both captured prefixes and the log, removes only the attempt output, keeps
  the unrelated file, no PDF.
- B20-B22 log/aux/out append acquisition failures each leave the VM fresh and
  prefixes unchanged; B23 same-VM retry then exactly equals the clean edited
  pass 2.
- A refused capture with a missing source continues in the same VM and
  reproduces the native first pass exactly.
- A fresh valid V12 capture after all refusals still settles to the clean
  edited pass 2.

## Pre-review

One independent DeepSeek child (`opencode-go/deepseek-v4.1-flash`, variant
max, isolated tool-prepared worktree) reviewed commit **2703e6e5** only; see
[PRE-REVIEW.md](PRE-REVIEW.md). It found:

- BLOCKER: the stronger hybrid that rewrites the outer original identity to a
  CRLF inner capsule was accepted. Fixed by canonical source reconstruction +
  exact raw-prefix binding; B7 now includes the strong hybrid and passes.
- MEDIUM: a late post-V11-capture source race could return a typed refusal
  after `State` consumption. Fixed by rebinding the nested source row to the
  prechecked read; normal admission refusals are before consumption. Internal
  serialization/storage failures remain terminal and are not represented as
  admission refusals.
- MEDIUM: B24 did not grow both owned prefixes before the late lookup. Fixed;
  the test now writes to `\@mainaux` and `\@outlinefile` and asserts rollback.
- LOW: field-diff reverted entire structures. Fixed to revert only the declared
  allowlist; extra path/non-main assertions added.
- LOW: PDF outline count/absence not pinned. Fixed: exactly two TOC entries and
  no `Edited destination` in the pass-2 PDF outline.
- INFO: stack/boxed decode, public surface, unchanged V11/V7 were confirmed.

The final commit `bf1831eb` was **not** independently pre-reviewed; the fixes
above were verified locally by the implementing agent. Root Sol HIGH review is
required.

## Tests and accounting

One final native `cargo test -j1 -p lrs-vm -p lrs-kpse` after final source:
**590 passed, 0 failed, 68 ignored**, 24 test binaries, exit 0
(`evidence/final-cargo-test.out`). Versus the supplied `587/0/66`, this is
exactly `+3 passed, +2 ignored`: three new unit tests plus two ignored V12
independent-process tests. Schema 33 and format bytes unchanged.

Older affected profiles were run once on the final source with the retained
genuine format: V6 loaded article, V7 suffix edit, V8 aux second pass, V9
paragraph, V10 PDF shell, V11 hyperref positive/negatives/append-retry-late
lookup/outline-attr; all exit 0 (`evidence/final-*.out`).

Frozen libtest executable:
`frozen/helpers/lrs_vm-libtest-v12-bf1831eb`,
91,802,456 B, SHA-256
`11b2b39ed5582cca8b5b6cec5725f4ab81bbd14e4a3767116071a0a995759615`.
`--list` reports **299 tests, 0 benchmarks**, including the five V12 names
(three unit + two ignored) and the old V6-V11 names
(`evidence/libtest-list.txt`).

## Limits / no claims

- Not a public editor, CLI, primitive, dispatch hook or API.
- No format/schema change; no post-shipout, PDF transaction, images,
  font-runtime or microtype support.
- No generalized hyperref outline behavior: the new `.out` bookmark is not
  visible in the pass-2 PDF outline.
- Only canonical LF main sources are admitted by V12. CRLF/trailing-space/final
  partial-line sources are refused at capture.
- Integrity is not authentication; the non-hostile capsule model is unchanged.
  A self-consistent re-frame of both outer and nested identity fields is not
  claimed to be detected.
- No corpus/reference/full-108 campaign, format build, performance timing or
  incremental-editor latency claim. Corpus remains 106 verified + accepted
  14505/08149 limitations + font-six-only deferral.

## Storage

All builds used the canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target` serially,
`CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`. No duplicate target. Final
free space was ~2.6 GiB, above the 1.5 GiB hard stop. Retained sources,
history, formats, helpers and evidence were preserved; only this task's own
redundant test roots (mutated capsules) were pruned after freezing
representative capsules. See [REPRO.md](REPRO.md) for frozen paths/hashes.
