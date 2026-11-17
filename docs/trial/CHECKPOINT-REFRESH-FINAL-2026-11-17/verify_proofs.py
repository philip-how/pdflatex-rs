#!/usr/bin/env python3
from pathlib import Path
import sys,hashlib,ast
root=Path(sys.argv[1]);checks=0

def check(ok,label):
 global checks
 assert ok,label
 checks+=1

for label in ['P0','early','late','02010-P0','02010-early','02010-late']:
 d=root/'pass-bytes'/label
 a={p.name:p.read_bytes() for p in (d/'candidate').iterdir()}; b={p.name:p.read_bytes() for p in (d/'oracle').iterdir()}
 check(a==b,label+' full artifact union')
 check((d/'candidate-terminal.bin').read_bytes()==(d/'oracle-terminal.bin').read_bytes(),label+' terminal')
 statuses=(d/'status.txt').read_text().splitlines();check(len(statuses)==2 and statuses[0]==statuses[1],label+' status/pages')
 log=next(v for k,v in a.items() if k.endswith('.log'))
 check(log.count(b'REFRESH-JOB-ONCE')==1,label+' actual everyjob once')
 if not label.startswith('02010-'):check(log.count(b'REFRESH-PREFIX-ONCE')==1,label+' actual prefix once')
 tag='real-02010' if label.startswith('02010-') else 'controlled';phase=label.removeprefix('02010-')
 p=root/tag/'published-passes'/(phase+'-durable')
 published={q.name:q.read_bytes() for q in p.iterdir() if q.name not in ('inodes.txt','commit.txt')}
 check(published==a,label+' actual durable bytes')
 check('continuity_head: Some(' in (p/'commit.txt').read_text(),label+' real continuity commit facts')
for tag in ['controlled','real-02010']:
 base=root/tag
 inodes=[ast.literal_eval((base/'published-passes'/(phase+'-durable')/'inodes.txt').read_text()) for phase in ['P0','early','late']]
 check(inodes[0]==inodes[1]==inodes[2],tag+' write-through output inodes across publications')
 facts=dict(line.split('=',1) for line in (base/'late-selection.txt').read_text().splitlines())
 check(facts['pages']=='25' and facts['generation']=='1',tag+' latest page25/newgeneration')
 check(int(facts['raw_prefix_len'])>0 and int(facts['next_line'])>0,tag+' captured cursor/prefix facts')
print(f'{checks} checks, 0 failures')
