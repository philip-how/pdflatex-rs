#!/usr/bin/env bash
# Build the native CLI with profile-guided optimization on the host target.
set -euo pipefail

if [[ $# != 1 || $1 == -h || $1 == --help ]]; then
    printf 'Usage: %s /path/to/pdflatex.lfmt\n' "$0"
    if [[ $# == 1 ]]; then exit 0; fi
    exit 2
fi
if [[ ! -r $1 || ! -f $1 ]]; then
    printf 'Cannot read LaTeX format %s\n' "$1" >&2
    exit 1
fi

format=$(cd "$(dirname "$1")" && printf '%s/%s\n' "$PWD" "$(basename "$1")")
root=$(cd "$(dirname "$0")/.." && pwd)
target_dir=${CARGO_TARGET_DIR:-"$root/target"}
mkdir -p "$target_dir/pgo"
output=$(cd "$target_dir/pgo" && pwd)
cd "$root"

compiler=${RUSTC:-rustc}
host=$("$compiler" -vV | sed -n 's/^host: //p')
sysroot=$("$compiler" --print sysroot)
profdata="$sysroot/lib/rustlib/$host/bin/llvm-profdata"
if [[ ! -x $profdata ]]; then
    rustup component add llvm-tools
fi
if [[ ! -x $profdata ]]; then
    printf 'Cannot find llvm-profdata for the selected rustc in %s\n' "$sysroot" >&2
    exit 1
fi

tex_bin=${PDFLATEX_RS_TINYTEX_BIN:-${LRS_TINYTEX_BIN:-"$HOME/.TinyTeX/bin/${host%%-*}-linux"}}
if [[ -d $tex_bin ]]; then export PATH="$tex_bin:$PATH"; fi
command -v bibtex >/dev/null || { printf 'Cannot find bibtex for training\n' >&2; exit 1; }
command -v python3 >/dev/null || { printf 'Cannot find python3 for training\n' >&2; exit 1; }

work=$(mktemp -d "$output/training.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/raw"

# Explicit --target keeps profile flags off host build scripts and proc macros.
# Encode flags so the profile path also works when the target directory has spaces.
flags=${CARGO_ENCODED_RUSTFLAGS:-}
if [[ ! -v CARGO_ENCODED_RUSTFLAGS && -n ${RUSTFLAGS:-} ]]; then
    read -r -a rustflags <<< "$RUSTFLAGS"
    flags=$(printf '%s\x1f' "${rustflags[@]}")
    flags=${flags%$'\x1f'}
fi
flags=${flags:+"$flags"$'\x1f'}
build=(cargo build --locked --profile dist --target "$host" --bin pdflatex-rs)

printf 'Building the instrumented engine\n'
CARGO_ENCODED_RUSTFLAGS="${flags}-Cprofile-generate" \
    "${build[@]}" --target-dir "$output/instrumented"
instrumented="$output/instrumented/$host/dist/pdflatex-rs"

export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C

train() (
    cd "$1"
    local document=$2 label=$3 passes=${4:-2} pass
    for ((pass = 1; pass <= passes; pass++)); do
        printf 'Training on %s (pass %s)\n' "$label" "$pass"
        rm -f "$document.pdf"
        if ! LLVM_PROFILE_FILE="$work/raw/$label-$pass-%m.profraw" \
            "$instrumented" "-fmt=$format" -progname=pdflatex -no-shell-escape \
            -interaction=nonstopmode "$document.tex" >engine.log 2>&1; then
            cat engine.log >&2
            exit 1
        fi
        if [[ ! -s $document.pdf ]]; then
            printf '%s did not produce a PDF\n' "$label" >&2
            exit 1
        fi
        if [[ $document == bibliography && $pass == 1 ]]; then
            bibtex "$document"
        fi
    done
)

# The benchmark paper (2401.02010), one-page Hello World, and the image-heavy
# corpus papers (attention, higgs, 2502.02811v1, 2502.00638v1, ...) are held out.
cp -R bench/texbench/fixtures "$work/smoke"
for fixture in text math layout graphics bibliography; do
    train "$work/smoke" "$fixture" "$fixture"
done
cp -R crates/pdflatex-rs/tests/beamer "$work/beamer"
train "$work/beamer" pgf-transparency-title beamer
for paper in ricci bert; do
    cp -R "bench/texbench/.cache/sources/$paper" "$work/$paper"
    train "$work/$paper" main "$paper"
done
python3 scripts/pgo-workload.py "$work/media" crates/pdflatex-rs/tests/pdf/assets
train "$work/media" figures media-figures 1
train "$work/media" media-paper media-paper

"$profdata" merge -o "$work/merged.profdata" "$work/raw/"*.profraw
# A changed profile needs a different rustc flag for Cargo to rebuild the binary.
profile_digest=$(sha256sum <"$work/merged.profdata")
mkdir -p "$output/profiles"
profile="$output/profiles/${profile_digest%% *}.profdata"
mv -f "$work/merged.profdata" "$profile"
printf 'Building the optimized engine\n'
# Keep the zlib-rs match search on the regular fat-LTO pipeline. The PGO
# pipeline emits a slower inner loop for large image streams, even with image
# coverage. Use a separate Cargo cache from full-PGO builds.
optimized="$output/optimized-without-zlib-pgo"
PDFLATEX_RS_PGO_RUSTC="$compiler" RUSTC="$root/scripts/rustc-pgo.sh" \
CARGO_ENCODED_RUSTFLAGS="${flags}-Cprofile-use=$profile" \
    "${build[@]}" --target-dir "$optimized"
cp "$optimized/$host/dist/pdflatex-rs" "$work/pdflatex-rs"
mv -f "$work/pdflatex-rs" "$output/pdflatex-rs"
printf '%s\n' "$output/pdflatex-rs"
