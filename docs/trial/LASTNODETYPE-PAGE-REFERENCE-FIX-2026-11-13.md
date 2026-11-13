# Page-builder last-node state and saved references (2026-11-13)

Merged reviewed candidate `435ed21` at trial `6ee4e72`. The source-exact
runtime correction updates the page builder's saved node type and uses it
for `\lastnodetype` only when the external vertical contribution list is
empty. Current-list precedence, internal modes, output expansion mode zero,
extension-type clamping, fresh-page reset and format-load scrub follow WEB
§980 and the matching e-TeX change file. Schema remains 32.

The missing state made Hyperref insert a no-break penalty before a section
break. The PDF eventually matched, but the immediately captured cleveref
page number was 27 instead of 28. The deferred ordinary label page was 28
in both engines. The actual 30-page arxiv2611.14468 PDF now passes the public
strict gate and target; all three primary auxiliary snapshots match.

Independent HIGH review: `/var/tmp/lrs-review-435ed21/REVIEW.md`, GO with the
new regression and eight fresh differential cases (68 matching observations).
Supplied full suite: 523 passed, 0 failed, 21 ignored, independently counted.
The retained schema-32 format loads. Manager verified exact staged source
and test bytes against the reviewed candidate before merging.

Evidence boundary: all three primary `.aux` snapshots and final `.aux`,
`.bbl`, `.out` bytes are verified. Intermediate sidecars were not retained,
so complete every-pass sidecar acceptance needs a fresh locked replay with
all byte snapshots. Other residual papers were not rechecked by this fix's
implementation or review; no shared-root or corpus-wide claim is made.


Subsequent locked replay `03ac90a`, merged `059e6e9`, closes that evidence
gap: all `.aux`, `.bbl` and `.out` bytes, hashes and suffix presence match
on all three passes from a fresh source-only workdir. The same checkpoint
also establishes a full pass for 14511. See
`STAGE3-LASTNODETYPE-RECHECK-2026-11-13.md`; the other three selected papers
still have the explicitly recorded target/position differences.
