import gdb, pathlib, glob, shutil, os
out=pathlib.Path('/var/tmp/lrs-edit-lookup-repairs-2026-11-16/repro')
mode=os.environ.get('LRS_REVIEW_MODE','appear')
ext=out/('absence-'+mode+'-search');ext.mkdir(exist_ok=True)
# The shell sets TEXINPUTS to this directory before starting the helper.
f=ext/'review-neighbor.tex'
if mode=='present': f.write_bytes(b'present\n')
else:
 if f.exists(): f.unlink()
def root(): return pathlib.Path(glob.glob('/var/tmp/lrs-snapshot-edit-commit-%d-*'%gdb.selected_inferior().pid)[0])
class Inject(gdb.Breakpoint):
 def __init__(self,line,sub):
  super().__init__('crates/lrs-vm/src/session/edit_admission_tests.rs:'+str(line)); self.sub=sub
 def stop(self):
  p=root()/self.sub/'main.tex'
  data=p.read_bytes().replace(b'Second page edited text.',b'\\IfFileExists{review-neighbor.tex}{\\typeout{REVIEWFOUND}}{\\typeout{REVIEWABSENT}}\nSecond page edited text.')
  p.write_bytes(data); print('INJECTED',p);return False
Inject(752,'oracle');Inject(758,'run')
class Change(gdb.Breakpoint):
 def stop(self):
  if mode=='appear':f.write_bytes(b'present\n');print('CREATED outside-root search result before commit',f)
  shutil.copytree(root(),out/('absence-'+mode+'-precommit'),dirs_exist_ok=True)
  return False
Change('lrs_vm::session::edit::EditGuard::revalidate')
class Save(gdb.Breakpoint):
 def stop(self):
  shutil.copytree(root(),out/('absence-'+mode+'-artifacts'),dirs_exist_ok=True)
  print('COMMIT RETURNED SUCCESS; outside-root result exists=',f.exists());return False
Save('crates/lrs-vm/src/session/edit_admission_tests.rs:768')
gdb.execute('run session::edit_admission_tests::edit_plain_disk_committed_branch_publishes_exact_edited_outputs --exact --test-threads=1 --nocapture')
