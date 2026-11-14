set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
class GetFinish(gdb.FinishBreakpoint):
    def __init__(self, s, caller):
        super().__init__(internal=True)
        self.s = s
        self.caller = caller
    def stop(self):
        try:
            p = int(self.return_value)
        except Exception:
            p = -1
        extra = ""
        if p > 0 and self.caller == "znewwhatsit":
            try:
                extra = " w1=%d w2=%d w3=%d w5=%d w6=%d" % tuple(
                    int(gdb.parse_and_eval("zmem[%d].u.CINT" % (p + k)))
                    for k in (1, 2, 3, 5, 6))
            except Exception as e:
                extra = " RAWERR:" + str(e).split("\n")[0]
        print("RGET s=%d p=%d from=%s%s" % (self.s, p, self.caller, extra))
        return False
class GetBP(gdb.Breakpoint):
    def stop(self):
        try:
            s = int(gdb.parse_and_eval("s"))
        except Exception:
            s = -1
        f = gdb.newest_frame().older()
        GetFinish(s, f.name() if f else "?")
        return False
GetBP("zgetnode")
end
run -ini -interaction=nonstopmode t.tex
