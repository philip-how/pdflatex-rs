set pagination off
set debuginfod enabled off
set confirm off
set print finish off
python
import gdb
def rd(e):
    try: return int(gdb.parse_and_eval(e))
    except gdb.error: return None
def blk(expr):
    try: return int(gdb.parse_and_eval(expr))
    except gdb.error: return None
def alloc_report():
    p=rd("$rax")
    if p is None: return
    print("ALLOC7 p=%d w=%s h=%s d=%s" % (p,
        rd("zmem[%d].u.CINT"%(p+1)), rd("zmem[%d].u.CINT"%(p+2)), rd("zmem[%d].u.CINT"%(p+3))))
    if p==2135:
        print("ALLOC2135 w=%s h=%s d=%s" % (
            rd("zmem[2136].u.CINT"), rd("zmem[2137].u.CINT"), rd("zmem[2138].u.CINT")))
end
break zgetnode if s==7
commands
silent
set $sz=s
finish
python alloc_report()
continue
end
break zfreenode if p==2135
commands
silent
printf "FREE2135 s=%d\n", s
bt 4
continue
end
run
