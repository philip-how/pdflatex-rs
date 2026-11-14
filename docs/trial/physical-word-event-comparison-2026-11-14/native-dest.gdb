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
        v = gdb.parse_and_eval("node")
        k = kind(v)
        if k == "Dest":
            print("NDEST %s" % str(v))
        return False
AllocBP("lrs_vm::nodes::NodeArena::alloc")
end
run -ini t.tex
