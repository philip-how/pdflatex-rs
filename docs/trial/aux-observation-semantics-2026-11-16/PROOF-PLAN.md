# Proof plan: producer-scalar split for ordinary-article aux reuse

Status: future plan only. Nothing here was run for this packet; no source,
build, test, instrumentation, helper, benchmark, or filesystem walk was
executed. P2's existing normal-aux test and its 1100 ms sleep are treated as
existing-measured context, not rerun. Current V1 tests must remain unchanged
and green.

## Acceptance target

A future implementation is acceptable only if all of these hold together:

1. **V1 unchanged.** `ObservationPolicy::Enabled` keeps generic full
   `Observation::Stat` and all current negatives, including
   `continuity_normal_aux_old_c_refuses_and_fresh_c2_captures`.
2. **V2 opt-in.** `FieldSensitive` captures `MetaProbe::{Size,ModDate}` from
   the two pdfutil producers only; no global mtime/byte waiver.
3. **Exact normal reuse.** An ordinary `article` with a real aux (no
   `\nofiles`) can reuse one C for original P0 then E1/E2 while aux stays
   byte-stable; each pass exactly matches an independent clean ordinary
   oracle from that pass’s actual prepass filesystem.
4. **No masking.** Date consumers still bind mtime; full-Stat import still
   binds len/mtime/inode; reads/digests/ranges/lookups/absence/local world
   remain exact.
5. **Convergence honesty.** When aux content actually changes, old C refuses;
   a fresh ordinary pass and new C2 are required. No old-VM injection and no
   frozen-aux promise.

## Ranked proof matrix

| Rank | Test (future) | Setup / action | Required result |
|---|---|---|---|
| 1 | `aux_v2_repeated_normal_article_old_c_e1_e2` (first RED→GREEN) | Ordinary two-page `article`, no `\nofiles`; seed ordinary run; C at `AfterFirstShipout`; P0; edit the unread page-2 suffix, admit/publish E1; edit the same suffix again (alternate text), admit/publish E2 from same C if aux remains byte-identical. Same directory; explicit `request_source_revision` without `Session::start`; no deletion/reset/output timestamp rewrite. | **RED before slice:** old C refuses (current `ExternalMetadataChanged`). **GREEN after:** E1 and E2 publish; candidate in-memory artifacts, durable bytes, terminal/status/pages and published aux exactly equal per-pass clean ordinary oracles; PDFs differ; aux exists and is byte-identical P0/E1/E2; C fingerprint/capture_id unchanged; heads/request epochs monotone. |
| 2 | `aux_v2_true_filemoddate_mtime_only_refuses` | Separate fixture with `\pdffilemoddate{stamp}` (same bytes, mtime only +1 s); old C admission after P0. Prefer a stamp outside captured local roots (dedicated `TEXINPUTS` dir) so the date `Stat` is the gate, not local-world mtime. | Refuses `ExternalMetadataChanged`; no durable writes; no receipt/path waiver. Proves V2 did not turn date into a size/existence probe. |
| 3 | `aux_v2_size_mtime_only_reuses_but_size_change_refuses` | Fixture with `\pdffilesize{stamp}` only, stamp in a dedicated `TEXINPUTS` dir outside captured local roots. (a) touch mtime same len; (b) change len at the same path. | (a) old C admits and output exactly matches a clean pass; (b) refuses `ExternalMetadataChanged` (Size), no writes. Separates `Size` from `ModDate` without local-world interference. |
| 4 | `aux_v2_same_path_same_result_inode_replacement` | Scalar-only probe in a dedicated `TEXINPUTS` dir; replace target atomically with same len (size) or same mtime (date), different inode. Compare with a clean pass. | Scalar result identical → admission may pass; no claim that a later **read** passes: if the test then reads the target, `Read`/`SourceOpen` must refuse via inode/nlink/content. Documents inode-vs-result distinction explicitly. |
| 5 | `aux_v2_aux_content_change_same_len_refuses` | After P0, rewrite aux with different bytes but same length; admit edit. | Refuses `ExternalInputChanged`/`ExternalSourceChanged`/`ExternalSourceLinesChanged` via the existing read/source hash; not rescued by `Size`. No writes. |
| 6 | `aux_v2_digest_range_negatives` | `\pdfmdfivesum file{aux}` / `\pdffiledump offset length{aux}`; change content inside/outside the range; zero-length dump. | Digest/read exact negative; range shape/result negative; zero-length remains a no-lookup/no-receipt case. No new scalar path bypasses them. |
| 7 | `aux_v2_lookup_absence_path_alias_negatives` | Remove aux; re-create aux; retarget symlinked aux; hardlink/alias aux or output; main raw utility on `main.tex`. | Absence→present/present→absence, lookup path/origin/symlink change, aliases refuse; `\pdffilesize{main.tex}`/`\pdffilemoddate{main.tex}` still make main editing unavailable. |
| 8 | `aux_v2_late_commit_change_refuses` | Admit stable aux, then before commit change aux bytes, size, or mtime only. | Commit refuses before durable write; output bytes/head/world unchanged. A late mtime-only touch must still refuse via `revalidate_local`/world, proving no blanket mtime waiver; the normal P0 receipt is what makes the immediate post-P0 case legal. |
| 9 | `aux_v2_changed_aux_requires_fresh_c2` | Run one old-C pass whose edit changes page count or a label, so its commit writes a genuinely different aux. Then try the *next* edit from old C. Then fresh ordinary pass over current inputs, new continuity C2, next edit. | Old C refuses on the changed aux at the next admission; fresh pass and C2 succeed; the next edited pass matches its clean oracle. Old VM never receives new aux bytes. |
| 10 | `aux_v2_nonconverged_multipass_requires_each_pass` | Two successive fresh passes where aux still changes (e.g. page/total-page or label convergence). After each pass, try an edit from that pass's checkpoint. | Each differing aux generation refuses its old C until a fresh checkpoint captures the actual current aux; no frozen-aux or one-pass convergence claim. |
| 11 | `aux_v2_real_article_control` | Retained real article (e.g. `arxiv-2401.02010`): unchanged P0 exact; edited old-C refusal; fresh C2. Only after rank 1–10. | Exact unchanged P0 + honest refusal/fresh recovery; repeated real-document success is not claimed by this slice. |
| 12 | Regression | Existing V1 continuity, edit-admission, observation, snapshot, neighbour suites. | All current results unchanged; disabled/ordinary path performs no new probe work; V1 `Stat` full comparison still active. |

## First future RED→GREEN sequence in detail

Use one immutable C captured at `AfterFirstShipout` on an ordinary article
(`\documentclass{article}`, two pages, no `\nofiles`, real `main.aux`), in one
production directory. No reset, deletion, output mtime rewrite, hidden prefix
replay, or `Session::start` for edits.

1. Seed an ordinary run; copy it preserving bytes and mtimes; capture C.
2. P0 completes and commits; head `0→1`; record actual prepass/durable
   inventory and aux bytes.
3. Before each admission, copy that pass’s **actual** production filesystem
   (including real aux) to an oracle directory with bytes+mtime preserved;
   run a clean ordinary compile there in a separate context with no continuity
   and no reused C.
4. E1: explicit source request for edit 1 in the unread page-2 suffix; admit
   from C; continue; commit; head `1→2`. E2: alternate the same suffix; use the
   same C only if aux is byte-identical and C's readset is still valid;
   otherwise this is a fresh-C2 scenario, not a reuse pass.
5. Compare exactly: in-memory artifact set/bytes, durable published bytes,
   terminal, exit status, page count, aux bytes. Assert candidate PDF differs
   across passes; aux is present in every pass; oracle input aux equals the
   candidate’s actual prepass aux.
6. Actual-input oracles: source request bytes/digest equals the edited disk/
   memory input; aux read bytes and hashes equal the prepass aux; no synthetic
   bytes are injected.
7. Repeat V1 normal-aux test unchanged in the same run to prove V1 still
   refuses where full `Stat` is authoritative.

The first test must be red on current source for the right reason: old C
refuses at admission with the generic metadata check, not because the edit or
oracle is malformed. After the slice it must be green with exact oracle
equality.

## Stable aux versus nonconverged multipass

- **Stable aux:** P0/E1/E2 write the same aux bytes. The only changed generic
  fact is aux mtime from P0’s legitimate rewrite. `Size` ignores mtime; read/
  source hashes see identical bytes; the post-P0 receipt world matches the
  published aux. Old C can be reused for further stable edits.
- **Nonconverged:** if a pass changes aux bytes (page count, labels, rerun
  data), old C’s aux `Read`/`SourceOpen`/`OpenInput` baseline no longer matches
  the durable aux. That is a real semantic change and must refuse. Do a fresh
  ordinary full pass and capture C2 from the new actual aux. If aux changes
  again, repeat. The engine must never inject fresh aux bytes into an old VM
  or claim the aux is frozen.

## Exactness boundaries

- `Size` binds the resolved lookup/presence and length only. It intentionally
  does not bind inode/nlink; a same-path, same-length replacement is
  indistinguishable to `\pdffilesize` itself. Any actual bytes consumption is
  a separate `Read`/`SourceOpen`/import event that still binds identity/bytes.
- `ModDate` binds resolved lookup/presence and mtime only. `SOURCE_DATE_EPOCH`/
  `FORCE_SOURCE_DATE` date policy is already part of the captured environment.
- Full `Stat` remains mandatory for PDF import cache reuse and any future
  consumer that reads identity; it is not deleted or globally weakened.
- Local-world validation still compares mtime/inode/sha for every captured
  entry. The normal aux case passes because the verified P0 receipt advances
  the world; a late external mtime-only change still refuses.
- Present lookup with missing metadata in a scalar producer is
  edit-unavailable (fail closed), not an empty/receipt-free success.

## Safety / evidence rules for the future run

Use the canonical existing target, serial jobs, `CARGO_INCREMENTAL=0`,
`TMPDIR=/var/tmp`, explicit UTC/SDE only if already part of the profile, and
the same checkout; no duplicate target, cleanup while another writer is
active, broker/PR, or source GO. New evidence must include exact commands,
actual source SHA, frozen helper pin, per-pass oracle/candidate summaries,
aux bytes and inventory, and all negative categories. This packet itself is
docs-only and makes no source/performance/support claim.
