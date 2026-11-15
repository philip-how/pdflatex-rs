# Evidence index

The TSV files in this directory are machine-derived records written by the
crate-private tests.  Raw bytes are retained at
`/var/tmp/lrs-snapshot-evidence-2026-11-16` (5.5 MiB) and are the source for
every length/SHA-256 row.

```
python3 verify_evidence.py /var/tmp/lrs-snapshot-evidence-2026-11-16
```

checks every artifact, union digest, terminal byte string, immutable baseline
copy (bytes and modification time) and the refusal set.  The journal is not
used as a dependency proof.

- `exactness.tsv` — case × boundary × variant union bytes/hash.  The five
  variants are `oracle` (clean full compile), `resumed-prefix`, `same-owner`,
  `branch-a`, `branch-b`; all five are byte-identical in every row.
- `artifacts.tsv` — per-artifact length/hash for the retained union.
- `baselines.tsv` — immutable baseline bytes and mtime records, re-verified
  after each attempt row.  Retained copies are under `baselines/<case>/`.
- `terminal.tsv` — captured terminal bytes/hashes; the same bytes are checked
  by the tests against the clean compile.
- `refusals.tsv` — lifecycle/profile negatives executed before any branch
  effect.
- `ordinary.tsv` — frozen-release ordinary CLI comparison (clean `diff -r`,
  PDF length/hash).
- `frozen-helpers.tsv` — actual final libtest executables and their
  `--list` inventories.
- `test-accounting.tsv` — reviewed baseline vs final full-suite totals.
- `snapshot-test-names.txt` — the seven expected new test names.
