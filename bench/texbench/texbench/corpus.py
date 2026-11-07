"""Versioned source acquisition with a reviewed, content-addressed lock file."""

from __future__ import annotations

import gzip
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import tarfile
import tempfile
import time
import urllib.request


ROOT = Path(__file__).resolve().parent.parent
MAX_ARCHIVE = 100 * 1024 * 1024
MAX_EXPANDED = 512 * 1024 * 1024


class CorpusError(RuntimeError):
    pass


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def tree_digest(root: Path) -> str:
    """Hash names and contents (including locally modified style/figure files)."""
    h = hashlib.sha256()
    for path in sorted(root.rglob("*")):
        if path.is_symlink():
            raise CorpusError(f"Symlink in source tree: {path}")
        if path.is_file():
            name = path.relative_to(root).as_posix().encode()
            content = path.read_bytes()
            h.update(len(name).to_bytes(8, "big") + name)
            h.update(len(content).to_bytes(8, "big") + content)
    return h.hexdigest()


def extract_source(data: bytes, destination: Path) -> None:
    """Handle tar, gzipped single TeX, and plain TeX; never extract links/devices."""
    try:
        archive = tarfile.open(fileobj=io.BytesIO(data), mode="r:*")
    except tarfile.ReadError:
        if data.startswith(b"\x1f\x8b"):
            with gzip.GzipFile(fileobj=io.BytesIO(data)) as compressed:
                data = compressed.read(MAX_EXPANDED + 1)
        if len(data) > MAX_EXPANDED or b"\\document" not in data or b"\x00" in data:
            raise CorpusError("Response is not a supported TeX source archive")
        destination.mkdir(parents=True, exist_ok=True)
        (destination / "main.tex").write_bytes(data)
        return
    with archive:
        members = []
        total = 0
        seen = set()
        for entry in archive:
            members.append(entry)
            if len(members) > 20_000:
                raise CorpusError("Too many archive entries")
            name = PurePosixPath(entry.name)
            if name.is_absolute() or ".." in name.parts or "\\" in entry.name:
                raise CorpusError(f"Unsafe archive path: {entry.name}")
            if not (entry.isfile() or entry.isdir()):
                raise CorpusError(f"Unsupported archive entry: {entry.name}")
            if name in seen and entry.isfile():
                raise CorpusError(f"Duplicate archive entry: {entry.name}")
            seen.add(name)
            total += entry.size
            if total > MAX_EXPANDED:
                raise CorpusError("Expanded source exceeds size limit")
        destination.mkdir(parents=True, exist_ok=True)
        for entry in members:
            target = destination / entry.name
            if entry.isdir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                with archive.extractfile(entry) as source, target.open("wb") as out:
                    shutil.copyfileobj(source, out)


def find_main(root: Path) -> str:
    candidates = []
    for path in sorted(root.rglob("*.tex")):
        text = path.read_text(errors="replace")
        text = re.sub(r"(?m)(?<!\\)%.*$", "", text)
        if re.search(r"\\document(?:class|style)\b", text) and "\\begin{document}" in text:
            candidates.append(path.relative_to(root).as_posix())
    if len(candidates) != 1:
        raise CorpusError(f"Expected one main TeX file, found {candidates}; set main in manifest")
    return candidates[0]


def read_manifest(path: Path) -> list[dict]:
    data = json.loads(path.read_text())
    if data.get("schema_version") != 1:
        raise CorpusError("Unsupported corpus schema")
    papers = data["papers"]
    ids = [p["id"] for p in papers]
    if not papers or len(ids) != len(set(ids)) or any(not re.fullmatch(r"[a-z0-9-]+", x) for x in ids):
        raise CorpusError("Corpus must have unique, safe, nonempty IDs")
    for paper in papers:
        if not re.fullmatch(r"(?:[a-z-]+/\d{7}|\d{4}\.\d{4,5})v[1-9]\d*", paper["arxiv"]):
            raise CorpusError(f"Pin an explicit arXiv version: {paper['id']}")
        if "main" in paper:
            main = PurePosixPath(paper["main"])
            if main.is_absolute() or ".." in main.parts or "\\" in paper["main"]:
                raise CorpusError(f"Unsafe main source path: {paper['main']}")
    return papers


def fetch(papers: list[dict], cache: Path, lock_path: Path, *, update_lock: bool = False) -> dict:
    lock = json.loads(lock_path.read_text()) if lock_path.exists() else {"schema_version": 1, "papers": {}}
    for index, paper in enumerate(papers):
        key = paper["id"]
        old = lock["papers"].get(key)
        if not update_lock and (not old or old["arxiv"] != paper["arxiv"]):
            raise CorpusError(f"{key}: no matching source lock; use fetch --update-lock and review it")
        url = f"https://arxiv.org/src/{paper['arxiv']}"
        archive_path = cache / "downloads" / f"{key}.source"
        archive_path.parent.mkdir(parents=True, exist_ok=True)
        if archive_path.exists():
            data = archive_path.read_bytes()
        else:
            if index:
                time.sleep(3)  # Be a polite client; no parallel arXiv requests.
            request = urllib.request.Request(url, headers={"User-Agent": "texbench/0.1 (LaTeX compatibility research)"})
            with urllib.request.urlopen(request, timeout=90) as response:
                data = response.read(MAX_ARCHIVE + 1)
            if len(data) > MAX_ARCHIVE:
                raise CorpusError(f"{key}: source archive exceeds size limit")
        sha = digest(data)
        if not update_lock and sha != old["sha256"]:
            raise CorpusError(f"{key}: source SHA-256 mismatch: expected {old['sha256']}, got {sha}")
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            extract_source(data, source)
            main = paper.get("main") or find_main(source)
            if not (source / main).is_file():
                raise CorpusError(f"{key}: main file missing: {main}")
            tree_sha = tree_digest(source)
            entry = {"arxiv": paper["arxiv"], "url": url, "sha256": sha, "tree_sha256": tree_sha, "main": main}
            if not update_lock and entry != old:
                raise CorpusError(f"{key}: extraction/manifest differs from lock")
            target = cache / "sources" / key
            target.parent.mkdir(parents=True, exist_ok=True)
            if target.exists():
                shutil.rmtree(target)
            shutil.copytree(source, target)
        archive_path.write_bytes(data)
        lock["papers"][key] = entry
        print(f"{key}: {main} sha256={sha}", flush=True)
    if update_lock:
        lock_path.parent.mkdir(parents=True, exist_ok=True)
        lock_path.write_text(json.dumps(lock, indent=2, sort_keys=True) + "\n")
    return lock
