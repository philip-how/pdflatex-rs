#!/usr/bin/env python3
"""Read-only pdfTeX t1_interp scan of Type 1 fonts.

Reimplements the cc_tab validation in pdftex writet1.c t1_interp() over
fontTools-decrypted CharStrings (eexec decrypt + lenIV strip already done),
then reports every glyph/Subr whose stack does not match a bottom command.
No font, source, engine or artifact is modified.
"""
import sys
import json
from fontTools.t1Lib import T1Font

# cc_tab from writet1.c: command -> (bottom, nargs, clear)
CC = {
    1: (True, 2, True),    # hstem
    3: (True, 2, True),    # vstem
    4: (True, 1, True),    # vmoveto
    5: (True, 2, True),    # rlineto
    6: (True, 1, True),    # hlineto
    7: (True, 1, True),    # vlineto
    8: (True, 6, True),    # rrcurveto
    9: (False, 0, True),   # closepath
    10: (False, 1, False), # callsubr
    11: (False, 0, False), # return
    13: (True, 2, True),   # hsbw
    14: (False, 0, True),  # endchar
    21: (True, 2, True),   # rmoveto
    22: (True, 1, True),   # hmoveto
    30: (True, 4, True),   # vhcurveto
    31: (True, 4, True),   # hvcurveto
    32 + 0: (False, 0, True),   # dotsection
    32 + 1: (True, 6, True),    # vstem3
    32 + 2: (True, 6, True),    # hstem3
    32 + 6: (True, 5, True),    # seac
    32 + 7: (True, 4, True),    # sbw
    32 + 12: (False, 2, False), # div
    32 + 16: (False, 0, False), # callothersubr
    32 + 17: (False, 0, False), # pop
    32 + 33: (True, 2, True),   # setcurrentpoint
}

class State:
    def __init__(self, subs):
        self.subs = subs
        self.stack = []
        self.last_other = 3
        self.trace = []

    def snapshot(self, glyph, depth, cmd, before, stack):
        self.trace.append((glyph, depth, cmd, before, list(stack)))

    def run(self, glyph, bytecode, depth=0, chain=()):
        i = 0
        n = len(bytecode)
        while i < n:
            b = bytecode[i]; i += 1
            if b >= 32:
                if b <= 246:
                    v = b - 139
                elif b <= 250:
                    if i >= n: raise ValueError('truncated number')
                    v = ((b - 247) << 8) + 108 + bytecode[i]; i += 1
                elif b <= 254:
                    if i >= n: raise ValueError('truncated number')
                    v = -((b - 251) << 8) - 108 - bytecode[i]; i += 1
                else:
                    if i + 4 > n: raise ValueError('truncated number')
                    v = int.from_bytes(bytes(bytecode[i:i+4]), 'big', signed=True); i += 4
                self.stack.append(v)
                continue
            cmd = b
            if cmd == 12:
                if i >= n: raise ValueError('truncated escape')
                cmd = bytecode[i] + 32; i += 1
            spec = CC.get(cmd)
            if spec is None:
                raise ValueError(f'command not valid: {cmd}')
            bottom, nargs, clear = spec
            self.snapshot(glyph, depth, cmd, len(self.stack), self.stack)
            if bottom and len(self.stack) != nargs:
                raise ValueError(
                    f'CharString stack has {len(self.stack)} entries, command {cmd} needs {nargs}')
            if cmd == 10:
                if not self.stack:
                    raise ValueError('subr stack underflow')
                idx = self.stack.pop()
                if idx < 0 or idx >= len(self.subs):
                    raise ValueError(f'Subrs entry index out of range ({idx})')
                self.trace[-1] = self.trace[-1] + (idx,)
                self.run(self.subs[idx].glyph_name if hasattr(self.subs[idx], 'glyph_name') else f'subr{idx}',
                         self.subs[idx].bytecode, depth + 1, chain + (idx,))
            elif cmd == 12 + 0 and False:
                pass
            elif cmd == 44:  # div
                if len(self.stack) < 2:
                    raise ValueError('div stack underflow')
                del self.stack[-2:]
                self.stack.append(0)
            elif cmd == 48:  # callothersubr
                if self.stack:
                    if self.stack[-1] == 3:
                        if len(self.stack) < 3:
                            raise ValueError('callothersubr stack underflow')
                        self.last_other = self.stack[-3]
                if len(self.stack) < 2:
                    raise ValueError('callothersubr stack underflow')
                pop = self.stack[-2] + 2
                if pop < 0 or len(self.stack) < pop:
                    raise ValueError('callothersubr stack underflow')
                del self.stack[-pop:]
            elif cmd == 49:  # pop
                self.stack.append(self.last_other)
            elif cmd == 38:  # seac
                if len(self.stack) < 5:
                    raise ValueError('seac stack underflow')
                self.stack.clear()
            else:
                if clear:
                    self.stack.clear()
        return

def scan(path):
    f = T1Font(path)
    f.parse()
    font = f.font
    cs = font['CharStrings']
    subs = font['Private']['Subrs']
    out = []
    for name, charstring in cs.items():
        st = State(subs)
        try:
            st.run(name, charstring.bytecode)
        except Exception as e:
            out.append({
                'font': path,
                'fontname': str(font.get('FontName', '')),
                'glyph': name,
                'error': str(e),
                'trace_tail': [
                    {'glyph': g, 'depth': d, 'cmd': c, 'stack_before': sb,
                     'stack': s[-12:]}
                    for (g, d, c, sb, s) in st.trace[-8:]
                ],
            })
    return out

if __name__ == '__main__':
    results = []
    for p in sys.argv[1:]:
        results.extend(scan(p))
    print(json.dumps(results, indent=1))
