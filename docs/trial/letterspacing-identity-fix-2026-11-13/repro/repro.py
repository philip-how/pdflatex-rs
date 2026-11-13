from pathlib import Path
import subprocess,os
root=Path('/var/tmp/lrs-fix-artifacts')
bin=str(Path('/home/philip/.t3/worktrees/latex-rs/t3-985f5ebc/target/debug/lrs-vm'))
ref='/home/philip/.TinyTeX/bin/x86_64-linux/pdftex'
pre=Path('/home/philip/.t3/worktrees/latex-rs/t3-985f5ebc/crates/lrs-vm/tests/trace/prelude.tex').read_text()
def run(engine,exe,case,name,body,args):
 d=root/case/engine;d.mkdir(parents=True,exist_ok=True)
 (d/(name+'.tex')).write_text(pre+body)
 try:
  o=subprocess.run([exe,*args,'-no-shell-escape','-interaction=nonstopmode',name+'.tex'],cwd=d,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,env={**os.environ,'TMPDIR':'/var/tmp'},timeout=30)
  out=o.stdout; rc=o.returncode
 except subprocess.TimeoutExpired as e:
  out=e.stdout or b''; rc='timeout'
 (d/(name+'.stdout')).write_bytes(out)
 print(engine,case,name,rc)
 return rc,out
build=r'''
\font\base=cmr10
\pdffontexpand\base 20 20 5 autoexpand
\dump
'''
use=r'''
\font\ex=cmr10+20
\message{BEFORE=[\the\tagcode\base`f][\the\tagcode\ex`f]}
\setbox0=\hbox{\ex ffi}\message{WIDTH0=[\the\wd0]}
{\tagcode\base`f=-1}
\message{AFTER=[\the\tagcode\base`f][\the\tagcode\ex`f]}
\setbox0=\hbox{\ex ffi}\message{WIDTH1=[\the\wd0]}
\end
'''
reverse=r'''
\font\base=cmr10
\pdffontexpand\base 20 20 5 autoexpand
\font\ex=cmr10+20
\tagcode\ex`f=-1
\message{REVERSE=[\the\tagcode\base`f][\the\tagcode\ex`f]}
\setbox0=\hbox{\base ffi}\message{WIDTH=[\the\wd0]}
\end
'''
for engine,exe in [('candidate',bin),('oracle',ref)]:
 run(engine,exe,'alias','build',build,['-ini','-etex'])
 run(engine,exe,'alias','use',use,['-fmt=build','-etex'])
 run(engine,exe,'reverse','probe',reverse,['-ini','-etex'])
for case,body in {'auto-min':r'''
\pdfoutput=1
\font\a=cmr10
\letterspacefont\b\a 73
\pdffontexpand\b 20 20 1 autoexpand
\pdfadjustspacing=2
\setbox0=\vbox{\hsize=52pt \parindent=0pt \b alpha beta gamma\par}
\shipout\box0 \end
''','auto-base-control':r'''
\pdfoutput=1
\font\a=cmr10
\pdffontexpand\a 20 20 1 autoexpand
\letterspacefont\b\a 73
\pdffontexpand\b 20 20 1 autoexpand
\pdfadjustspacing=2
\setbox0=\vbox{\hsize=52pt \parindent=0pt \b alpha beta gamma\par}
\shipout\box0 \end
'''}.items():
 for engine,exe in [('candidate',bin),('oracle',ref)]:
  rc,out=run(engine,exe,case,'probe',body,['-ini','-etex'])
  print(case,engine,rc,'pdf',(root/case/engine/'probe.pdf').exists())
