#!/usr/bin/env python3
"""Byte-for-byte mimic of lrs-vm type1subset.rs PFB/private dictionary
parsing, used only to compare the resulting decrypted CharStrings with
fontTools' independent t1Lib decryption. Read-only."""
import sys
from fontTools.t1Lib import T1Font


def newline_after(data, pos):
    i = pos
    while i < len(data) and data[i] not in (10, 13):
        i += 1
    if i == len(data):
        return i
    i += 1
    if data[i - 1] == 13 and i < len(data) and data[i] == 10:
        i += 1
    return i


def parse_cs_section(data, key, require_line_start):
    pos = 0
    found = None
    while pos < len(data):
        end = newline_after(data, pos)
        line = data[pos:end]
        if (require_line_start and line.startswith(key)) or (not require_line_start and key in line):
            found = pos
            break
        pos = end
    if found is None:
        raise ValueError('no ' + key.decode())
    start = found
    nl = newline_after(data, start)
    header = data[start:nl]
    entries = []
    if key == b'/Subrs':
        size = int(header[len(key):].split()[0])
        entries = [None] * size
    pos = nl
    while pos < len(data):
        line_end = newline_after(data, pos)
        line = data[pos:line_end]
        ok = line.startswith(b'dup ') if key == b'/Subrs' else line.startswith(b'/')
        if not ok:
            break
        index, entry, nxt = parse_cs_entry(data, pos)
        if index is None:
            entries.append(entry)
        else:
            if index >= len(entries):
                raise ValueError('Subrs entry index out of range')
            entries[index] = entry
        pos = nxt
    return entries


def parse_cs_entry(data, start):
    pos = start
    if not data.startswith(b'dup ', pos) and data[pos:pos+1] != b'/':
        raise ValueError('invalid CharString entry')
    if data.startswith(b'dup ', pos):
        pos += 4
        while pos < len(data) and bytes([data[pos]]).isspace():
            pos += 1
        istart = pos
        while pos < len(data) and 48 <= data[pos] <= 57:
            pos += 1
        index = int(data[istart:pos])
        while pos < len(data) and data[pos] == 32:
            pos += 1
        entry, nxt = parse_entry_rest(data, pos, b'<subr>')
        return index, entry, nxt
    pos += 1
    nstart = pos
    while pos < len(data) and not bytes([data[pos]]).isspace() and data[pos] != 47:
        pos += 1
    name = data[nstart:pos]
    entry, nxt = parse_entry_rest(data, pos, name)
    return None, entry, nxt


def parse_entry_rest(data, pos, name):
    while pos < len(data) and bytes([data[pos]]).isspace():
        pos += 1
    lstart = pos
    while pos < len(data) and 48 <= data[pos] <= 57:
        pos += 1
    if pos == lstart:
        raise ValueError('no length')
    cslen = int(data[lstart:pos])
    while pos < len(data) and data[pos] == 32:
        pos += 1
    tstart = pos
    while pos < len(data) and not bytes([data[pos]]).isspace() and pos - tstart < 2:
        pos += 1
    while pos < len(data) and data[pos] == 32:
        pos += 1
    if pos - tstart < 2:
        raise ValueError('no RD/ND token')
    if pos + cslen > len(data):
        raise ValueError('truncated CharString')
    enc = data[pos:pos+cslen]
    pos += cslen
    while pos < len(data) and data[pos] not in (10, 13):
        pos += 1
    if pos < len(data):
        if data[pos] == 13 and pos + 1 < len(data) and data[pos+1] == 10:
            pos += 2
        else:
            pos += 1
    return {'name': name, 'data': enc}, pos


def cdecrypt(cipher, cr):
    plain = cipher ^ (cr >> 8)
    cr = ((cipher + cr) * 52845 + 22719) & 0xffff
    return plain, cr


def decrypt(data, seed):
    out = bytearray()
    cr = seed
    for c in data:
        p, cr = cdecrypt(c, cr)
        out.append(p)
    return bytes(out)


def pfb_parts(path):
    b = open(path, 'rb').read()
    clear = bytearray()
    enc = bytearray()
    i = 0
    saw = False
    while i + 6 <= len(b):
        if b[i] != 0x80:
            raise ValueError('PFA unsupported in this probe: ' + path)
        kind = b[i+1]
        ln = int.from_bytes(b[i+2:i+6], 'little')
        i += 6
        chunk = b[i:i+ln]
        i += ln
        if kind == 1 and not saw and not clear:
            clear += chunk
        elif kind == 1:
            pass
        elif kind == 2:
            saw = True
            enc += chunk
        elif kind == 3:
            pass
    return bytes(clear), bytes(enc)


def scan_len_iv(private):
    for line in private.split(b'\n'):
        line = line.strip()
        if line.startswith(b'/lenIV'):
            try:
                return int(line[len(b'/lenIV'):].split()[0])
            except Exception:
                return None
    return None


def mimic(path):
    clear, enc = pfb_parts(path)
    private = decrypt(enc, 55665)[4:]
    charstrings = parse_cs_section(private, b'/CharStrings', False)
    len_iv = scan_len_iv(private)
    if len_iv is None:
        len_iv = 4
    out = {}
    for e in charstrings:
        if e is None:
            continue
        bc = decrypt(e['data'], 4330)[len_iv:]
        out[e['name']] = bc
    return out


if __name__ == '__main__':
    for path in sys.argv[1:]:
        mine = mimic(path)
        f = T1Font(path)
        f.parse()
        ref = {k.encode() if isinstance(k, str) else k: bytes(v.bytecode) for k, v in f.font['CharStrings'].items()}
        bad = []
        for k in sorted(set(mine) | set(ref)):
            if mine.get(k) != ref.get(k):
                bad.append((k, len(mine.get(k, b'')), len(ref.get(k, b'')), mine.get(k, b'')[:12], ref.get(k, b'')[:12]))
        print(path.split('/')[-1], 'charstrings', len(mine), 'ref', len(ref), 'mismatches', len(bad))
        for x in bad[:10]:
            print('  MISMATCH', x)
