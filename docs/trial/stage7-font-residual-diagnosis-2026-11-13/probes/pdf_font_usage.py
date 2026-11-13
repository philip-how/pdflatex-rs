#!/usr/bin/env python3
"""Read-only: list per-page text codes used with each embedded Type 1 font in
the retained 2401.02010 PDFs, and compare CMEX10 code/name usage."""
import sys
from collections import defaultdict, Counter
import pikepdf
from fontTools.t1Lib import T1Font

CMEX_SRC = '/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/amsfonts/cm/cmex10.pfb'

def builtin_encoding(path):
    f = T1Font(path)
    f.parse()
    enc = f.font['Encoding']
    return {i: (n if n not in (None, '.notdef') else None) for i, n in enumerate(enc)}

def font_map(page):
    out = {}
    res = page.get('/Resources')
    if res is None or '/Font' not in res:
        return out
    for name, obj in res['/Font'].items():
        base = str(obj.get('/BaseFont', ''))
        out[str(name)] = (base, obj)
    return out

def content_codes(page):
    """Yield (font_resource_name, code, op) text-show events."""
    cur = None
    try:
        instructions = pikepdf.parse_content_stream(page)
    except Exception:
        return
    for inst in instructions:
        operands = inst.operands
        op = str(inst.operator)
        if op == 'Tf' and len(operands) >= 2:
            cur = str(operands[0])
        elif op in ('Tj', "'", '"'):
            s = operands[-1]
            if isinstance(s, pikepdf.String):
                for b in bytes(s):
                    yield cur, b, op
        elif op == 'TJ':
            arr = operands[0]
            if isinstance(arr, pikepdf.Array):
                for el in arr:
                    if isinstance(el, pikepdf.String):
                        for b in bytes(el):
                            yield cur, b, op

def scan(pdf_path):
    pdf = pikepdf.open(pdf_path)
    per_font = defaultdict(Counter)
    fonts = {}
    for page in pdf.pages:
        fm = font_map(page)
        for k, (base, obj) in fm.items():
            fonts.setdefault(k, base)
        for resname, code, op in content_codes(page):
            if resname is None:
                continue
            per_font[fonts.get(resname, '?')][code] += 1
    return per_font, fonts

if __name__ == '__main__':
    enc = builtin_encoding(CMEX_SRC)
    for label in sys.argv[1:]:
        per_font, fonts = scan(label)
        print('==', label)
        for base in sorted(per_font):
            codes = per_font[base]
            if 'CMEX' in base:
                detail = ', '.join(f'{c}:{enc.get(c)}x{n}' for c, n in sorted(codes.items()))
                print(' ', base, 'codes', detail)
            else:
                print(' ', base, 'codes', len(codes))
