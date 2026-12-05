# Accepted measurement and direct pdfTeX comparison

The independent review of f53732e5 reproduced all nine full RGBA comparisons
and both predeclared performance targets. On one three-page article, the
median edit-to-bitmap wall was 131.327 ms with the PNG route and 49.611 ms
with P6, with a median paired saving of 79.421 ms. These were two latex-rs
preview routes. They do not compare compilers or measure UI latency.

The report corrects a rounded phase time and the vendor warning count. The
successful result stands. Future experiment drivers must arm cleanup only
after a clean expected-head precheck and before applying their own patch.
A renderer or parse failure can bypass the old helper's best-effort pixel
mismatch retention. Keep bounded failure bytes and check the receipt in any
new driver. The prototype has no renderer deadline and reads piped stderr
after stdout. A production design must bound or redirect stderr, enforce a
deadline, and manage the renderer process and buffer lifetimes.

## Next measurement

Compare the same nine live edits against a realistic pdfTeX loop on the
three-page article. Use an ordinary fresh pdfTeX process per edit, with
its own already-settled aux state and a warm filesystem cache. Use the
pinned TinyTeX executable and genuine format from the November 15 benchmark
after checking their hashes. Both routes use the same pinned Poppler P6
stdout capture, dimensions, resolution and RGBA conversion. pdfTeX renders
physical page 2 from its complete compiled PDF; latex-rs renders page 1 of
its one-page preview export for physical page 2. Keep each chain's state and
output directory independent. Time source write through RGBA, and include
the full pdfTeX compile in that wall. Report compile-only and post-preview
latex-rs publication separately. This compares the two interactive
workflows and their endpoints, and does not isolate engine speed.

Pair by edit ID, alternate order, and retain two warmups and seven measured
pairs. Predeclare a pixel comparability check, require exact latex-rs
preview/clean-oracle parity as before, and report actual cross-engine
pixel equality or the size and nature of differences. Preserve rendered
mismatches and full edit markers. If parity cannot be established under
the repository's existing strict gate, label observations accordingly
and withhold equivalent-output speedup. Keep inputs, versions, engine
flags, invocation failures, aux convergence, and child exit status explicit.
No UI claim, production API, or extension to other fixtures in this run.
