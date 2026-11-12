# TRIP / e-TRIP source and protocol readiness

Date: 2026-11-13. Read-only audit from reviewed checkpoint `52493a0`
(`f1be957` engine source); no engine, harness, normalizer, golden, PLAN or
MANAGER-NOTES changes. This is a protocol inventory, not conformance,
certification, or a pass rate.

## Sources and provenance

`AGENTS.md` is not present in this worktree; `docs/trial/PLAN.md` and
`docs/trial/MANAGER-NOTES.md` were read. Canonical TRIP is already in the
reviewed spec checkout at
`/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/triptrap/` (public
domain; TeX Live copy). Its `README` and `tripman.tex` are the authority.
Pinned hashes: `trip.tex` 15f15c2c…, `trip.pl` 93b38cc7…, `tripin.log`
ba013287…, `trip.log` 61a65352…, `trip.typ` 64efc62b…, `trip.fot`
89e275ac…, `tripos.tex` ea7447c7…, `trip.diffs` a9ddd648…. Sources:
`pdftex.web` a40dcca5… (matches required), `tex.web` c62ab513…,
`etex.ch` b102df60….

e-TRIP is absent from the checkout, `~/.TinyTeX`, and the spec cache. The
official primary source was taken from CTAN's obsolete e-TeX V2 reference
site, `https://mirrors.ctan.org/obsolete/systems/e-tex/v2/etrip/`:
`etrip.tex` d26a8f6e…, `etrip.pl` a11fb449…, `etripin.log` 4da194f5…,
`etrip.log` 0e484529…, `etrip.typ` 0c8fce1d…, `etrip.fot` 91d7c869…,
`etrip.out` 4e35f038…, `etripman.tex` 040a4f33…. Files and preflight logs
are retained outside git in
`~/.cache/latex-rs-build-tmp/trip-etrip-readiness-2026-11-13/`.
Oracle: TinyTeX pdfTeX 3.141592653-2.6-1.40.29, binary
1c5ff711…. Reviewed release `lrs-vm` binary hash
1be3215a… matches the required artifact.

## Official protocol (what acceptance actually requires)

TRIP (`tripman.tex:238-325`, TeX Live `trip.diffs`):

1. `pltotf trip.pl trip.tfm`, then `tftopl` round-trip and install the TFM.
2. Use a special INITEX (`init`, `tini`, `stat`, `tats` null; memory
   1..3000; `error_line=64`, `half_error_line=32`,
   `max_print_line=72`; otherwise normal `tex.web` capacities), or the
   TeX Live production binary with `triptrap/texmf.cnf` and its documented
   capacity/string filters.
3. First run: `\input trip` → `tripin.log` + `trip.fmt`. Second run:
   `&trip  trip` → `trip.log`, `trip.dvi`, `tripos.tex`, and terminal
   `trip.fot`.
4. Diff logs allowing only dates/filenames, glue-set and accent-kern
   rounding, capacity/help/string/memory-statistics differences
   (`tripman.tex:279-304`). Convert DVI with `dvitype -output-level=2
   -dpi=72.27 -page-start='*.*.*.*.*.*.*.*.*.*'`; positions must match
   within documented rounding (`tripman.tex:306-325`).

e-TRIP (`etripman.tex:205-326`): `pltotf etrip.pl etrip.tfm`; e-IniTeX
with `pool_size`/`max_strings` minima; first run `*etrip` must match
`etripin.log` with no errors; second run `&etrip etrip` must produce
`etrip.log`, `etrip.dvi`, `etrip.out`, `etrip.fot`; no “Emergency stop” or
“Bug in your e-TeX implementation” lines. Capacity, save/buffer-position,
memory-statistics, date and filename differences are explicitly permitted;
everything else is compared.

## Bounded preflight results

Oracle TRIP first pass, run in a fresh `/tmp` directory under pdfTeX DVI
mode (`-output-format=dvi`) with the unmodified `trip.tex`: it executes and
dumps `trip.fmt`, but every `trip` TFM lookup fails
(`! Font \trip=trip not loadable: Metric (TFM) file not found`), kpathsea
attempts `mktextfm`, and the dump reports **0 preloaded fonts** with
nullfont text. That is an invalid TRIP configuration, not an engine result.
Root cause: the pinned TinyTeX has no `trip.tfm`, `pltotf`, `tftopl`, or
`dvitype`; canonical TRIP cannot be run unchanged until those official
TeXware pieces exist.

Oracle e-TRIP first pass with unmodified `etrip.tex`: it announces
“You are using e-TeX version/revision 2.6” and immediately prints
“Emergency stop: I have expected e-TeX v3.14159-2.0…”; TeX then exits 0
because the source ends with `\end`. Exit status therefore cannot be used
as acceptance. The 1998 e-TRIP masters target e-TeX 2.0; no version-matched
official e-TRIP master was found in the checkout, TinyTeX, or the checked
CTAN reference tree.

Native engine: `lrs-vm` exposes `-ini`, `-etex`, `-fmt`, `-progname` and
translation options, but no output-format switch. Shipout explicitly
rejects non-positive `\pdfoutput` with “lrs-vm has no DVI output”
(`crates/lrs-vm/src/pdf/shipout.rs:116-118`). Thus the canonical TRIP
`trip.dvi`/`dvitype` criterion cannot be attempted natively. The existing
ungated 15-page tracing output is likewise DVI-boundary evidence and is not
reassigned as PASSING.

## Genuine blockers and required distinctions

1. **Backend:** canonical TRIP/e-TRIP require DVI and `dvitype`; native is
   PDF-only and refuses DVI. A PLAN-authorized, documented PDF-mode
   exception or a real DVI backend is required. No fake/no-op shipout is
   acceptable.
2. **TeXware/font artifacts:** no `trip.tfm`/`etrip.tfm`, `pltotf`,
   `tftopl`, or `dvitype` in the pinned profile. The oracle and native TFM
   path must use an official, hash-pinned tool/artifact inventory.
3. **e-TRIP version:** primary masters are e-TeX 2.0, engine is 2.6.
   Unmodified `etrip.tex` stops at its own guard; this is a source
   applicability mismatch, not evidence that native e-TeX is wrong.
4. **Log versus output:** TeX-core log semantics (error text, box
   arithmetic, tracing) and DVI-byte/backend exit checks are distinct.
   Capacity, string-pool, hyphenation-trie and memory-stat lines are
   permitted manual differences only when itemized; blanket exclusion or
   normalization is not.
5. **Profile:** TeX Live's dynamic memory/TFM profile can differ from a
   special TRIP build even when reference output is correct. Such
   differences must be labelled as profile differences, not automatic
   native failures.

## Next bounded task

Acquire/build the official TeXware `pltotf`, `tftopl`, and `dvitype` from
pinned TeX Live source into a harness-only tools directory outside git;
generate and round-trip `trip.tfm`/`etrip.tfm`; then run the canonical
pdfTeX DVI TRIP reference to pin local artifacts. In parallel, locate an
official e-TRIP master for e-TeX 2.6 or document the version-master
exception. Only afterwards should the first native ordinary step be
attempted. Separately, the parent must decide whether a DVI backend or a
PLAN-level PDF-mode exception is the intended conformance route. No engine
fix is in scope for either task.
