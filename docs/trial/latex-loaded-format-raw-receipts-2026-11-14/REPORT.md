# Loaded checkpoint raw-file receipts and original aux ownership (V6)

Status: implementation candidate for independent HIGH review. This report is
not a self-GO.

- Branch: `t3/persist-observation-receipts` (feature/Philip author).
- Dependent merge: `3415cace9ed4483e3757175387cab25da1f311ec`
  (`origin/t3/guard-raw-file-observations`), preserving manager notes/PLAN.
- Tested source: `e3b442f1d4c5ad3b2282b5bc0294fcb6e3a52109`
  (tree `d1c6ccf67a73277bfc5ca9403c6fc03bcf3e7b95`), pushed on
  `origin/t3/persist-observation-receipts`. The tested source commit is on
  the remote branch; the delivered and reviewed feature head is
  `525d9644f24b5118e2dd193c74ffe249060acbcc` (the earlier 16725d4 was
  an intermediate evidence commit).
- Manager docs and `docs/trial/PLAN.md` were not edited.
- Scope remains the crate-private loaded-format article/one-aux
  pre-first-shipout profile. No public CLI/editor, general LaTeX, arbitrary
  State authentication, timing, corpus, reference-engine or format-build claim.

## Contract implemented

**V6 envelope.** Serialized loaded payload changed, so the family is explicit:

| item | old (V5/r3) | new (V6/r4) |
| --- | --- | --- |
| frame magic | `LRSCKFR5` | `LRSCKFR6` |
| capsule magic | `LRSCKPT5` | `LRSCKPT6` |
| capsule version | 5 | 6 |
| profile version | 3 | 4 |
| engine identity suffix | `checkpoint-v5-...-r3` | `checkpoint-v6-...-r4` |

An old V5 frame is rejected by the frame identity before any bincode payload
decoding. Old capsule/profile/engine identities are rejected by
`check_loaded_header`. No serde-default shim accepts an old payload. The
`.lfmt` schema-33 layout and the V2/V3 checkpoint layouts are untouched.

**Original observation receipts.** Every `\pdfmdfivesum file`, `\pdffilesize`,
`\pdffilemoddate` and `\pdffiledump` (nonempty length) observation now carries,
stamped when the primitive actually executes:

- a typed serializable utility enum (no borrowed diagnostic string);
- the exact expanded request spelling;
- the offset/length arguments for `\pdffiledump`;
- the canonical target bytes actually resolved, or `Missing` (byte paths, not
  lossy display strings);
- the original role: `External`, or `OwnedAux { expected }`;
- the actual returned byte length and SHA-256.

**Aux ownership at observation time.** `OwnedAux` is stamped only when the
original request either (a) resolved to the job's own canonical
`$cwd/<job>.aux`, or (b) was missing and its file name plus canonical parent
were exactly the job's auxiliary name and job directory. A later
canonicalization of an old spelling never creates ownership. Thus an
originally missing `alias.dat` later linked to `article.aux`, and an existing
external alias retargeted to `article.aux`, remain external and refuse. There
is no blanket `*.aux` exemption. An originally owned spelling that is later
retargeted elsewhere refuses instead of transferring its exemption to the new
external file. Unsupported alias spellings conservatively refuse; the
unchanged canonical parent-alias F1 positive remains accepted.

**Capture boundary.** Live capture re-observes every external receipt and
refuses on path/result disagreement. It validates the actual captured
auxiliary stream id/register, opened and created canonical paths, created-new
binding, durable length/prefix/position, and requires every owned-aux receipt's
original expected identity to equal that captured canonical aux path.

**Fresh resume boundary.** `resume_loaded_and_finish` validates the persisted
receipts after environment/aux-path validation but before State restore, log or
aux append-handle acquisition, and lookup-guard publication. Every external
receipt is re-observed through the same pdfutil seam using the validated
host/PDF context. Missing-to-present, present-to-missing, path retarget,
byte/digest, size, modification-date and observed dump-range changes refuse.
Owned-aux receipts skip result comparison only because the captured aux path
and prefix were just validated, and only while the original spelling still
resolves to that exact path.

**Retained boundary.** The existing normalized-input-line plus current-disk
history check is narrower than original raw input identity; it is not
generalized. Raw utility-only receipts are not declared continuation lookups:
the closed lookup guard still refuses unknown future resource lookups. If such
a receipt is ever declared a known lookup, it must be constrained to its exact
request/path/identity, not arbitrary input.

## Finding closure

| Finding | Disposition | Evidence |
| --- | --- | --- |
| R1: aux exemption granted by current identity/resolution | Closed: ownership stamped at observation; retargeted arbitrary aliases refuse capture; owned retarget refuses resume | `loaded_aux_exemption_is_bound_to_original_observation_identity`; reviewer `aux-repro.py` both cases capture exit 20 for `raw-file` |
| Capture-only ledger: resume did not revalidate utility reads | Closed for the four tracked utilities: receipts persisted and revalidated before restore/append | `loaded_utility_receipts_refuse_post_capture_changes_before_append`; reviewer `controls.py` after-capture change/remove now resume exit 40 |
| Prior legitimate aux growth / alias positive | Retained | `loaded_aux_early_probe_growth_remains_native_exact`, `loaded_missing_own_aux_probe_growth_remains_native_exact`, `loaded_aux_opened_spelling_is_bound_to_validated_target` |
| F1 aux opened spelling/prefix corruption | Retained green | `loaded_aux_opened_spelling_is_bound_to_validated_target`, negatives test |
| F3 restored source/buffer association | Retained green | `loaded_restored_source_and_buffer_association_are_checked` |
| F4 non-UTF8 ordinary format path | Retained green | `loaded_format_non_utf8_target_is_valid_for_ordinary_execution` |
| F5 acquisition failure and same-VM retry | Retained green | `loaded_append_acquisition_failure_keeps_vm_and_thread_reusable` |
| Fresh semantic capsule mutation reaches intended guard | Covered | `loaded_unchanged_receipt_resume_is_native_exact_and_mutation_hits_raw_guard` (re-framed digest mutation reaches `RawFile`, not `LogMismatch`) |

## Tests and evidence

- Focused ignored loaded controls: 20 passed / 0 failed (`focused.log`).
- Final native suite (`cargo test -p lrs-vm -p lrs-kpse`): 24 sections,
  573 passed / 0 failed / 45 ignored, exit 0 (`full-suite.log`, exact totals
  in `summary.json`). This includes one new non-ignored bounded-ledger
  overflow control; the prior candidate count was 572, with the additional
  ignored loaded controls now 45 total.
- Reviewer reproduction against this binary, with the same fresh-root harness:
  `reviewer-aux-repro/results.json` (both retarget cases capture exit 20),
  `reviewer-controls/results.json` and `.log` (capture-time changes exit 20;
  after-capture change/remove capture succeeds and fresh resume exits 40;
  zero-length dump and string MD5 remain native-equal positives).
- Source delta: `source-diff.patch`.
- `MANIFEST.sha256` covers every evidence file except itself, and is verified
  against the files.
- A fresh `git archive` of the committed source is verified in
  `archive-verification.txt` (tree hash equality across two fresh archives).

Reproduction environment for the focused controls: retained genuine schema-33
format (`a527f09a...`), `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`,
`TMPDIR=/var/tmp`, PATH `/home/philip/.cargo/bin`. No retained target,
binary, format or prior evidence was modified.

## Explicit non-claims and known limits

- Not a self-GO; the required independent fresh Sol HIGH coherent recheck must
  still decide.
- Normal file utility semantics, string MD5 and zero-length dump results are
  unchanged. Receipt bookkeeping adds runtime overhead (path canonicalization,
  classification and later dedup scans); no performance claim is made.
- The auxiliary exemption is only for the one captured, created-new
  `jobname.aux` output whose opened canonical path/prefix are validated. It is
  not a wildcard for auxiliary-like file names.
- Unknown future lookups remain refused by the closed continuation lookup
  guard; no generic filesystem monitor, input raw tracker, editor or
  transaction rewrite is introduced.
- Successful-local-I/O rollback limits and capture's post-openout truncation
  disclosure remain as previously documented.

## Independent review and integration

Focused HIGH GO exact525d9644f24b5118e2dd193c74ffe249060acbcc:
/var/tmp/review-receipts-525d964/REVIEW.md. Fresh independent compilation,
20 loaded controls, 17 existing checkpoint/ledger controls and additional
ordinary raw-observation/alias/after-capture controls passed. Supplied native
573/0/45 and all10 manifest entries verified. Reviewed source merged unchanged
as ab72aa1. Approval remains restricted to the internal unchanged-source
article/oneaux profile; no general LaTeX, editor, source-edit or timing claim.
Manager corrected the stale intermediate feature-head reference above and
updated this manifest's REPORT.md entry; historical source and proof unchanged.
