from pathlib import Path
import hashlib,json,subprocess,shutil,time
out=Path('/var/tmp/lrs-edited-preview-root-check-2026-11-18')
evid=Path('/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012');p=Path.cwd()/'docs/trial/edited-page-preview-diagnostic-2026-11-18';checks=[]
def ck(k,v):
 checks.append({'name':k,'pass':bool(v)});assert v,k
h=lambda f:hashlib.file_digest(open(f,'rb'),'sha256').hexdigest()
helper=evid/'commands/frozen/lrs_vm-edited-preview-debug';ck('frozen actual helper pin',helper.stat().st_size==109522952 and h(helper)=='787f373009d886c441f763c0aabbf9e6e231183a76dd532986e1ed13b4eefd18')
for stage,oracle in [('p0','oracle0'),('e1','oracle1')]:
 for kind in ['terminal.bin','status.txt']:ck(stage+' '+kind,(evid/'primary'/f'{stage}-{kind}').read_bytes()==(evid/'primary'/f'{oracle}-{kind}').read_bytes())
for suffix in ['pdf','log','aux']:ck('published '+suffix,(evid/'primary/run'/f'main.{suffix}').read_bytes()==(evid/'primary/oracle1'/f'main.{suffix}').read_bytes())
ck('preview deterministic',(evid/'primary/preview/preview-a.pdf').read_bytes()==(evid/'primary/preview/preview-b.pdf').read_bytes())
# The retained inventory uses literal backslash-t separators, not real tabs.
inv=(evid/'control/control-inventory-at-pause.tsv').read_text().splitlines();names=[]
for line in inv[1:]:
 parts=line.split('\\t') if '\\t' in line else line.split('\t');name,size,mtime,ino,nlink,digest=parts;names.append(name);f=evid/'control/run'/name;st=f.stat()
 ck('stale post-state '+name,(st.st_size,st.st_mtime_ns,st.st_ino,st.st_nlink,h(f))==(int(size),int(mtime),int(ino),int(nlink),digest))
ck('stale inventory union',sorted(names)==sorted(str(f.relative_to(evid/'control/run')) for f in (evid/'control/run').rglob('*') if f.is_file()))
for dpi in [150,300]:
 for label,file,pg in [('preview',evid/'primary/preview/preview-a.pdf',1),('clean-p2',evid/'primary/oracle1/main.pdf',2)]:
  args=['/usr/bin/pdftoppm','-png','-r',str(dpi),'-f',str(pg),'-l',str(pg),'-singlefile',str(file),str(out/f'{label}-{dpi}')]
  r=subprocess.run(args,capture_output=True);(out/f'{label}-{dpi}.stdout').write_bytes(r.stdout);(out/f'{label}-{dpi}.stderr').write_bytes(r.stderr);(out/f'{label}-{dpi}.exit').write_text(str(r.returncode)+'\n');ck('render exit '+label+str(dpi),r.returncode==0)
verifier=p/'render/verify.py'
def verify(root,output,success):
 args=['python3',str(verifier),'--evidence-root',str(root),'--render-dir',str(out),'--output',str(out/output)]
 r=subprocess.run(args,capture_output=True);(out/(output+'.stdout')).write_bytes(r.stdout);(out/(output+'.stderr')).write_bytes(r.stderr);ck('verifier '+output,(r.returncode==0)==success);return json.loads((out/output).read_text())
valid=verify(evid,'verified.json',True)
# Negatives use separate tiny inputs. Never overwrite supplied candidate/oracle/facts.
for label in ['wrong-pdf','missing-full-marker']:
 root=out/label
 for target in ['primary/run/main.pdf','primary/oracle1/main.pdf','primary/preview/preview-a.pdf','primary/edited-facts.txt']:
  dest=root/target;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(evid/target,dest)
 if label=='wrong-pdf':shutil.copy2(evid/'primary/preview/preview-a.pdf',root/'primary/run/main.pdf')
 else:
  f=root/'primary/edited-facts.txt';s=f.read_text();s=s.replace('edited_marker=Selected page two EDITED text A B a.','edited_marker=Selected page two EDITED absent marker.');f.write_text(s)
 result=verify(root,label+'.json',False)
 if label=='wrong-pdf':ck('negative isolates PDF gate',result['structural_ok'] and result['render_ok'] and not result['candidate_equals_clean_pdf'])
 else:ck('negative isolates full marker',result['text_facts']['preview_page_contains_edited_word'] and not result['text_facts']['preview_page_contains_full_marker'])
r={'utc':time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()),'checks':checks,'failures':sum(not x['pass'] for x in checks),'engine_test_rerun':False,'render_rgba':[x['preview_rgba_sha256'] for x in valid['pixels']]};(out/'RESULT.json').write_text(json.dumps(r,indent=2)+'\n');print('checks',len(checks),'failures',r['failures'],'rgba',r['render_rgba'])
