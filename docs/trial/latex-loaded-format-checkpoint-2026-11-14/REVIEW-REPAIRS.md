# V4 review follow-up (2026-11-14)

Original exact5a37fca is HOLD. Independent review:
/var/tmp/review-loaded-5a37fca7/REVIEW.md. Five findings remain review items:
auxiliary opened spelling/canonical identity, actual-read package provenance,
restored FileData/source association, ordinary format OS-path regression,
and setup failure leaving installed VM/lookup state.

Manager repaired the small ordinary format-path regression F4: successful
ordinary loads no longer require a UTF-8 canonical OS path. A representable
canonical path produces optional checkpoint provenance; otherwise provenance
is None and the private loaded checkpoint profile refuses capture. This also
avoids imposing new canonicalization errors on an already successful read.
No lossy string identity is stored for unsupported paths.

A new Unix genuine-format regression copies the format to an actual non-UTF8
byte pathname, loads through an ASCII symlink, checks absent checkpoint
provenance, then runs a normal document to a valid PDF. Focused test passed
1/0 (ignored opt-in because it needs the retained genuine format). Initial
assertion used article.pdf although write_source creates spike.tex; corrected
the helper's expected job basename and reran successfully. No full suite yet.

F1/F2/F3/F5 require coherent file/state/acquisition repair and fresh HIGH
recheck. This manager change is not a GO and no feature source has merged.
Original evidence/manifest remains historical and unchanged.
