import fitz, hashlib, os
base = "/var/tmp/hyperref-canonical-role-2026-11-15/green-evidence/loaded-two-output-hyperref/evidence"
out = []
for passno in (1, 2):
    out.append(f"===== PASS {passno} =====")
    variants = [f"pass{passno}-native", f"pass{passno}-full-load-resume", f"pass{passno}-prepared-resume"]
    hashes = {}
    for v in variants:
        path = os.path.join(base, v, "article.pdf")
        data = open(path, "rb").read()
        h = hashlib.sha256(data).hexdigest()
        hashes[v] = h
        doc = fitz.open(path)
        toc = doc.get_toc(simple=False)
        names = doc.resolve_names()
        text = doc[0].get_text()
        links = []
        for pno in range(doc.page_count):
            for link in doc[pno].get_links():
                kind = link.get("kind")
                if kind == fitz.LINK_URI:
                    links.append(("URI", link.get("uri")))
                elif kind == fitz.LINK_NAMED:
                    links.append(("GoTo/named", link.get("nameddest"), link.get("page"), str(link.get("to"))))
                elif kind == fitz.LINK_GOTO:
                    links.append(("GoTo/page", link.get("page"), str(link.get("to"))))
        out.append(f"-- {v} --")
        out.append(f"pdf_sha256={h} bytes={len(data)} pages={doc.page_count}")
        out.append(f"outline_entries={len(toc)}")
        for entry in toc:
            level, title, dest = entry[0], entry[1], entry[2]
            extra = entry[3] if len(entry) > 3 else {}
            out.append(f"  h={level} title={title!r} dest={dest!r} nameddest={extra.get('nameddest')!r} page={extra.get('page')!r} to={extra.get('to')!r} collapse={extra.get('collapse')!r}")
        out.append(f"named_destinations={sorted(names.keys())}")
        out.append(f"links={links}")
        assert doc.page_count == 1
        if passno == 1:
            assert len(toc) == 0, "pass1 outline not empty"
            assert "section.1" in names and "subsection.1.1" in names
            assert any(k == "URI" for k, *_ in links)
        else:
            assert len(toc) == 2, f"pass2 outline entries {len(toc)}"
            titles = [e[1] for e in toc]
            assert titles[0] == "First section" and titles[1] == "First subsection", titles
            assert "section.1" in names and "subsection.1.1" in names
            assert any(k == "URI" for k, *_ in links)
            assert any(k == "GoTo/named" for k, *_ in links)
            assert "Section 1.1" in text, "resolved reference text missing"
            assert "1.1" in text
        out.append(f"text_snippet={text[:240]!r}")
        doc.close()
    assert len(set(hashes.values())) == 1, f"pass {passno} variants not byte-equal: {hashes}"
    out.append(f"all_variants_byte_equal=true sha256={next(iter(hashes.values()))}")
print("\n".join(out))
