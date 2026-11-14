set pagination off
set debuginfod enabled off
set confirm off
python
import gdb
def kind(v):
    s = str(v)
    if "{" in s:
        s = s.split("{", 1)[0]
    return s.rsplit("::", 1)[-1]
class AllocBP(gdb.Breakpoint):
    def stop(self):
        try:
            k = kind(gdb.parse_and_eval("node"))
        except Exception as e:
            k = "ERR:" + str(e).split("\n")[0]
        f = gdb.newest_frame().older()
        print("NALLOC kind=%s from=%s" % (k, f.name() if f else "?"))
        return False
class FreeBP(gdb.Breakpoint):
    def stop(self):
        try:
            i = int(gdb.parse_and_eval("id.0"))
        except Exception:
            i = -1
        f = gdb.newest_frame().older()
        print("NFREE id=%d from=%s" % (i, f.name() if f else "?"))
        return False
class MarkBP(gdb.Breakpoint):
    def stop(self):
        print("NMARK")
        return False
AllocBP("lrs_vm::nodes::NodeArena::alloc")
FreeBP("lrs_vm::nodes::NodeArena::free_node")
MarkBP("lrs_vm::Vm::issue_message")
end
run -ini t.tex
