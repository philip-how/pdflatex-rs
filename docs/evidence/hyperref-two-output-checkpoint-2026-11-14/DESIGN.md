# Private two-output pre-first-shipout checkpoint design

Actual first UTC `2026-11-14T23:28:43Z` (Saturday, allowed).  This is a
crate-private design record, not a public API or support claim.  The retained
11326570-byte schema-33 format `a527f09a...` is unchanged; older V6/V8/V10
capsules and the ordinary CLI path are unchanged.

## Scope

One new checkpoint family for an unchanged real `article` + `hyperref` source
that opens and owns **two output streams** (`<job>.aux`, `<job>.out`) and stops
at the existing stable positive outer-vertical, empty-current-list,
pre-first-shipout boundary.  It supports:

- a first pass with two created-new outputs and no input baselines;
- a genuine second pass whose two pre-existing pass-1 files are both inputs and
  whose same two paths become the newly truncated output prefixes;
- the actual PDF runtime measured at that boundary, including named
  destinations and the outline/catalog/action/title object graph.

Not in scope: suffix edits, source changes, HMODE/open-paragraph extension,
post-shipout/PDF transactions, microtype/font-runtime, images/imports,
public CLI/API, performance, corpus claims, or general filesystem safety.  The
inherited limitation remains: TeX has already truncated the output paths by the
time capture/validation can refuse; there is no new atomic-filesystem claim.

## Ownership and serialization

The two output roles have explicit typed register policies: the canonical
`@mainaux` chardef for the main auxiliary and the canonical `@outlinefile`
chardef for the secondary outline stream.  These are checkpoint
output-identity constants, not source-text or package-name matching, and not a
capsule-supplied name.  Each value/identity is revalidated against the actual
restored eqtb; only `CHAR_GIVEN`+`Payload::Char` (LaTeX `\newwrite`) is
accepted, so a primitive integer or count register with the same numeric value
cannot substitute.

New envelope (distinct magic/version/profile/engine/frame identity; schema-33
`FormatState` nested unchanged):

- source, complete `FileIdentity` history, dependency and environment identity,
  format identity, host identity, log durable prefix, raw utility receipts with
  event-time phase, boundary report;
- `outputs: Vec<OwnedOutput>` in fixed order `[main aux, secondary out]`:
  - `kind`, actual stream id, exact `\openout` spelling, canonical path,
    created-new/preexisting flag, durable prefix bytes/length/SHA-256, flushed
    position, and the canonical role-specific write-register identity
    (`@mainaux` for the main aux, `@outlinefile` for the secondary stream) with
    its exact captured value.  The value is a `CHAR_GIVEN`+`Payload::Char`
    chardef produced by LaTeX `\newwrite`; primitive `Int` or count-register
    `IntReg` meanings that merely share the numeric value are not owners.  The
    role name is not a capsule-selected lookup key: resume requires the
    canonical name for the output kind before recomputing that name in the
    restored eqtb;
  - optional `OutputInputBaseline`: canonical path, exact original bytes,
    length/SHA-256, read-time modified stamp, the successful open event
    `(stream, seq)`, and one `(FileData index, read seq, translated-line
    digest)` record for every `FileData` record the run actually read from that
    path.  The bytes are recorded at the ordinary input seam, never re-read
    from the later truncated output.
- PDF shell DTO: document snapshot, extended object runtime table, catalog
  token ref, openaction, `last_link`, seven-field image config, named
  destinations, outline entries (`object`, `action`, `title`, `count`,
  `parent`, `prev`, `next`, `first`, `last`, optional `attr` token ref),
  `first_outline`, `last_outline`, `parent_outline`, and a digest over all of
  it including the owned token table.  Every live PDF owner not represented is
  a typed refusal.
- One capsule-owned `TokenTable` for the catalog and outline `attr` lists.
  State-owned raw/node token lists remain in `FormatState` and are audited
  against the restored eqtb exactly as V10 does.

The `FormatState` DTO is not changed.  No `.lfmt` schema or format identity is
changed.  V10's strict one-aux accepted shape is not widened.

## Host event model and receipts

`LoadedCheckpointTracking` gains a two-output opt-in.  Ordinary VMs and old
profile helpers keep the existing policy and never classify/record the second
output.  In the new policy:

- raw-file utility requests naming `$cwd/<job>.out` are stamped
  `OwnedOut { expected }` in addition to the existing main-aux role.  Every old
  profile explicitly refuses the new role, so old accepted sets do not widen.
- receipt phases distinguish `NotAux`, aux input baseline, aux owned output,
  secondary input baseline and secondary owned output.  Deduplication compares
  both receipt and phase; overflow stays sticky.
- the input read ledger covers both owned output paths; the open ledger already
  records every successful `\openout` with a monotonically increasing sequence.

Capture validates, for each output, exactly one matching open event, exact
canonical/spelling identity, the expected two-stream set, no third open stream,
consistent created-new/preexisting status, and the canonical role-specific
typed `\newwrite` chardef value equal to the actual stream id.  Any selected
TCX translation profile is refused, because the exact input-baseline
reconstruction is for identity xord only.  A pre-existing output requires
at least one actual read of that path, every bound `FileData` record must be
matched one-to-one to a read of the same path/file index with identical bytes
and translated-line digest, and every read must precede the open.  A
created-new output requires no such input records and no baseline.  Any
ambiguity is a typed refusal.

Raw receipts are validated against their event-time phase before publication:
input-baseline receipts are recomputed from the retained bytes/metadata, never
from the current truncated file; missing-before-creation receipts are accepted
only for an owned created-new output with the same original target and current
ownership; post-open owned-output receipts and phase/role mismatches refuse.
External receipts keep full re-observation.

## Validation and publication

Resume, before any effect:

1. header/version/engine/profile, fresh VM (or bound fresh-format preparation),
   output directory/job/source/file-history/dependency/environment/log prefix;
2. no PDF; both owned outputs exist as regular non-symlink files with exact
   captured spelling/canonical path/prefix/position; both expected stream ids
   are present and distinct;
3. input baselines are structurally associated with the output identity and
   all FileData records; stored baseline bytes/translation are self-consistent;
4. persisted receipts revalidate by phase; external receipts re-observed;
5. restore state; the serialized image/import tables and form counters are
   rejected before `FormatState::restore` can reopen paths; validate actual
   restored State, file history, PDF token owners, object graph, metadata,
   catalog/openaction/last-link/image config and recomputed digest;
6. build all runtime owners locally (document, catalog TokenList, outline
   entries with resolved attrs, openaction, last link, image config);
7. acquire log, aux append and out append handles locally.  Failure at any
   acquisition leaves format preparation, State, handlers, guard, lookup
   guard and filesystem effects unpublished; the same fresh VM can retry.
8. publish only after every check/handle succeeds; run continuation; any late
   unrecorded lookup restores the captured log and **both new output prefixes**
   (not the old input baselines), removes only attempt-created unrelated paths,
   and leaves unrelated files untouched.

Constructed source sets remain closed: no source patch, font discovery after
capture, or external tool.

## Actual audited boundary (discovery, not acceptance)

Real fixture `\documentclass{article}`, `hyperref`, a section, a label, a
resolved second-pass `\ref`, and `\url`, marker after the first paragraph.
Measured 2026-11-14:

- first pass: 29 files, open outputs `1=article.aux`, `3=article.out`, both
  created-new; `.out` size/hash probes originally `Missing`; PDF document shell
  present, object slots `Other, Page, Other, Other`, active stream
  `(3,[1])`, catalog 21 tokens, `openaction=1`, `last_link=4`, zero outlines.
- genuine second pass (final fixture): 32 files, both outputs pre-existing
  (`created_new=false`), one tracked `article.aux` input read and two actual
  `article.out` FileData reads; `.out` probes were `Present` before open.
  PDF owners beyond V10: 13 slots; two outline entries
  (`First section` with a closed `-1` count and child `First subsection` with
  count `0`); two named destinations; `openaction=10`, `last_link=13`;
  action/title objects are members of the active object stream; `info/names/
  trailer` source lists absent, no completed stream or write log.  The
  earlier one-section discovery fixture had nine slots, one outline and
  `openaction=6`; it is historical, not the final acceptance shape.

The accepted outline count policy is closed parents (`count` negative whose
magnitude equals the direct-child chain length) and zero-count leaves; an open
bookmark (`count` positive) is an explicit refusal, not a silent rewrite.
These are the owners the new family represents.  The discovery source probe is
removed before the feature commit; the retained real fixtures are the
acceptance inputs.
