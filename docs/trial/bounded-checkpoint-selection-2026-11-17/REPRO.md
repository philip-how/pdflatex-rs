# Read-only reproduction and provenance

This packet is docs-only. It was produced without a build, test, benchmark,
corpus/reference/format run, timing campaign, helper hash, filesystem cleanup,
fixture copy or source edit. Source claims are read from the accepted tree; the
supplied 770/0/66/schema-33 and corpus accounting is not rerun here.

## Fixed provenance

| Item | Value |
|---|---|
| Worktree head at design start | `a278c6c4b5be1692f217fcdcf38bd4b9d034993d` |
| Branch | `t3/bounded-checkpoint-selection-docs` |
| Accepted executable source | `c8a03d1695760c2ed06b732cded00d88c80b543f` + accepted comment `381fbb53` |
| Crates tree | `4dd5a417528d96c410dfa7ac3f30318686feaace` |
| Supplied accounting | 770 passed / 0 failed / 66 ignored / 25 sections / schema 33 |
| Supplied corpus | 106 verified passes; accepted 14505 bug (strict FAIL) / 08149 NOVERDICT of 108; font-six-only RED deferral unchanged |
| Storage at design start | 3,171,094,528 B free (`df -B1 /`); no build/cleanup/deletion |
| Prior storage record | `/var/tmp/latex-rs-cache-maintenance-2026-11-17-fifteenth.json` (inactive compiler rlib/rmeta only; 311 executable/format pins unchanged) |

Current free is below the 3 GiB future-build headroom. This slice does not
build; a future proof needs root approval plus actual and anticipated peak/
artifact checks at build/run/evidence stages and the hard stop before 1.5 GiB.

## Read-only source inspection

Paths are relative to the repository root; line numbers are from the accepted
tree above.

- `crates/lrs-vm/src/session/mod.rs` — `Session`/policy fields 295–308;
  `Session::new` 311–473; `request_source_revision`/key 512–571; owner
  accessors 573–585; `start` 587–725; `CompileAttempt` 760–780; `commit`
  863–932; commit guard 936–1000.
- `crates/lrs-vm/src/session/snapshot.rs` — targets/boundaries 46–132;
  `SessionSnapshot` 164–186; `try_run_until` 201–239; `try_continue_until`
  253–286; `try_continue` 290–302; `snapshot` 306–393; `boundary` 411;
  `instantiate` 418–455; `same_session` 457–461; `admit_main_suffix_edit`
  466–472; `instantiate_edited` 476–518; `deep_clone_vm` 564+.
- `crates/lrs-vm/src/session/edit.rs` — errors 33–138; `MainSourceBaseline`
  140–161; `MainPrefixIdentity` 163–185; `EditSnapshotBaseline` 187–194;
  `EditReadset` 196–211; `SessionEditAdmission` 213–225; `EditGuard` 249–644;
  `revalidate` 643–694; `validate_readset` 872–1077; `revalidate_local`
  1357–1413; `revalidate_resolver` 1415–1479; `main_prefix_matches` 1486–1550;
  `capture_edit_baseline` 1656–1830; `capture_prefix` 1896+; `admit`
  2040–2107; `build_continuity_admission` 2109–2190; `build_readset`
  2236–2270; `derive` 2274–2322.
- `crates/lrs-vm/src/session/continuity.rs` — policy/key/request 31–161;
  tickets 163–349; owner 351–576; errors 578–657; `MainSourceIdentity`
  984–1116; `verify_source_request` 1120–1169; `ContinuitySnapshot` 1170–1180;
  admission/commit guard 1182–1226; `ExpectedLocalWorld` 1228–1459; receipt
  apply 1461+; `world_digest` 1966+.
- `crates/lrs-vm/src/session/io.rs` — local baseline capture 580–585;
  edit/continuity bind 481–490, 627–631; `FileLayer::commit` 2409–2486+.
- `crates/lrs-vm/src/session/observation.rs` — local kinds/entries/fingerprint
  400–457; capture 460+; ledger; `capture_local_baseline` 783+.
- `crates/lrs-vm/src/host.rs` — `capture_local_baseline_if_observed` 338+.

Docs read: `docs/trial/MANAGER-NOTES.md`;
`publication-continuity-contract-2026-11-16/{CONTRACT,SEAM-MAP,ROOT-RETENTION-
UPDATE-BRIEF}.md`; the prior `checkpoint-selection-design-2026-11-16/
{REPORT,SEAM-MAP,ROOT-ASSESSMENT}.md`; `progressive-pause-2026-11-16/`;
`session-edit-admission-contract-2026-11-16/`; `later-page-checkpoint-2026-11-16/
REPORT.md` as measurement background only. The old design's single-publication
restriction is explicitly not carried forward.

## Manifest

The manifest is self-excluding: it lists the report, seam map and this
reproduction file, not itself.

```sh
cd docs/trial/bounded-checkpoint-selection-2026-11-17
sha256sum -c MANIFEST.sha256
```

To create it deterministically from the three files:

```sh
cd docs/trial/bounded-checkpoint-selection-2026-11-17
sha256sum REPORT.md SEAM-MAP.md REPRO.md > MANIFEST.sha256
```

## Fresh archive verification

Run after the docs commit (approved temp area; no fixture trees):

```sh
tmp=$(mktemp -d /home/philip/.cache/latex-rs-tmp-archive-2026-11-14/opencode/bounded-selection.XXXXXX)
git archive --format=tar HEAD | tar -x -C "$tmp"
( cd "$tmp/docs/trial/bounded-checkpoint-selection-2026-11-17" \
  && sha256sum -c MANIFEST.sha256 )
rm -rf "$tmp"
```

Expected: three `OK` lines and only committed files. This is doc-manifest
verification, not a source test or proof run.

## Worktree and protected checks

```sh
git -C /home/philip/.t3/worktrees/latex-rs/t3-000b4c9e-387786b4eb5ea748 \
  diff --stat a278c6c4 -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git -C /home/philip/.t3/worktrees/latex-rs/t3-000b4c9e-387786b4eb5ea748 \
  status --porcelain=v1
```

Expected: protected diff empty; only this packet's four files added. No source,
test, manager/PLAN, helper, format, corpus, evidence or sibling worktree is
touched. Both remotes must receive the same commit SHA.

## Scope statement

No build, test, corpus, reference, format, snapshot proof, timing, helper hash,
filesystem sweep, cleanup, deletion, PR, main/trial push or new worktree was
performed. The 770/0/66 and corpus numbers are accepted manager-supplied facts,
not new measurements. The report contains no speed, memory or product claim and
does not authorize implementation.
