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
        print("RGET s=%d p=%d from=%s" % (self.s, p, self.caller))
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
class FreeBP(gdb.Breakpoint):
    def stop(self):
        try:
            s = int(gdb.parse_and_eval("s")); p = int(gdb.parse_and_eval("p"))
        except Exception:
            s = -1; p = -1
        try:
            w0 = int(gdb.parse_and_eval("zmem[%d].hh.u.B0" % p))
        except Exception:
            w0 = -1
        f = gdb.newest_frame().older()
        print("RFREE p=%d s=%d w0=%d from=%s" % (p, s, w0, f.name() if f else "?"))
        return False
class MarkBP(gdb.Breakpoint):
    def stop(self):
        print("RMARK")
        return False
GetBP("zgetnode")
FreeBP("zfreenode")
MarkBP("zshowtokenlist")
end
run -ini -interaction=nonstopmode t.tex
