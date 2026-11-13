# 05280 intermediate auxiliary byte proof

The source GO is `/var/tmp/review-ec21336/REVIEW.md` for exact `ec21336`.
Review found that the original acceptance retained pass-1 hashes, but not
pass-1 auxiliary bytes. This fresh source-only replay closes that evidence gap.
No new source change, build, reference run, or full suite was needed.

Tested source `520826c`, exact source merge `5b8d6b4`; retained 549-test binary
`caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9`,
genuine schema-33 format `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`.
Unchanged public stage-6 driver runs exactly one selected paper, two locked
passes, 20 pages, zero external tools, from pristine source with no aux/PDF seed.

Strict gate and target pass. All 22 suffix-presence checks match; all FOUR
present auxiliary-file pairs (.aux/.out on passes 1 and 2) were independently
compared byte-for-byte after the run and retained under the new raw cache.
Candidate PDF remains `3f555a91f1876b1f5937e4ce24c209dee124c895717d053543d559cb80dba781`.
Evidence and immutable-reference verification are in evidence.json and
`/home/philip/.cache/latex-rs-build-tmp/linebreak-05280-aux-proof-2026-11-13/`.

The report's original hashes are historical evidence, not overwritten. This
is not another corpus campaign, new source review, performance or full-parity
claim. 08149 remains no verdict; 14505 and the deferred font-six case remain.
