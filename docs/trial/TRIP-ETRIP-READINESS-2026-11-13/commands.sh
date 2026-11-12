#!/bin/sh
# Reproduction commands for the 2026-11-13 TRIP/e-TRIP readiness audit.
# Report/manifest only: do not use this to modify engine, harness, or tests.
set -eu

TINYTEX="$HOME/.TinyTeX/bin/x86_64-linux"
SPEC="/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec"
TRIPTRAP="$SPEC/triptrap"
CACHE="$HOME/.cache/latex-rs-build-tmp/trip-etrip-readiness-2026-11-13"
export PATH="$HOME/.cargo/bin:$TINYTEX:$PATH"

# 1. Provenance.
sha256sum "$TRIPTRAP"/{trip.tex,trip.pl,tripin.log,trip.log,trip.typ,trip.fot,tripos.tex,trip.diffs,README}
sha256sum "$SPEC"/{pdftex.web,tex.web,etex.ch} "$TINYTEX/pdftex"
sha256sum "$HOME/.t3/worktrees/latex-rs/t3-01834334/target/release/lrs-vm"
sha256sum "$CACHE"/etrip-src/{etrip.tex,etrip.pl,etripin.log,etrip.log,etrip.typ,etrip.fot,etrip.out,etripman.tex}

# 2. Oracle version and DVI capability.
pdftex --version | head -2
pdftex --help 2>&1 | grep -E 'output-format|output-comment'

# 3. TRIP INITEX preflight (not canonical: trip.tfm is absent).
rm -rf /tmp/trip-preflight && mkdir -p /tmp/trip-preflight
cd /tmp/trip-preflight
ln -s "$TRIPTRAP/trip.tex" .
printf '\n\\input trip\n' |
  pdftex --progname=initex --ini -output-format=dvi -interaction=nonstopmode \
  >trip-preflight.out 2>&1 || true
grep -a 'TFM) file not found\|preloaded fonts\|Beginning to dump' trip.log

# 4. e-TRIP INITEX preflight (version guard stops the 1998 masters).
rm -rf /tmp/etrip-preflight && mkdir -p /tmp/etrip-preflight
cd /tmp/etrip-preflight
cp "$CACHE/etrip-src/etrip.tex" .
printf '*etrip\n' |
  pdftex --progname=etex --ini -output-format=dvi -interaction=nonstopmode \
  >etrip-preflight.out 2>&1
grep -a 'e-TeX version/revision\|Emergency stop' etrip.log

# 5. Missing canonical TeXware/font artifacts in the pinned profile.
for x in pltotf tftopl dvitype; do command -v "$x" || echo "missing: $x"; done
kpsewhich trip.tfm etrip.tfm || true

# 6. Native output-format check (DVI unsupported).
/home/philip/.t3/worktrees/latex-rs/t3-01834334/target/release/lrs-vm --help
grep -n 'no DVI output' \
  /home/philip/.t3/worktrees/latex-rs/t3-5b10a8ab/crates/lrs-vm/src/pdf/shipout.rs

# Next bounded work (deliberately not run here):
# - build/fetch pinned official pltotf, tftopl, dvitype outside git
# - pltotf "$TRIPTRAP/trip.pl" trip.tfm; tftopl trip.tfm trip.roundtrip.pl
# - run canonical TRIP DVI protocol with a valid trip.tfm
# - locate an official e-TRIP master matching e-TeX 2.6
# - decide DVI backend vs PLAN-authorized PDF-mode exception
