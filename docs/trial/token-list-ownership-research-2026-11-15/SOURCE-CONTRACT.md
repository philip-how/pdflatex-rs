# Source contract for the token-list ownership research slice

Read-only research; no production change is part of this slice.

| Item | Value |
|---|---|
| Checkout | `/home/philip/.t3/worktrees/latex-rs/t3-307d457f-73086c0c53210a32` |
| Branch | `t3/token-list-ownership-research` |
| Docs base / HEAD at launch | `7ede41cbb50f1b8de5d2a52af78502f7d947c93d` |
| Reviewed production source | engine/tests `343260f4`, source `c25ecb10` |
| Reviewed full suite | 581 passed / 0 failed / 66 ignored (supplied history) |
| Format schema | 33 |
| `crates/lrs-vm/src/ids.rs` SHA-256 | `6a0ae3f5e71d88628ba5ceb82ba6f40bdcb90b97c887be4940465fdcf057384e` |
| `crates/lrs-vm/src/scan.rs` SHA-256 | `d921e398b4a8b7a966a72315ef167cd100bd12e4620c0bfab95570b02591ca4b` |
| `crates/lrs-vm/src/main.rs` SHA-256 | `c343d648c26ffef6f104c4b7336cc74a07ac9b5eaf8fe458bbf405a18643d36d` |
| Ordinary binary | `~/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate`, SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96` |
| Format | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pdfTeX oracle | `~/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| pdfTeX format | `~/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Instrumented diagnostic binary | `~/.cache/latex-rs-token-list-ownership-2026-11-15/bin/lrs-vm-tl-site-counter`, SHA-256 `66bec21da1d0fa59bf269065bfd8c74270d879f0d71806e8401271ff081e0b1e` |
| Instrumentation patch | [instrumentation/tl-site-histogram.patch](instrumentation/tl-site-histogram.patch), SHA-256 `9df33ee981d6aec4f7b52df51c669b3b49ed64d25cff0c93303136a29ecdbbc2` |

The instrumented patch touched only `ids.rs`, `scan.rs` and `main.rs`; all
three were restored with `git checkout --` after the counter run.  `git
status` is clean except this documentation directory, `git apply --check`
passes on the patch, and `git diff 343260f4 HEAD --
crates scripts bench Cargo.toml Cargo.lock vendor .cargo` is empty.

No `TokenList` representation, constructor signature, public API, serde wire,
format schema, trace fixture, benchmark helper, `MANAGER-NOTES.md` or `PLAN.md`
was changed.  The next experiment's source change is described in
[REPORT.md](REPORT.md) and is not part of this commit.
