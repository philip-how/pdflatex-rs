import pathlib,hashlib,subprocess,re,json
r=pathlib.Path('/var/tmp/review-field-sensitive-final-123b10a5'); c=pathlib.Path('/home/philip/.t3/worktrees/latex-rs/t3-280bfabf-c090f48dd579d931'); packet=c/'docs/trial/field-sensitive-final-2026-11-17'; frozen=pathlib.Path('/var/tmp/lrs-field-sensitive-final-2026-11-17/evidence')
sha=lambda b:hashlib.sha256(b).hexdigest()
res={}
for name in ['field-sensitive-final-2026-11-17','field-sensitive-observation-p2-2026-11-17']:
 m=c/'docs/trial'/name/'MANIFEST.sha256'; rows=m.read_text().splitlines(); ok=0
 for row in rows:
  h,p=row.split(None,1);p=p.lstrip('*')
  blob=subprocess.check_output(['git','-C',str(c),'show','123b10a59889afa35059adc2d23c3b32c4332aa9:'+p]);assert sha(blob)==h,p;ok+=1
 res[name+'_git_blob_manifest_entries']=ok
res['helper_test_names']=sum(x.endswith(': test') for x in (r/'test-list.txt').read_text().splitlines());assert res['helper_test_names']==476
res['frozen_test_list_matches']=(r/'test-list.txt').read_bytes()==(packet/'full-test-list.txt').read_bytes();assert res['frozen_test_list_matches']
res['root_delta_patch_matches']=subprocess.check_output(['git','-C',str(c),'diff','beed3fc5','c8a03d16','--','crates'])==(packet/'source-diff.patch').read_bytes();assert res['root_delta_patch_matches']
log=(packet/'full-suite.log').read_text(); results=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
res['supplied_full_suite_sections']=len(results);res['supplied_full_suite_totals']=[sum(int(x[i]) for x in results) for i in range(3)]
assert res['supplied_full_suite_totals']==[770,0,66];assert len(results)==25
pairs=[('field-sensitive-p0','field-sensitive-oracle0'),('field-sensitive-e1','field-sensitive-oracle1'),('field-sensitive-e2','field-sensitive-oracle2'),('field-sensitive-02010-p0','field-sensitive-02010-oracle0'),('field-sensitive-02010-e1','field-sensitive-02010-oracle1')]
res['independent_exact_pairs']=[]
for a,b in pairs:
 da,db=r/'evidence'/a,r/'evidence'/b
 files=lambda d:{str(p.relative_to(d/'artifacts')):p.read_bytes() for p in (d/'artifacts').rglob('*') if p.is_file()}
 assert files(da)==files(db),(a,b,'artifacts');assert (da/'terminal.bin').read_bytes()==(db/'terminal.bin').read_bytes();assert (da/'summary.txt').read_text().split('\t',1)[1]==(db/'summary.txt').read_text().split('\t',1)[1]
 inv=lambda d:[(f[0],f[1],f[-1]) for row in (d/'durable.tsv').read_text().splitlines() if (f:=row.split('\t'))]
 assert inv(da)==inv(db),(a,b,'durable contents')
 for d in [da,db]:
  assert (d/'summary.txt').read_bytes()==(frozen/d.name/'summary.txt').read_bytes(),(d,'frozen summary')
  assert files(d)==files(frozen/d.name),(d,'frozen artifacts')
 res['independent_exact_pairs'].append({'candidate':a,'oracle':b,'artifact_count':len(files(da)),'summary':(da/'summary.txt').read_text().strip()})
res['packet_evidence_files']=len([p for p in (packet/'evidence').rglob('*') if p.is_file()]);res['packet_summary_count']=len(list((packet/'evidence').rglob('summary.txt')))
assert 'edited admission succeeded' in (r/'field-sensitive.log').read_text()
res['source_tail_empty']=not subprocess.check_output(['git','-C',str(c),'diff','c8a03d16','HEAD','--','crates'])
res['remote_refs']={x:subprocess.check_output(['git','-C',str(c),'rev-parse',x+'/t3/field-sensitive-metadata']).decode().strip() for x in ['origin','local-origin']}
(r/'verification.json').write_text(json.dumps(res,indent=2));print(json.dumps(res,indent=2))
