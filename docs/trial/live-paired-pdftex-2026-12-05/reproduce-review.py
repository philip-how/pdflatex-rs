"""Independent read-only checks of the exact Neon archive and host-local raw evidence."""
from pathlib import Path
from statistics import median, mean
import csv
import hashlib
from io import BytesIO
import math
import os
import re
import subprocess

import fitz
from PIL import Image

ROOT = Path(__file__).resolve().parent
WORK = Path('/home/philip/.t3/worktrees/latex-rs/t3-c39b0843-2f2f49b9496c1678')
COMMIT = 'e11becab961afe6884515f74ca6359541ea7eac7'
PACKET = ROOT / 'docs/trial/live-paired-pdftex-2026-12-05'
P = PACKET / 'primary'
R = Path('/var/tmp/lrs-paired-pdftex-benchmark-2026-12-05/run-20261205T081829Z')
RP = R / 'primary'
PRIOR = Path('/var/tmp/lrs-live-paired-raster-2026-12-05/run-20261205T042550Z/primary')
HIST = Path('/var/tmp/lrs-preview-latency-2026-11-18-1056')
ENV = dict(os.environ, GIT_OPTIONAL_LOCKS='0')

def run(*args):
    return subprocess.check_output(args, env=ENV)

def git(*args):
    return run('git', '-C', str(WORK), *args)

def sha(blob):
    return hashlib.sha256(blob).hexdigest()

def digest(path):
    return sha(path.read_bytes())

def tsv(path):
    return list(csv.DictReader(path.read_text().splitlines(), delimiter='\t'))

def kv(path):
    return dict(line.split('=', 1) for line in path.read_text().splitlines() if '=' in line and not line.startswith(('#', ' ')))

def manifest(root, controls, exclude=()):
    entries = [line.split('  ', 1)[::-1] for line in controls.read_text().splitlines() if line]
    files = {str(p.relative_to(root)) for p in root.rglob('*') if p.is_file()}
    assert len(entries) == len(dict(entries))
    assert set(dict(entries)) == files - set(exclude), sorted(set(dict(entries)) ^ files)
    for name, expected in entries:
        assert digest(root/name) == expected, name
    return dict(entries)

def patch_reconstruct():
    patch = PACKET/'commands/temporary-cfgtest.patch'
    expected = dict(line.split('  ', 1)[::-1] for line in (PACKET/'commands/worktree-patched-file-sha256.txt').read_text().splitlines())
    for part in patch.read_bytes().split(b'diff --git ')[1:]:
        header, *lines = part.splitlines(keepends=True)
        path = header.split(b' b/', 1)[1].strip().decode()
        new_file = b'new file mode' in part.split(b'\n@@', 1)[0]
        base = [] if new_file else git('show', pins['base_head'] + ':' + path).splitlines(keepends=True)
        if not new_file:
            assert b''.join(base) == git('show', COMMIT + ':' + path) == (WORK/path).read_bytes()
        else:
            assert not (WORK/path).exists()
        out, cursor, index = [], 0, 0
        while index < len(lines):
            match = re.match(rb'@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@', lines[index])
            index += 1
            if match is None:
                continue
            old, old_n, new, new_n = (int(v) if v is not None else 1 for v in match.groups())
            offset = old - 1 if old_n else old
            out.extend(base[cursor:offset])
            assert len(out) == (new - 1 if new_n else new)
            cursor = offset
            new_begin = len(out)
            while index < len(lines) and not lines[index].startswith(b'@@'):
                line = lines[index]
                index += 1
                assert line[:1] in (b' ', b'+', b'-')
                if line[:1] != b'+':
                    assert line[1:] == base[cursor]
                    cursor += 1
                if line[:1] != b'-':
                    out.append(line[1:])
            assert cursor - offset == old_n and len(out) - new_begin == new_n
        out.extend(base[cursor:])
        actual = sha(b''.join(out))
        assert actual == expected.pop(path)
        print('Patch postimage', path, actual)
    assert not expected

def timing():
    rows = tsv(P/'rows.tsv')
    append = (P/'rows-raw-append.log').read_text().splitlines()
    summary = kv(P/'summary.txt')
    report_lines = (PACKET/'REPORT.md').read_text().splitlines()
    table = [l.split('|')[1:-1] for l in report_lines if re.match(r'^\| [1-9] \|', l)]
    assert len(rows) == len(append) == len(table) == 9
    phases = {
        'a': 'write request admission instantiate continue staged_capture extra_clone export_pdf render_capture parse_convert'.split(),
        'b': 'write pdftex_compile render_capture parse_convert'.split(),
    }
    records = []
    residuals = []
    for i, (row, raw) in enumerate(zip(rows, append), 1):
        expected_order = 'A_then_B' if i % 2 else 'B_then_A'
        tags = [str(i), f'EDITED{i}', str(i >= 3).lower(), expected_order]
        assert [row[key] for key in ('pair', 'edit_id', 'measured', 'order')] == tags
        receipt = raw.split('\t')
        assert receipt[:4] == tags
        assert all(row[k] == v for k, v in (field.split('=', 1) for field in receipt[4:]))
        ns = {k[:-3]: int(v) for k, v in row.items() if k.endswith('_ns')}
        for arm, names in phases.items():
            total = sum(ns[f'{arm}_{name}'] for name in names)
            residual = ns[f'{arm}_wall'] - total
            assert total == ns[f'{arm}_phase_sum']
            assert residual == ns[f'{arm}_wall_minus_phase_sum']
            residuals.append(residual)
        assert ns['b_minus_a_wall'] == ns['b_wall'] - ns['a_wall']
        ns['b_over_a'] = ns['b_wall'] / ns['a_wall']
        ns['a_prerender'] = sum(ns['a_'+name] for name in phases['a'][:-2])
        for arm in phases:
            ns[f'{arm}_raster_decode'] = sum(ns[f'{arm}_{name}'] for name in phases[arm][-2:])
        ns['raster_b_minus_a'] = ns['b_raster_decode'] - ns['a_raster_decode']
        ns['a_tail_finish'] = ns['a_tail_continue'] + ns['a_tail_commit']
        ns['a_wall_plus_tail'] = ns['a_wall'] + ns['a_tail_finish']
        ns['b_wall_minus_a_wall_plus_tail'] = ns['b_wall'] - ns['a_wall_plus_tail']
        ns['a_minus_b_wall'] = -ns['b_minus_a_wall']
        expected = [str(i), f'`EDITED{i}`', 'measured' if i >= 3 else 'warmup', f'`{expected_order}`']
        expected += [f"{ns['a_wall']/1e6:.3f}", f"{ns['b_wall']/1e6:.3f}", f"+{ns['b_minus_a_wall']/1e6:.3f}", f"{ns['b_over_a']:.3f}×"]
        expected += [f"{ns[k]/1e6:.3f}" for k in ('a_prerender','a_export_pdf','a_raster_decode','b_pdftex_compile','b_raster_decode')]
        expected += [f"{ns['a_tail_continue']/1e6:.3f} / {ns['a_tail_commit']/1e6:.3f}"]
        assert [cell.strip() for cell in table[i-1]] == expected, (i,table[i-1],expected)
        print('Timing row', i, tags[2], expected_order, ns['a_wall'], ns['b_wall'], ns['b_minus_a_wall'], f"{ns['b_over_a']:.9f}", *residuals[-2:])
        records.append(ns)
    assert (min(residuals), max(residuals)) == (18, 35)
    stat_fields = {
        'a_wall': 'a_lrs_wall_ms', 'b_wall': 'b_pdftex_wall_ms',
        'b_minus_a_wall': 'b_minus_a_wall_ms', 'a_minus_b_wall': 'a_minus_b_wall_ms',
        'b_over_a': 'b_over_a_ratio', 'a_prerender': 'a_prerender_group_ms',
        'a_raster_decode': 'a_raster_decode_group_ms', 'b_raster_decode': 'b_raster_decode_group_ms',
        'b_pdftex_compile': 'b_pdftex_compile_only_ms', 'a_tail_continue': 'a_tail_continue_ms',
        'a_tail_commit': 'a_tail_commit_ms', 'a_tail_finish': 'a_tail_finish_total_ms',
        'a_wall_plus_tail': None, 'b_wall_minus_a_wall_plus_tail': None, 'raster_b_minus_a': None,
    }
    for key, summary_key in stat_fields.items():
        divisor = 1 if key == 'b_over_a' else 1_000_000
        values = [item[key] for item in records[2:]]
        vals = {fn.__name__: fn(values)/divisor for fn in (min, median, mean, max)}
        print('Measured min/median/mean/max', key, *(f'{v:.9f}' for v in vals.values()))
        if summary_key:
            for stat, value in vals.items():
                assert summary[f'{summary_key}_{stat}'] == f'{value:.3f}', (key, stat)
    for order, seq in [('A_then_B', records[2::2]), ('B_then_A', records[3::2])]:
        assert int(summary[f'order_{order}_count']) == len(seq)
        for key, summary_key in [('a_wall','a_wall_ms'), ('b_wall','b_wall_ms'), ('b_minus_a_wall','b_minus_a_ms')]:
            value = median(row[key] for row in seq)/1e6
            print('Order', order, key, f'{value:.9f}')
            assert summary[f'order_{order}_{summary_key}_median'] == f'{value:.3f}'
    for arm, names in phases.items():
        for name in names:
            key = f'{arm}_{name}'
            value = median(row[key] for row in records[2:])/1e6
            assert summary[f'{key}_ms_median'] == f'{value:.3f}'
    return rows

def info(pdf):
    out = run('/usr/bin/pdfinfo', str(pdf)).decode()
    return int(re.search(r'^Pages:\s+(\d+)$', out, re.M)[1])

def page_text(pdf, page):
    out = run('/usr/bin/pdftotext', '-layout', '-f', str(page), '-l', str(page), str(pdf), '-')
    return ' '.join(out.decode().split())

def strict(a, b):
    out = []
    with fitz.open(a) as la, fitz.open(b) as lb:
        assert len(la) == len(lb) == 3
        for ca, cb in zip(la, lb):
            assert all(math.isfinite(x) and math.isfinite(y) and abs(x-y) <= 1e-6 for x,y in zip(ca.mediabox, cb.mediabox))
            na, nb = (d.read_contents().decode('latin1').split() for d in (ca, cb))
            assert na == nb
            x, y = (d.get_pixmap(dpi=144, colorspace=fitz.csRGB, alpha=False) for d in (ca, cb))
            assert (x.width, x.height, x.samples) == (y.width, y.height, y.samples)
            out.append(sha(x.samples)[:12])
    return out

def config_and_process():
    for prefix in ('lrs_format', 'pdftex_bin', 'pdftex_format', 'pdftoppm_bin', 'pdftotext_bin', 'pdfinfo_bin', 'frozen_helper'):
        path = Path(pins[prefix])
        key = prefix.removesuffix('_bin') if prefix.startswith('pdfto') or prefix.startswith('pdfinfo') else prefix
        assert digest(path) == pins[key+'_sha256']
        if key+'_bytes' in pins:
            assert path.stat().st_size == int(pins[key+'_bytes'])
        print('Verified executable/format pin', prefix, path.stat().st_size, digest(path))
    old = (WORK/'docs/trial/performance-reviewed-current-2026-11-15/PREDECLARATION.md').read_text()
    assert all(pins[k+'_sha256'] in old for k in ('pdftex_bin','pdftex_format','lrs_format'))
    assert git('rev-parse','HEAD').decode().strip() == COMMIT
    assert git('status','--porcelain','--untracked-files=all') == b''
    assert git('diff','--cached') == git('diff') == b''
    assert all(git('rev-parse',f'{ref}:crates').decode().strip() == pins['expected_crates_tree'] for ref in (COMMIT, pins['base_head'],pins['accepted_source']))
    assert git('diff',pins['accepted_source'],COMMIT,'--','crates','scripts','bench','Cargo.toml','Cargo.lock','vendor','.cargo') == b''
    changed = git('diff','--name-only',pins['base_head'],COMMIT).decode().splitlines()
    assert len(changed) == 156 and all(name.startswith('docs/trial/live-paired-pdftex-2026-12-05/') for name in changed)
    assert digest(PACKET/'commands/temporary-cfgtest.patch') == pins['patch_sha256']
    assert (PACKET/'commands/temporary-cfgtest.patch').stat().st_size == int(pins['patch_bytes'])
    patch_reconstruct()
    cmd = PACKET/'commands'
    restore = (cmd/'restore-trap.log').read_text()
    assert all(s in restore for s in ('BEFORE git apply','driver_exit=0','RESTORE_VERIFICATION=CLEAN_EXACT', f'head_after={pins["base_head"]}', f'crates_after={pins["expected_crates_tree"]}', 'protected_diff_41cc_to_HEAD_bytes=0'))
    assert len(restore.splitlines()) == 10
    pre = (cmd/'pre-mutation-check.txt').read_text()
    assert f'head={pins["base_head"]}' in pre and '---\nNONE\nloadavg=' in pre
    frozen = [l for l in (cmd/'frozen/test-list.txt').read_text().splitlines() if l.endswith(': test')]
    assert len(frozen) == 542 and len(set(frozen)) == 542 and sum('live_paired_pdftex_tests' in l for l in frozen) == 2
    exec_log = (cmd/'test-execution.log').read_text()
    assert exec_log.count('pre_exec_frozen_sha256='+pins['frozen_helper_sha256']) == 2
    assert exec_log.count('541 filtered out') == 2
    assert exec_log.count('_exit=0') == 2
    gates = tsv(cmd/'storage-stage-gates.tsv')
    assert len(gates) == 7
    for idx, g in enumerate(gates):
        free, floor, margin = (int(g[k]) for k in ('free_bytes','floor_bytes','margin_bytes'))
        assert floor == (5_368_709_120 if idx < 2 else 3_745_513_472)
        assert int(g['hard_stop_bytes']) == 1_610_612_736 and g['result'] == 'PASS'
        assert free - floor == margin >= 0
    trace = tsv(cmd/'build-space-trace.tsv')
    low = min(int(r['free_bytes']) for r in trace)
    assert low == 5_991_284_736 and int(gates[1]['free_bytes']) - low == 23_695_360
    printk = (cmd/'cargo-release-build.log').read_text()
    assert re.findall(r'^warning: (.*)', printk, re.M)[-1].startswith('`lopdf` (lib) generated 2 warnings')
    print('Storage and process receipts', len(gates), 'gates,', len(trace), 'samples, min', low, 'post-run', gates[-1]['free_bytes'], '| 542 frozen tests, 2 exact test invocations, clean restore')
    checkpoints = tsv(P/'affinity-load.tsv')
    names = ['campaign_start'] + [f'pair_{i:02d}_{label}' for i in range(1, 10) for label in ('pre','post')] + ['campaign_end']
    assert [r['stage'] for r in checkpoints] == names
    assert all((r['affinity_cpus'],r['running_cpu'],r['cpus_allowed_list'],r['competing_procs']) == ('[3]','3','3','NONE') for r in checkpoints)
    print('All checkpoints CPU3, competing NONE, load range', min(r['load1'] for r in checkpoints), max(r['load1'] for r in checkpoints))
    argv = tsv(P/'argv.tsv')
    assert len(argv) == 27
    for i in range(1,10):
        a, b, br = argv[3*i-3:3*i]
        assert all(int(rec['pair']) == i and rec['order'] == ('A_then_B' if i%2 else 'B_then_A') for rec in (a,b,br))
        assert (a['arm'], a['step']) == ('A','render') and (b['arm'],b['step']) == ('B','compile') and (br['arm'],br['step']) == ('B','render')
        assert a['argv_joined'] == f'/usr/bin/pdftoppm -r 150 -f 1 -l 1 -singlefile {RP}/preview-a/pair-{i:02d}-a.pdf'
        assert br['argv_joined'] == f'/usr/bin/pdftoppm -r 150 -f 2 -l 2 -singlefile {RP}/run-b/main.pdf'
        assert b['argv_joined'] == f'{pins["pdftex_bin"]} -progname=pdflatex -interaction=batchmode -halt-on-error -no-shell-escape -fmt={pins["pdftex_format"]} -jobname=main main.tex'
    for ctrl, tag, file in [('malformed','COMPLETE','raw-complete.ppm'), ('overlimit','TRUNCATED_PREFIX_AT_BOUND','raw-truncated-prefix.ppm')]:
        d = R/'controls'/f'control-{ctrl}-retention'
        receipt = kv(d/'REFUSAL-capture-or-parse.txt')
        assert receipt['raw_ppm_file'] == file and receipt['capture_completeness'] == tag
        assert receipt['saved_bytes_readback_verified'] == 'true'
        for field, path in [('raw_ppm', d/file), ('stderr', d/'stderr.bin')]:
            assert int(receipt[f'{field}_verified_bytes']) == path.stat().st_size
            assert receipt[f'{field}_verified_sha256'] == digest(path)
        print('Retention control', ctrl, tag, receipt['raw_ppm_verified_bytes'], receipt['raw_ppm_verified_sha256'])
    ctrl = (R/'controls/CONTROLS-RESULT.txt').read_text()
    assert ctrl.count('accepted=true') == 22
    assert 'stderr_len=65536 truncated=true' in ctrl and 'deadline_ms=150 actual_elapsed_ms=151' in ctrl

def check_content(rows):
    declare = kv(P/'PREDECLARED.txt')
    original = (RP/'template/article.tex').read_bytes()
    inputs = {'main.tex': original, **{name: (RP/'template'/name).read_bytes() for name in ('loom.png','embedded.pdf')}}
    assert (RP/'embedded-run/embedded.pdf').read_bytes() == inputs['embedded.pdf']
    assert git('show', COMMIT+':legacy/examples/assets/loom.png') == inputs['loom.png']
    for actual, prior, field, prekey in [('main.tex','article.tex','article_source','source'), ('loom.png','loom.png','loom_png','image'), ('embedded.pdf','embedded.pdf','embedded_pdf','embedded')]:
        data = inputs[actual]
        assert (PRIOR/'template'/prior).read_bytes() == data
        real = sha(data)
        assert real == declare[prekey+'_sha256']
        if real != pins[field+'_sha256']:
            print('SOURCE-PINS MISMATCH', field, 'packet', pins[field+'_sha256'], 'actual bytes / predeclaration / accepted prior', real)
    orig_line = b'Selected page two text A B a.'
    def source(i):
        assert original.count(orig_line) == 1
        return original if i == 0 else original.replace(orig_line, f'Selected page two EDITED{i} text A B a.'.encode())
    aux = (RP/'baseline-lrs/main.aux').read_bytes()
    assert len(aux) == 373 and sha(aux) == pins['lrs_warm_aux_sha256'] == pins['pdftex_warm_aux_sha256']
    all_aux = list(RP.rglob('*.aux'))
    actual_aux = [p for p in all_aux if p.parent.name != 'embedded-run']
    assert len(actual_aux) == 25 and all(p.read_bytes() == aux for p in actual_aux), len(actual_aux)
    print('Settled aux actual files', len(actual_aux), 'all identical', sha(aux))
    p0a = RP/'oracle0-a/main.pdf'
    p0b = RP/'p0-b-main.pdf'
    facts = kv(P/'facts.txt')
    assert digest(p0a) == facts['p0_pdf_a_sha256']
    assert digest(p0b) == facts['p0_pdf_b_sha256']
    p0_txt = orig_line.decode() + ' Ref 1.'
    assert all(info(pdf) == 3 and p0_txt in page_text(pdf,2) for pdf in (p0a,p0b))
    print('Strict P0', *strict(p0a,p0b))
    expected_statuses = [(RP/'pdftex-warm'/f'pass{i}', 3 if i==1 else 0) for i in (1,2)]
    expected_statuses += [(RP/'p0-b', 0)] + [(RP/'pdftex-outputs'/f'pair-{i:02d}',0) for i in range(1,10)]
    for base, warn in expected_statuses:
        status = kv(Path(str(base)+'-status.txt'))
        log = Path(str(base)+'-main.log').read_text()
        assert (status['exit_code'],status['pages'],status['bang_lines'],status['warning_lines']) == ('0','3','0',str(warn))
        assert sum(l.startswith('!') for l in log.splitlines()) == 0
        assert sum('Warning:' in l for l in log.splitlines()) == warn
        assert len(Path(str(base)+'-terminal.bin').read_bytes()) == 164
        assert Path(str(base)+'-stderr.bin').read_bytes() == b''
    print('12 pdfTeX passes reconcile statuses, log warnings/errors, and captured streams (pass 1: 3 warnings)')
    cas_rows = tsv(P/'content-address.tsv')
    png_rows = tsv(P/'png-inventory.tsv')
    assert len(cas_rows) == len(png_rows) == 9
    bitmaps = set()
    for i in range(10):
        tag = 'p0' if i == 0 else f'edit{i}'
        oracle_tag = f'oracle{i}'
        for suffix in ('status.txt','terminal.bin'):
            assert (P/f'{tag}-a-{suffix}').read_bytes() == (P/f'{oracle_tag}-a-{suffix}').read_bytes()
        ao = RP/('oracle0-a' if i==0 else f'oracle-a-edit{i}')
        assert (ao/'main.tex').read_bytes() == source(i)
        inv_a, inv_b = ({r['rel']:r for r in tsv(P/f'prepass-{arm}-{tag}-inventory.tsv')} for arm in 'ab')
        prior_edit = max(0,i-1)
        a_previous_tree = RP/('baseline-lrs' if i==0 else 'oracle0-a' if i==1 else f'oracle-a-edit{prior_edit}')
        b_previous_tree = RP/'baseline-pdftex'
        b_previous_pdf = b_previous_tree/'main.pdf' if i==0 else p0b if i==1 else RP/f'pdftex-outputs/pair-{prior_edit:02d}-main.pdf'
        b_previous_log = b_previous_tree/'main.log' if i==0 else RP/'p0-b-main.log' if i==1 else RP/f'pdftex-outputs/pair-{prior_edit:02d}-main.log'
        for name in ('main.tex','loom.png','embedded.pdf','main.aux','main.pdf','main.log'):
            if name == 'main.tex':
                a_bytes = b_bytes = source(prior_edit)
            elif name == 'main.aux':
                a_bytes = b_bytes = aux
            elif name in inputs:
                a_bytes = b_bytes = inputs[name]
            else:
                a_bytes = (a_previous_tree/name).read_bytes()
                b_bytes = (b_previous_pdf if name == 'main.pdf' else b_previous_log).read_bytes()
            for rec, expected in ((inv_a[name],a_bytes),(inv_b[name],b_bytes)):
                assert rec['sha256'] == sha(expected), (tag,name,rec['sha256'],sha(expected))
                assert int(rec['len']) == len(expected)
                assert rec['nlink'] == '1'
            assert inv_a[name]['ino'] != inv_b[name]['ino']
        for name in ('loom.png','embedded.pdf'):
            assert (ao/name).read_bytes() == inputs[name]
            assert str((ao/name).stat().st_ino) not in (inv_a[name]['ino'],inv_b[name]['ino'])
        if i == 0:
            continue
        row = rows[i-1]
        cas = cas_rows[i-1]
        png_row = png_rows[i-1]
        assert row['edit_id'] == cas['edit_id'] == f'EDITED{i}'
        rgba = []
        p6 = []
        for arm in 'ab':
            ppm = Path(cas[f'{arm}_ppm_cas_path']).read_bytes()
            raw = Path(cas[f'{arm}_rgba_cas_path']).read_bytes()
            assert sha(ppm) == cas[f'{arm}_ppm_sha256'] == row[f'{arm}_ppm_sha256']
            assert sha(raw) == cas[f'{arm}_rgba_sha256'] == row[f'{arm}_rgba_sha256']
            header = b'P6\n1241 1754\n255\n'
            assert ppm.startswith(header) and len(ppm) == 17 + 1241*1754*3
            decoded = Image.frombytes('RGB',(1241,1754), ppm[len(header):]).convert('RGBA').tobytes()
            assert len(raw) == 1241*1754*4 and decoded == raw and raw[3::4] == b'\xff'*(1241*1754)
            p6.append(ppm)
            rgba.append(raw)
        clean = Path(png_row['path'])
        assert int(png_row['len']) == clean.stat().st_size
        assert digest(clean) == png_row['sha256'] == row['clean_png_sha256']
        with Image.open(clean) as img:
            assert img.size == (1241,1754)
            clean_rgba = img.convert('RGBA').tobytes()
        assert p6[0] == p6[1] and rgba[0] == rgba[1] == clean_rgba
        bitmaps.add(sha(clean_rgba))
        preview = RP/f'preview-a/pair-{i:02d}-a.pdf'
        pdf_a = ao/'main.pdf'
        pdf_b = RP/f'pdftex-outputs/pair-{i:02d}-main.pdf'
        assert digest(preview) == row['a_preview_pdf_sha256']
        assert digest(pdf_a) == row['a_published_pdf_sha256']
        assert digest(pdf_b) == row['b_complete_pdf_sha256']
        marker = f'Selected page two EDITED{i} text A B a. Ref 1.'
        for pdf, count, page in ((preview,1,1),(pdf_a,3,2),(pdf_b,3,2)):
            assert info(pdf) == count
            txt = page_text(pdf,page)
            assert marker in txt and 'Page one text' not in txt and 'Page three text' not in txt
            if count == 3:
                assert 'Page one text A B a.' in page_text(pdf,1)
                assert 'Page three text. No preview.' in page_text(pdf,3)
        if i==1:
            assert (RP/'PREDECLARED.txt').stat().st_mtime_ns < preview.stat().st_mtime_ns
        print('Pair',i,'P6/CAS/PNG + PDFs exact; RGBA',sha(clean_rgba),'strict RGB page digests',*strict(pdf_a,pdf_b))
    assert len(bitmaps) == 9
    for arm in 'ab':
        live = RP/f'run-{arm}'
        assert (live/'main.tex').read_bytes() == source(9)
        assert (live/'main.pdf').read_bytes() == (pdf_a if arm=='a' else pdf_b).read_bytes()
        for file, data in inputs.items():
            if file != 'main.tex':
                assert (live/file).read_bytes() == data
    assert preview.read_bytes() == (PRIOR/'preview-b/pair-09-b.pdf').read_bytes()
    assert rgba[0] in [(Path(rr['rgba_cas_path'])).read_bytes() for rr in tsv(PRIOR/'content-address.tsv')[-1:]]
    november = 'docs/trial/edited-page-preview-latency-2026-11-18/primary'
    assert preview.read_bytes() == git('show',f'{COMMIT}:{november}/preview/preview-9.pdf')
    with Image.open(BytesIO(git('show',f'{COMMIT}:{november}/render/preview-9.png'))) as im:
        assert rgba[0] == im.convert('RGBA').tobytes()
    print('November committed pair 9 actual preview PDF and decoded RGBA match byte-for-byte')
    print('All 20 full inventory records reconciled against corresponding actual bytes or exact reconstructed prior edit source; final live publications and previous raster pair 9 matched')

pins = kv(PACKET/'SOURCE-PINS.txt')
packet_manifest = manifest(PACKET, PACKET/'MANIFEST.sha256', ('MANIFEST.sha256',))
raw_manifest = manifest(R, PACKET/'RAW-MANIFEST.sha256')
both = set(packet_manifest) & set(raw_manifest)
assert all(packet_manifest[name] == raw_manifest[name] for name in both)
ignored_commit = git('diff','--name-only',COMMIT+'^',COMMIT).decode().splitlines()
assert len(ignored_commit) == 28
assert all((ROOT/n).exists() and n.endswith(('.log','.aux')) for n in ignored_commit)
assert set(git('check-ignore','--no-index',*ignored_commit).decode().splitlines()) == set(ignored_commit)
assert not any(n.endswith(('.pdf','.ppm','.png')) for n in packet_manifest)
print('Manifests',len(packet_manifest),'packaged,',len(raw_manifest),'raw,',len(both),'byte-identical overlap;',len(ignored_commit),'restored ignored receipts confirmed in fresh archive')
config_and_process()
rows = timing()
check_content(rows)
