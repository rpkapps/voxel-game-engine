import sys, zlib, struct
def load(p):
    d=open(p,'rb').read(); assert d[:8]==b'\x89PNG\r\n\x1a\n'; i=8; idat=b''; w=h=None
    while i<len(d):
        n,=struct.unpack('>I',d[i:i+4]); ty=d[i+4:i+8]; data=d[i+8:i+8+n]; crc,=struct.unpack('>I',d[i+8+n:i+12+n])
        assert zlib.crc32(ty+data)&0xffffffff==crc, 'crc'
        if ty==b'IHDR': w,h=struct.unpack('>II',data[:8])
        if ty==b'IDAT': idat+=data
        i+=12+n
    raw=zlib.decompress(idat); out=bytearray(); stride=w*3
    for y in range(h):
        f=raw[y*(stride+1)]; row=bytearray(raw[y*(stride+1)+1:(y+1)*(stride+1)]); assert f==1
        for x in range(3,stride): row[x]=(row[x]+row[x-3])&255
        out+=row
    return bytes(out)
ref=open(sys.argv[1],'rb').read()
for p in sys.argv[2:]:
    print(p, 'pixels identical' if load(p)==ref else 'MISMATCH')
