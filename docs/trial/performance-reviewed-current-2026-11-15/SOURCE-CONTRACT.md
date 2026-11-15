# Scope and source contract — reviewed current research, 2026-11-15

This slice is research/evidence only.  It adds documentation, helpers,
measurements, representative bytes and temporary diagnostic patches under
`docs/trial/performance-reviewed-current-2026-11-15/`.  It does not change
`crates/`, `scripts/`, `bench/`, `Cargo.toml`, `Cargo.lock`, `vendor/` or
`.cargo/` in the final tree.

## Base and identity

* Base `55508c3721a03b61897aa26978fa94e77207d60e`, the merge of the
  independently reviewed direct-csname byte assembly `343260f4`.
* `git diff 343260f4 55508c37 -- crates scripts bench Cargo.toml Cargo.lock
  vendor .cargo` is empty.  Approved source/tests are `c25ecb10`; the
  independent review is GO for exact `343260f4`.
* Timed binary `31ba0903…` is the frozen ordinary release already built from
  that source and used by the reviewed csname campaign.  No new ordinary
  build was made for this research.
* Source tree digest before/after timing:
  `53b4e3ebd63159ace2e3328d432eed52a583e6f29a72d8501a93c213d3e0ab12`
  over `crates`, `scripts`, `bench`, `vendor`, `.cargo`, `Cargo.toml`,
  `Cargo.lock`; it was stable during the campaign and the verification
  rechecked an empty source-status porcelain.
* The ordinary format, tracking policy, schema and gate are unchanged.
  Ordinary loading does not compute the optional format identity/hash;
  tracking remains disabled.  No format was rebuilt.

## Temporary instrumentation

All diagnostic source edits were local, temporary and fully reversed before
final evidence.  The complete diffs are retained as evidence:

| Patch | Purpose | SHA-256 |
|---|---|---|
| `diagnosticpatch/phase-timing.patch` | first/second `Host::new`, kpse, format read/decode/restore/scrub/scratch phases | `111afa550ff30c1225b7cf36c00ec15134f8846e3db34fefe1901ab0ef988853` |
| `diagnosticpatch/getnext-counting.patch` | `get_next` branch/coverage counters | `831cca2e3a21dd8f13448c436efa9d49b97a0d710106b0f67703fdc0cfc55f54` |
| `diagnosticpatch/token-list-counting.patch` | `TokenList::new`/`from_slice` list/token/byte counters | `6f79536dc5ffaad36b5e59e774b49e9c7228628257199b4db761e4202c54e8c9` |

Each patch applies with `git apply --check` against the clean base after the
final tree was produced.  The diagnostic binaries are separate artifacts and
were never used for a timed number:

* phase `7377002a088519a380a5907092bbf9be3440ec370ec4ae1f7cf8f8ed0f6ab385`
  (23,374,592 B);
* get_next counter `d941ba5cfd7d82dd77423e609279ee513a826bcaba37b878fc981d2a4ae35f7b`
  (23,371,632 B);
* token-list counter `4b110a93866ba78ea6ce8e70dc8b01f7f30ec0031e527b053af994aaab8d93d9`
  (23,386,064 B);
* profile `d9b146c58de71d6e5e9bf38ddbbdee67aa07358069f0af1edf7f7c6247a769a3`
  (23,361,840 B).

The retained `lrsprof.c` sampler source and built `lrsprof.so` are included
under `completeinstrumentation/`; they are diagnostic only.  The profile
build used `debug=1`, `strip=false`, `-C force-frame-pointers=yes`, never the
timed binary.

## Correctness boundary

The verification used the public strict `scripts/pdf-verify.py` on every page
of hello 1/1, long 55/55, gx 1/1, 2611.14493 10/10 and 02010 27/27; compared
text, font inventory after subset-prefix stripping and decoded
`ToUnicode`/CMaps; checked the full auxiliary-suffix key union; rechecked the
locked real candidate/reference PDF hashes and fixed-output continuity; and
ran the 11-marker genuine-format status probe and two-pass gx.  All 32
warmups and 112 timed records are retained and valid.  `ALL_PASS` is in
`representativeverification/verification.json`.

No full suite, 108-case campaign, reference campaign, format build or V11
editor/checkpoint-latency benchmark was run.  Root actual 581/0/66 is
supplied history, not a new count.  Corpus 106 + accepted 14505 FAIL / 08149
NO VERDICT and the font-six-only deferral are unchanged.  The failed Fable
attempt produced no finished report and is not used.
