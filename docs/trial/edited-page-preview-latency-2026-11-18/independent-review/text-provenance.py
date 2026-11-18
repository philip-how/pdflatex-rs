from pathlib import Path
import subprocess,hashlib,csv,json
R=Path('/var/tmp/lrs-preview-latency-2026-11-18-1056'); out=[]
def text(p): return subprocess.check_output(['/usr/bin/pdftotext','-layout',str(p),'-']).decode()
for i in range(1,10):
 p=R/f'primary/preview/preview-{i}.pdf'; t=text(p)
 assert f'Selected page two EDITED{i} text A B a.' in t and 'Page three text' not in t
 assert len(t.split('\f'))==2
 out.append({'sample':i,'text':t.strip(),'one_page':True})
marker='Edited suffix after the captured warm-aux first page.'
for kind in ['branch-sample','expected-inmemory']:
 p=Path('/var/tmp/lrs-page-probe-2026-11-16/primary-uninstrumented/artifacts/02010-warmaux-page25')/kind/'main.pdf'
 t=text(p); pages=t.split('\f'); hits=[i+1 for i,p in enumerate(pages) if marker in p]
 assert hits==[27] and len(pages)==28
 out.append({'old_pdf':str(p),'sha256':hashlib.sha256(p.read_bytes()).hexdigest(),'pages':27,'marker_pages':hits})
t=text(R/'probe/probe-preview.pdf'); assert marker in t and len(t.split('\f'))==2
out.append({'probe_preview_marker':True,'one_page':True})
p=Path('/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt'); b=p.read_bytes()
assert len(b)==11326570 and hashlib.sha256(b).hexdigest()=='a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea'
out.append({'format_pin_matches':True})
inv=[list(csv.DictReader((R/f'primary/prepass{i}-inventory.tsv').open(),delimiter='\t')) for i in range(1,10)]
main=[next(x for x in rows if x['rel']=='main.tex') for rows in inv]
assert len({x['ino'] for x in main})==1 and all(x['nlink']=='1' for x in main)
assert len({x['sha256'] for x in main})==9
out.append({'prepass_main_same_inode_nlink1':True,'nine_distinct_prepass_mains':True})
for f in ['main.aux','main.log','main.pdf']:
 ts=[int(next(x for x in rows if x['rel']==f)['mtime_ns']) for rows in inv]
 assert all(a<b for a,b in zip(ts,ts[1:]))
 out.append({'publication':f,'prepass_mtime_strictly_advances':True})
print(json.dumps(out,indent=2))
