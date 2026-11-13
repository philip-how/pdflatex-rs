import hashlib, re, sys
import fitz

def untag(name):
    return re.sub(r"^[A-Z]{6}\+", "", name)

path=sys.argv[1]
doc=fitz.open(path)
programs={}; descriptors=[]; fonts=[]
for xref in range(1, doc.xref_length()):
    body=doc.xref_object(xref)
    if "/Type /FontDescriptor" in body:
        name=re.search(r"/FontName /([^\s/]+)", body)
        fontfile=re.search(r"/FontFile\s+(\d+)\s+0\s+R", body)
        bbox=re.search(r"/FontBBox \[([^\]]+)\]", body)
        ffid=int(fontfile.group(1)) if fontfile else None
        if ffid is not None:
            data=doc.xref_stream(ffid)
            pname=re.search(rb"/FontName /([^\s/]+)", data)
            programs[ffid]=(len(data), hashlib.sha256(data).hexdigest(), untag(pname.group(1).decode()) if pname else "")
        charset=re.search(r"/CharSet \(([^)]*)\)", body)
        descriptors.append((xref, untag(name.group(1)) if name else "", ffid,
                            ",".join(bbox.group(1).split()) if bbox else "",
                            int("/CharSet" in body), charset.group(1) if charset else ""))
    elif "/Type /FontDescriptor" not in body and re.search(r"/Type /Font\b", body):
        base=re.search(r"/BaseFont /([^\s/]+)", body)
        desc=re.search(r"/FontDescriptor (\d+) 0 R", body)
        widths=re.search(r"/Widths (\d+) 0 R", body)
        encoding=re.search(r"/Encoding (\d+) 0 R", body)
        tounicode=re.search(r"/ToUnicode (\d+) 0 R", body)
        fonts.append((xref, untag(base.group(1)) if base else "",
                      int(desc.group(1)) if desc else -1,
                      int(widths.group(1)) if widths else -1,
                      int(encoding.group(1)) if encoding else -1,
                      int(tounicode.group(1)) if tounicode else -1))
print("file", path, "sha256", hashlib.sha256(open(path,'rb').read()).hexdigest())
for xref, name, ffid, bbox, charset, charsettext in descriptors:
    print(f"descriptor {xref} name={name} fontfile={ffid} bbox={bbox} charset={charset} charsettext={charsettext}")
for ffid, (size, digest, name) in sorted(programs.items()):
    print(f"program {ffid} bytes={size} sha={digest} name={name}")
for xref, base, desc, widths, encoding, tounicode in fonts:
    print(f"font {xref} base={base} descriptor={desc} widths={widths} encoding={encoding} tounicode={tounicode}")
