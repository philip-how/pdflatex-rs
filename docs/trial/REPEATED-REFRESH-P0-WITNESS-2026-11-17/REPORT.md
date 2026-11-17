# Repeated-refresh P0: checked witness foundation (activation CLOSED)

Status: **P0 implementation only. No repeated-refresh GO, no promotion beyond
the accepted `g0 -> g1`, no second staged capture, no source integration.**
Actual UTC start 2026-11-17 21:21Z; focused evidence 21:44–21:45Z.
Feature branch `t3/bounded-g0-refresh-witness`; local base
`9f08e3ae71a3f57185167319da70ffbdbb4742a2`; source/tests commit
`860e47788dd7bca3933d22ad4c7f4468d4388e25`.
Protected accepted source `fc4cfa5730a540d51a5e044aef74f7b57255d323` /
crates `34e9563d1e1cfae064061d9ffe2638d34ce18989` and accepted
823passed/0failed/66ignored/schema33 are unchanged and were not rerun.

Authoritative ROOT-REPEATED-REFRESH-P0-PLAN.md, the full
REPEATED-REFRESH-DESIGN-2026-11-17 contract/seams/proof packet and the actual
source were read before implementation. The root plan took precedence; no
manager/root PLAN file was edited.

## 1. Implemented P0 plumbing

- `SourceRevisionProvenance::OriginalOpen` now carries the full fixed-size
  original anchor (open sequence, raw length/hash, translated-line hash/count,
  xord hash). `DerivedFromEdit` carries those immutable original facts plus the
  immediate `parent_generation`/parent raw and the admitted raw/request epoch.
  There is no history vector, parent Arc chain, cumulative digest authority or
  live owner in the witness.
- `SourceRevisionWitness { generation, provenance }` is plain data with
  checked `validate`/`matches_source`/`anchor`/`current_raw` helpers.
- `revision_from_snapshot` reconstructs a checked witness from the actual
  immutable original/staged snapshot binding and edit baseline, including the
  continuity main raw identity; no current disk bytes or caller hash are used.
  `check_revision_child` binds parent generation/current raw, the unchanged
  original anchor, admitted raw and request epoch.
- `SessionEditAdmission.parent_revision` is built at admission and carried to
  `CompileAttempt.parent_revision` by `instantiate_edited`. Ordinary/untracked
  attempts carry `None` and allocate no owner/Arc/hash/walk.
- `SessionSnapshot`/`StagedBinding` carry the checked parent witness so a later
  staged admission can rebuild the child provenance without trusting
  self-asserted fields.
- `RetentionAffinity.revision` is installed from the actual original baseline
  at `g0` and from the accepted staged revision on first promotion. `retain`
  refuses an original into a promoted pool; `begin_staged` matches the branch
  parent witness to the live pool revision and affinity current raw/open
  seq/xord; `capture_staged` requires an exact checked child of that parent and
  caches one equal revision across all entries; `promote_staged` rechecks the
  live parent/revision before the existing generation advance/swap.
- The literal `g0` only checks in `begin_staged` and
  `snapshot_staged_replacement` remain in force, with their refusal categories
  and messages. `capture_derived_edit_baseline` retains its original-receipt
  comparison unchanged; it only emits the extended `g0` provenance values.
  No second-stage/second-promotion/positive repeated reuse is activated.
- Existing suffix rewrite, inherited late lookup/resource/scalar closure,
  `install_derived_edit_guard` moves, world/root/request/head/ticket/seal/
  verified-receipt/commit-poison behavior and the current original receipt
  guard are unchanged. Scalar selected-field semantics, imports/full Stat and
  the ordinary disabled fast path are unchanged. No public API, CLI, schema,
  format, capsule or editor surface changed.

## 2. Actual focused verification

Executed on exact committed source `860e4778` with the canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial `-j1`,
`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`, genuine retained format, normal stack
(`RUST_MIN_STACK` unset).

**8 focused tests executed / 8 passed / 0 failed** (`focused.log`), covering:

1. witness legal shape, anchor tamper, current/admitted raw, request epoch,
   generation skip and checked overflow;
2. ordinary admission/branch `None` witness with no continuity owner;
3. actual `g0` original witness == live pool revision, missing/malformed parent
   refusal with no staged entry/head/generation change, branch isolation,
   derived-preamble staged immediately, `page1` staged next, exact installed
   `g1` pool revision and original-anchor survival, promoted-pool original
   refusal, checked reconstruction from the real promoted snapshot, actual
   generation-1 second stage full admission/instantiation followed by the
   literal `StageError::Unsupported` refusal before any durable change;
4. the accepted derived-source `g0` provenance/one-receipt neighbor;
5. the accepted controlled `g0 -> g1` green neighbor;
6. the accepted real 2401.02010 stable-aux one-promotion neighbor;
7. the accepted inherited late-lookup alias neighbor;
8. the accepted staged lifecycle/capacity/cancel neighbor.

The full test list has **532 names / 27 refresh names** (`test-list.txt`).
No full suite, corpus, reference, format or performance campaign was run;
the accepted 823/schema33 counts above are not claimed as rerun.

Actual command shape is in `COMMANDS.sh`; complete stdout is in `focused.log`
and the build log in `build.log`. Key commands:

```sh
env -u RUST_MIN_STACK CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
  CARGO_INCREMENTAL=0 TMPDIR=/var/tmp LRS_SESSION_FORMAT=<genuine format> \
  cargo test --offline -j1 -p lrs-vm --lib <focused name> -- --test-threads=1
```

## 3. Frozen helper / list / pins

One final focused helper was frozen after the last build, without overwriting
an earlier helper:

- `/var/tmp/lrs-refresh-p0-witness-2026-11-17/helpers/lrs_vm-refresh-p0-witness-860e4778`
  108483520 B, SHA-256
  `205497491184d49a9a1a1dfe6e2c35de315eb2a89b701d4d561c621e45dd38c3`
  (`helper-pin.json`).
- Genuine format
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  11326570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`;
  it was never rebuilt, overwritten or pinned anew.
- Old helpers, source, history, proofs, formats and runs were preserved.

Storage was checked before the build/run: actual free 4.54GB at 21:41Z, above
the 4GiB first-build rule and far above the 1.5GiB hard stop. The canonical
target was used serially with no competing writer or duplicate target.

## 4. Limits / next gate (root-owned)

- This is a foundational partial stage, not P1/P2 and not a GO. The literal
  `g0` guards still prevent positive repeated promotion; the actual generation-1
  refusal above is the control, not a new repeated-refresh green.
- Changed semantic aux still requires a fresh pass/Session. Late budgets/poison
  remain cumulative and inherited; no resetting or unbounded witness claim.
- The witness representation is O(1) per revision; ledger/resources remain
  cumulative and pools count-bounded per coordinator. No global byte/RSS bound
  is claimed.
- Root owns review/repairs, any later P1/P2 coherent design, DS pre-review,
  final native-genuine/frozen helper+list and Sol HIGH before source integration.
  No automatic next stage and no merge/PR in this window.
