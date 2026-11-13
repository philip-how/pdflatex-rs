"""One fresh locked replay capturing intermediate auxiliary bytes, no rebuild."""
import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DRIVER = ROOT / 'docs/trial/corpus-stage6-native-pilot-2026-11-13/run_native_pilot.py'
spec = importlib.util.spec_from_file_location('stage6_aux_proof', DRIVER)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
m.BINARY = Path('/home/philip/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm')
m.BINARY_SHA256 = 'caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9'
m.BINARY_BYTES = 64310136
m.TESTED_SOURCE = m.TESTED_SOURCE_FULL = '520826cf4a3eb9a7ce492254ced3c2ae426aef4e'
m.ENGINE_MERGE = m.START_HEAD = '5b8d6b4ca1b30d4506222410cf4e9c63fe5732d7'
m.ENGINE = [str(m.BINARY), f'-fmt={m.FORMAT}', '-no-shell-escape',
            '-interaction=nonstopmode', '{main}']
sys.argv = [str(DRIVER), '--output',
            '/home/philip/.cache/latex-rs-build-tmp/linebreak-05280-aux-proof-2026-11-13',
            '--ids', 'arxiv-2301.05280', '--timeout', '120']
raise SystemExit(m.main())
