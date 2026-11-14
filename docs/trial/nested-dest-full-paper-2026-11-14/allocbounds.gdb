set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
def rd(e):
    try: return int(gdb.parse_and_eval(e))
    except gdb.error: return None
first=[True]
def rep():
    p=rd("$rax")
    print("DESTALLOC2 p=%s w=%s h=%s d=%s lo_mem_max=%s mem_bot=%s mem_min=%s" % (
        p, rd("zmem[%d].u.CINT"%(p+1)), rd("zmem[%d].u.CINT"%(p+2)), rd("zmem[%d].u.CINT"%(p+3)),
        rd("lo_mem_max"), rd("mem_bot"), rd("mem_min")))
end
break *(znewwhatsit + 0x29) if s==19 && w==7
commands
silent
python rep()
continue
end
run
