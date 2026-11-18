import csv, hashlib, pathlib, subprocess, statistics, json, re
from PIL import Image
R=pathlib.Path('/var/tmp/lrs-preview-latency-2026-11-18-1056')
W=pathlib.Path('/home/philip/.t3/worktrees/latex-rs/t3-3f357e37-6c57090a36a786b9')
P=W/'docs/trial/edited-page-preview-latency-2026-11-18'
C='7d8c03dc697e33d5fa788c45b0e24f40ba0d01e1'
def sha(b): return hashlib.sha256(b).hexdigest()
def git(*a): return subprocess.check_output(['git','-C',str(W),*a])
def check(label,x):
 assert x,label
 print('PASS',label)
check('exact candidate HEAD',git('rev-parse','HEAD').decode().strip()==C)
check('candidate clean',git('status','--porcelain')==b'')
check('protected tree accepted',git('diff','41cc4554d22dbd793dc1fecab4f939ceb37da9df',C,'--','crates','scripts','bench','Cargo.toml','Cargo.lock','vendor','.cargo')==b'')
manifest=P/'MANIFEST.sha256'
n=0
for line in manifest.read_text().splitlines():
 h,f=line.split('  ',1); b=(P/f).read_bytes()
 assert sha(b)==h,f
 assert git('show',C+':'+str((P/f).relative_to(W)))==b,f
 n+=1
print('PASS exact committed manifest blobs',n)
for p in (P/'primary').rglob('*'):
 if p.is_file(): assert p.read_bytes()==(R/p.relative_to(P)).read_bytes(),p
print('PASS primary packet equals raw')
helper=R/'commands/frozen/lrs_vm-preview-latency-release'
check('actual helper hash and length',helper.stat().st_size==10911560 and sha(helper.read_bytes())=='33c77c7a459a79eba8833e2798db132060807eebfb4441db449b67ae25a6d49d')
patch=(R/'commands/temporary-cfgtest.patch').read_bytes()
check('patch hash and length',len(patch)==111330 and sha(patch)=='0248daba1856083ea13e6b33dccc578aa39b85d30ced664b3a9fed7c68665ba4')
# Reconstruct patched content entirely in memory from the recorded LOCAL base.
expected={f:h for h,f in (l.split('  ',1) for l in (R/'commands/worktree-patched-file-sha256.txt').read_text().splitlines())}
for section in patch.decode().split('diff --git ')[1:]:
 lines=section.splitlines(True); f=lines[0].strip().split(' b/',1)[1]
 try: base=git('show','dca28c10d992cf02b4fb1dd7e8f215049250da93:'+f).decode().splitlines(True)
 except subprocess.CalledProcessError: base=[]
 out=[]; pos=0; i=0
 while i<len(lines):
  m=re.match(r'@@ -(\d+)(?:,\d+)? \+\d+(?:,\d+)? @@',lines[i])
  if not m: i+=1; continue
  start=max(0,int(m[1])-1); out+=base[pos:start]; pos=start; i+=1
  while i<len(lines) and not lines[i].startswith('@@'):
   l=lines[i]; i+=1
   if l.startswith(' '): assert base[pos]==l[1:]; out.append(base[pos]); pos+=1
   elif l.startswith('-'): assert base[pos]==l[1:]; pos+=1
   elif l.startswith('+'): out.append(l[1:])
  
 out+=base[pos:]; assert sha(''.join(out).encode())==expected[f],f
 print('PASS in-memory base+patch content hash',f)
rows=list(csv.DictReader((R/'primary/rows.tsv').open(),delimiter='\t'))
phase=['write_ns','request_ns','admission_ns','instantiate_ns','continue_ns','staged_capture_ns','extra_clone_ns','export_pdf_ns','render_ns','decode_ns']
for j,r in enumerate(rows,1):
 assert int(r['edit'])==j and (r['measured']=='true')==(j>=3)
 s=sum(int(r[k]) for k in phase)
 assert s==int(r['phase_sum_ns']) and int(r['wall_ns'])-s==int(r['sum_minus_wall_ns'])
raw=list(csv.reader((R/'primary/rows-raw-append.log').open(),delimiter='\t'))
for r,rr in zip(rows,raw): assert list(r.values())[:-2]==rr[:-2] and rr[-2:]==['0','0']
print('PASS all rows reconcile; raw pre-tail phases identical')
m=rows[2:]; walls=[int(r['wall_ns']) for r in m]
print('STAT wall ms',min(walls)/1e6,statistics.median(walls)/1e6,statistics.mean(walls)/1e6,max(walls)/1e6)
print('STAT first8 grouped median ms',statistics.median(sum(int(r[k]) for k in phase[:8]) for r in m)/1e6)
print('STAT render+decode grouped median ms',statistics.median(int(r['render_ns'])+int(r['decode_ns']) for r in m)/1e6)
facts=dict(l.split('=',1) for l in (R/'primary/primary-facts.txt').read_text().splitlines() if '=' in l)
for i in range(10):
 for suffix in ['terminal.bin','status.txt']:
  e='p0' if i==0 else f'e{i}'
  assert (R/f'primary/{e}-{suffix}').read_bytes()==(R/f'primary/oracle{i}-{suffix}').read_bytes()
 if i:
  b=(R/f'primary/oracle{i}/main.pdf').read_bytes()
  assert sha(b)==facts[f'edit{i}.candidate_pdf_sha256']==facts[f'edit{i}.oracle_pdf_sha256']
  assert sha((R/f'primary/preview/preview-{i}.pdf').read_bytes())==facts[f'edit{i}.preview_sha256']
  a=Image.open(R/f'primary/render/preview-{i}.png').convert('RGBA'); c=Image.open(R/f'primary/render/clean-{i}.png').convert('RGBA')
  assert a.size==c.size==(1241,1754) and a.tobytes()==c.tobytes()
  print('PASS Pillow RGBA',i,a.size,sha(a.tobytes()))
  # Prepass inventory must describe prior publication, immutable resources, and prior main.
  inv=list(csv.DictReader((R/f'primary/prepass{i}-inventory.tsv').open(),delimiter='\t'))
  for x in inv:
   prev=R/f'primary/oracle{i-1}'/x['rel']
   assert prev.is_file() and sha(prev.read_bytes())==x['sha256'],(i,x['rel'])
print('PASS P0+9 terminal/status; all 9 oracle+preview hashes; all prepass inventory content chains')
for f in ['main.pdf','main.aux','main.log','main.tex']:
 check('surviving E9 '+f,(R/'primary/run'/f).read_bytes()==(R/'primary/oracle9'/f).read_bytes())
for s in ['terminal.bin','status.txt']:
 check('probe '+s,(R/f'probe/probe-e1-{s}').read_bytes()==(R/f'probe/probe-oracle-{s}').read_bytes())
for f in ['main.pdf','main.log','main.aux','main.tex']:
 check('probe durable '+f,(R/'probe/run'/f).read_bytes()==(R/'probe/oracle-edited'/f).read_bytes())
a=Image.open(R/'probe/probe-preview.png').convert('RGBA'); c=Image.open(R/'probe/probe-clean.png').convert('RGBA')
check('Pillow probe RGBA',a.size==c.size==(1275,1650) and a.tobytes()==c.tobytes()); print('probe RGBA sha',sha(a.tobytes()))
for row in csv.DictReader((R/'stale/control-inventory-at-pause.tsv').open(),delimiter='\t'):
 p=R/'stale/run'/row['rel']; st=p.stat()
 assert (st.st_size,st.st_mtime_ns,st.st_ino,st.st_nlink,sha(p.read_bytes()))==(int(row['len']),int(row['mtime_ns']),int(row['ino']),int(row['nlink']),row['sha256'])
print('PASS stale saved inventory metadata and bytes')
print('stray dev txt retained:',*[str(p) for p in (R/'dev-runs').rglob('preview-1.txt')],sep='\n')
