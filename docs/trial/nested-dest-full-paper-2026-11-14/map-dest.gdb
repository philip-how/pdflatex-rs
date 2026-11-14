set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
def rd(e):
    try: return int(gdb.parse_and_eval(e))
    except gdb.error: return None
def nm(p):
    idr=rd("zmem[%d].hh.v.RH"%(p+5)); named=rd("zmem[%d].hh.u.B1"%(p+5))
    if not named or not idr: return "#"
    out=[]; h=rd("zmem[%d].hh.v.RH"%idr); n=0
    while h and n<100:
        info=rd("zmem[%d].hh.v.LH"%h)
        if info is None: break
        if info>=4095: out.append("?")
        else:
            c=info%256
            out.append(chr(c) if 32<=c<127 else "?")
        h=rd("zmem[%d].hh.v.RH"%h); n+=1
    return "".join(out)
def alloc():
    p=rd("$rax")
    print("MAPALLOC p=%s w=%s h=%s d=%s"%(p,rd("zmem[%d].u.CINT"%(p+1)),rd("zmem[%d].u.CINT"%(p+2)),rd("zmem[%d].u.CINT"%(p+3))))
def dest():
    p=rd("p")
    print("MAPDEST name=%s p=%s w=%s h=%s d=%s"%(nm(p),p,rd("zmem[%d].u.CINT"%(p+1)),rd("zmem[%d].u.CINT"%(p+2)),rd("zmem[%d].u.CINT"%(p+3))))
end
break *(znewwhatsit + 0x29) if s==19 && w==7
commands
silent
python alloc()
continue
end
break zdodest
commands
silent
python dest()
continue
end
run
