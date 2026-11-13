import glob, hashlib, re, sys

C1=52845; C2=22719; EEXEC=55665; CHAR=4330

def pfb_parts(path):
    b=open(path,'rb').read(); i=0; clear=bytearray(); enc=bytearray()
    while i+6<=len(b):
        assert b[i]==0x80, (path,i)
        kind=b[i+1]; n=int.from_bytes(b[i+2:i+6],'little'); i+=6
        chunk=b[i:i+n]; i+=n
        if kind==1 and not clear: clear+=chunk
        elif kind==2: enc+=chunk
    return bytes(clear), bytes(enc)

def dec(data, seed=EEXEC):
    cr=seed; out=bytearray()
    for c in data:
        p=c ^ (cr>>8)
        cr=((c+cr)*C1+C2)&0xffff
        out.append(p)
    return bytes(out)

def find_entry(private, glyph):
    # decrypted eexec stream; headers are ASCII
    m=re.search(rb'/'+re.escape(glyph.encode())+rb'\s+(\d+)\s+(RD|-\|)\s', private)
    if not m:
        return None
    n=int(m.group(1)); start=m.end()
    return m, n, start, private[start:start+n]

fonts={
 'xyatip10':('d124','/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/xypic/xyatip10.pfb'),
 'xybsql10':('d124','/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/xypic/xybsql10.pfb'),
 'xybtip10':('d124','/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/xypic/xybtip10.pfb'),
 'xydash10':('a116','/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/xypic/xydash10.pfb'),
 'sfti1200':('divorced','/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/cm-super/sfti1200.pfb'),
}
for name,(glyph,path) in fonts.items():
    clear,enc=pfb_parts(path)
    private=dec(enc)[4:]
    m=re.search(rb'/lenIV\s+(-?\d+)\s+def', private)
    leniv=int(m.group(1)) if m else 4
    r=find_entry(private,glyph)
    print('==',name,glyph,'pfb-sha',hashlib.sha256(open(path,'rb').read()).hexdigest(),'lenIV',leniv)
    if not r:
        print('  NOT FOUND'); continue
    m,n,start,data=r
    print('  header:',m.group(0).decode('latin1'))
    print('  first 12 encrypted internals:',data[:12].hex(' '))
    plain=dec(data,CHAR)
    print('  first 12 decrypted internals:',plain[:12].hex(' '))
    print('  first data byte:',hex(data[0]) if data else 'EMPTY')
    print('  post-data 12 bytes:',private[start+n:start+n+12])
    # count whitespace-leading entries in this font
    cnt=0; samples=[]
    for em in re.finditer(rb'/([A-Za-z0-9_.]+)\s+(\d+)\s+(RD|-\|) (\S)', private):
        if em.group(4) in b' \t\r\n':
            cnt+=1
    print('  entries whose first data byte is whitespace:', cnt)
