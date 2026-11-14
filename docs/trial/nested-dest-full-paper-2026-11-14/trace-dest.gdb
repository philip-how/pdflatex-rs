set pagination off
set debuginfod enabled off
set confirm off
set width 0
python
import gdb

def rd(expr):
    try:
        return int(gdb.parse_and_eval(expr))
    except gdb.error:
        return None

def dstname(p):
    named = rd("zmem[%d].hh.u.B1" % (p + 5))
    idr = rd("zmem[%d].hh.v.RH" % (p + 5))
    if named == 0:
        return "#%d" % idr if idr is not None else "?"
    if not idr:
        return "?"
    out = []
    h = rd("zmem[%d].hh.v.RH" % idr)
    n = 0
    while h and n < 200:
        info = rd("zmem[%d].hh.v.LH" % h)
        if info is None:
            out.append("?")
            break
        if info >= 4095:
            out.append("<cs%d>" % (info - 4095))
        else:
            m = info // 256
            c = info % 256
            out.append(chr(c) if 32 <= c < 127 else "<%d:%d>" % (m, c))
        h = rd("zmem[%d].hh.v.RH" % h)
        n += 1
    return "".join(out)

def matrix_str():
    used = rd("matrix_stack_used")
    if used is None:
        return "matrix_stack_used=?"
    if used <= 0:
        return "matrix_used=0"
    vals = []
    try:
        for k in "abcdef":
            v = gdb.parse_and_eval("matrix_stack[%d].%s" % (used - 1, k))
            vals.append("%s=%.9g" % (k, float(v)))
    except Exception as ex:
        return "matrix_used=%d stack_unreadable(%r)" % (used, ex)
    return "matrix_used=%d top[%s]" % (used, " ".join(vals))

def report():
    p = rd("p")
    nm = dstname(p)
    if not nm.startswith("table.8"):
        return
    print("ZDEST name=%s p=%d type=%d named=%d idref=%d" % (
        nm, p, rd("zmem[%d].hh.u.B0" % (p + 5)),
        rd("zmem[%d].hh.u.B1" % (p + 5)), rd("zmem[%d].hh.v.RH" % (p + 5))))
    print("ZDESTRAW w=%d h=%d d=%d raw4=%d" % (
        rd("zmem[%d].u.CINT" % (p + 1)),
        rd("zmem[%d].u.CINT" % (p + 2)),
        rd("zmem[%d].u.CINT" % (p + 3)),
        rd("zmem[%d].u.CINT" % (p + 4))))
    print("ZDESTPOS x=%d y=%d curh=%d curv=%d parent=%d" % (
        rd("x"), rd("y"), rd("curh"), rd("curv"), rd("parentbox")))
    pb = rd("parentbox")
    print("ZDESTPARENT w=%d d=%d h=%d" % (
        rd("zmem[%d].u.CINT" % (pb + 1)),
        rd("zmem[%d].u.CINT" % (pb + 2)),
        rd("zmem[%d].u.CINT" % (pb + 3))))
    def fnum(e):
        v = rd(e)
        return "?" if v is None else str(v)
    print("ZDESTENV margin=%s pageheight=%s %s" % (
        fnum("zeqtb[29929].u.CINT"), fnum("curpageheight"), matrix_str()))
    gdb.execute("set $targetp = %d" % p)

def finalrect():
    p = rd("p")
    t = rd("$targetp")
    if t is None or t == -1 or p != t:
        return
    print("ZRECTFINAL p=%d left=%d top=%d right=%d bottom=%d" % (
        p, rd("zmem[%d].u.CINT" % (p + 1)),
        rd("zmem[%d].u.CINT" % (p + 2)),
        rd("zmem[%d].u.CINT" % (p + 3)),
        rd("zmem[%d].u.CINT" % (p + 4))))
    gdb.execute("set $targetp = -1")
end
break zdodest
commands
silent
python report()
continue
end
break *(zdodest + 0x280)
commands
silent
python finalrect()
continue
end
run
