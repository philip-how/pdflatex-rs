# Independent review — GLM edited-continuity one-page preview diagnostic

Reviewer: Grok 4.7, read-only, no child/model call, no build, no engine test, no source/test/doc edit, no suite/corpus/format/timing run, no commit or cleanup.
Started `2026-11-18T10:39:37Z`. Written `2026-11-18T10:46:03Z`. Absolute stop `2026-11-18T10:50:30Z`.
Standalone directory: `/var/tmp/review-grok-edited-preview-20261118T103937Z`.
Earlier review left in place: `/var/tmp/review-grok-preview-20261118T095358Z/REVIEW.md`.
This is not a source GO and not a global pass over the engine. Root owns any later repair and the Sol gate.

## Checkout identity

| Item | Value |
|---|---|
| Candidate | `c7730723858a15fa2414c2b9cb2608a747a12ac3` |
| Candidate worktree | `/home/philip/.t3/worktrees/latex-rs/t3-a3b7480b-ba376547e0a33d8a` (clean; docs commit “record edited-continuity one-page preview diagnostic”) |
| Reviewer worktree | `423da938119ee70bbe065f6a10874ac025a28ed5` at `/home/philip/.t3/worktrees/latex-rs/t3-7c5bab8d-a2e2731d2232bf35` — not treated as the candidate |
| `crates` at candidate HEAD and at `41cc4554` | `475c6a7c95fa465717e14f961f71ddf933defe3e` |
| Diff `41cc4554`..candidate HEAD under `crates/`, `Cargo.toml`, `Cargo.lock`, `vendor/`, `scripts/` | empty |
| Accepted accounting | 834/0/66, schema 33, not rerun |

## Verdict

The temporary diagnostic implements the intended edited-owner proof and the stale-request control. The passing run is not only a green label.

The edited session is FieldSensitive with continuity enabled, fixed clock `946684800s/0us`, captured terminal, and closed stdin. The declared edit is written to the live main before admission. `admit_main_suffix_edit` / `instantiate_edited` and `snapshot_staged_replacement` are the existing seams. Prospective `to_generation 1` / `head_after 2` stay on the snapshot; the live counters stay head 1 / request 2 / generation 0 through capture and both exports. Preview clones are `deep_clone_vm` plus the existing one-page finalizer, then dropped. The same edited owner commits, and its PDF/log/aux/terminal/status match an oracle copied from the real prepass world plus that edited main. A separate context refuses `CommitError::ContinuityNotReady { reason: "stale source request (latest epoch 3, ticket 2)" }` with the run-directory inventory unchanged, including inode and mtime. Production guards are not edited. The patch is four `#[cfg(test)]` files and was present for the build.

No material defect in that bounded claim.

## Scope actually reviewed

Packet `docs/trial/edited-page-preview-diagnostic-2026-11-18/` on the candidate: `REPORT.md`, `FAILED-RUNS.md`, `SOURCE-PINS.txt`, `commands/temporary-cfgtest.patch` (full), `commands/run-diagnostic.sh`, `commands/precheck.txt`, `commands/test-execution.log`, `commands/restore-trap.log`, `commands/frozen/{freeze-time,frozen-sha256,test-list}.txt`, `commands/worktree-patched-file-sha256.txt`, `render/verify.py`, `render/verify.json`, exit files, PNG headers, `facts/*`.

Accepted source, read for the seams the claim uses: `SessionProfile::default` (`mod.rs` stdin `Closed`, terminal `Capture`), `CompileAttempt::commit` / `continuity_guard_for_commit` (guard before `take_attempt_layer`), `ContinuityError::StaleSourceRequest` display, `snapshot_staged_replacement` (prospective `to_generation` / `head_after`, `capture_generation: to_generation`, no live counter write), `fingerprint`, `copy_file_preserving` / `copy_tree_preserving` (`std::fs::copy`).

Tests covered, and only these two:

- `session::edited_preview_tests::edited_continuity_staged_snapshot_preview_and_same_owner_commit`
- `session::edited_preview_tests::edited_continuity_newer_same_byte_request_refuses_before_durable_effects`

Artifact checks, not a re-execution: on-disk passing helper rehashed to `787f373009d886c441f763c0aabbf9e6e231183a76dd532986e1ed13b4eefd18` / 109,522,952 bytes; both failed helpers rehashed to the pins in `SOURCE-PINS.txt`; packet PDF shas; surviving `/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012/primary/{oracle0,oracle1,run}` inodes; PyMuPDF text on the packet preview and on clean/attempt page 2; PNG IHDR sizes. `pdftoppm` was not rerun. The helper was not launched.

## What the proof actually does

Live disk edit. `build_edited_context` writes `ARTICLE_SOURCE`, warms two ordinary passes, copies that baseline into `run`, and only then replaces the one original marker in `run/main.tex`. It asserts the live bytes before `request_source_revision` and `admit_main_suffix_edit(EditedInput::Disk)`. `facts/prepass0-inventory.tsv` main.tex is sha `59292b0e…` / 602 bytes / nlink 1. `facts/prepass1-inventory.tsv` main.tex is sha `dab0616d…` / 609 bytes / same inode `11584748` / nlink 1. Replacing the marker in the packet `source/article.tex` reproduces those two digests.

Profile. `field_sensitive_continuity_profile` sets `ContinuityPolicy::Enabled`, `ObservationPolicy::FieldSensitive`, and the fixed clock, and otherwise uses `SessionProfile::default`, whose terminal is `Capture` and whose only stdin policy is `Closed`. The EndPreamble snapshot asserts `capture_request_epoch == 1`, `capture_head == 0`, and a `MetaProbe` ledger entry. The predeclared “ClosedStdin” line is backed by that default, not only by the label.

Oracle provenance. P0’s oracle is `copy_tree_preserving` of `run` after the prepass inventory and before `try_continue` / `commit`. E1’s oracle is the same copy after the live edit and before the edited request, admission, and continuation. `copy_file_preserving` is `std::fs::copy` plus timestamp restore, so the oracle is a new inode. Surviving evidence: `oracle0/main.tex` inode `11584756` sha `59292b0e…`; `oracle1/main.tex` inode `11584768` sha `dab0616d…`; `run/main.tex` inode `11584748` sha `dab0616d…`. `oracle0/main.pdf` sha `1e2c5532…` (59,263 bytes, the pre-edit warm PDF in prepass0) differs from `oracle1/main.pdf` and `run/main.pdf`, both `1a1af553…` / 59,717 bytes, inodes `11584767` and `11584747`. The oracle session is `plain_profile`: fixed clock, continuity left disabled. That is the bound ordinary oracle. No candidate aux is copied back.

Staged capture. The patch calls `snapshot_staged_replacement` and asserts `from_generation 0`, `to_generation 1`, `head_before 1`, `head_after 2`, `request_epoch 2`, and snapshot `capture_generation 1`. That last field is the existing snapshot-local prospective generation (`snapshot.rs` sets `capture_generation: to_generation`). Immediately afterwards the live triple is still `(head 1, request 2, generation 0)`. The patch does not call `begin_staged`, `capture_staged`, `select`, `promote_staged`, or unedited `instantiate`. Pause uses `try_continue_until(ShippedPageTarget(2))` and asserts `status.pages == 2`.

Finalizer-only clones. Two `deep_clone_vm(staged.captured_vm())` calls, each passed to `export_one_page_preview`, then dropped. The export takes the clone’s document, keeps the last committed page, clears that clone’s dest-name table, and calls `PdfDocument::finish`. It writes with `create_new` outside the attempt root. It checks the selected page/content/resources hashes still match the pre-finish bodies. There is no `try_continue` and no `commit` on a clone. After both exports the test re-reads the owner `PreviewFacts`, the staged `PreviewFacts`, both fingerprints, and the live counters.

Same-owner commit. `edited.try_continue()` then `edited.commit()` on that same attempt. The seal must bind `owner_branch_token` captured before the snapshot, with head 1→2, request epoch 2, generation 0. `assert_same_pass` compares status pages, terminal bytes, artifact bytes, and durable published bytes with oracle1. The test also compares the published PDF bytes with `oracle1/main.pdf` and rejects a published name containing `preview`. Packet `attempt/main.pdf` and `clean/main.pdf` both hash to `1a1af55337366d6a0b4be827221e4b70dc99194b62f2669cfc597c40a8b3139a`. Separate terminal files: `e1-terminal.bin` and `oracle1-terminal.bin` both `bcc7222e85bb90926531486340f19207e19608d5a205d568f1eec952adc42123`; `p0-terminal.bin` and `oracle0-terminal.bin` both `9f9b3fb50f2e56edbe2b54c1275720e63b94ab8cb602ff2807b162dda08da791`. The edited pair and the original pair differ. All four status files are `exit_failure=false` / `pages=3`.

C / staged immutability. `assert_c_unchanged` compares C’s fingerprint and the staged fingerprint plus staged `PreviewFacts` after the exports and again after the commit. The fingerprint helper is the existing cheap digest (job, page count, token/mode, node/eqtb/file/font/image/import counts, input bounds, journal length). The owner and staged page/content/resources body hashes are the stronger check, and they stay `18015244…` / `125f54fc…` / `bcbaffa7…` with page 11, content 12, resources 10.

Stale control. Separate `CONTROL_OUT`, same builder through one valid pause, staged capture, and preview-a. Inventory of `run` is recorded, including length, mtime, inode, nlink, and sha256. A second `request_source_revision` of the same `Disk` main leaves the file bytes unchanged and moves the live epoch to 3. `try_continue` reaches 3 pages with live head still 1. `commit` must be `ContinuityNotReady` and the Debug text must contain `stale source request`. Post-refusal inventory equals both the pre-continue inventory and the pause inventory. Live generation stays 0. The owner state must not be `Unknown`. `facts/control-facts.txt` records the exact reason `stale source request (latest epoch 3, ticket 2)`. In accepted `commit`, `continuity_guard_for_commit` calls `check_publication` and returns `ContinuityNotReady` before `take_attempt_layer`. `StaleSourceRequest`’s display is that epoch/ticket sentence. The preview file is allowed to remain. The test records no UI, cancel, or display-ticket claim.

Renderer. `verify.py` puts renderer exits, equal dimensions, and equal decoded RGBA into `render_ok`, and puts page-dict / decoded-content / resources equality, parsed `/PTEX.FileName` basename versus `embedded_base`, PNG 480×260 8 bpc DeviceRGB Flate, and extracted edited text into `structural_ok`. `verify.json` has `overall: true`. Independent of that script: all four packet exit files are `0`; PNG IHDR is 1241×1754 and 2481×3508; PyMuPDF on packet `preview/preview-a.pdf` page 1 and on `clean/main.pdf` and `attempt/main.pdf` page 2 contains the full marker `Selected page two EDITED text A B a.` and does not contain `Page three text` on that page. Preview subset tags in `verify.json` are `OHCNLL+CMBX12`, `BWTXUI+SFRM1000`, `ZHZPNY+CMR10`. The report does not require those tags or FontFile bytes to equal the full PDF. Exact publication equality is the same-owner PDF hash above.

Build versus empty protected diff. `SOURCE-PINS.txt` and `REPORT.md` identify the built tree as local base `f5e21e6f243dc25accb40ba2d6da70362ca3c27f`, whose protected diff to `41cc4554` is empty, plus patch sha `162d06430111dfe69862b18c3249e63b89e4b941fb0adcee64f7e1351711bbc8`. That patch sha matches the packet file. `commands/precheck.txt` at `10:18:43Z` already lists the four dirty cfg(test) paths while the protected diff is 0 bytes. `commands/cargo-05-build.log` compiles `lrs-vm` from the candidate worktree. The phrase “protected diff empty” in the report and in `restore-trap.log` is the committed tree versus `41cc4554`, and the trap runs on driver EXIT after `git checkout` of the three tracked files and removal of `edited_preview_tests.rs`. It does not say the patch was absent while the helper was compiled. Three executed hashes are distinct: passing `787f3730…` / 109,522,952; 10:28 `4f5d210e…` / 109,526,640; 10:25 `f01227ab…` / 109,556,504. I rehashed all three on disk.

Process. `commands/frozen/freeze-time.txt` is `2026-11-18T10:31:53Z`. `test-list.txt` ends `542 tests, 0 benchmarks` and names both diagnostic tests. The execution log’s passing section starts `2026-11-18T10:32:01Z` by reprinting hash `787f3730…`, then both tests exit 0 (4.46 s, 2.99 s, 541 filtered). The 10:25 transcript panics `warm baseline pass 1 failed`. The 10:28 transcript panics `pause edited owner: AlreadyFinished` at the old `try_run_until` call. Those trees and both failed binaries remain under `failed-runs/`. The driver trap restores only the four patched paths. No cache deletion is in that script.

## Ranked findings

No material defect.

Non-blocking notes, none of which make the retained green false:

1. **Report pause sentence over-counts fonts.** `REPORT.md` step 4 says the pause has “5 fonts”. The test’s pause `PreviewFacts` record `owner_before.font_count=3` (`PdfDocument` font list). The test asserts only `font_count > 0`, plus a non-empty image-data list and `pdf_imports.open_count() > 0`. `verify.json` `type1_count` is 5 on the finished preview, which includes the two form-internal Type1 objects. The pause fact and the finished-file fact are both real; the report sentence merges them.

2. **Verifier gate is slightly looser than the facts it records.** `structural_ok` requires the extracted word `EDITED`, `type1_count >= 3`, and at least one encoding object, and it does not fold `candidate_equals_clean_pdf` or the full-marker flags into `overall`. The JSON still records full-marker true on both pages, `type1_count` 5, three Difference encodings, and `candidate_equals_clean_pdf: true`. The engine test is what rejects a PDF mismatch. Independent hashes and a PyMuPDF read match those recorded facts. Subset-tag inequality with the full file is outside the required claim.

3. **Candidate P0 PDF is not a separate retained file.** E1 commits over `run/main.pdf`. P0 equality is the in-process `assert_same_pass`, plus the retained `p0` / `oracle0` terminal and status pair. `oracle0/main.pdf` still exists, nlink 1, and matches the pre-edit warm PDF sha `1e2c5532…`.

## GLM evidence against the previous ordinary diagnostic’s process gaps

Compared with the ordinary one-page packet reviewed in `/var/tmp/review-grok-preview-20261118T095358Z/REVIEW.md`:

- The passing debug helper is frozen before it runs: `10:31:53Z`, 542-name `--list`, hash and size, then execution at `10:32:01Z`. The on-disk binary still matches. That closes the earlier retrospective-pin gap for this packet.
- Failed runs stay on disk with their own hashes, sizes, and the execution transcript. The driver does not delete caches or evidence.
- Terminal pairs are separate files, and the original pair’s digest differs from the edited pair’s digest. Status pairs are separate files. That closes the earlier single-terminal-file gap.
- The renderer predicate consumes the recorded exit codes. `PTEX.FileName` is parsed from the Form object and compared with the fixture basename. Preview FontFile / subset-tag equality with the full PDF is stated as out of scope, which matches the binding.

The fixture is one three-page article, one declared edit, two warm passes, page 2, and one same-byte epoch bump. That narrowness is honest. It is the coverage above, not a source GO.
