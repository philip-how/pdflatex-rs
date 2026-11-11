# Latin Modern

The `.ttf` files in this directory were converted from the Latin Modern
OpenType distribution (GUST, 2003–2009, B. Jackowski and J. M. Nowacki) to
TrueType outlines with `../../tools/convert_fonts.py` so that a single simple PDF
font embedding path can be used.  These assets belong to the legacy pipeline;
the native engine resolves installed TeX Live fonts instead.

Latin Modern is distributed under the GUST Font License (GFL), which is
compatible with the LaTeX Project Public License.  The fonts may be
redistributed and modified; generated PDF documents are not affected.

Source: https://www.gust.org.pl/projects/e-foundry/latin-modern

## DejaVu fallback fonts

`DejaVuSerif*.ttf`, `DejaVuSans*.ttf` and `DejaVuSansMono.ttf` are used as
script fallback for Greek, Cyrillic and other characters missing from Latin
Modern.  They are distributed under the Bitstream Vera/DejaVu license; see
`DEJAVU-LICENSE.txt`.
