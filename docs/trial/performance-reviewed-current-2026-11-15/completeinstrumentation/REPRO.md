# Complete diagnostic instrumentation — reproduction and provenance

All source edits below were temporary, diagnostic-only and fully reversed.
Final repository source is exactly base
`55508c3721a03b61897aa26978fa94e77207d60e` over
`crates scripts bench Cargo.toml Cargo.lock vendor .cargo`; the ordinary
timed binary was never rebuilt or modified.

## Included artifacts

| File | What it is |
|---|---|
| `phase-timing.patch` (in `../diagnosticpatch/`) | first/second `Host::new`, kpse, format find/read/header/decode/identity/footer/restore/validate/scrub/scratch/tail phases |
| `getnext-counting.patch` (in `../diagnosticpatch/`) | `get_next` call/restart/file/token-list/Char/Cs/Param/other/backed-up/end/DONT_EXPAND/alignment/outer-cs counters |
| `token-list-counting.patch` (in `../diagnosticpatch/`) | `TokenList::new` and `from_slice` call/item/byte/max-length counters |
| `lrsprof.c` | retained SIGPROF frame-pointer sampler source (unchanged from the 2026-11-11 profiling tools) |
| `lrsprof.so` | built sampler used for the profile binary (16,520 B, SHA-256 `815b3d460d9ac12d25c03bd418ed1bfb878fc201a4ca54e55563ee77379e1759`) |
| `phase-summary.json` | 30-run phase medians/min/max/MAD |
| `getnext-counters.json` | one untimed counter run per case |
| `token-list-counters.json` | one untimed counter run per case |

## Exact base and binaries

* Base `55508c37…`; approved source/tests `c25ecb10`; ordinary release
  `31ba0903…` (4,161,040 B).
* Profile: `d9b146c58de71d6e5e9bf38ddbbdee67aa07358069f0af1edf7f7c6247a769a3`
  (23,361,840 B), built with `debug=1`, `strip=false`,
  `-C force-frame-pointers=yes`.
* Phase: `7377002a088519a380a5907092bbf9be3440ec370ec4ae1f7cf8f8ed0f6ab385`
  (23,374,592 B).
* get_next counter: `d941ba5cfd7d82dd77423e609279ee513a826bcaba37b878fc981d2a4ae35f7b`
  (23,371,632 B).
* TokenList counter: `4b110a93866ba78ea6ce8e70dc8b01f7f30ec0031e527b053af994aaab8d93d9`
  (23,386,064 B).

Built serially in the inactive canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target` with
`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`, jobs 1.  The ordinary binary was
copied out before the first profile build.

## Application / restoration

```bash
cd <repo>
git apply docs/trial/performance-reviewed-current-2026-11-15/diagnosticpatch/phase-timing.patch
# build/run phase diagnostic
git checkout -- crates/lrs-vm/src/host.rs crates/lrs-vm/src/lib.rs crates/lrs-vm/src/dump.rs

git apply docs/trial/performance-reviewed-current-2026-11-15/diagnosticpatch/getnext-counting.patch
# build/run get_next counter
git checkout -- crates/lrs-vm/src/input.rs crates/lrs-vm/src/main.rs

git apply docs/trial/performance-reviewed-current-2026-11-15/diagnosticpatch/token-list-counting.patch
# build/run TokenList counter
git checkout -- crates/lrs-vm/src/ids.rs crates/lrs-vm/src/main.rs
```

All three patches pass `git apply --check` against the final clean base.  The
diagnostic binaries are separate byte artifacts and are **never** used for a
timed number.  Counter branch/site definitions are exact for the named
events; they are not wall-time shares, and inclusive profile frames are not
additive.
