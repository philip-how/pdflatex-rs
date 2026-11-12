#!/bin/bash
# usage: run_case.sh NAME PASSES
set -u
name=$1; passes=$2
root=/tmp/lrs-pkg-probes-20261112
bin=/home/philip/.t3/worktrees/latex-rs/t3-0e51e309/target/debug/lrs-vm
fmt=/tmp/lrs-vm-latex-fmt.dtYYSY/ours/pdflatex.lfmt
src=$root/cases/$name.tex
nd=$root/native/$name; rd=$root/ref/$name
mkdir -p "$nd" "$rd"
cp "$src" "$nd/"; cp "$src" "$rd/"
export PATH=$HOME/.TinyTeX/bin/x86_64-linux:$PATH
# reference
(
 cd "$rd"
 for i in $(seq 1 "$passes"); do
   timeout 120 pdflatex -interaction=nonstopmode -file-line-error "$name.tex" > "pass$i.stdout" 2>&1
   echo $? > "pass$i.exit"
 done
)
# native
(
 cd "$nd"
 for i in $(seq 1 "$passes"); do
   timeout 180 "$bin" -fmt="$fmt" -progname=pdflatex -interaction=nonstopmode -file-line-error "$name.tex" > "pass$i.stdout" 2>&1
   echo $? > "pass$i.exit"
 done
)
