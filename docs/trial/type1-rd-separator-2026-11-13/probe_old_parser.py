import glob, re
C1=52845; C2=22719; EEXEC=55665; CHAR=4330
def dec(data, seed=EEXEC):
    cr=seed; out=bytearray()
    for c in data:
        out.append(c ^ (cr>>8)); cr=((c+cr)*C1+C2)&0xffff
    return bytes(out)
def pfb(path):
    b=open(path,'rb').read(); i=0; clear=bytearray(); enc=bytearray()
    while i+6<=len(b):
        kind=b[i+1]; n=int.from_bytes(b[i+2:i+6],'little'); i+=6
        c=b[i:i+n]; i+=n
        if kind==1 and not clear: clear+=c
        elif kind==2: enc+=c
    return bytes(clear),bytes(enc)
fonts={'xyatip10':'d124','xybsql10':'d124','xybtip10':'d124','xydash10':'a116','sfti1200':'divorced'}
for name,glyph in fonts.items():
    p=glob.glob('/home/philip/.TinyTeX/texmf-dist/fonts/type1/**/'+name+'.pfb',recursive=True)[0]
    private=dec(pfb(p)[1])[4:]
    m=re.search(rb'/'+glyph.encode()+rb' (\d+) (RD|-\|) ',private)
    n=int(m.group(1)); sep=m.end()
    correct=private[sep:sep+n]
    # old Rust behaviour: after token, skip every space byte, then copy n bytes
    old_start=sep
    while private[old_start:old_start+1]==b' ': old_start+=1
    old=private[old_start:old_start+n]
    print(name,glyph,'correct_first_decrypted',dec(correct,CHAR)[:10].hex(' '))
    print('   old_start_offset',old_start-sep,'old_first_decrypted',dec(old,CHAR)[:10].hex(' '))
    print('   old_cipher_first',old[:10].hex(' '),'correct_cipher_first',correct[:10].hex(' '))
