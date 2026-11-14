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
        if info is None: break
        if info>=4095: out.append("<cs%d>"%(info-4095))
        else:
            m=info//256; c=info%256
            out.append(chr(c) if 32<=c<127 else "<%d:%d>"%(m,c))
        h=rd("zmem[%d].hh.v.RH"%h); n+=1
    return "".join(out)
def ser():
    i=rd("i")
    if i is None: return
    nm=dstname(i)
    if not nm.startswith("table.1"): return
    def f(e):
        v=rd(e); return "?" if v is None else str(v)
    print("ZSER name=%s i=%d type=%s left=%s top=%s right=%s bottom=%s originh=%s originv=%s pageheight=%s" % (
        nm,i,f("zmem[%d].hh.u.B0"%(i+5)),
        f("zmem[%d].u.CINT"%(i+1)),f("zmem[%d].u.CINT"%(i+2)),
        f("zmem[%d].u.CINT"%(i+3)),f("zmem[%d].u.CINT"%(i+4)),
        f("pdforiginh"),f("pdforiginv"),f("curpageheight")))
end
break pdftex0.c:25521
commands
silent
python ser()
continue
end
run
