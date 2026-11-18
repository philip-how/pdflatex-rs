# Failed runs retained

All failed attempts are preserved under `/var/tmp`; logs are copied into
`commands/`. No PDF/fixture/renderer criterion was changed to rescue a result.

1. `04:50:17Z` shell launch failed before cargo: `cargo` was not on PATH.
   Exit `127`, no diagnostic output root. `commands/cargo-01-timeout.log`.
2. `04:50:45Z` compile failure in the test-only image-table fingerprint:
   `ImageTable` has no `Hash` implementation. No measured run.
   `commands/cargo-02-compile.log`.
3. `04:51:41Z` assertion compared owner and snapshot `CharInfoStore`
   process-local addresses. A complete snapshot clone deliberately creates
   fresh stores per source identity; the diagnostic stopped before preview.
   Output retained at
   `/var/tmp/lrs-page-preview-diagnostic-2026-11-18-0501-failed-charids`.
   `commands/cargo-03-owner-snapshot-charids.log`.
4. `04:52:26Z` same ownership-address assertion for the first fresh preview
   clone. Both previews had already been exported. Output retained at
   `/var/tmp/lrs-page-preview-diagnostic-2026-11-18-0501b-failed-clonecharids`.
   `commands/cargo-04-clone-charids.log`.
5. `04:53:09Z` publication path assertion rejected every attempt path because
   the evidence root path itself contains the word `preview`; the owner had
   already committed and exact PDF/log/aux checks had passed. Output retained
   at `/var/tmp/lrs-page-preview-diagnostic-2026-11-18-0501c-failed-pathcheck`.
   `commands/cargo-05-published-name-path.log`.
6. `04:53:45Z` final passing run. `commands/cargo-06-pass.log`.

The fixes were confined to the temporary test/helper code: image-table
signature compilation, expected snapshot `CharInfoStore` address difference,
and checking the published filename rather than an over-broad full path
substring. The source fixture, renderer command line/options and finalizer
usage were unchanged.
