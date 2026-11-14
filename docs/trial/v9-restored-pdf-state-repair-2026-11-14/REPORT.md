# V9 restored PDF-State validation repair

Status: manager repair of F1 in `/var/tmp/review-v9-fc2b56bb/REVIEW.md`;
independent HIGH recheck required before trial merge. This report covers a
validation repair, not new checkpoint scope.

Original candidate `fc2b56bb0dec64256f9558ac356dda8643da0d7b` was HOLD. The
reviewer demonstrated that a correctly re-encoded capsule could add a reserved
Raw object while keeping the paragraph report unchanged. Fresh resume checked
the pristine placeholder VM, then published the unchecked capsule PDF table.
That output differed by seven bytes. The original ordinary captured fixture
and actual after-capture suffix-edit continuation worked in the disclosed
resource-declared diagnostic variant.

## Repair

Code/test commit: `9585e9cb7fda397ddad62cea83c8bc677c5e4561`.
Only `checkpoint/loaded_para.rs` and `checkpoint/tests.rs` change in production
or test source relative to the held candidate.

The shared State-only `check_paragraph_payloads` now checks the actual object
runtime, image entries and both counters, decoded image-byte map and included
PDF cache, in addition to pending PDF whatsits. Capture and restored-State
validation both call it. Existing separate checks for pristine Vm fields remain.

Before generic `FormatState::restore`, V9 rejects any non-default serialized
`PdfObjectTable` or `ImageTable`, including counter-only tables. Thus a forbidden
image entry cannot make restoration reopen its path before the profile refuses.
After restore the same State-only predicate runs before append acquisition,
State/handler publication or continuation. No older profile, schema-33 format,
ordinary load/compile path, comparer or resource guard changes.

## Regressions and actual edit ordering

The new unit exercises a real reserved object, image counter, decoded image
bytes and included-source cache. Eight new correctly framed capsule mutations
leave the paragraph report unchanged: one reserved Raw slot, each of four
object counters independently, both image counters independently, and one image
entry naming a nonexistent file. Each must refuse for its specific PDF-State
reason before effects, preserving log/aux prefixes and creating no PDF.

The positive test now explicitly restores original source before capture,
waits for that process to exit, writes the suffix edit, then resumes the same
unchanged capsule. It compares complete log/PDF/aux with clean edited pass 2
from the same genuine pass-1 auxiliary. Original and edited PDF/aux must differ.
Existing same-VM append-failure retry and late-lookup rollback proofs remain.

## Baseline failure and final validation

New tests compiled against held production first. Both exit 101 for the intended
assertions: the State unit finds no object refusal, and the capsule case observes
successful exit 0/output instead of required refusal 40. The latter emits the
same 29,883-byte four-page PDF behavior as the review. These are runtime failures,
not compilation errors. `red-results.json` and red logs retain commands and hash.

Final results: **574 passed / 0 failed / 60 ignored** in 24 native sections
(previous candidate 573/0/60 plus the new State unit); **34 loaded controls
and 1 focused State unit passed**. The eight added capsule mutations all refuse
before effects. Actual original/fresh and clean-edited/edited-fresh log/PDF/aux
bytes match, and original versus edited PDF/aux differ. Artifact identities and
actual-byte comparison hashes are recorded in `summary.json`. All final commands use the one new
`/var/tmp/v9-state-repair-target` with incremental compilation disabled, jobs=1,
and TMPDIR=/var/tmp. Original helper/format/evidence paths are read-only.
The retained native format is still schema 33, SHA-256
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## Evidence corrections

Historical `loaded-open-paragraph-v9-2026-11-14/REPORT.md` now gives actual marked
and edited lengths 832/902, the primary retained capsule hash
`b2d8f34dbfadd1c49ee8617ef9d010b76b98c06af53d83112f7fa2ed36045139`,
and states that full capsule bytes are required at runtime although not committed
to Git. Shared format validation was extracted with checks/order preserved;
old callers were not byte-identical. `results.json` agrees. Original raw evidence
is unchanged. Its edited sample alone proved continuation of already-edited
input; independent review separately proved a post-capture edit. The corrected
permanent test and new proof close that ordering gap directly.

## Scope and limits

This remains the private positive-HMODE/one-empty-VMODE-parent, default semantic
context, pre-first-shipout, closed-resource one-aux profile. The diagnostic memoir
copy preloads cmtt8; untouched memoir resource availability is not claimed. No
public API/CLI, arbitrary HMODE, PDF transaction, performance, format rebuild or
full-108 rerun. Capsule integrity is accidental-corruption detection, not hostile
authentication; semantic fail-closed State checks still apply. Corpus remains
106 verified passes plus two user-accepted limitations, font-six deferral only
font-six. Manager-owned notes/PLAN are unchanged in this feature.
