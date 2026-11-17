#!/usr/bin/env python3
from pathlib import Path
import sys
root=Path(sys.argv[1]); checks=0
for case in ['before-admission','after-admission']:
 text=(root/('alias-'+case)/'alias-result.txt').read_text()
 assert 'LateLookupIdentityChanged' in text and 'link="../a.tfm"' in text
 assert ('head=2' in text and 'generation=1' in text) if case=='before-admission' else 'EditEpochChanged' in text
 checks+=2
text=(root/'alias-stable'/'alias-result.txt').read_text(); assert 'result=Ok(' in text;checks+=1
d=root/'pass-bytes'/'alias-stable'
a={p.name:p.read_bytes() for p in (d/'candidate').iterdir()};b={p.name:p.read_bytes() for p in (d/'oracle').iterdir()};assert a==b;checks+=1
assert (d/'candidate-terminal.bin').read_bytes()==(d/'oracle-terminal.bin').read_bytes();checks+=1
pub=root/'alias-stable'/'published-passes'/'alias-stable-durable'
assert {p.name:p.read_bytes() for p in pub.iterdir() if p.name not in ('commit.txt','inodes.txt')}==a;checks+=1
print(f'{checks} lookup-repair checks, 0 failures')
