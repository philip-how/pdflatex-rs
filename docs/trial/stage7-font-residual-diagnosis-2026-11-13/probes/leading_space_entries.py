#!/usr/bin/env python3
"""Read-only: list all CharStrings in the 01700 font set whose first encrypted
data byte is a 0x20, and show the exact error lrs-vm's shifted parse produces."""
import sys
import hashlib
import re
from rust_parser_mimic import pfb_parts, decrypt, mimic
from t1_scan import State
from fontTools.t1Lib import T1Font

for path in open('01700-pfb-list.txt').read().split():
    mine = mimic(path)
    f = T1Font(path)
    f.parse()
    ref = {k.encode(): bytes(v.bytecode) for k, v in f.font['CharStrings'].items()}
    bad = [k for k in mine if mine[k] != ref.get(k)]
    if not bad:
        continue
    print(path.split('/')[-1], 'sha256',
          hashlib.sha256(open(path, 'rb').read()).hexdigest(),
          'mismatches', len(bad))
    clear, enc = pfb_parts(path)
    priv = decrypt(enc, 55665)[4:]
    for g in bad:
        i = priv.find(b'/' + g + b' ')
        line = priv[i:i + 80]
        m = re.match(rb'/' + g + rb' (\d+) (?:RD|-\|)', line)
        n = int(m.group(1))
        tok_end = i + m.end()
        raw = priv[tok_end + 1:tok_end + 1 + n]
        lead = len(raw) - len(raw.lstrip(b' '))
        st = State(f.font['Private']['Subrs'])
        try:
            st.run(g.decode(), mine[g])
            res = 'OK'
        except Exception as e:
            res = str(e)
        print('  glyph', g.decode(), 'len', n, 'leading_space_bytes', lead,
              'first_data', raw[:4].hex(), 'engine_parse:', res)
