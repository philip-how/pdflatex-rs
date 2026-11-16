# Aux old-C invalidation: generic Stat overcapture and the smallest exact producer split

Actual UTC: research started **2026-11-16T23:14:55Z**; packet written
**2026-11-16T23:30:00Z**; budget 35–50 min, hard stop **2026-11-17T00:30Z**
before the 00:55 paid-DS buffer. Read-only research; no source/build/test,
instrumentation, helper execution, benchmark, filesystem walk, child/model,
PR, manager/PLAN edit, corpus/schema/gate/font change, or current-feature
weakening. Base and branch checkout: `591d7b81` on isolated docs branch
`t3/aux-observation-research-2026-11-16` (parent candidate remains unreviewed;
this packet neither approves nor imports it).

SAME guard re-verified **2026-11-16T23:23:34Z** by `list_scheduled_tasks`:
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` enabled, bound to
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next **2026-11-17T00:55:00Z**.

## Bottom line

**Yes, for the normal-article aux path the old-C refusal is generic metadata
overcapture, not a genuine aux semantic change.** LaTeX's `\IfFileExists`
calls `\file_full_name:n`, which calls `\tex_filesize:D` (`\pdffilesize`) to
test presence; `\pdffilesize` returns only the byte length. The engine's
session producer then records a generic `Observation::Stat` with `len`,
`mtime`, `inode` and `nlink`, and validation compares all four. P0's legitimate
aux rewrite keeps the same aux bytes/length/inode/nlink but changes `mtime`,
so old C is rejected with `ExternalMetadataChanged`.

This is **not** a reason to waive `Stat`, `mtime`, or receipts. The exact fix
is an **opt-in producer split**: a size probe records only its actual result
(length plus resolved/absence identity); a date probe records its actual
result (mtime, plus date policy already in the captured environment); full
`Stat` remains for consumers that really use identity, and all read/digest/
range/lookup/absence observations remain exact. Current `ObservationPolicy::
Enabled`/continuity behaviour and every current negative stay authoritative.
No global “compare bytes only” or “ignore mtime” rule is proposed.

## Decisive current failure path (source-inferred unless marked measured)

Fixture `NORMAL_TWO_PAGE` is ordinary `article`, no `\nofiles`, two pages. Seed
run leaves a stable `main.aux` (LaTeX writes `\relax` and the last-page gdef;
no labels/page-count change in this fixture). Continuity C is snapshotted at
`AfterFirstShipout`; P0 then completes and publishes the same aux bytes with a
new mtime.

1. During the preamble/begin, LaTeX does `\@input{main.aux}`. The format's
   `\@input` uses `\IfFileExists`; current `\IfFileExists@@` calls
   `\file_full_name:n`; l3's file layer defines `\__file_size:n` as
   `\tex_filesize:D`, aliased to `\pdffilesize` (prebuilt format macro text
   2026-06-01; source-inferred, external format, not repo source).
2. `\pdffilesize` routes `pdfext.rs:422` → `file_size_observed_io`
   (`pdfutil.rs:273`) → `find_input_io` (records `Observation::Lookup`) →
   `Host::file_metadata_io` (`host.rs:750`) → `FileLayer::file_metadata`
   (`io.rs:1169`).
3. `file_size_observed_io` discards the second tuple field:
   `.map(|(len, _)| len)` (`pdfutil.rs:277-278`). The primitive's result is the
   decimal length. The l3 caller only tests non-emptiness and discards the
   number. Neither consumes mtime, inode, or nlink.
4. The ledger nevertheless records
   `Observation::Stat { len: L, mtime: pre-P0, inode, nlink,
   phase: ExternalInputBaseline }` (`io.rs:1203-1216`).
5. P0 writes the same aux through the captured entry (`WriteThrough`), so len,
   content hash and inode are unchanged; its publication receipt advances
   `ExpectedLocalWorld` to the post-P0 mtime/sha
   (`continuity.rs:1421`, file write branch at `1570-1580`).
6. At old-C admission, `validate_readset` matches `Observation::Stat` and
   compares `len`, `mtime`, `inode`, `nlink` (`edit.rs:838-868`). Only mtime
   differs → `ExternalMetadataChanged`. The test deliberately sleeps 1100 ms
   to cross the seconds-resolution boundary (`continuity_tests.rs:1265-1269`);
   without that second crossing the same check can pass, which is itself a
   tell that no semantic field except mtime changed. Existing P2 evidence
   (`docs/trial/publication-continuity-p2-2026-11-16/STATUS.md`, focused log)
   reports the refusal (measured, not rerun here); the trace above is
   source-inferred.

The aux `Read`/`SourceOpen`/`OpenInput` hashes would pass because the bytes are
identical. The generic Stat's mtime is the sole failure for the stable-aux
case. If aux content really changes (page count, labels), the read hashes still
refuse; that is the correct nonconverged multipass case and must remain.

## Smallest coherent next slice (not implemented here)

Add an opt-in **producer-typed scalar probe** beside the unchanged generic
`Stat`:

```text
Observation::MetaProbe { seq, target, probe, phase }
probe = Size { len: u64 } | ModDate { mtime: i64 }
```

- `Size` is produced only by `\pdffilesize`/`file_size_observed_io`; it binds
  the resolved lookup identity, presence/absence, and the length actually
  returned. It does not bind mtime/inode/nlink.
- `ModDate` is produced only by `\pdffilemoddate`/`file_mod_date_observed`; it
  binds the resolved lookup identity, presence/absence, and mtime (the date
  result also depends on captured `SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE`
  policy, already in the environment baseline). It does not bind len/inode/
  nlink.
- Old `Observation::Stat` remains exactly as today for PDF import
  `stat_identity` and any future full-identity consumer; its validation is
  untouched.
- `Lookup`, `Read` (whole/digest/range), `SourceOpen`, `OpenInput`,
  `OutputVersion`, local-world receipts and continuity tickets are unchanged.
- New profile only: `ObservationPolicy::Enabled` (V1) keeps current full-Stat
  producers and tests; a new `FieldSensitive` policy is required for the new
  receipts. Mixing/unknown schema fails closed as edit-unavailable, never as a
  waiver. Current continuity requires observation enabled; the new policy must
  satisfy that gate explicitly.
- Runtime `EditGuard::check_metadata` gains a probe-kind parameter; commit
  `validate_readset` dispatches by probe kind. `expected_world` still validates
  the whole local world including aux mtime, so an arbitrary external
  mtime-only touch of a captured local file still refuses; only the duplicate
  mtime in a size primitive disappears.
- `capture_edit_baseline`/`main_is_unambiguous` must classify `MetaProbe` as a
  file-metadata utility so `\pdffilesize{main.tex}`/`\pdffilemoddate{main.tex}`
  still make main-source editing unavailable.

See `SOURCE-MAP.md` for producers and `PROOF-PLAN.md` for the ranked red/green
matrix, inode-versus-semantic-result cases, and the first normal-article
C→P0→E1→E2 test.

## Limits and unknowns (no win invented)

- This enables only **stable-aux** repeated ordinary article passes. A pass
  that changes aux bytes must use a fresh ordinary pass and C2; old C must
  refuse via the existing read/OpenInput hashes. No frozen-aux promise, no
  new aux bytes injected into an old VM.
- It does not change the current feature’s `Stat` contract, does not enable
  serialized receipt migration, and does not cover loaded-checkpoint/V8 aux
  capsules (snapshot already refuses active loaded tracking at
  `snapshot.rs:310`).
- `Size` still over-refuses a pure existence check if the file stays present
  but changes size; the primitive result itself changed, so this is honest
  producer-level exactness. A macro-aware existence-only receipt would be a
  larger change and is not proposed.
- A same-path, same-result inode replacement of a scalar-only probe is
  semantically identical to the primitive result (see SOURCE-MAP); any actual
  read of that target still binds inode/nlink and bytes. This is a deliberate
  scalar distinction, not a blanket identity waiver.
- Full `Stat` is semantically required for PDF import reuse (len+mtime+inode)
  and `\pdffilemoddate` genuinely requires mtime. Those stay strict; no STOP
  condition for the aux slice.
- Real-article repeated edits remain future proof work; this packet is
  source research plus a proof plan, not a support claim.

## Next direction

Implement exactly one opt-in slice: add `FieldSensitive` observation policy,
`MetaProbe::{Size,ModDate}`, split Host/FileLayer producers for the two
pdfutil call sites, dispatch admission/runtime/commit validation, and keep
every current V1 arm unchanged. Then run the first future RED→GREEN normal
article C→P0→E1→E2 proof in PROOF-PLAN before any broader claim. No source GO,
no merge, no performance claim from this packet.
