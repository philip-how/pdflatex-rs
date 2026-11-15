#!/usr/bin/env python3
"""Independent fresh-capture reproductions of the reviewer's F1/F2 mutations.

The V11 capsule binds the absolute output directory, so both helper runs use
the genuine fresh job directory that produced the capsule.  Captured prefixes
are restored before every run and all results are copied out; the original
supplied reviewer tree and supplied job/capsules are never touched.
"""
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys

import fitz

BASE = pathlib.Path('/var/tmp/hyperref-graph-repair-2026-11-15')
FRESH = BASE / 'green-evidence' / 'loaded-two-output-hyperref'
JOB = FRESH / 'job'
CAP = FRESH / 'evidence' / 'pass2.cap'
PREFIX = FRESH / 'evidence' / 'pass2-captured-prefixes'
SRC = JOB / 'article.tex'
FORMAT = pathlib.Path(
    '/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt')
NEW_HELPER = BASE / 'helpers' / 'lrs_vm-graph-0e4502b4'
OLD_HELPER = pathlib.Path(
    '/var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-final-3a3f4ab7')
MUT_DIR = BASE / 'mutations'
RUN_DIR = BASE / 'runs'
REVIEW = pathlib.Path('/var/tmp/review-v11-ed05c697')


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def jsonable(value):
    if isinstance(value, dict):
        return {str(k): jsonable(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [jsonable(v) for v in value]
    if isinstance(value, (str, int, float, bool)) or value is None:
        return value
    return str(value)


def file_state(job):
    out = {}
    for ext in ('log', 'aux', 'out', 'pdf'):
        p = job / f'article.{ext}'
        out[ext] = None if not p.exists() else {
            'bytes': p.stat().st_size, 'sha256': sha256(p)}
    return out


def reset_job():
    for ext in ('log', 'aux', 'out'):
        shutil.copyfile(PREFIX / f'article.{ext}', JOB / f'article.{ext}')
    (JOB / 'article.pdf').unlink(missing_ok=True)


def run(helper, cap, label):
    outdir = RUN_DIR / label
    if outdir.exists():
        shutil.rmtree(outdir)
    outdir.mkdir(parents=True)
    reset_job()
    pre = file_state(JOB)
    env = os.environ.copy()
    env.update({
        'PATH': '/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:' + env.get('PATH', ''),
        'TMPDIR': '/var/tmp',
        'LRS_LOADED_ROLE': 'resume-two-output-loaded-fresh',
        'LRS_LOADED_SOURCE': str(SRC),
        'LRS_LOADED_FORMAT': str(FORMAT),
        'LRS_LOADED_CAPSULE': str(cap),
        'SOURCE_DATE_EPOCH': '1763000000',
        'FORCE_SOURCE_DATE': '1',
    })
    env.pop('RUST_MIN_STACK', None)
    p = subprocess.run(
        [str(helper), '--exact', 'checkpoint::tests::loaded_checkpoint_process_helper',
         '--nocapture', '--test-threads=1'],
        env=env, cwd=JOB, capture_output=True, timeout=120)
    post = file_state(JOB)
    for ext in ('log', 'aux', 'out', 'pdf'):
        if (JOB / f'article.{ext}').exists():
            shutil.copyfile(JOB / f'article.{ext}', outdir / f'article.{ext}')
    (outdir / 'status').write_text(f'{p.returncode}\n')
    (outdir / 'stdout').write_bytes(p.stdout)
    (outdir / 'stderr').write_bytes(p.stderr)
    parse = None
    if (JOB / 'article.pdf').exists():
        doc = fitz.open(JOB / 'article.pdf')
        parse = {
            'pages': doc.page_count,
            'toc': jsonable(doc.get_toc()),
            'names': jsonable(doc.resolve_names()),
            'links': jsonable(doc[0].get_links() if doc.page_count else []),
            'text': doc[0].get_text() if doc.page_count else '',
            'catalog': doc.xref_object(doc.pdf_catalog()),
        }
        doc.close()
    return {
        'label': label,
        'job': str(JOB),
        'helper': str(helper),
        'helper_sha256': sha256(helper),
        'capsule': str(cap),
        'capsule_sha256': sha256(cap),
        'capsule_bytes': cap.stat().st_size,
        'status': p.returncode,
        'stdout': p.stdout.decode('utf-8', 'replace'),
        'stderr': p.stderr.decode('utf-8', 'replace'),
        'pre': pre,
        'post': post,
        'pdf_sha256': post['pdf']['sha256'] if post['pdf'] else None,
        'pdf_semantics': parse,
    }


def main():
    MUT_DIR.mkdir(exist_ok=True)
    RUN_DIR.mkdir(exist_ok=True)
    final_copy = FRESH / 'job-final-positive'
    if not final_copy.exists():
        shutil.copytree(JOB, final_copy)
    dest_empty = MUT_DIR / 'fresh-pass2-dest-table-empty.cap'
    cycle = MUT_DIR / 'fresh-pass2-outline-ancestry-cycle.cap'
    orig = CAP.read_bytes()
    # Exact reviewer mutators; they re-digest the PDF wire payload and rebuild
    # the outer V11 frame.  The originals are only read.
    for script, out in ((REVIEW / 'mutate-dest.py', dest_empty),
                        (REVIEW / 'mutate.py', cycle)):
        p = subprocess.run([sys.executable, str(script), str(CAP), str(out)],
                           capture_output=True, check=True)
        print(f'{out.name}: {sha256(out)} {out.stat().st_size} B')
        p.check_returncode()
    report = {
        'source_capsule': {
            'path': str(CAP), 'bytes': len(orig), 'sha256': sha256(CAP)},
        'captured_prefixes': str(PREFIX),
        'mutations': {
            'dest-table-empty': {
                'path': str(dest_empty), 'bytes': dest_empty.stat().st_size,
                'sha256': sha256(dest_empty)},
            'outline-ancestry-cycle': {
                'path': str(cycle), 'bytes': cycle.stat().st_size,
                'sha256': sha256(cycle)},
        },
        'runs': [],
    }
    for name, cap in (('dest-table-empty', dest_empty),
                      ('outline-ancestry-cycle', cycle)):
        report['runs'].append(run(NEW_HELPER, cap, f'new-refusal-{name}'))
        report['runs'].append(run(OLD_HELPER, cap, f'old-accept-{name}'))
    out = BASE / 'raw' / 'red-equivalent.json'
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(out)
    for r in report['runs']:
        sem = r['pdf_semantics'] or {}
        print(r['label'], 'status', r['status'], 'pdf', r['pdf_sha256'],
              'toc', len(sem.get('toc', [])), 'names', len(sem.get('names', {})),
              'stderr', r['stderr'].strip().splitlines()[-1][:160] if r['stderr'].strip() else '')


if __name__ == '__main__':
    main()
