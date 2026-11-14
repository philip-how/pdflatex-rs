set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
def rd(e):
    try: return int(gdb.parse_and_eval(e))
    except gdb.error: return None
def dstalloc():
    p=rd("$rax")
    if p is None: return
    print("DESTALLOC p=%d w=%s h=%s d=%s linkword=%s" % (p,
        rd("zmem[%d].u.CINT"%(p+1)), rd("zmem[%d].u.CINT"%(p+2)),
        rd("zmem[%d].u.CINT"%(p+3)), rd("zmem[%d].u.CINT"%p)))
end
break *(znewwhatsit + 0x29) if s==19 && w==7
commands
silent
python dstalloc()
continue
end
break zfreenode if p==2135
commands
silent
printf "FREE2135 s=%d\n", s
bt 5
continue
end
run
