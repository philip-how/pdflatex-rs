# Hyperref two-output suffix-edit contract — research slice

Status: **research contract and settling plan only; no production source, test,
bench, script, Cargo or vendor change; no merge/self-GO and no support or
performance claim.** Prepared under `PLAN.md` milestone 5 (incremental
checkpoints) at tool-prepared base `734bfe8e`; reviewed ordinary source
`fac9153f` / source `8efa96c0`, schema 33, supplied full-suite accounting
587/0/66. Actual UTC observations `2026-11-15T11:31Z`–`11:43Z`, Sunday, inside
the authorized window; hard stop `2026-11-16T00:55Z`. Budget consumed about
25 minutes; no archive history was re-read and the macro-runtime STOP seams
were not reopened.

## Question and answer

Question: what is the smallest **separate private profile** that composes the
reviewed V11 hyperref first/genuine second-pass two-owned-output PDF/outline
capsule with the reviewed V7/V8 unread-main-suffix edit contract, while leaving
V11 unchanged?

Answer: **GO to implementation as a new private V12 wrapper profile**, because
the contract fits one coherent reviewable layer and every new owner is named
below. The wrapper is not a V11 edit mode:

- V11 remains byte-for-byte authoritative for two-output capture, owned-output
  input baselines, raw receipts, PDF destination/outline graph, restore,
  append acquisition, late-lookup rollback and fresh-format resume.
- V7 remains authoritative for the raw main prefix, current buffered line,
  cursor and `\endlinechar`.
- V12 owns only: the outer `LRSCKPTC`/version-12 frame, the `EditPrefixIdentity`
  association, the original inner-V11 capsule bytes/digest, and the narrow
  in-memory derivation of one post-edit V11 capsule that V11 then validates and
  resumes through its ordinary entry points.

No V11 source, capsule family, profile version, check or test is changed. No
public API, CLI, editor/API, post-shipout transaction, microtype/image/font
runtime, hostile capsule authentication or generalized hyperref support is
proposed.

## Why this is the smallest coherent profile

A separate V12 capsule stores the exact reviewed V11 capsule plus one prefix:

```text
LRSCKPTC frame (v12)
  profile: loaded-format-stable-vmode-latex-article-two-output-outline-edit
  prefix: EditPrefixIdentity (V7 type)
  inner_capsule_sha256: SHA-256 of the exact V11 encoded bytes
  inner_capsule: exact V11 encoded bytes
```

At capture, V12 calls `capture_prefix` and then V11's public
`capture_loaded_two_output`, checks that the prefix names the same main
`FileData`/history cursor and line count, and stores the exact V11 encoding.
At resume, V12 validates the raw prefix and current buffered line with
`validate_edit_source`, derives an edited V11 capsule **in memory only**
(main source identity, main history row, and main `FileData.lines`), and calls
V11's ordinary full-load or fresh-format resume entry. V11 then performs all of
its existing checks on that derived capsule, including its unchanged-source
identity check, file history, both output baselines, raw receipts, PDF/outline
graph, append handles, late-lookup rollback and final artifacts.

This avoids either (a) changing V11 visibility/source to call its private
restore/rollback helpers, or (b) duplicating ~1,000 lines of reviewed V11
validation. The derived capsule is never persisted; the persisted V12 capsule
keeps the original V11 bytes and digest for audit. Capsules are not
authenticated against hostile producers; that claim is out of scope.

## Delivered files

- [SOURCE-CONTRACT.md](SOURCE-CONTRACT.md): exact seam map, reused owners, new
  DTO/check list and the V11-derived capsule contract.
- [FIXTURE.md](FIXTURE.md): predeclared article+hyperref fixture, edit and
  baseline rules.
- [OBSERVATIONS.md](OBSERVATIONS.md): actual retained-helper runs, hashes,
  natural boundary and V11 edited-source refusal.
- [NEGATIVE-PLAN.md](NEGATIVE-PLAN.md): positive/negative/fresh-proof matrix,
  append/rollback and older-profile controls.
- [REPRO.md](REPRO.md): exact no-build reproduction commands and provenance.
- `fixture/` and `observations/`: the small fixture and raw result excerpts.

## Limits

- The actual runs are the retained V11 helper and ordinary V11 capture/resume
  roles, no build. No V12 code exists, so there is no fresh-VM V12 positive
  proof and no claim that an edited V12 resume works.
- The actual V11 edited-source control refuses in `SourceMismatch` before
  append; this is the old profile's unchanged-source behavior, not a V12
  result.
- The fixture is one article+hyperref shape, pre-first-shipout, one page, one
  main source. No general LaTeX, package, editor, post-shipout, image/font or
  performance claim.
- The edited pass 2 changes text, named destinations and `.aux`/`.out` bytes.
  Its PDF `/Outlines` tree remains the reviewed two-entry tree; the new
  subsection appears in the `.out` outline file and in the next natural pass.
  This is disclosed as the existing V11/hyperref behavior, not widened.
