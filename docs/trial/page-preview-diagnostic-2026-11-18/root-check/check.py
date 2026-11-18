import pathlib,subprocess,json,hashlib,re,time,shutil
import fitz
from PIL import Image
out=pathlib.Path('/var/tmp/lrs-preview-root-recheck-2026-11-18')
raw=pathlib.Path('/var/tmp/lrs-page-preview-diagnostic-2026-11-18-0501d')
h=lambda b:hashlib.sha256(b).hexdigest()
checks=[]
def ck(name,value):
 checks.append({'name':name,'pass':bool(value)});assert value,name
preview=raw/'preview/preview-a.pdf'; clean=raw/'clean/main.pdf'
ck('two independent previews equal',preview.read_bytes()==(raw/'preview/preview-b.pdf').read_bytes())
for suffix in ['pdf','log','aux']:
 ck('published '+suffix,(raw/f'attempt/main.{suffix}').read_bytes()==(raw/f'clean/main.{suffix}').read_bytes())
ck('same input and output file union',sorted(p.name for p in (raw/'attempt').iterdir())==sorted(p.name for p in (raw/'clean').iterdir()))
p=fitz.open(preview);c=fitz.open(clean)
ck('one-page preview and three-page final',len(p)==1 and len(c)==3)
page=p[0];cp=c[1]
ck('selected page dictionary',p.xref_object(page.xref)==c.xref_object(cp.xref))
ck('decoded selected content',page.read_contents()==cp.read_contents())
res=int(p.xref_get_key(page.xref,'Resources')[1].split()[0]); cres=int(c.xref_get_key(cp.xref,'Resources')[1].split()[0]);ck('selected resources',p.xref_object(res)==c.xref_object(cres))
par=int(p.xref_get_key(page.xref,'Parent')[1].split()[0]); ck('parent count/kids',p.xref_get_key(par,'Count')==('int','1') and p.xref_get_key(par,'Kids')[1]=='[11 0 R]')
cat=p.xref_object(p.pdf_catalog());trailer=p.pdf_trailer();ck('catalog/trailer valid minimal', '/Pages 7 0 R' in cat and '/Root ' in trailer and all('/'+key not in cat+' '+trailer for key in ['Info','ID','Names','Outlines','OpenAction']))
fonts=page.get_fonts(full=True); ck('five real Type1 resources',len(fonts)==5 and all(f[2]=='Type1' for f in fonts))
for f in fonts:
 value=p.xref_get_key(f[0],'ToUnicode');ck('actual ToUnicode stream '+str(f[0]),value[0]=='xref' and bool(p.xref_stream(int(value[1].split()[0]))))
enc=0
for f in fonts:
 typ,val=p.xref_get_key(f[0],'Encoding')
 if typ=='xref':
  enc+=1;ck('actual Differences '+str(f[0]),'/Differences' in p.xref_object(int(val.split()[0])))
ck('three actual encoded fonts',enc==3)
images=page.get_images(full=True);ck('actual PNG image',any(i[2:4]==(480,260) for i in images))
forms=page.get_xobjects();ck('actual imported Form/PTEX filename',any(p.xref_get_key(x[0],'PTEX.FileName')==('string','./embedded.pdf') and p.xref_get_key(x[0],'Subtype')==('name','/Form') for x in forms))
pixels=[]
version=subprocess.run(['/usr/bin/pdftoppm','-v'],capture_output=True);(out/'renderer-version.txt').write_bytes(version.stdout+version.stderr);ck('renderer version command exit',version.returncode==0)
for dpi in [150,300]:
 for label,file,pg in [('preview',preview,1),('clean',clean,2)]:
  dest=out/f'{label}-{dpi}';args=['/usr/bin/pdftoppm','-png','-r',str(dpi),'-f',str(pg),'-l',str(pg),'-singlefile',str(file),str(dest)]
  proc=subprocess.run(args,capture_output=True);(out/f'{label}-{dpi}.stdout').write_bytes(proc.stdout);(out/f'{label}-{dpi}.stderr').write_bytes(proc.stderr);ck('render exit '+label+str(dpi),proc.returncode==0)
 a=Image.open(out/f'preview-{dpi}.png').convert('RGBA');b=Image.open(out/f'clean-{dpi}.png').convert('RGBA');ck('decoded dimensions '+str(dpi),a.size==b.size);ck('decoded RGBA '+str(dpi),a.tobytes()==b.tobytes());pixels.append({'dpi':dpi,'dimensions':a.size,'rgba_sha256':h(a.tobytes()),'difference_pixels':0})
helper=pathlib.Path('/var/tmp/hyperref-canonical-role-2026-11-15/target/debug/deps/lrs_vm-a7deaa6d1f4f3644');dest=out/'lrs_vm-preview-diagnostic-retrospective-debug';shutil.copy2(helper,dest)
listed=subprocess.run([str(dest),'--list'],capture_output=True,check=True);(out/'helper-list.txt').write_bytes(listed.stdout);names=[l for l in listed.stdout.decode().splitlines() if l.endswith(': test')];ck('actual diagnostic name present',any('preview' in x for x in names))
r={'utc':time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()),'checks':checks,'pixels':pixels,'helper':{'path':str(dest),'bytes':dest.stat().st_size,'sha256':hashlib.file_digest(open(dest,'rb'),'sha256').hexdigest(),'tests':len(names),'pin_scope':'Retrospective root pin of current debug binary at logged execution path; original owner did not freeze/pin this binary contemporaneously. Not a release timing proof.'},'preview_sha256':h(preview.read_bytes()),'final_pdf_sha256':h(clean.read_bytes())}
(out/'RESULT.json').write_text(json.dumps(r,indent=2)+'\n');print(json.dumps({'checks':len(checks),'failures':sum(not c['pass'] for c in checks),'pixels':pixels,'helper':r['helper']}))
