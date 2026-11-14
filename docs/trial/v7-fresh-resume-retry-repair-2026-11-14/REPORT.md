# V7 fresh-resume pre-publication repair

Manager repair of independent HIGH F1 (P2) at exact `15af100`: failure to
acquire the auxiliary append handle left format identity/handlers/printable
table published, preventing same-VM retry. Original review remains HOLD
until a fresh independent recheck approves this repair.

Preparation now returns an owned local `ResumeFormatPreparation`, without
mutating the VM. The new entry checks freshness before preparing anything;
all source/history/receipts/environment/format/State associations and both
append handles complete before the preparation is committed with State/Host.
The auxiliary input filename check also occurs before publication. Errors
before that point drop local preparation and handles, preserving the caller.
The old explicit prepare-and-publish entry exists only under `cfg(test)` for
the retained successful-preparation/reuse refusal control. Ordinary format
loading, capsules/profiles/schema33 and late continuation rollback unchanged.

The existing independent-process fresh/full/clean positive now includes a
third route: inject auxiliary append-acquisition failure, check unchanged
format flags/identity, printable table, handlers, eqtb meanings, buffer and
fresh State markers, raw receipts, open streams, log/aux bytes and no PDF/
lookup guard, then retry the exact same entry on the SAME VM. Final log/PDF/
aux must equal the clean edited build and the other two routes. No new test
count is inferred from the additional route.

Red on original production code plus the new regression: exit101 at
`failed acquisition published format flag`. Two preliminary compile attempts
used non-serializable State/eqtb snapshots; the final regression compares
actual eqtb meanings and fresh State fields instead. The accepted RED is
the runtime assertion above, not a compile failure.

Green: loaded controls 27/0; final committed-source native suite 24 sections,
573 passed / 0 failed / 53 ignored; final fresh/full/clean + same-VM retry
positive 1/0. This extends an existing ignored test rather than adding a new
test count. The same-VM branch is shown by FRESH-FORMAT-fresh-retry-OK; its
child asserts the injected Io refusal, unchanged fields and successful retry.
Evidence root /var/tmp/v7-f1-manager-evidence retains fresh source/log/PDF/aux
and capsules. Test executable SHA-256 is in test-binary.sha256. Retained format
is unchanged a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea. No new timing campaign: previous performance numbers remain
evidence of the pre-repair candidate, not a fresh measurement of this repair.
No source/format/reference/full108 changes outside the scoped repair.

Tested source repair: `d2ad7e9bd825f3824ff32224f965d69227958563`,
against reviewed HOLD candidate `15af100`. The 27/0 loaded-control run was
performed before the final test-only publishing-wrapper restriction and
comment cleanup; those changes do not alter the loaded test configuration.
The final native suite and final fresh/retry proof use committed repair
source. Historical evidence under performance-v7-resume-format-prep is not
rewritten.
