import gdb,pathlib,glob,os,shutil
out=pathlib.Path('/var/tmp/lrs-byte-lookup-fix-2026-11-16/repro')
def root(): return pathlib.Path(glob.glob('/var/tmp/lrs-snapshot-edit-commit-%d-*'%gdb.selected_inferior().pid)[0])
class Setup(gdb.Breakpoint):
 def stop(self):
  shutil.copyfile('docs/trial/benchmark-2026-11-11/fixtures/gx-assets/gray8.png',os.fsencode(root()/'baseline')+b'/byte-\xff.tex')
  print('ADDED unchanged byte-name PNG to baseline'); return False
Setup('crates/lrs-vm/src/session/edit_admission_tests.rs:749')
class Inject(gdb.Breakpoint):
 def __init__(self,line,sub):
  super().__init__('crates/lrs-vm/src/session/edit_admission_tests.rs:'+str(line));self.sub=sub
 def stop(self):
  p=root()/self.sub/'main.tex'
  p.write_bytes(p.read_bytes().replace(b'Second page edited text.',b'\\catcode255=12\\relax\n\\pdfximage{byte-^^ff.tex}\\pdfrefximage\\pdflastximage\nSecond page edited text.'))
  print('INJECTED',p);return False
Inject(752,'oracle');Inject(758,'run')
class Validate(gdb.Breakpoint):
 def stop(self):
  shutil.copytree(root(),out/'byte-image-exact-precommit',dirs_exist_ok=True);print('REACHED COMMIT');return False
Validate('lrs_vm::session::edit::EditGuard::revalidate')
class Save(gdb.Breakpoint):
 def stop(self):
  shutil.copytree(root(),out/'byte-image-exact-artifacts',dirs_exist_ok=True);print('COMMIT RETURNED SUCCESS');return False
Save('crates/lrs-vm/src/session/edit_admission_tests.rs:768')
gdb.execute('run session::edit_admission_tests::edit_plain_disk_committed_branch_publishes_exact_edited_outputs --exact --test-threads=1 --nocapture')
