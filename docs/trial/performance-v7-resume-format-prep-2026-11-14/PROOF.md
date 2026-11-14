# V7 fresh-resume format preparation: safety proof

Written **before** implementation, at 2026-11-14T14:23Z.  This document is the
gate for the one optimization in this slice.  If any obligation below fails,
the implementation is abandoned or reduced to a safe fallback; the contract is
not weakened.

## Measured target

The reviewed V7 fresh-process resume currently calls the ordinary
`Vm::load_format`, which reads the 11.3 MB retained format, deserializes the
full `FormatState`, restores it, validates/scrubs it, and then
`resume_loaded_edit_and_finish` replaces `vm.state` wholesale with the capsule
`State`.  The discarded materialisation measured 22.746 ms on the diagnostic
build (17.169 decode + 3.754 restore + 1.823 scrub); 22.7 ms is a hypothesis
for the removable ceiling, not a claim.  Format SHA-256 (6.27 ms), capsule
read/integrity/decode, prefix/aux/history/dependency checks and continuation
remain.

## Provenance premise

A successful full ordinary `load_format` on the capture side:

1. reads the complete format file;
2. checks magic and schema version;
3. deserializes the complete serialized `FormatState`;
4. locates and decodes the printable footer at the payload end;
5. restores the complete `State`, including font tables, token/node graphs,
   PDF object/image graphs and image-file reopening;
6. validates the persistent font parameter tables;
7. scrubs runtime-only fields and commits the State;
8. only for a tracking-enabled VM, canonicalises the exact file path and
   records `LoadedFormatIdentity { path, len, sha256, format_ident,
   interaction }` from the bytes that were just accepted.

V7 capture additionally requires the loaded State to be at its narrow
article/one-aux boundary with an **empty PDF image table**, and binds that
identity into the V7 capsule.

At fresh resume, the proposed private path reads the exact canonical path
recorded in that identity, requires the same byte length, and computes SHA-256
over the **complete file**.  Only when path, length and digest all match does
it certify that these are bytes a successful ordinary full load already
decoded, restored and validated under the same engine/schema/profile.

## Accepted threat model (explicit, not expanded)

The capsule is an unkeyed serialized envelope; its frame digest detects
accidental corruption, not a hostile forger who can rewrite the capsule and
recompute that digest.  This proof does **not** claim capsule authentication.
Under the existing accepted model - stale files, accidental corruption, and
mismatched environments - a matching bound digest means the resume process is
looking at exactly the format bytes that capture's successful full load
accepted.  A hostile actor who can rewrite both the capsule and the format file
is outside this contract, exactly as the reviewed V7 capsule already is; no
new trusted state is introduced.

Because the expected `format_ident`/`interaction` come from that same
runtime-only identity rather than a second decode, the private path also
depends on the capsule being the unmodified product of V7 capture.  Accidental
capsule corruption is rejected by the frame digest; a deliberate forger is
outside the model.  The restored capsule `State`'s `format_ident` and
`interaction` are still compared with the identity before any output effect,
so a stale/mismatched capsule State cannot associate with a different format.

## What the private path still validates

- Tracking must be enabled before any format work; ordinary VMs refuse.
- The VM must not already have loaded a format (`loaded_format_loaded`), so a
  second call cannot reuse a dirty VM; all existing fresh-state/host/runtime
  assertions remain.
- Header magic and schema version.
- Printable footer magic/table.  The footer is accepted only at the canonical
  trailing 40-byte position, which is exactly how `dump` writes it.  A
  previously accepted file with extra trailing bytes is refused by this new
  private entry rather than searched for a footer; the reviewed full-load
  route remains the control/fallback for such a file.
- Canonical path, complete length and complete SHA-256 against the capsule
  identity: no sampling and no skipped hash.
- Capsule frame magic/length/digest, envelope version, engine/profile version,
  and capsule decode remain unchanged.
- The restored capsule `State` is fully restored by the existing
  `restore_loaded_state`, then the existing `check_loaded_state` verifies
  `state.format_ident == identity.format_ident` and
  `identity.interaction == state.interaction`; the fresh placeholder State is
  never used as evidence for those two identities.
- The persistent font parameter tables are validated on the restored capsule
  `State` actually used, not on a discarded format State.
- Every existing V7 prefix/state/history/current-buffer/end-line/xord/format/
  environment/dependency/negative-VF/raw-receipt/original-aux-ownership/
  canonical-path/log/aux-prefix/stream/`\@mainaux` check keeps its order.
- Handler fn pointers are built by the same `Vm::new(..).handlers` registry
  path as today; nothing is taken from the capsule.

## Observable effects

- `load_format` currently prints format-image reopen warnings via
  `take_load_warnings`.  A V7 capture is only possible when the loaded format
  State has an empty PDF image table (`check_loaded_runtime` rejects
  non-empty images), and `FormatState::restore` produces warnings only from
  serialized image rows.  Therefore no successful V7 capsule can require a
  format-image warning at resume.  Skipping the discarded format State cannot
  omit one.  The capsule State's own restore path is unchanged.
- Date/time eqtb values assigned by `load_format` are already discarded when
  the capsule State replaces the format State; the new path does not publish
  them either.  `apply_host` still overwrites host mappings exactly as now.
- The printable footer is decoded and installed on `Host::xprn` before
  `apply_host` overwrites it, preserving the same intermediate host state.
- A failure in the private preparation is detected before append handles, log
  publication, state assignment or the lookup guard, using local buffers and
  the scratch handler VM; the existing late-lookup rollback is unchanged.

## Stop condition

If a required observable (format DTO validation provenance, warnings,
non-UTF ordinary behavior, or capsule-State association) cannot be preserved
by the argument above, this optimization is not implemented.  The fallback is
to keep full decode and optimize nothing in this slice.
