# Edited-continuity one-page preview diagnostic — actual 2026-11-18

Status: **PASS for this bounded temporary `cfg(test)` diagnostic**. This is not
a source GO, a preview API/UI, a visibility/latency/cancellation claim, or
authorization for a next stage. Production source/config was restored EXACTLY
to the accepted tree (protected diff vs `41cc4554d22dbd793dc1fecab4f939ceb37da9df`
EMPTY) by the recorded restore trap BEFORE this docs-only commit.

Actual start `2026-11-18T10:04:37Z`; frozen helper pinned `10:28:13Z` for the
failed `AlreadyFinished` development run and `10:31:53Z` for the passing run;
both tests passed `10:32:01–10:32:09Z` (4.46 s + 2.99 s); render/verify
`~10:33Z`; report `10:35Z`. Budget 70–90 min, cap 100, absolute STOP `11:45Z`.

## What was executed

One frozen actual DEBUG libtest helper, built on the sole canonical target
(`CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`), executed directly twice
(`--exact`, one test per invocation), from the current tree pinned by
patch hash:

- helper `commands/frozen/lrs_vm-edited-preview-debug`, 109,522,952 bytes,
  sha256 `787f373009d886c441f763c0aabbf9e6e231183a76dd532986e1ed13b4eefd18`,
  frozen BEFORE execution with a 542-name `--list` including both diagnostic
  tests (`commands/frozen/test-list.txt`)
- built tree identity: LOCAL base `f5e21e6f243dc25accb40ba2d6da70362ca3c27f`
  (protected diff to accepted `41cc4554` EMPTY) PLUS temporary patch
  `commands/temporary-cfgtest.patch` sha256
  `162d06430111dfe69862b18c3249e63b89e4b941fb0adcee64f7e1351711bbc8`
  (4 files, all `#[cfg(test)]`; per-file hashes in
  `commands/worktree-patched-file-sha256.txt`). The accepted HEAD itself was
  never labeled as the built tree.
- full suite NOT run: 2 tests executed, 540 others filtered out

## Primary proof — edited continuity with a real warm aux

Fixture: normal three-page `article` (source below), declared 2 warm ordinary
passes in the baseline directory with the aux byte-stable across them
(373 bytes, sha `a01076693f4c1baade7bca37f872169f7d94d0d156e5ef118ce4eeb4655fff0a`,
`facts/warm-aux.txt`), fixed clock `946684800s/0us`, captured terminal, closed
stdin, **FieldSensitive observation and continuity enabled throughout** the
edited path. Page two carries the explicit `ecrm1000` Type1 face, explicit
`\pdfglyphtounicode` entries, the existing PNG (`loom.png`, 480×260) and the
imported one-page PDF Form (`embedded.pdf`); no custom Pages drawing
attributes, no catalog OCG/color configuration, no cross-page navigation.

1. Original `C` captured at **EndPreamble** (aux read to EOF, back on main
   input); capture epoch 1/head 0; FieldSensitive ledger carried MetaProbe
   entries.
2. Independent **P0 oracle** copied from the actual prepass world before any
   original publication; the same original owner continued and committed
   normally (head 0→1). Full artifact union, terminal bytes, status/pages and
   durable bytes equal the oracle (`facts/p0-*` vs `facts/oracle0-*`).
3. Declared unread main edit written to the **live disk** before admission and
   any derived capture (`Selected page two text A B a.` →
   `Selected page two EDITED text A B a.`); page three retained as the unread
   suffix. Independent **E1 oracle** copied from the actual prepass world plus
   that same edited main before any candidate continuation (no candidate
   postoutputs adopted).
4. New explicit source request (epoch 2), unchanged full
   `admit_main_suffix_edit`/`instantiate_edited` → the SAME edited owner.
   Paused at actual shipped page 2 via `try_continue_until(2)`;
   `status.pages == 2` exactly (no relabel); pending raw objects empty, no
   in-flight form, 3 document fonts at the pause, image data present, embedded
   import open. The finalized preview contains 5 Type1 resource objects including
   the two inside the imported Form.
5. Existing `snapshot_staged_replacement()` called with every guard
   unchanged and PASSED: checked parent/source/revision/closure,
   owner/head/request/generation/world/root all validated. Its binding records
   only snapshot-local prospective `to_generation 1` / `head_after 2`; the
   LIVE session stayed head 1 / request 2 / generation 0 through the capture
   and both exports. No staged pool, no retain/select/promote, no generation
   advance, no commit seal minted, no `Original` relabel.
6. Temporary test-only friend: `deep_clone_vm(staged.captured_vm())` twice;
   each clone consumed only by the existing one-page view + existing
   finalizer, writing external diagnostic PDFs outside the attempt root,
   FileLayer, overlay and commit set. The two exports are byte-identical
   (57,152 bytes, sha `08b23cc8fc57d4809c1c8969e4da4052325b297925f9a4e76002e98d3eec067b`).
   Clones were dropped; never resumed, never committed.
7. The SAME edited owner continued to completion and committed through the
   ordinary verified path: E1 head 1→2, request epoch 2, generation 0, normal
   receipt/seal (seal binds the edited owner's branch token,
   `e1_seal_*` in facts). Full PDF/log/aux bytes, named published union,
   durable bytes, terminal pair and status/pages equal the independent E1
   oracle (`attempt/` vs `clean/`):
   `1a1af55337366d6a0b4be827221e4b70dc99194b62f2669cfc597c40a8b3139a`;
   terminal sha `bcc7222e85bb90926531486340f19207e19608d5a205d568f1eec952adc42123`
   on both sides. `C` (fingerprint `fe3d1df92895c54f`) and the staged
   snapshot (fingerprint `f8c647fb5c9edee8`) stayed immutable through both
   exports and the final commit. No preview path/filename entered the
   publication set.

## Render + parsed structure (independent verifier)

`/usr/bin/pdftoppm` 25.03.0, same flags at both densities; all four exits 0
(recorded per command, and required in the verifier's overall predicate):

| dpi | dimensions | decoded RGBA sha256 | differing pixels |
|---:|---|---|---:|
| 150 | 1241×1754 | `7a39e226422f0712888cd1c0e6898b99fd7adffc6fb309982a3d2e41704c45ca` | 0 |
| 300 | 2481×3508 | `de8cad8383a3a98cfea80198b32595f6492afadfcc5300257c1a43969f5cabbf` | 0 |

`render/verify.json` records the actual parsed facts: preview is exactly one
page; page dictionary, decoded content stream and resources dictionary are
byte-equal to the edited clean oracle's page 2; parent `7` is `/Type /Pages`
with `/Count 1 /Kids [11 0 R]`; catalog/trailer valid with no Info/ID/Outlines/
Names/OpenAction; 5 Type1 fonts all with `/ToUnicode`, 3 with real
`/Encoding` `/Differences` objects; exactly one PNG XObject 480×260 8 bpc
`/DeviceRGB` `/FlateDecode`; exactly one imported Form whose **parsed**
`/PTEX.FileName (./embedded.pdf)` matches the actual fixture basename
(not a hardcoded label), `/PTEX.PageNumber 1`, with resources; the actual
edited text and the full edited marker are present on both the preview page
and the clean oracle page 2 (text extraction). Three unreachable prefix
objects `1,2,3` are retained and reported honestly; no serializer,
renumbering, opaque-body rewrite, slot deletion, body synthesis, reachability
pruning or normalization. Preview subset tags/FontFile bytes are NOT required
to equal the full final document (they legitimately differ); the exactness
claim is the selected-page pixels/content/resources plus the same-owner full
publication equality above.

## Focused stale-request control

Separate context, same warm baseline and admitted edited owner, valid pause +
staged capture + one preview export; then a NEWER same-byte explicit request
(epoch 3, main bytes unchanged on disk), the old owner continued normally
(3 pages), and its commit refused with the existing guard BEFORE durable
effects (before the attempt layer is taken):

```
CommitError::ContinuityNotReady { reason: "stale source request (latest epoch 3, ticket 2)" }
```

Durable inventory identical before/after refusal and equal to the state at
the valid pause; live head stayed 1, request epoch 3, generation 0, owner not
Unknown. The static preview file remains on disk: NO UI stale-display,
renderer-cancel or display-ticket claim is made; no cancellation mechanism
was built. `facts/control-facts.txt`.

## Failed/development runs (retained, honest)

- `10:25Z` — both tests panicked `warm baseline pass 1 failed`: the warm
  baseline directory lacked `loom.png`/`embedded.pdf`. Fixture setup defect;
  fixed by copying both assets into the baseline before warming. No guard,
  profile, renderer or acceptance criterion changed.
- `10:28Z` — both tests panicked `pause edited owner: AlreadyFinished`: a
  paused instantiated branch must use `try_continue_until(ShippedPageTarget)`,
  not the initial-run `try_run_until`. Test sequencing defect only.
- Raw failed OUT trees, the two executed failed helper binaries (with their
  own freeze hashes and `--list`) and every cargo log are retained under
  `/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012/failed-runs/`;
  all three execution transcripts are in `commands/test-execution.log`.

## Storage / process

Root preflight: 5,242,953,728 B free at 10:03 (root 27/28 cleanups, pins
unchanged). Child gates rechecked before every stage: first build
4,965,306,368 B ≥ 4 GiB + 500 MB; later stages ≥ 4.6 GiB ≥ 3 GiB + allowance;
never below the 1.5 GiB hard stop. Sole canonical
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial,
`CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`, no competing writer.
NO cleanup of anything was performed by the child (no `.rlib`/`.rmeta`/
incremental/cache/evidence deletion). The ACTUAL restore trap fired after
every driver run; `commands/restore-trap.log` records empty status/diff and
protected diff 0 bytes.

## Scope / limits

- No public preview API, editor/UI, daemon, latency, copy-cost, cancellation,
  visible-page, performance or source-GO claim.
- No permanent production/API/CLI/guard/schema/format change retained; the
  temporary patch is `commands/temporary-cfgtest.patch`, all `#[cfg(test)]`.
- No fake SourceOpen, no new unchecked VM, no guard stripping, no request
  reseed, no receipt/path exemption, no budget reset, no fixture weakening,
  no `nofiles`, no unedited-continuity `instantiate` bypass (never called).
- No full suite/corpus/reference/format build/timing campaign/children/models/
  Arena. Accepted 834/0/66, schema 33 NOT rerun.
- Genuine format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  (11,326,570 B, sha `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`)
  read-only, never rebuilt. Frozen prior helper
  `/var/tmp/lrs-repeat-root-final-2026-11-17/helpers/lrs_vm-repeated-final-41cc4554`
  retained unchanged, NOT executed.
- Fingerprints supplement the exact-output equality; they do not replace it.
