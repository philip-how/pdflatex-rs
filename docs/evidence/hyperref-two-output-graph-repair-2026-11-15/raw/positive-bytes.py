#!/usr/bin/env python3
"""Independent byte-equality and PDF-semantics checks for the fresh positives."""
import hashlib
import json
import pathlib
import subprocess

import fitz

BASE = pathlib.Path('/var/tmp/hyperref-graph-repair-2026-11-15')
EV = BASE / 'green-evidence' / 'loaded-two-output-hyperref' / 'evidence'
SRC = BASE / 'green-evidence' / 'loaded-two-output-hyperref' / 'src' / 'article.tex'
FORMAT = pathlib.Path(
    '/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt')
VARIANTS = {
    'pass1': ['pass1-native', 'pass1-full-load-resume', 'pass1-prepared-resume'],
    'pass2': ['pass2-native', 'pass2-full-load-resume', 'pass2-prepared-resume'],
}
EXTS = ('log', 'pdf', 'aux', 'out')


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def semantics(path):
    doc = fitz.open(path)
    cat_xref = doc.pdf_catalog()
    sem = {
        'pages': doc.page_count,
        'toc': doc.get_toc(),
        'names': doc.resolve_names(),
        'links': doc[0].get_links() if doc.page_count else [],
        'text': doc[0].get_text() if doc.page_count else '',
        'catalog': doc.xref_object(cat_xref),
    }
    doc.close()
    return sem


def main():
    report = {
        'source': {'path': str(SRC), 'bytes': SRC.stat().st_size,
                   'sha256': sha256(SRC)},
        'format': {'path': str(FORMAT), 'bytes': FORMAT.stat().st_size,
                   'sha256': sha256(FORMAT)},
        'artifacts': {},
        'equality': {},
        'semantics': {},
    }
    for pass_name, dirs in VARIANTS.items():
        report['artifacts'][pass_name] = {}
        for d in dirs:
            entry = {}
            for ext in EXTS:
                p = EV / d / f'article.{ext}'
                entry[ext] = {
                    'bytes': p.stat().st_size,
                    'sha256': sha256(p),
                    'path': str(p),
                }
            report['artifacts'][pass_name][d] = entry
        first = dirs[0]
        eq = {}
        for ext in EXTS:
            ref = report['artifacts'][pass_name][first][ext]
            eq[ext] = all(
                report['artifacts'][pass_name][d][ext]['sha256'] == ref['sha256']
                and report['artifacts'][pass_name][d][ext]['bytes'] == ref['bytes']
                for d in dirs)
        report['equality'][pass_name] = eq

    p1 = semantics(EV / 'pass1-native' / 'article.pdf')
    p2 = semantics(EV / 'pass2-native' / 'article.pdf')
    report['semantics'] = {'pass1': p1, 'pass2': p2}
    p1txt = subprocess.run(['pdftotext', '-layout',
                            str(EV / 'pass1-native' / 'article.pdf'), '-'],
                           capture_output=True, check=True).stdout.decode()
    p2txt = subprocess.run(['pdftotext', '-layout',
                            str(EV / 'pass2-native' / 'article.pdf'), '-'],
                           capture_output=True, check=True).stdout.decode()
    report['pdftotext'] = {'pass1': p1txt, 'pass2': p2txt}
    out = BASE / 'raw' / 'positive-bytes.json'
    out.write_text(json.dumps(report, indent=2, default=str) + '\n')
    print(out)
    for p in ('pass1', 'pass2'):
        print(p, 'equality', report['equality'][p])
        sem = report['semantics'][p]
        print(p, 'pages', sem['pages'], 'toc', sem['toc'],
              'names', sorted(sem['names']),
              'links', [(l.get('kind'), l.get('nameddest'), l.get('uri'))
                        for l in sem['links']])
    print('pass1 text:', repr(report['pdftotext']['pass1'][:300]))
    print('pass2 text:', repr(report['pdftotext']['pass2'][:300]))


if __name__ == '__main__':
    main()
