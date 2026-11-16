# Root identity repair after final review HOLD

Exact source **a5450f4276abb621b7fbbd1580b9aada48d1e812** on
UNMERGED t3/continuity-root-repair. Earlier held candidate591d7b81/source2b4cfd3f
and its helper/proofs remain unchanged. Accepted trial stays705/0/66 until GO.

Final independent Sol review (retained review/REVIEW.md) reproduced replacing
the document root while preserving every child inode/byte/mtime, both before
admission and after admission/before rebinding. Old candidate silently adopted
the new live publication_parent and published successfully.126 focused tests
passed, including earlier F1/F4 repairs; R1 is a new physical-lineage defect,
not a claimed semantic PDF mismatch or a concurrent-filesystem race.

## Repair

- Opt-in local baseline now captures canonical root path/dev/ino when it
  captures the directory contents. Missing/non-directory/symlink root
  identity is unavailable. This adds no work to disabled ordinary sessions.
- ExpectedLocalWorld derives root identities from those captured facts,
  requires exact path/order coverage, and includes them in its digest.
  Receipt application remains pure, retains identities, and never reseeds
  them from a current scan. Root len/mtime are not newly captured semantic
  facts; no existing metadata observation is waived.
- validate_current checks the established root identities before scanning
  children, so unchanged child facts cannot disguise replacement. It runs
  during admission and before publication. Rebinding separately checks the
  roots at its entry. Publication coverage also validates the captured roots.
- Physical rebind gets publication_parent from captured root/directory
  world facts, never live metadata. The permitted three-field allowlist and
  all semantic readset/late-read/ticket/source/receipt checks are unchanged.
- Real continuity regression replaces root before admission, before rebind,
  or before commit. It renames children back without copying/touching them,
  asserts their complete inventory (inode/nlink/len/nsmtime/hash) unchanged,
  and requires refusal with no publication, no head/request advance and no
  Unknown (nothing was written). Existing no-reset positive remains.

Root focused33/33 passed43.54s before one final pure captured-root-association
check was added. Final native/genuine run recompiles exact a5450f42 and
repeats the new test and all affected observations/snapshots; actual final
accounting/pins are appended after run completion. No source approval yet.
No helper/format/proof/source/history deletion.

## Final exact-source verification

Final native exited0: **738 passed / 0 failed / 66 ignored**,25sections,
exact sourcea5450f42 with LRS_SNAPSHOT_PROOF=1, explicitUTC/SDE946684800.
This includes all33 active continuity tests and genuine snapshot/edited
continuation proofs, real02010, trace_logs and format_reload_equivalence.
Unit inventory444 names,403 active+41ignored. No corpus/format/timing run.

Frozen actual helper:
/var/tmp/lrs-continuity-root-identity-2026-11-16/helpers/lrs_vm-libtest-root-identity
105300392B, SHA256
`d11ba13ff0bf4fa9557b427700ab5284885188ad17859e1230dcf1d266a3ca82`.
Actual --list444 names/33continuity; copied from finalnativeunit executable.
Full/focused logs,pin and list retained here; no binary committed. Oldheld
helper and review recipes remain under their original /var/tmp paths.

No independent approval yet. One focused Sol HIGH affected-lineage recheck
will assess capture/digest/admission/rebind/commit/receipt transitions and
rerun the held/new counterexamples before any trialmerge.

## Independent R1 closure and manager acceptance

Focused Sol HIGH GO exact9ac3de7a/sourcea5450f42, completed2026-11-16
23:39:58UTC. Root read FULL report, retained report/commands/logs/assessments
under recheck/.54 unmodified independent tests pass; held helper accepts
both original root swaps, repaired helper refuses at admission/rebind and
beforecommit. All child inventories, head1/request2/Current state preserved.
Actual no-reset candidate/oracle outputs still exact. Independent full-suite
accounting738/0/66 reconciled, not rerun. No new material findings. Prior
wholefeatureHIGH accepted all other invariants/F1/F4; R1 now closed.

Manager accepts the existing scoped PRIVATE publication-continuity profile
only; exactsource will be verified on merge. Normalaux Stat refusal remains,
positive nofiles/stableinput scope unchanged; no editor/speed/API/corpus claim.
Original heldsource/helper/review, all proofs and history remain preserved.
