# Proof plan: first red/green plus refusals

Status: test design only; nothing was built or run. Paths are at reviewed
source `35b1c2c0`. No corpus, schema, Cargo, bench or helper changes.

## Placement and reusable helpers

Add one focused `continuity_tests.rs` (registered like `edit_admission_tests`),
or initially append tests to `edit_admission_tests.rs` to keep private helpers
private. Reuse:

- `snapshot_tests::{format_path, scratch, open_session, start, record_files,
  copy_tree_preserving, clean_run, artifacts, terminal, same_nonmain}`
  ([snapshot_tests.rs:17](../../../crates/lrs-vm/src/session/snapshot_tests.rs#L17)).
- `edit_admission_tests::{enabled_profile, paused_snapshot, admission_err}`
  ([edit_admission_tests.rs:11](../../../crates/lrs-vm/src/session/edit_admission_tests.rs#L11)).
  Add local `continuity_profile()` (`enabled_profile` plus
  `ContinuityPolicy::Enabled`) and `paused_continuity_snapshot()`; do not
  change the ordinary helpers.
- Existing tamper precedents `edit_negative_published_pass_baseline_change_refused`
  ([edit_admission_tests.rs:656](../../../crates/lrs-vm/src/session/edit_admission_tests.rs#L656))
  and `edit_negative_post_admission_external_change_poisons_commit`
  ([edit_admission_tests.rs:590](../../../crates/lrs-vm/src/session/edit_admission_tests.rs#L590)).

Do **not** use `progressive_pause_tests::reset_run`
([progressive_pause_tests.rs:98](../../../crates/lrs-vm/src/session/progressive_pause_tests.rs#L98))
or any candidate restore/delete/timestamp operation.

## Fixture

One deterministic two-page article, no labels/refs, fixed clock:

```tex
\documentclass{article}
\IfFileExists{\jobname.aux}{%
  \newwrite\continuityside
  \immediate\openout\continuityside=\jobname.side
  \immediate\write\continuityside{side}%
}{}
\typeout{continuity-prefix-once}
\begin{document}
First page text.
\newpage
Second page text.
\end{document}
```

Seed pass 1 runs in a separate `baseline` directory and ordinary `Session`;
aux is absent there, so `main.side` is absent. Copy the committed baseline to
`run`. Capture `C` at `AfterFirstShipout` of pass 2: aux is a stable
pre-openout input; `main.side` was absent at capture, opened in the captured
prefix, and never observed as an input. This exercises both stale baseline
entries and the stale absent/inode/type preflight condition. Edit marker
`Second page text.` -> `Second page edited text.` / `Second page alternate text.`.

## Red stages (before implementation)

1. `continuity_red_p1_admission_after_own_commit`: seed/copy/capture/commit
   `P0`; write `E1` to `run/main.tex`; call `C.admit_main_suffix_edit`. Today it
   fails with `LocalBaselineChanged` (created aux/log/PDF/side), or an earlier
   typed captured-observation mismatch if the fixture observes one. First
   blocker.
2. `continuity_red_absent_output_preflight_after_own_commit`: after `P0`,
   `C.instantiate`, continue, `commit`. Today `preflight_commit` sees `main.side`
   as `Absent` with no inode while disk has a regular single-link file and
   returns `Preflight` ("target identity/type changed"). Second blocker.
   Retain the fixture; after implementation change the expectation to success
   plus oracle.

## Green: one `C`, same directory

`continuity_one_checkpoint_p0_p1_p2`:

1. Seed/copy. Record `p0_inputs = record_files(run)`.
2. Continuity Session start `P0`, pause at `AfterFirstShipout`, capture `C`.
   Assert `main.side` absent on disk, its ledger event is
   `OutputVersion{Opened, created:true}`, and no `Read`/`Stat`/`OpenInput`
   observed it as external input.
3. Copy `p0_inputs` to sibling `oracle0`; `clean_run` there with original
   source. This is the P0 oracle, never a candidate reset.
4. Continue `P0`, commit. Assert head `0 -> 1`, exact `oracle0`
   artifacts/terminal, all expected names durable.
5. Copy post-`P0` state to `oracle1`; write `E1` only in `oracle1`; `clean_run`.
   Assert candidate changed only in main: `same_nonmain(p0_post, p1_pre)`.
6. Write `E1` to `run`; admit from **the same `C`**; assert
   `Arc::ptr_eq(&C.capture_id, &admission1.snapshot_id)`. Instantiate; assert
   rebound `main.side` is `Regular` with `P0`'s inode and its
   `bytes`/`generation`/position are unchanged. Continue, commit; assert head
   `1 -> 2`, exact `oracle1`, side inode unchanged (write-through, no rename).
7. Repeat for `E2`: copy post-`P1` to `oracle2`, edit/clean-run there; write
   `E2` to `run`, re-admit from the same `C`, instantiate/continue/commit.
   Assert head `2 -> 3`, exact `oracle2`, side/aux inodes still original.
8. Assert `C.fingerprint()` and captured local baseline entries/`capture_id`
   are unchanged; no second `snapshot()`. Count `continuity-prefix-once` in
   each terminal: exactly one, proving no hidden prefix/startup replay.

Both admissions must point at `C`. Same-directory inventories and inode
continuity are the anti-reset evidence; publication count alone is not.

## Required refusal proofs

| Test | Setup | Required result |
|---|---|---|
| `continuity_stale_head_ticket` | Admit `E1` twice from `C` before `P1` commit (second ticket head `1`). Commit `P1`. | Second ticket `StalePublicationHead`; no write. Re-admit after `P1` at head `2`. |
| `continuity_stale_memory_request` | Memory-source continuity session; capture `C`; call `Session::start` again with **same bytes**. | `C` admission `StaleSourceRequest` even though the old private overlay is unchanged. |
| `continuity_pre_admission_owned_tamper` | After `P0`, rewrite `main.pdf` in place same length/inode. Admit `E1`. | Typed refusal (`ContinuityRefused`/`OwnedOutputChanged`/`ReadsetChanged`); head unchanged. |
| `continuity_post_admission_owned_tamper` | Admit/instantiate `E1`; rewrite `main.pdf` same length/inode; continue; commit. | `ContinuityRefused` before first durable write; `record_files` before/after commit identical; tamper not repaired. |
| `continuity_changed_aux_then_fresh_recheckpoint` | After `P0`, change `main.aux`; admit `E1`. Then a fresh ordinary Session completes a full pass over the same durable directory; a new continuity pass pauses and captures `C2`; edit/publish. | Old `C` refuses with `ExternalSourceChanged`/`ExternalInputChanged`/`ExternalMetadataChanged`. Fresh pass and `C2` work; no aux injected into old VM. |
| `continuity_captured_metadata_not_waived` | Separate fixture with captured `Stat`/`\pdffilemoddate` of an external stamp; change only its mtime (same bytes) before admission. | `ExternalMetadataChanged`; no local-baseline/publication receipt waiver. Keep the P0/P1/P2 path free of timestamp setup. |
| `continuity_own_output_satisfies_absence` | Separate fixture captures negative lookup (`\IfFileExists{shadow.tex}`), then `P0` creates `shadow.tex` as owned output. Admit `P1`. | `AbsenceBecamePresent`; no extension/path exemption. |
| `continuity_partial_marks_unknown` | Reuse `fail_after_publications` ([io.rs:2124](../../../crates/lrs-vm/src/session/io.rs#L2124)) with a continuity ticket. | Existing `Partial`; owner becomes `Unknown`; next admission refuses; no restore. |
| `continuity_symlink_or_hardlink_refused` | Continuity output/entry is symlink or `nlink > 1`; ordinary compile still supports it. | `ContinuityRefused` before write; ordinary behavior and existing tests unchanged. |

## Oracle and evidence rules

- Every oracle is copied from the candidate's **actual pre-pass state** into a
  separate sibling directory, then edited there. The candidate is never
  restored, cleaned, re-copied or timestamp-adjusted between `P0`, `P1`, `P2`.
- Compare full named-output set, actual PDF/log bytes, terminal bytes and
  status. `clean_run` returns in-memory artifacts; after commit also read the
  durable files from `run`.
- Assert `same_nonmain` at each transition. Assert inode continuity for
  `main.side` and `main.aux`; later temp+rename is a red flag.
- A test that silently captures a new snapshot or resets a template is a false
  proof, not a continuity proof.
- Add one real-article control (retained 27-page article) before claiming more
  than the minimal fixture. Disclose fixed clock, stable aux and no
  package/image/external-tool/dynamic-dependency/settling coverage.

## First green acceptance and estimate

Green requires exact P0/P1/P2 oracle rows, both blockers fixed, both tamper
refusals, changed-aux invalidation plus fresh recheckpoint, and ordinary
disabled-path regression. Expected effort 8-11 hours across two windows; the
first green test is about 2.5 hours after the owner/receipt/rebind seams exist.
No performance, crash-atomicity, race-free or general-VFS claim follows.
