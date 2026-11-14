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
    print("DESTALLOC p=%d w=%s h=%s d=%s" % (p,
        rd("zmem[%d].u.CINT"%(p+1)), rd("zmem[%d].u.CINT"%(p+2)),
        rd("zmem[%d].u.CINT"%(p+3))))
    if p==2135:
        print("DEST2135 w=%s h=%s d=%s" % (rd("zmem[2136].u.CINT"),
            rd("zmem[2137].u.CINT"), rd("zmem[2138].u.CINT")))
def freerep():
    print("FREE2135 s=%s type=%s subtype=%s w=%s h=%s d=%s" % (
        rd("s"), rd("zmem[2135].hh.u.B0"), rd("zmem[2135].hh.u.B1"),
        rd("zmem[2136].u.CINT"), rd("zmem[2137].u.CINT"), rd("zmem[2138].u.CINT")))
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
python freerep()
continue
end
run
