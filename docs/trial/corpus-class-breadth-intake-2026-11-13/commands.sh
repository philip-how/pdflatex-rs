#!/bin/bash
# Class-breadth reference-only intake, 2026-11-13.
# Official CTAN/installed published examples + pinned pdfLaTeX reference.
# No native engine, no harness/engine/Cargo/vendor edits, no package installs,
# no document fixes.  Raw evidence stays under /home.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-27c2ede9
HERE="$ROOT/docs/trial/corpus-class-breadth-intake-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# 0. Scope and pinned reference provenance.  No native binary is used.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --stat 6787433..HEAD -- crates Cargo.toml Cargo.lock vendor scripts bench/texbench
pdflatex --version | head -2
readlink -f "$(which pdflatex)" | xargs sha256sum
bibtex --version | head -1
makeindex --version 2>&1 | head -1 || true
command -v biber || true

# 1. Download the exact official package archives (9 archives, 15,854,267
#    bytes; under the 10-package / 50 MB caps).  Sequential, no crawl.
mkdir -p "$CACHE/downloads" "$CACHE/sources" "$CACHE/sources/cases" \
         "$CACHE/reference-work" "$CACHE/logs"
cd "$CACHE/downloads"
for p in memoir exam moderncv tufte-latex dinbrief g-brief akletter koma-script europecv; do
  curl -sSL --fail -o "$p.zip" "https://mirrors.ctan.org/macros/latex/contrib/$p.zip"
done
sha256sum *.zip
# Expected values are pinned in source-lock.json and checked by the driver.

# 2. Extract archives; inspect local TinyTeX examples first.
cd "$CACHE/sources"
for p in memoir exam moderncv tufte-latex dinbrief g-brief akletter europecv; do
  mkdir -p "$p"
  unzip -q -o "../downloads/$p.zip" -d "$p"
done

# 3. Stage only the published example + its own assets.  Class/style files
#    are not staged, so the installed TeX Live profile supplies them.
C="$CACHE/sources/cases"
mkdir -p "$C/ctan-memoir-trims" "$C/ctan-moderncv-template" \
         "$C/ctan-europecv-template" "$C/ctan-tufte-handout/graphics" \
         "$C/ctan-tufte-book/graphics" "$C/ctan-koma-scrlttr2-letter" \
         "$C/ctan-dinbrief-example" "$C/ctan-g-brief2-example"
cp "$CACHE/sources/memoir/memoir/doc-src/trims-example.tex" "$C/ctan-memoir-trims/"
cp "$CACHE/sources/moderncv/moderncv/"{template.tex,picture.jpg,signature.png,publications.bib} \
   "$C/ctan-moderncv-template/"
cp "$CACHE/sources/europecv/europecv/templates/cv_template_en.tex" "$C/ctan-europecv-template/"
cp "$CACHE/sources/tufte-latex/tufte-latex/"{sample-handout.tex,sample-handout.bib} \
   "$C/ctan-tufte-handout/"
cp "$CACHE/sources/tufte-latex/tufte-latex/graphics/"{helix.pdf,sine.pdf,hilbertcurves.pdf} \
   "$C/ctan-tufte-handout/graphics/"
cp "$CACHE/sources/tufte-latex/tufte-latex/"{sample-book.tex,sample-handout.bib} \
   "$C/ctan-tufte-book/"
cp "$CACHE/sources/tufte-latex/tufte-latex/graphics/"*.pdf "$C/ctan-tufte-book/graphics/"
cp "$HOME/.TinyTeX/texmf-dist/doc/latex/koma-script/examples/letter-example-07-en.tex" \
   "$C/ctan-koma-scrlttr2-letter/"
# The two letter examples are verbatim published examples embedded in their
# official .dtx files; only the enclosing documentation is stripped.
sed -n '661,700p' "$CACHE/sources/dinbrief/dinbrief/dinbrief.dtx" \
  > "$C/ctan-dinbrief-example/example.tex"
sed -n '1493,1572p' "$CACHE/sources/g-brief/g-brief/g-brief.dtx" \
  > "$C/ctan-g-brief2-example/beispiel2.tex"

# 4. Pin archives/source trees/main bytes, then compile the eight selected
#    examples sequentially.  Existing public APIs are used unchanged:
#    texbench.prepare.prepare(variant="unmodified") and texbench.build.build
#    (REFERENCE, max_passes=4, timeout=120, run_tools=True).
python3 "$HERE/reference_inventory.py" lock
python3 "$HERE/reference_inventory.py" compile --timeout 120 --max-passes 4

# 5. Re-verify every archive and staged tree after compilation.
python3 "$HERE/reference_inventory.py" verify

# 6. Independent audit: zero TeX error lines, PDF valid with pages, aux state
#    converged, PDF/source/main hashes intact, prepared tree == source tree.
python3 "$HERE/reference_inventory.py" audit

# 7. Cheap replay of the smallest ready case (memoir, 4 pages, 2 passes, no
#    external tool) in a fresh directory; exact pass count / PDF / aux state.
python3 "$HERE/reference_inventory.py" replay ctan-memoir-trims --timeout 120

# 8. Raw evidence hash manifest.  The manifest excludes itself.
python3 "$HERE/reference_inventory.py" manifest
sha256sum "$CACHE/logs/raw-sha256.txt"
