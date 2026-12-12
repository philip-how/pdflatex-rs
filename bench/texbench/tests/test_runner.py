from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

from texbench.build import BuildError, REFERENCE, build, command, execute
from texbench.cli import main
from texbench.corpus import ROOT
from texbench.prepare import prepare
from texbench.report import summary, write_reports
from texbench.runner import load_cases, resolve_candidate, run


class RunnerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def test_empty_suite_and_unknown_selection_rejected(self):
        with self.assertRaises(ValueError):
            summary([])
        with self.assertRaisesRegex(ValueError, "Unknown"):
            load_cases("smoke", self.root, ["typo"])

    def test_every_nonpass_counts_and_no_rounding_to_100(self):
        cases = [{"status": status} for status in ["passed", "different", "not_run", "source_error", "candidate_error"]]
        result = summary(cases)
        self.assertEqual(result["pass_percent"], "20.0000")
        self.assertFalse(result["perfect"])
        many = [{"status": "passed"}] * 10000 + [{"status": "not_run"}]
        self.assertLess(float(summary(many)["pass_percent"]), 100)

    def test_argv_preserves_spaces_braces_and_shell_metacharacters(self):
        result = command(["engine", "{main}", "{pdf}", "{jobname}", "{work}", "$(touch bad)", r"\def{x}"],
                         "dir/my paper.tex", Path("/tmp/work space"))
        self.assertEqual(result, ["engine", "dir/my paper.tex", "my paper.pdf", "my paper", "/tmp/work space", "$(touch bad)", r"\def{x}"])

    def test_execution_failure_contains_actual_error_and_log(self):
        with self.assertRaises(BuildError) as caught:
            execute([sys.executable, "-c", "print('unknown control sequence at math.tex:42'); raise SystemExit(7)"],
                    self.root, self.root / "log.txt", 5)
        self.assertIn("math.tex:42", str(caught.exception))
        self.assertIn("exited 7", str(caught.exception))
        self.assertTrue(caught.exception.log)

    def test_timeout_is_failure(self):
        with self.assertRaisesRegex(BuildError, "Timed out"):
            execute([sys.executable, "-c", "import time; time.sleep(20)"], self.root, self.root / "log.txt", 0.05)

    def test_success_without_pdf_is_failure(self):
        with self.assertRaisesRegex(BuildError, "no PDF"):
            build([sys.executable, "-c", "pass"], "main.tex", self.root)

    def test_stale_pdf_not_reused(self):
        (self.root / "main.pdf").write_bytes(b"stale")
        with self.assertRaisesRegex(BuildError, "no PDF"):
            build([sys.executable, "-c", "pass"], "main.tex", self.root)

    def test_nonconverging_aux_files_fail(self):
        code = "from pathlib import Path; import time; Path('main.pdf').write_bytes(b'pdf'); Path('main.aux').write_text(str(time.time_ns()))"
        with self.assertRaisesRegex(BuildError, "did not converge"):
            build([sys.executable, "-c", code], "main.tex", self.root, max_passes=3)

    def test_success_with_undefined_reference_fails(self):
        code = "from pathlib import Path; Path('main.pdf').write_bytes(b'pdf'); print('LaTeX Warning: There were undefined references.')"
        with self.assertRaisesRegex(BuildError, "Unresolved references"):
            build([sys.executable, "-c", code], "main.tex", self.root)

    def test_forced_pass_count_runs_exactly_that_many_times_without_convergence(self):
        code = ("from pathlib import Path; import time; Path('main.pdf').write_bytes(b'pdf'); "
                "Path('main.aux').write_text(str(time.time_ns()))")
        info = build([sys.executable, "-c", code], "main.tex", self.root, passes=4)
        self.assertEqual(info["passes"], 4)
        self.assertFalse(info["converged"])
        self.assertEqual(len(info["snapshots"]), 4)

    def test_external_outputs_are_installed_at_the_right_pass(self):
        # The replay build must see the reference's .bbl before pass 2.
        code = ("from pathlib import Path; Path('main.pdf').write_bytes(b'pdf'); "
                "p=Path('main.pass'); n=int(p.read_text())+1 if p.exists() else 1; p.write_text(str(n)); "
                "assert n == 1 or Path('main.bbl').read_text() == 'REFERENCE BBL'")
        info = build([sys.executable, "-c", code], "main.tex", self.root, passes=2,
                     external={1: {"main.bbl": b"REFERENCE BBL"}}, run_tools=False)
        self.assertEqual(info["passes"], 2)
        self.assertEqual((self.root / "main.bbl").read_text(), "REFERENCE BBL")

    def test_missing_sources_fail_per_case(self):
        cases = load_cases("papers", self.root / "cache", ["attention", "resnet"])
        with redirect_stdout(io.StringIO()):
            report = run(cases, ["never-run"], self.root / "out")
        self.assertEqual(report["summary"]["total"], 2)
        self.assertEqual(report["summary"]["passed"], 0)
        self.assertTrue(all(c["status"] == "source_error" for c in report["cases"]))
        self.assertTrue(report["complete"])
        self.assertFalse((self.root / "out/INCOMPLETE").exists())

    def test_missing_vm_candidate_fails_cleanly(self):
        cases = load_cases("smoke", self.root, ["text"])
        with patch("texbench.runner.repo_root", return_value=self.root), redirect_stdout(io.StringIO()):
            report = run(cases, None, self.root / "vm", candidate="vm")
        self.assertEqual(report["cases"][0]["status"], "candidate_error")
        self.assertIn("candidate missing", report["cases"][0]["error"])
        self.assertTrue(report["complete"])

    def test_vm_format_uses_schema34_cache_and_honors_overrides(self):
        binary = self.root / "target/release/pdflatex-rs"
        binary.parent.mkdir(parents=True)
        binary.touch()
        cached = self.root / ".cache/latex-rs-build-tmp/schema34/pdflatex.lfmt"
        cached.parent.mkdir(parents=True)
        cached.touch()
        override = self.root / "override.lfmt"
        override.touch()
        explicit = self.root / "explicit.lfmt"
        explicit.touch()

        with patch("texbench.runner.repo_root", return_value=self.root), \
             patch("texbench.runner.Path.home", return_value=self.root), \
             patch.dict("os.environ", {"LRS_REAL_FORMAT": ""}):
            self.assertIn(f"-fmt={cached}", resolve_candidate("vm")[0])
            with patch.dict("os.environ", {"LRS_REAL_FORMAT": str(override)}):
                self.assertIn(f"-fmt={override}", resolve_candidate("vm")[0])
                self.assertIn(f"-fmt={explicit}", resolve_candidate("vm", format_path=explicit)[0])

    def test_partial_report_marks_unrun_cases_as_failures(self):
        report = {"complete": False, "cases": [{"id": "a", "status": "passed"}, {"id": "b", "status": "not_run"}]}
        write_reports(report, self.root)
        self.assertEqual(report["summary"]["pass_percent"], "50.0000")
        suite = ET.parse(self.root / "junit.xml").getroot()
        self.assertEqual(suite.attrib["failures"], "1")

    def test_html_escapes_engine_errors(self):
        report = {"cases": [{"id": "sample", "status": "candidate_error", "error": "<script>alert('bad')</script>"}]}
        write_reports(report, self.root)
        html = (self.root / "report.html").read_text()
        self.assertNotIn("<script>", html)
        self.assertIn("&lt;script&gt;", html)

    def test_unmodified_variant_does_not_apply_preparation_edits(self):
        source = self.root / "source"
        source.mkdir()
        (source / "main.tex").write_text("\\documentclass{article}\n\\begin{document}x\\end{document}")
        info = prepare({"id": "attention", "main": "main.tex", "source": source},
                       self.root / "prepared", timeout=5)
        self.assertEqual(info["variant"], "unmodified")
        self.assertEqual(info["compile_fixes"], [])
        self.assertFalse(info["latin_modern_injected"])
        (source / "adversarial.tex").write_text("unexpected upstream content")
        with self.assertRaisesRegex(Exception, "exactly once"):
            prepare({"id": "gan", "main": "main.tex", "source": source},
                    self.root / "prepared2", timeout=5, variant="prepared")

    def test_unmodified_compile_fix_is_applied_and_labelled(self):
        source = self.root / "source"
        source.mkdir()
        before = "\\newcommand{\\theHalgorithm}{\\arabic{algorithm}}\n"
        (source / "adversarial.tex").write_text(before)
        (source / "main.tex").write_text("\\documentclass{article}\n\\begin{document}x\\end{document}")
        info = prepare({"id": "gan", "main": "main.tex", "source": source},
                       self.root / "fixed", timeout=5)
        self.assertEqual(info["variant"], "unmodified+compile-fix")
        self.assertFalse(info["latin_modern_injected"])
        self.assertEqual([fix["file"] for fix in info["compile_fixes"]], ["adversarial.tex"])
        self.assertEqual((self.root / "fixed/adversarial.tex").read_text(),
                         before.replace("\\newcommand", "\\providecommand"))
        # The pristine corpus tree is never modified; the copy is.
        self.assertEqual((source / "adversarial.tex").read_text(), before)

    def test_compile_fix_requires_exactly_one_match(self):
        source = self.root / "source"
        source.mkdir()
        (source / "adversarial.tex").write_text("no matching command")
        (source / "main.tex").write_text("\\documentclass{article}\n\\begin{document}x\\end{document}")
        with self.assertRaisesRegex(Exception, "compile fix did not match exactly once"):
            prepare({"id": "gan", "main": "main.tex", "source": source},
                    self.root / "fixed", timeout=5)

    def test_higgs_compile_fix_removes_grouped_graphicx_and_stages_eps(self):
        source = self.root / "source"
        source.mkdir()
        (source / "preprintcover.sty").write_text("header\n\t\\RequirePackage{graphicx}\nfooter\n")
        (source / "AC_atlaslogo.eps").write_bytes(b"%!PS-Adobe-3.0 EPSF-3.0\n")
        (source / "main.tex").write_text("\\documentclass{article}\n\\begin{document}x\\end{document}")

        def fake_execute(argv, cwd, log, timeout):
            self.assertEqual(argv[0], "epstopdf")
            Path(argv[1].removeprefix("--outfile=")).write_bytes(b"%PDF-1.4\n")

        with patch("texbench.prepare.execute", side_effect=fake_execute):
            info = prepare({"id": "higgs", "main": "main.tex", "source": source},
                           self.root / "fixed", timeout=5)
        self.assertEqual(info["variant"], "unmodified+compile-fix")
        self.assertEqual(info["converted_eps"], ["AC_atlaslogo.eps"])
        self.assertNotIn("RequirePackage", (self.root / "fixed/preprintcover.sty").read_text())
        self.assertTrue((self.root / "fixed/AC_atlaslogo.pdf").is_file())
        self.assertTrue((self.root / "fixed/AC_atlaslogo-eps-converted-to.pdf").is_file())

    def test_prepared_variant_injects_lmodern_and_is_labelled(self):
        source = self.root / "source"
        source.mkdir()
        (source / "main.tex").write_text("\\documentclass{article}\n\\begin{document}x\\end{document}")
        info = prepare({"id": "sample", "main": "main.tex", "source": source},
                       self.root / "prepared", timeout=5, variant="prepared")
        self.assertEqual(info["variant"], "prepared")
        self.assertTrue(info["latin_modern_injected"])
        self.assertIn("\\usepackage{lmodern}", (self.root / "prepared/main.tex").read_text())

    def test_cli_configuration_errors_and_exit_codes(self):
        with redirect_stdout(io.StringIO()):
            self.assertEqual(main(["run", "--engine", '["none"]', "--suite", "smoke", "--cases", "bad",
                                   "--output", str(self.root / "out")]), 2)
            self.assertEqual(main(["run", "--engine", '["none"]', "--dpi", "0",
                                   "--output", str(self.root / "out")]), 2)
            self.assertEqual(main(["run", "--engine", '["none"]', "--max-passes", "9",
                                   "--output", str(self.root / "out")]), 2)

    def test_existing_output_preserved(self):
        output = self.root / "existing"
        output.mkdir()
        (output / "keep").write_text("evidence")
        with self.assertRaisesRegex(ValueError, "already exists"):
            run(load_cases("smoke", self.root, ["text"]), ["none"], output)
        self.assertEqual((output / "keep").read_text(), "evidence")

    def test_output_inside_source_rejected_before_creation(self):
        cases = load_cases("smoke", self.root, ["text"])
        with self.assertRaisesRegex(ValueError, "inside a source"):
            run(cases, ["none"], ROOT / "fixtures/nested-output")
        self.assertFalse((ROOT / "fixtures/nested-output").exists())

    @unittest.skipUnless(shutil.which("pdflatex") and shutil.which("bibtex"), "TeX Live required for integration")
    def test_end_to_end_calibration_bibtex_and_auxiliary_comparison(self):
        cases = load_cases("smoke", self.root, ["bibliography"])
        with redirect_stdout(io.StringIO()):
            good = run(cases, REFERENCE, self.root / "good", dpi=72)
            bad = run(cases, [sys.executable, "-c", "raise SystemExit(17)"],
                      self.root / "bad", dpi=72)
        case = good["cases"][0]
        self.assertEqual(case["status"], "passed", case.get("error"))
        self.assertTrue(case["comparison"]["target_passed"])
        self.assertTrue(case["auxiliary"]["passed"])
        self.assertEqual(case["reference"]["passes"], case["candidate"]["passes"])
        self.assertFalse(bad["summary"]["perfect"])
        self.assertEqual(bad["cases"][0]["status"], "candidate_error")
        self.assertTrue((self.root / "bad/bibliography/candidate/engine-pass-1.txt").exists())

    @unittest.skipUnless(shutil.which("pdflatex") and shutil.which("synctex"), "TeX Live required for integration")
    def test_real_displacement_reports_source_and_artifacts(self):
        cases = load_cases("smoke", self.root, ["math"])
        with redirect_stdout(io.StringIO()):
            report = run(cases, [sys.executable, str(ROOT / "tests/helpers/shift_engine.py"), "{main}"],
                         self.root / "shift", dpi=72)
        result = report["cases"][0]
        self.assertEqual(result["status"], "different", result.get("error"))
        page = result["comparison"]["pages"][0]
        self.assertIn("glyph_position", page["counts"])
        self.assertTrue(page["source_locations"])
        self.assertEqual(page["source_locations"][0]["file"], "math.tex")
        self.assertGreater(page["source_locations"][0]["line"], 0)
        self.assertTrue((self.root / "shift/math/diff/page-0001/difference.png").exists())


if __name__ == "__main__":
    unittest.main()
