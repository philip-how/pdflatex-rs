set pagination off
set confirm off
set auto-load off
python
import gdb, os, glob, json, hashlib
class ReplaceRoot(gdb.Breakpoint):
    def stop(self):
        paths=glob.glob('/var/tmp/review-continuity-root-recheck-9ac3de7a/post-owner-probe-scratch/*/run')
        if len(paths)!=1:
            raise RuntimeError('unexpected probe paths '+repr(paths))
        run=paths[0]
        def inv():
            return {n:(os.stat(run+'/'+n).st_ino,os.stat(run+'/'+n).st_size,os.stat(run+'/'+n).st_mtime_ns,hashlib.sha256(open(run+'/'+n,'rb').read()).hexdigest()) for n in os.listdir(run)}
        before=inv(); old=os.stat(run).st_ino
        os.rename(run,run+'-old-root')
        os.mkdir(run)
        for n in os.listdir(run+'-old-root'):
            os.rename(run+'-old-root/'+n,run+'/'+n)
        after=inv(); new=os.stat(run).st_ino
        assert before==after and old!=new
        result={'run':run,'old_root_ino':old,'new_root_ino':new,'children_unchanged':before==after,'children':before}
        open('/var/tmp/review-continuity-root-recheck-9ac3de7a/post-owner-probe.json','w').write(json.dumps(result,indent=2))
        print('ROOT_REPLACED '+json.dumps(result))
        self.saved_run=run
        self.saved_children=after
        self.enabled=False
        return False
probe=ReplaceRoot('lrs_vm::session::io::FileLayer::rebind_output_preconditions')
def finished(event):
    run=probe.saved_run
    after={n:(os.stat(run+'/'+n).st_ino,os.stat(run+'/'+n).st_size,os.stat(run+'/'+n).st_mtime_ns,hashlib.sha256(open(run+'/'+n,'rb').read()).hexdigest()) for n in os.listdir(run)}
    unchanged=after==probe.saved_children
    print('FINAL_DURABLE_UNCHANGED '+str(unchanged))
    open('/var/tmp/review-continuity-root-recheck-9ac3de7a/post-owner-probe-final.json','w').write(json.dumps({'unchanged':unchanged,'children':after,'exit_code':event.exit_code},indent=2))
gdb.events.exited.connect(finished)
class InspectPanic(gdb.Breakpoint):
    def stop(self):
        f=gdb.newest_frame()
        while f:
            if f.name() and f.name().endswith('continuity_p2_independent_oracle_p0_p1_p2'):
                f.select()
                print('READ_ONLY_SESSION_AT_REFUSAL')
                import re
                printed=gdb.execute('print session.continuity',to_string=True)
                address=int(re.search(r'pointer: (0x[0-9a-f]+)',printed).group(1),16)
                typ=gdb.lookup_type('alloc::rc::RcInner<core::cell::RefCell<lrs_vm::session::continuity::PublicationOwner>>')
                value=gdb.Value(address).cast(typ.pointer()).dereference()
                print('OWNER_RC_INNER '+str(value))
                break
            f=f.older()
        self.enabled=False
        return False
InspectPanic('core::panicking::panic_fmt')
end
run session::continuity_tests::continuity_p2_independent_oracle_p0_p1_p2 --exact --nocapture --test-threads=1
