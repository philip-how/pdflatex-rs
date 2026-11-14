# Loaded-format article suffix-edit checkpoint (V7)

Status: implementation candidate for one independent coherent Sol HIGH review.
This report is not a self-GO.

- First actual UTC: **2026-11-14T12:43:26Z** (Saturday; paid window allowed).
- Prepared checkout: manager trial `2a4672b`, containing reviewed opt-in
  tracking merge `248a527` (tested source `083e577`).
- Tested source head: `040b4a75d0c36519fc4e1eca477d699ec588f863`
  (tree `7b3bf0ee2bf4c01a9186e999a8ffcb3b8eb0f7b3`); final commits after that head are docs/evidence only.
- Branch: this feature branch (`t3/loaded-format-suffix-edit-2026-11-14`),
  pushed only to its own origin ref. No trial/main/sibling push, no children,
  reviews, PRs, new worktrees, format rebuild or corpus rerun.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` are unchanged.

## Result

A separate crate-private V7 loaded-format edit profile now captures a genuine
loaded-format article at the reviewed one-aux pre-first-shipout boundary,
including the exact raw main-file prefix consumed and currently buffered.  A
fresh tracked `Vm`/`Host` in a separate OS process resumes from only the
capsule and the edited on-disk source, replaces only unread translated main
lines, and produces final log/PDF/aux bytes identical to an independent clean
build of the edited source.  V6 remains unchanged-source-only.  V2/V3, the
`.lfmt` schema-33 layout and all decoding identities are untouched.

No public CLI/API/primitive/per-token production dispatch hook was added.
`Vm::new` remains tracking-disabled and refuses both V7 capture and resume
before effects; only the existing crate-private tracked constructor enables
tracking, before format load/execution.

## V7 contract

| item | V6 (unchanged) | V7 (new) |
| --- | --- | --- |
| frame magic | `LRSCKFR6` | `LRSCKFR7` |
| capsule magic | `LRSCKPT6` | `LRSCKPT7` |
| capsule version | 6 | 7 |
| profile | `loaded-format-stable-vmode-latex-article-oneaux` v4 | `loaded-format-stable-vmode-latex-article-oneaux-edit-prefix` v1 |
| engine identity | `…checkpoint-v6-loaded-format-oneaux-r4` | `…checkpoint-v7-loaded-format-oneaux-edit-prefix-r1` |

Old V6/V5 frames and payloads are rejected by frame/header identity before
payload decoding; V7 frames are rejected by V6 decode (and vice versa).  There
is no serde-default compatibility shim.

**Capture.**  The same reviewed loaded boundary checks apply.  In addition,
capture requires identity `xord`/no TCX, one main `FileData` record with a
current buffered line and at least one following physical line, an active
`\endlinechar`, cursor/buffer agreement, and the on-disk source translating to
exactly the retained `FileData.lines`.  The capsule binds:

- the main `FileData` index/cursor, current buffer and `\endlinechar`;
- the raw byte offset/digest through the current buffered physical line
  (including CR/LF/trailing spaces; the current line is immutable);
- the complete captured main translated-line digest in `file_history[0]`;
- every non-main `FileData` record with full path/length/hash/translated-line
  identity and cursor;
- the V6 loaded-format provenance, dependencies, negative VF probes, persisted
  raw-file receipts and original auxiliary observation ownership;
- host/environment, log prefix and the one auxiliary stream id/spelling/
  canonical path/durable prefix/position/`@mainaux` binding.

**Resume.**  V7 resumes only after a fresh VM has loaded the capsule's exact
format bytes ordinarily (no format-load scrub/replay).  It validates the
environment, log prefix, absent PDF, auxiliary identity/prefix, every non-main
file record and every persisted raw-file receipt before State restore.  The
main source's original full length/digest is **not** required; instead the
immutable raw prefix digest and the translated consumed/buffered lines must
match exactly.  Only `restored.files[0].lines[next_line..]` is replaced from
the current source.  The restored page, macros, registers, buffer/cursor,
non-main history and PDF/font runtime are retained.  Both append handles are
acquired before VM/Host/guard/log publication; late unknown lookups roll back
to the captured log and auxiliary prefix and delete only attempt-owned outputs.

**Receipts.**  Raw utilities that observed the main file before capture remain
ordinary external receipts.  A suffix edit that changes the saved size/MD5/
date/dump result refuses with `RawFile`; main-file receipts are not exempted to
make this demo pass.  Unknown future resources still refuse.

## Proof

Positive fixture: one genuine loaded-format `article` (no token-list frame at
the boundary), one main auxiliary, pre-first-shipout, pristine PDF/font
runtime, same closed resource profile, retained genuine schema-33 format
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`
(11,326,570 B; not rebuilt).

Sequence (independent OS processes; helper roles are `#[cfg(test)]` only):

1. Original uninterrupted native run.
2. Tracked capture at the active-character marker, then process exit.
3. Actual on-disk suffix edit: inserted line, changed text and changed label
   (later crosscases also cover CRLF, trailing spaces, no final newline and a
   reverse capture→restore that is a net suffix deletion).  The original-source
   backup file is removed before resume.
4. Fresh tracked `Vm`/`Host` resume using only capsule + current source.
5. Separate clean EDITED native run under the same initial auxiliary
   conditions and environment.

Results in `RESULTS.txt`:

- resumed log/PDF/aux **byte-identical** to the clean edited build;
- all three visibly different from the original build;
- captured log/aux are exact prefixes of the final files, and every complete
  final auxiliary line matches the clean edited auxiliary;
- prefix marker once, startup banner/everyjob not replayed, saved macro
  `SAVED-MACRO`, register `42` and page value used after the boundary;
- warning line numbers shift `12--15` → `13--16` and the resumed log matches
  the edited line numbers.

Fresh negative controls (each with a fresh capture/log and no masked stale
outputs) reach their intended refusal before append, preserving log/aux and
creating no PDF: consumed/buffered prefix edit, mutated prefix/cursor
association, changed non-main local package (`DependencyMismatch`), changed
source path, environment, log prefix, auxiliary canonical-path alias, auxiliary prefix and auxiliary stream id,
incompatible version/engine capsule, raw-observation-invalidating main-file
edit (`RawFile`), and late unknown lookup
(`ContinuationLookup`, with attempt output removed and captured prefixes
restored).  Ordinary `Vm::new` refuses capture and resume with
`TrackingDisabled` before source/log/aux/PDF inspection.  The unchanged V6
profile still accepts its positive proof and rejects the same-path suffix edit
with `SourceMismatch`.

Focused V6+V7 run: **25 passed / 0 failed** (21 retained loaded controls +
4 new V7 controls; `focused-v6v7.log`).  Final native suite:
**573 passed / 0 failed / 51 ignored**, 24 sections (`full-suite.log`).  This is
the unchanged 573/0/47 plus four new ignored V7 controls; no non-ignored test
delta.  No full-108/reference rerun, no format build, no benchmark and no speed
claim.

## Explicit limits

- Crate-private experimental profile only; no editor/CLI/API and no general
  LaTeX, package, input, group, after-shipout or PDF transaction support.
- One article/one auxiliary, pre-first-shipout, pristine PDF/font runtime,
  identity `xord`/no TCX, supported loaded boundary and closed resources only.
- Only the unread main-file translated suffix may change; consumed/buffered
  raw bytes, non-main files, dependencies, receipts, environment, log and
  auxiliary identity keep the V6 contract.
- Inherited limits remain: successful-local-I/O-only rollback, capture's
  post-`\openout` truncation disclosure, and no hostile capsule
  authentication/resource-limit claim.
- Corpus remains 106 verified full passes plus two accepted limitations
  (14505 RED, 08149 NOVERDICT); font-six deferral unchanged.
- No unresolved blocker was found for this bounded profile.  No self-GO:
  independent review decides.

## Evidence

- `RESULTS.txt`, `negative-refusals.txt`, `focused-v6v7.log`,
  `full-suite.log`, `test-binary.sha256`, `source-diff.patch`, `commands.sh`.
- `MANIFEST.sha256` is self-excluding and is verified from a fresh `git
  archive` of the committed tree.
- Reproduction uses `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`,
  `TMPDIR=/var/tmp`, one own target `/var/tmp/loaded-edit-target`, and the
  retained genuine format above.  No retained target/binary/format/evidence
  was modified.
