set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
def rd(e):
    try: return int(gdb.parse_and_eval(e))
    except gdb.error: return None
def dstname(p):
    named=rd("zmem[%d].hh.u.B1"%(p+5)); idr=rd("zmem[%d].hh.v.RH"%(p+5))
    if named==0: return "#%d"%idr
    out=[]; h=rd("zmem[%d].hh.v.RH"%idr); n=0
    while h and n<200:
        info=rd("zmem[%d].hh.v.LH"%h)
        if info is None: out.append("?"); break
        if info>=4095: out.append("<cs%d>"%(info-4095))
        else:
            m=info//256; c=info%256
            out.append(chr(c) if 32<=c<127 else "<%d:%d>"%(m,c))
        h=rd("zmem[%d].hh.v.RH"%h); n+=1
    return "".join(out)
def rep():
    p=rd("p"); print("ZDESTDBG p=%d type=%d named=%d idref=%d name=[%s]"%(
        p,rd("zmem[%d].hh.u.B0"%(p+5)),rd("zmem[%d].hh.u.B1"%(p+5)),
        rd("zmem[%d].hh.v.RH"%(p+5)),dstname(p)))
end
break zdodest
commands
silent
python rep()
continue
end
run
