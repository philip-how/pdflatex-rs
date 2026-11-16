# Source map: producer → actual result → recorded facts

Read-only trace at base `591d7b81`. Labels: **direct** = repo source read;
**source-inferred** = repo source plus prebuilt format macro text
(2026-06-01 `pdflatex.lfmt`, external; offsets cited for audit only);
**existing-measured** = already published in the P2 packet, not rerun here.

## Ordinary article aux event sequence

| # | Event | Evidence | Recorded now | Actually consumed |
|---|---|---|---|---|
| 1 | LaTeX `\@input{main.aux}` → `\IfFileExists` → `\file_full_name:n` → `\tex_filesize:D` (`\pdffilesize`) | format macro text offsets ~8,384,528 / ~9,489,804 / ~8,996,047; source-inferred | `Lookup` then generic `Stat{len,mtime,inode,nlink,ExternalInputBaseline}` | lookup identity + presence; length is the primitive result; **mtime/inode/nlink are not consumed** |
| 2 | `\@@input{main.aux}` opens/reads old aux | `input.rs:171`, `host.read_file_lines_io` → `io.rs:1049` | `Read{Source, result_sha256, whole_sha256}` and `SourceOpen{raw_sha256, translated_lines_sha256, line_count}` | actual raw bytes, translated lines, path identity |
| 3 | `\openout\@mainaux` then writes | `io.rs:1509`, `io.rs:1689` | `OutputVersion{Opened/generation}`, `OutputWrite`, `OutputVersion{Closed}` with `OwnedOutput{generation}` reads | owned overlay version/generation; not durable external disk |
| 4 | P0 commit publishes aux through captured entry | `continuity.rs:1421`, write-through branch ~`1570`; receipt includes post-write `dev/ino/len/mtime/sha256` | `ExpectedLocalWorld` advances to post-P0 facts | whole local world, including aux mtime/sha |
| 5 | E1 old-C admission | `edit.rs:740` `validate_readset`; `edit.rs:1074` `revalidate_local` | validates every captured observation, then the derived world | `Stat` compares all four fields; read/source events compare bytes/identity |

Result: for stable aux, step 5 fails only at the generic `Stat` mtime
(`edit.rs:859-867`). If aux bytes change, step 2's hashes fail — correctly.

## Producer table

| Producer / primitive | Real call path | Actual TeX-visible result and use | Current record | Truly needed for exactness | Generic extra | Label |
|---|---|---|---|---|---|---|
| `\IfFileExists`’s internal `\pdffilesize` (normal aux, classes, packages) | `\IfFileExists@@` → `\file_full_name:n` → `\tex_filesize:D` → `pdfext.rs:422` → `pdfutil.rs:273` → `host.rs:750` → `io.rs:1169` | decimal `len` bytes; l3 uses non-empty as existence and discards the number | `Observation::Stat{len, mtime, inode, nlink}` (`observation.rs:184-192`, `io.rs:1203`) | resolved lookup identity, presence/absence, len | mtime, inode, nlink for a scalar size probe | direct + source-inferred |
| `\pdffilesize` directly | same path; `pdfutil.rs:277-278` `.map(|(len, _)| len)` | decimal length | same generic `Stat` | resolved lookup, presence/absence, len | mtime/inode/nlink | direct |
| `\pdffilemoddate` | `pdfext.rs:390` → `pdfutil.rs:225` → `host.rs:750` → `io.rs:1169` | formatted date from mtime; `file_mod_date_observed` keeps only `modified` (`pdfutil.rs:230-235`) | same generic `Stat` | resolved lookup, presence/absence, mtime; date policy from captured `SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE` | len/inode/nlink for a date probe | direct |
| `\pdfmdfivesum file` | `pdfext.rs:447` → `pdfutil.rs:333` `md5_file_io` → `read_file_io(Digest)` → `io.rs:1086` | md5 hex of whole file | `Observation::Read{Digest, result_sha256, whole_sha256}` | actual bytes (whole sha), result range shape | none | direct |
| `\pdffiledump offset/length` | `pdfext.rs:477` → `pdfutil.rs:295` `file_dump_io` → `read_file_range_io` → `io.rs:1106` | hex of requested range; zero length returns empty with **no lookup/read** | `Observation::Read{Range{offset,requested,returned}, result_sha256, whole_sha256}` | actual whole bytes/range bytes; zero-length no event | none | direct |
| `\input` / `\openin` aux or arbitrary input | `input.rs:171` / `host.rs:560` `open_in_file` → `io.rs:1049` / `io.rs:1296` | translated lines, or stream lines | `Read`/`SourceOpen` or `Read`+`OpenInput` with raw/result hashes | actual bytes, translated-line hash, count, path identity | none | direct |
| PDF import / `\pdfximage` released-document reuse | `pdfext.rs:995` → `host.rs:770` `source_file_stat_io` → `io.rs:1226` `stat_identity` | import cache identity (len, mtime, synthetic/real inode) | `Observation::Stat{len,mtime,inode,nlink}` | **all**: len+mtime+inode are used by the import reuse decision | none | direct |
| Resolver lookup | `io.rs:825` `find_file` / `io.rs:1041` `find_file_bytes` | selected path/origin or absence | `Observation::Lookup{request,format,origin,target,absence}` | request bytes, format, origin, canonical target, absence; fresh re-resolution | inode/nlink are not the lookup identity | direct |
| Local document world | `observation.rs:404` `LocalBaselineFingerprint::capture`; `continuity.rs:1379` `validate_current` | current local files/dirs vs derived world | `LocalEntry{kind,len,mtime,inode,nlink,symlink,sha256}` | full world as currently contracted; changed only by verified receipts | none (not the aux failure; P0 receipt advances it) | direct |
| Generic raw metadata utility on main | `edit.rs:1500-1517` `capture_edit_baseline`; `edit.rs:1557-1571` `main_is_unambiguous` | makes main-source editing unavailable | looks for `Observation::Stat`/`Read` | must also catch new `MetaProbe` | none | direct |

## Inode identity versus semantic result (explicit)

- **Scalar size/date probes.** `\pdffilesize` and `\pdffilemoddate` return only
  a number/date. Their `Host::file_metadata_io` tuple's other field is already
  discarded at the producer (`pdfutil.rs:277-278`, `230-233`). Inode/nlink are
  physical facts of the generic stat, not part of the TeX-visible result.
  A same-path in-place replacement with the same length (size probe) or same
  mtime (date probe) is semantically indistinguishable to that primitive.
  Therefore a new scalar receipt may omit inode/nlink as *gating* facts, while
  still binding the resolved target path/id/symlink and absence through its
  `Lookup`/`TargetIdentity`.
- **Retarget is not exempt.** A different resolved path/id, a new symlink
  value, or absent→present/present→absent still refuses via `Lookup` and the
  scalar observation's re-resolution. Same-path replacement is not a retarget.
- **Reads and source opens keep identity.** Any actual consumption of bytes
  (`Read`, `SourceOpen`, `OpenInput`, image/PDF import) still compares
  inode/nlink and content/translation hashes (`edit.rs:748-837`, 870-888;
  `validate_external_identity` at `edit.rs:928+`). A scalar-only probe cannot
  authorize a read of changed bytes; a later unconsumed read poisons/refuses.
- **PDF import keeps full Stat.** `stat_identity` uses len+mtime+inode because
  the import cache decision consumes all of them (`host.rs:770-785`,
  `io.rs:1226-1290`). This alone is why generic `Stat` cannot be deleted.
- **Local world keeps mtime/inode.** `revalidate_local` still compares the
  complete derived world (`edit.rs:1074-1080`, `continuity.rs:1379-1418`).
  The aux case passes because P0's receipt advances the world to the published
  aux facts; an arbitrary later `touch` still refuses. This is not a global
  mtime waiver.
- **Late/runtime/commit.** `EditGuard::check_metadata` must receive the probe
  kind and compare only the expected scalar for that kind; commit re-runs
  `validate_readset` and `revalidate_local` against the same captured ticket/
  world. Request epoch, head, source-request digest and owner-world digest
  checks are unchanged.

## Current versus opt-in receipt shape

Current V1 (`ObservationPolicy::Enabled`) keeps
`Observation::Stat{len,mtime,inode,nlink}` exactly as authoritative. New V2
(`FieldSensitive`) adds:

```text
Observation::MetaProbe {
  seq: u64,
  target: TargetIdentity,      // path/symlink provenance; identity not gating
  probe: Size { len: u64 } | ModDate { mtime: i64 },
  phase: ReadPhase,
}
```

Producers: `FileLayer::file_size` / `file_mod_date` (new Host `*_io` routes),
used only by `pdfutil::file_size_observed_io` / `file_mod_date_observed`.
Overlay/OwnedOutput phases use overlay logical len/mtime and remain internal;
`ExternalInputBaseline` is revalidated. `Size`/`ModDate` capture only when
metadata is present; a present lookup with missing metadata is
edit-unavailable (fail closed), not a silent empty receipt. Old V1 readset
validation is unchanged; unknown/mixed schema fails closed. No serialized
receipt migration is claimed.

## Source index

- `crates/lrs-vm/src/pdfext.rs:390-445` — file date/size primitives.
- `crates/lrs-vm/src/pdfutil.rs:224-280`, `290-345` — date/size/dump/md5.
- `crates/lrs-vm/src/host.rs:750-785` — `*_io` routers and import stat.
- `crates/lrs-vm/src/session/io.rs:1049-1320` — source/read/stat/openin producers.
- `crates/lrs-vm/src/session/observation.rs:155-226` — event types.
- `crates/lrs-vm/src/session/edit.rs:480-548`, `712-925` — runtime guard and
  readset validation.
- `crates/lrs-vm/src/session/continuity.rs:1379-1580` — local world and receipts.
- `crates/lrs-vm/src/session/continuity_tests.rs:1259-1317` — normal-aux
  negative (existing-measured pass; sleep at 1265-1269).
