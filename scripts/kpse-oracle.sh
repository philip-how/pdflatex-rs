#!/usr/bin/env bash
# Regenerate the kpathsea oracle used by crates/pdflatex-rs-kpse/tests/oracle.rs.
#
# The committed queries live in crates/pdflatex-rs-kpse/tests/queries.tsv.  This
# script records exactly one kpsewhich answer per query in oracle.tsv.
# It is deliberately run with an almost empty environment so a developer's
# TEXINPUTS/BIBINPUTS cannot change the committed answers.
set -uo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
QUERIES="$ROOT/crates/pdflatex-rs-kpse/tests/queries.tsv"
OUT="$ROOT/crates/pdflatex-rs-kpse/tests/oracle.tsv"
KPSEWHICH=${KPSEWHICH:-$HOME/.TinyTeX/bin/x86_64-linux/kpsewhich}

if [ ! -x "$KPSEWHICH" ]; then
    echo "error: kpsewhich not found at $KPSEWHICH" >&2
    echo "set KPSEWHICH=/path/to/kpsewhich" >&2
    exit 1
fi

tmp="$OUT.part"
rm -f "$tmp"
{
    printf '# kind\tformat\tname\texpected\n'
    while IFS=$'\t' read -r kind fmt name; do
        case "$kind" in
            ''|\#*) continue ;;
            format)
                ans=$(env -i HOME="$HOME" LC_ALL=C "$KPSEWHICH" \
                    --progname=pdftex --engine=pdftex --format="$fmt" "$name" \
                    2>/dev/null || true)
                printf 'format\t%s\t%s\t%s\n' "$fmt" "$name" "$ans"
                ;;
            var)
                ans=$(env -i HOME="$HOME" LC_ALL=C "$KPSEWHICH" \
                    --progname=pdftex --engine=pdftex --var-value="$name" \
                    2>/dev/null || true)
                printf 'var\t\t%s\t%s\n' "$name" "$ans"
                ;;
            *)
                echo "error: unknown query kind '$kind'" >&2
                exit 1
                ;;
        esac
    done < "$QUERIES"
} > "$tmp"
mv "$tmp" "$OUT"
echo "wrote $OUT ($(grep -vc '^#' "$OUT") answers)"
