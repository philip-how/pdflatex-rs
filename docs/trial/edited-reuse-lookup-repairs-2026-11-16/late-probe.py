import gdb, pathlib, glob, shutil, os
out=pathlib.Path('/var/tmp/lrs-edit-lookup-repairs-2026-11-16/repro')
mode=os.environ.get('LRS_REVIEW_MODE','retarget')
fonts=out/'fonts'; fonts.mkdir(exist_ok=True)
shutil.copyfile('/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/cm/cmr10.tfm',fonts/'a.tfm')
shutil.copyfile('/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/cm/cmtt10.tfm',fonts/'b.tfm')
link=fonts/'review.tfm'
if link.is_symlink(): link.unlink()
link.symlink_to('b.tfm' if mode=='stable-b' else 'a.tfm')
def root():
 return pathlib.Path(glob.glob('/var/tmp/lrs-snapshot-edit-commit-%d-*'%gdb.selected_inferior().pid)[0])
class Inject(gdb.Breakpoint):
 def __init__(self,line,sub):
  super().__init__('crates/lrs-vm/src/session/edit_admission_tests.rs:'+str(line)); self.sub=sub
 def stop(self):
  p=root()/self.sub/'main.tex'
  data=p.read_bytes(); data=data.replace(b'Second page edited text.',b'\\font\\reviewfont='+str(link.with_suffix('')).encode()+b' at 10pt\n\\setbox0=\\hbox{\\reviewfont MMM}\\typeout{REVIEWWIDTH:\\the\\wd0}\nSecond page edited text.')
  p.write_bytes(data)
  print('INJECTED',p)
  return False
Inject(752,'oracle'); Inject(758,'run')
class Retarget(gdb.Breakpoint):
 def stop(self):
  
  if mode=='retarget':
   link.unlink(); link.symlink_to('b.tfm'); print('RETARGETED late font entry to b.tfm before commit validation')
  elif mode=='bytechange':
   shutil.copyfile(fonts/'b.tfm',fonts/'a.tfm'); print('CHANGED actual canonical font bytes before commit validation')
  else: print('UNCHANGED font control',mode)
  shutil.copytree(root(),out/(mode+'-precommit'),dirs_exist_ok=True)
  return False
Retarget('lrs_vm::session::edit::EditGuard::revalidate')
class Save(gdb.Breakpoint):
 def stop(self):
  shutil.copytree(root(),out/(mode+'-artifacts'),dirs_exist_ok=True)
  print('COMMIT RETURNED SUCCESS; final font entry=',os.readlink(link));return False
Save('crates/lrs-vm/src/session/edit_admission_tests.rs:768')
gdb.execute('run session::edit_admission_tests::edit_plain_disk_committed_branch_publishes_exact_edited_outputs --exact --test-threads=1 --nocapture')
