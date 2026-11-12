# Combined special + pdfmatch integration (2026-11-12)

Status: combined candidate on `t3/integrate-tracks-layout-fix`, source parents
`99edfab` (latest `tex-engine-trial`), regex `eb156735`, special `f0aed6b8`.
Both feature tracks are merged additively; shared `PASSING` has 315 gates.

## Layout decision (schema 28)

`FormatWhatsit::Special` gained a serialized `late` flag.  `#[serde(default)]`
is **not** a bincode layout migration, and a typed special whatsit can exist
through the Rust API (and be encoded) even when an old CLI primitive format
never defined `\special`.  The combined candidate therefore reserves a fresh
schema **28** for the special layout and rejects every retained `0..=27`
header with the clean `has format version N, expected 28` diagnostic.  The
old retained schema-27 format is intentionally rejected; it does not load.
Regex capture state remains runtime-only and is reset at format load; its new
meaning entries are written only into fresh schema-28 formats.

## Fresh genuine format

Built once with the combined source by `scripts/vm-latex-fmt.sh none`
(dump-statistics tail is the known inherited log difference; no patch,
stub or fallback):

- `/tmp/opencode/lrs-vm-latex-fmt.rcND9r/ours/pdflatex.lfmt`
- schema 28, 11,325,247 bytes
- sha256 `b448c7aaed485f79c8ff8e518abda1551fd64d4e63a4176764575cc49cd0287d`

A derivative format built from that file preserves
`\pdfmatch`/`\pdflastmatch`/`\special` aliases; load resets captures
(`RESET=-1->`), a construction-time match is observable (`PRE=0->r`), and a
late special calling `\pdfmatch` changes the global capture at shipout
(`POST=1->sss`).  The retained schema-27 format rejects with
`format version 27, expected 28`.

## Validation

`cargo test -j1 -p lrs-vm -p lrs-kpse` at the combined source:
**432 passed, 0 failed, 12 ignored**; 230 PDF tests, 165 `lrs-vm` unit
tests, 14 format tests, 315 gated traces, format reload;
`/tmp/opencode/combined-full-suite-final.log`.

Focused differential crosscase with pinned pdfTeX 1.40.29
(`/tmp/opencode/combined-crosscase/`): primitives and aliases, late special
at copies, forms, leaders and deferred `\write`; both engines agree on
`PRE=10->a BOXED=0->a FORM=0->a POST=1->late`, identical `combined.out`
(`WRITE=11->write`), and PDF media/streams/144 dpi raster/font gates pass
(only PDF statistics/object-size tail differs; normalizer-covered semantic
log lines match).  Real package probes with the fresh format: `case05-tables`
and `case11-memoir` exit 0 in both engines, with strict PDF, font/CMap,
`.aux` and `.toc` gates matching (`/tmp/lrs-pkg-probes-20261112/`,
`/tmp/opencode/combined-case*-*.log`).

## Limits

No microtype expansion/protrusion parity is claimed: the package can load
further, but `lpcode`/`rpcode` still expose the font-algorithm gap.  The
POSIX regex backend deliberately calls the host glibc boundary in the C
locale, as pinned pdfTeX does; no other backend or process is used.  Old
schema-27 format evidence remains source evidence only and is rejected.
