# Expanded-only base font attributes: review repair

Candidate source: `dbb4afebaa06c7d22e053d8d6b73d70504eaf83e`, on the unmerged
font-attribute feature `f784f780`. The manager repaired review P2 E1 from
`/var/tmp/review-f784f78/REVIEW.md` directly; no extra implementation delegate.

`pdf_init_font` recursively initializes an automatically expanded font's base,
and `pdf_use_font` marks it used (pinned WEB 16126–16135 and 16097–16104).
The native resource resolver already selected that base but marked only the
expanded font used. The final ascending attribute merge therefore skipped a
base used exclusively through expansion when another size owned the resource.

The correction marks the resolved expansion-base chain used after successful
physical font use. It does not merge all loaded fonts, copy attributes eagerly,
change alias ordering, or introduce a font-name or CMap special case. No format
layout, schema, builtin suppression policy, or resource identity changes.

Permanent fixture `m3x-fontattr-expanded-base` uses a 10pt representative,
12pt base typeset only through expansion, a custom ot1.cmap, and an entirely
unused 14pt alias carrying a conflicting marker. The old release binary loses
/BaseAlias; this baseline RED is retained. Fixed streams, rasters and font CMaps
match a fresh pinned pdfTeX oracle; the unused marker is absent and no spurious
conflict warning appears. The new test also requires one shared physical font
and nonzero expansion. All previous oracles are unchanged.

Both exact reviewer failures (`auto`, `auto-cmap`) and the `unexpanded` and
`unused` controls exit 0 and pass unchanged pdf-verify.py and pdf-fonts.py against
the reviewer's retained fresh oracle PDFs. No reference input/output was edited.

One full suite on this source tree: **548 passed, 0 failed, 21 ignored**, 22
result groups. Log SHA-256:
`4e72c150f453f7942d9ce6f5a29f18a08fa75fef5bd048a48941fa7e388b1542`.
New debug binary (separate HOME target; old release preserved):
`/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm`,
SHA-256 `fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af`.

Fresh source-only 14493 replay: 3/3 locked passes, 10 pages, strict gate and
target pass, 0 errors or external tools. All 33 suffix-presence checks and all
9 present auxiliary-file pairs match reference bytes/hashes. Source-owned bbl
remains legitimate; no generated reference aux/PDF seed. Final PDF remains
`8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f`.
The raw underlying intake counter still says selected=20/reference_bibtex_runs=5;
those describe the intake, not this single selected paper. Actual replay scope
is exactly one paper, three passes, zero external invocations.

The existing genuine schema-33 font-attribute format is reused unchanged:
`a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`.
No new format build was necessary for a runtime use-flag repair. Existing old/new
format and primitive alias proofs from the review are not rerun or expanded.

Corrected nonblocking D1 (numeric cmd/chr meanings ARE persisted; preserving
partokenname=44 requires the new modifier=45) in source comments and feature
report; corrected D2 oracle digest label to SHA-256. No dispatch value changed.

Raw proof: `/var/tmp/fontattr-base-fix-proof/`; fresh paper evidence:
`/home/philip/.cache/latex-rs-build-tmp/fontattr-base-repair-2026-11-13/replay-14493/`.
Each has a self-excluded SHA256SUMS. Compact evidence.json contains counts,
commands/provenance and exact paths. This branch remains unmerged pending one
focused HIGH recheck of E1. No full-corpus, performance, PDF-byte or font-six
acceptance claim. No current-main comparer patch is imported into this feature.
