set pagination off
set confirm off
set breakpoint pending on
break lrs_vm::session::edit::validate_late_lookup
commands
silent
python
import gdb,pathlib,os
pid=gdb.selected_inferior().pid
roots=list(pathlib.Path('/tmp').glob('lrs-snapshot-review-font-stable-'+str(pid)+'-*'))
assert len(roots)==1, roots
entry=roots[0]/'external-search/second/review.tfm'
old=os.readlink(entry)
assert pathlib.Path(old).is_absolute()
entry.unlink()
entry.symlink_to('../a.tfm')
print('PROBE same canonical target; changed link text:',old,'->',os.readlink(entry))
end
disable 1
continue
end
break crates/lrs-vm/src/session/edit.rs:1355
commands
silent
printf "PROBE ledger lookup validator reached Ok return at edit.rs:1355\n"
continue
end
break crates/lrs-vm/src/session/edit.rs:1386
commands
silent
printf "PROBE late lookup validator reached LateLookupIdentityChanged at edit.rs:1386\n"
bt 4
quit
end
run session::edit_admission_tests::edit_review_late_font_lookup_revalidates_request_and_alias_identity --exact --test-threads=1 --nocapture
