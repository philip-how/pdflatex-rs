#!/usr/bin/env python3
"""Read-only extraction/comparison of the CMEX10 Type 1 programs embedded in
the retained 2401.02010 reference and candidate PDFs. No PDF is modified."""
import sys
import json
import hashlib
import pikepdf
from rust_parser_mimic import parse_cs_section, decrypt, scan_len_iv


def embedded_private(fontfile):
    b = bytes(fontfile)
    i = b.find(b'currentfile eexec')
    if i < 0:
        raise ValueError('no currentfile eexec')
    j = b.find(b'\n', i)
    if j < 0:
        raise ValueError('no newline after eexec')
    enc = b[j+1:]
    # trailing 512 ASCII zeroes are after the encrypted stream; decryption of
    # them yields garbage but parsing stops at closefile anyway.
    private = decrypt(enc, 55665)[4:]
    return private, b


def dump_font(pdf_path, out_prefix):
    pdf = pikepdf.open(pdf_path)
    found = []
    for obj in pdf.objects:
        try:
            if not isinstance(obj, pikepdf.Dictionary) or str(obj.get('/Type', '')) != '/Font':
                continue
            if '/BaseFont' not in obj or 'CMEX' not in str(obj['/BaseFont']):
                continue
            desc = obj['/FontDescriptor']
            ff = desc['/FontFile']
            data = bytes(ff.read_bytes())
            length1 = int(ff.get('/Length1', 0))
            length2 = int(ff.get('/Length2', 0))
            private, program = embedded_private(data)
            cs = parse_cs_section(private, b'/CharStrings', False)
            subrs = parse_cs_section(private, b'/Subrs', True)
            len_iv = scan_len_iv(private)
            names = [e['name'].decode('latin1') for e in cs if e is not None]
            enc = obj.get('/Encoding')
            enc_desc = None
            if isinstance(enc, pikepdf.Dictionary):
                diff = enc.get('/Differences')
                enc_desc = [str(x) for x in diff] if diff is not None else None
            elif enc is not None:
                enc_desc = str(enc)
            entry = {
                'object': int(obj.objgen[0]),
                'basefont': str(obj['/BaseFont']),
                'firstchar': int(obj.get('/FirstChar', -1)),
                'lastchar': int(obj.get('/LastChar', -1)),
                'length1': length1, 'length2': length2,
                'fontfile_sha256': hashlib.sha256(data).hexdigest(),
                'fontfile_bytes': len(data),
                'charcount': len(names),
                'charset': names,
                'subrcount': len(subrs),
                'leniv': len_iv,
                'encoding_differences': enc_desc,
                'widths': [int(x) for x in obj.get('/Widths', [])],
                'descriptor_charset': str(desc.get('/CharSet', '')),
            }
            # decrypted bytecode per glyph
            out = {}
            for e in cs:
                if e is None:
                    continue
                n = e['name'].decode('latin1')
                iv = len_iv if len_iv is not None else 4
                out[n] = decrypt(e['data'], 4330)[iv:]
            found.append((entry, out, subrs))
        except Exception as exc:
            continue
    with open(out_prefix + '.json', 'w') as f:
        json.dump([e for e, _, _ in found], f, indent=1)
    # persist bytecode as hex for comparison
    for idx, (entry, out, subrs) in enumerate(found):
        with open(out_prefix + f'-{idx}.bytecode.txt', 'w') as f:
            for n in sorted(out):
                f.write(n + ' ' + out[n].hex() + '\n')
            for si, s in enumerate(subrs):
                if s is not None:
                    f.write(f'<subr{si}> ' + s['data'].hex() + '\n')
    return found


if __name__ == '__main__':
    ref = dump_font(sys.argv[1], sys.argv[2])
    cand = dump_font(sys.argv[3], sys.argv[4])
    print('reference fonts:', [e['basefont'] for e, _, _ in ref])
    print('candidate fonts:', [e['basefont'] for e, _, _ in cand])
