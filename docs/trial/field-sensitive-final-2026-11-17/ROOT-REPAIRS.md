# Root corrections after independent PRE-GO

Reviewed baseline source beed3fc5/docs9499eb6e; independent PRE-review retained
verbatim in PRE-REVIEW.md. Final source c8a03d16 adds a bounded late-scalar
receipt list and validates every actual selected scalar result at commit.
The prereviewer called date-only late changes a scope limitation; root chose
the stronger exact commit-epoch contract instead. This is a narrow source
strengthening, not just the reviewer's nonblocking evidence corrections.

The new synthetic test FAILED on beed3fc5: after a legal bounded late .fd
lookup, date probe and read, a date-only change returned Ok from revalidate.
It passes after the fix. Same-byte size-only mtime changes still pass; unknown
paths still refuse and excessive late scalar receipts poison. Each event
retains actual selected value and entry/canonical/symlink spelling without
another stat to manufacture a value; fresh commit replays every event.
No generic inode/nlink overcapture is applied to scalar values. Existing late
lookup provenance, actual read hash and read-required checks remain strict.

Existing mixed-readset admission now imports a real PDF and asserts both
Stat and MetaProbe in the same readset. Real-02010 saves both clean oracle
evidence sets; LRS_REQUIRE_REAL_ARTICLE=1 makes missing-fixture or admission
refusal a hard failure in the final campaign. Stale activation comments were
corrected. P2 helper count corrected475 tests/477 lines, evidence count32
files/8 summaries, and original real-oracle retention claim corrected honestly.
Historical frozen helpers and original9499 commit evidence remain preserved.

Root focused build:30 field-sensitive tests passed, genuine real02010 edited
admission printed. This was before adding the overflow assertion and required-
fixture switch, both included in final source/full-suite execution. Red and
focused-green logs retained. No new independent re-review is implied: final
Sol HIGH must review the complete feature plus this root source delta.

Final native/genuine suite and final helper pins are recorded separately on
completion. No performance, editor, public API, corpus or schema claim.
