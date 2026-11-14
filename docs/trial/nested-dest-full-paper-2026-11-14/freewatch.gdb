set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
TARGETS={353,763,1996,1989,1982,1517,1563,2135}
def rd(e):
    try: return int(gdb.parse_and_eval(e))
    except gdb.error: return None
def freerep():
    p=rd("p")
    if p not in TARGETS: return
    print("FREE p=%d s=%s type=%s subtype=%s w=%s h=%s d=%s" % (
        p, rd("s"), rd("zmem[%d].hh.u.B0"%p), rd("zmem[%d].hh.u.B1"%p),
        rd("zmem[%d].u.CINT"%(p+1)), rd("zmem[%d].u.CINT"%(p+2)), rd("zmem[%d].u.CINT"%(p+3))))
end
break zfreenode
commands
silent
python freerep()
continue
end
run
