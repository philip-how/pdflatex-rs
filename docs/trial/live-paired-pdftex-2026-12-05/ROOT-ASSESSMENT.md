# Accepted interactive comparison

Accept the successful matched measurement in e11becab for the warmed
three-page article. Seven measured edits followed two warmups. The
prepared latex-rs workflow took 49.042 ms median from source write to
decoded pixels. A fresh pdfTeX process with settled auxiliary files and
the same renderer took 86.441 ms. The median paired saving was 37.399 ms.
All nine target-page bitmap pairs match exactly. All ten complete PDF
pairs, including the baseline, pass the strict three-page gate.

This compares the workflows users would run with and without a reusable
checkpoint. Preparing the latex-rs session and checkpoint happens outside
the timed interval. It includes all of pdfTeX's per-edit process startup and
compilation. Both sides time the actual renderer and full conversion to RGBA.
Latex-rs finishes and publishes after the preview, with separate tail clocks.
No measured editor display, ordinary full-compile or other-fixture claim
follows from this result.

The independent review reproduced the timing and rendered output checks
from retained files. The raw inputs match the earlier fixture. The original
source summary contained three wrong digest strings. The corrected verifier
checks actual input bytes against the summary and the predeclaration. It also
resolves validated CAS references below the selected raw evidence directory.
The packet-only archive covers receipts and arithmetic, while full verification
uses the retained raw payloads. The original raw measurements, patch, logs
and experimental executables are preserved.

Failure retention was exercised for bounded-prefix and malformed captures.
The runner can mislabel interrupted output as complete, and some untimed
or compiler failure paths lack checked retention. The independent review
also found deadline and process-lifecycle limits outside the observed cases.
These are constraints on reusing the temporary helper for production.
