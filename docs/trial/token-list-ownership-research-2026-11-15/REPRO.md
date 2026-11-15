# Reproduction

All steps run from the repository root.  The instrumented binary is diagnostic
and must never be timed.  The ordinary frozen binary and the format are not
modified.

```sh
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
export TMPDIR=/var/tmp
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
CACHE=$HOME/.cache/latex-rs-token-list-ownership-2026-11-15
HERE=docs/trial/token-list-ownership-research-2026-11-15

# 1. Confirm pins and unchanged production source.
sha256sum "$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate"
git diff --stat 343260f4 HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo

# 2. Apply the temporary histogram patch and build once in the inactive
#    canonical target (no fresh target, CARGO_INCREMENTAL=0, jobs 1).
git apply "$HERE/instrumentation/tl-site-histogram.patch"
git diff --check
CARGO_INCREMENTAL=0 cargo build -p lrs-vm --release --target-dir "$TARGET" --jobs 1
mkdir -p "$CACHE/bin"
cp -p "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-tl-site-counter"
sha256sum "$CACHE/bin/lrs-vm-tl-site-counter"   # 66bec21d...

# 3. Run only the two real papers (untimed, CPU 3, expected 10/27 pages).
TL_SITE_BIN="$CACHE/bin/lrs-vm-tl-site-counter" \
  python3 -u "$HERE/run_tl_site_histogram.py"

# 4. Derive allocation/copy bounds from the raw site records.
python3 "$HERE/derive_counts.py"

# 5. Restore the source exactly.
git checkout -- crates/lrs-vm/src/ids.rs crates/lrs-vm/src/scan.rs crates/lrs-vm/src/main.rs
git status --porcelain
git apply --check "$HERE/instrumentation/tl-site-histogram.patch"

# 6. Representative safe-Rust probe, three fresh processes.
rustc -O "$HERE/microbench/token_list_repr.rs" -o /var/tmp/token_list_repr
/var/tmp/token_list_repr | tee "$CACHE/diagnostic/microbench-run1.txt"
/var/tmp/token_list_repr | tee "$CACHE/diagnostic/microbench-run2.txt"
/var/tmp/token_list_repr | tee "$CACHE/diagnostic/microbench-run3.txt"

# 7. Optional focused source-size probe (same diagnostic binary).
#    See raw/tlsize.txt for the recorded line.
```

`run_tl_site_histogram.py` imports the frozen 2026-11-15 benchmark helper only
for `child_env` and `copy_inputs`; it does not run the timed campaign.  Inputs
come from
`~/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13/cases/`
with the supplied pass-3 auxiliaries.  Every run is checked for exit status,
absence of TeX `!` lines and page count.

Raw outputs are preserved in [raw/](raw/):
`tl-site-lines-*.txt` (all sites, kind 0 new, 1 from_slice, 2 back_list caller),
`tl-site-summary-*.tsv`, `derived-site-counts.json`, `tlsize.txt`,
`instrumented-source-hashes.txt` and the three microbench runs.
