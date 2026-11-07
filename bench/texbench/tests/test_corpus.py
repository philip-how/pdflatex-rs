import gzip
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from texbench.corpus import ROOT, CorpusError, digest, extract_source, fetch, find_main, read_manifest, tree_digest


TEX = b"\\documentclass{article}\n\\begin{document}Hello\\end{document}\n"


class CorpusTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def archive(self, entries):
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w:gz") as archive:
            for name, kind, content in entries:
                info = tarfile.TarInfo(name)
                info.type = kind
                if kind == tarfile.SYMTYPE:
                    info.linkname = "/tmp/escape"
                else:
                    info.size = len(content)
                archive.addfile(info, io.BytesIO(content))
        return data.getvalue()

    def test_tar_and_single_file_formats(self):
        for index, data in enumerate([TEX, gzip.compress(TEX), self.archive([("paper.tex", tarfile.REGTYPE, TEX)])]):
            destination = self.root / str(index)
            extract_source(data, destination)
            self.assertEqual((destination / find_main(destination)).read_bytes(), TEX)

    def test_html_and_pdf_are_not_sources(self):
        for data in [b"<html>Unavailable</html>", b"%PDF-1.7\x00\\document"]:
            with self.assertRaises(CorpusError):
                extract_source(data, self.root / "source")

    def test_reject_path_traversal_absolute_links_devices_duplicates(self):
        for entries in [[("../escaped", tarfile.REGTYPE, TEX)],
                        [("/escaped", tarfile.REGTYPE, TEX)],
                        [("x\\escaped", tarfile.REGTYPE, TEX)],
                        [("link", tarfile.SYMTYPE, b"")],
                        [("device", tarfile.CHRTYPE, b"")],
                        [("a", tarfile.REGTYPE, TEX), ("a", tarfile.REGTYPE, TEX)]]:
            with self.assertRaises(CorpusError):
                extract_source(self.archive(entries), self.root / "source")

    def test_ambiguous_main_fails(self):
        (self.root / "a.tex").write_bytes(TEX)
        (self.root / "b.tex").write_bytes(TEX)
        with self.assertRaisesRegex(CorpusError, "Expected one"):
            find_main(self.root)

    def test_main_detection_ignores_comments(self):
        (self.root / "a.tex").write_bytes(TEX)
        (self.root / "b.tex").write_bytes(b"%\\documentclass{article}\n%\\begin{document}")
        self.assertEqual(find_main(self.root), "a.tex")

    def test_tree_hash_detects_figure_changes_and_renames(self):
        file = self.root / "figure.pdf"
        file.write_bytes(b"one")
        first = tree_digest(self.root)
        file.write_bytes(b"two")
        second = tree_digest(self.root)
        self.assertNotEqual(first, second)
        file.rename(self.root / "renamed.pdf")
        self.assertNotEqual(second, tree_digest(self.root))

    def test_tree_hash_rejects_symlinks(self):
        (self.root / "link").symlink_to("/tmp")
        with self.assertRaises(CorpusError):
            tree_digest(self.root)

    def test_fetch_requires_lock_and_rejects_corruption(self):
        paper = {"id": "sample", "arxiv": "1234.5678v1"}
        cache, lock = self.root / "cache", self.root / "lock.json"
        with self.assertRaisesRegex(CorpusError, "no matching source lock"):
            fetch([paper], cache, lock)
        download = cache / "downloads/sample.source"
        download.parent.mkdir(parents=True)
        download.write_bytes(TEX)
        fetch([paper], cache, lock, update_lock=True)
        fetch([paper], cache, lock)
        download.write_bytes(TEX + b"%changed")
        with self.assertRaisesRegex(CorpusError, "SHA-256 mismatch"):
            fetch([paper], cache, lock)

    def test_reject_unversioned_and_duplicate_manifest_entries(self):
        path = self.root / "manifest.json"
        for papers in [[{"id": "sample", "arxiv": "1234.5678"}],
                       [{"id": "sample", "arxiv": "1234.5678v1"}] * 2]:
            path.write_text(json.dumps({"schema_version": 1, "papers": papers}))
            with self.assertRaises(CorpusError):
                read_manifest(path)

    def test_size_limits(self):
        with patch("texbench.corpus.MAX_EXPANDED", 3):
            for data in [gzip.compress(TEX), self.archive([("x.tex", tarfile.REGTYPE, TEX)])]:
                with self.assertRaises(CorpusError):
                    extract_source(data, self.root / "source")

    def test_compile_fix_edits_match_the_pinned_sources(self):
        sources = ROOT / ".cache/sources"
        if not sources.is_dir():
            self.skipTest("vendored corpus sources are not present")
        specs = json.loads((ROOT / "corpus/compile-fixes.json").read_text())["papers"]
        for case_id, spec in specs.items():
            source = sources / case_id
            if not source.is_dir():
                self.skipTest(f"pinned source for {case_id} is not present")
            for edit in spec.get("edits", []):
                text = (source / edit["file"]).read_text()
                self.assertEqual(text.count(edit["before"]), 1,
                                 f"{case_id}: compile fix for {edit['file']} must match exactly once")


if __name__ == "__main__":
    unittest.main()
