"""Optional fixture regeneration with ReportLab 4.4.10. No Python needed to run the app."""
from reportlab.graphics.barcode import qrencoder as qr
from pathlib import Path
folder=Path(__file__).resolve().parent
# Some ReportLab releases omit the second group for 15-H.
qr.QRRSBlock.RS_BLOCK_TABLE[59] = [11,36,12,7,37,13]
def grid(version,level,mask,*parts):
    code=qr.QRCode(version,level)
    for part in parts:
        code.addData(part)
    code.makeImpl(False,mask)
    return bytes(int(x != 0) for row in code.modules for x in row)
with (folder/'standard.bin').open('wb') as f:
    for v in range(1,41):
        for level in range(4):
            a=grid(v,level,(v+level*3)%8,qr.QRAlphaNum('V%02d%d'%(v,level)))
            f.write(bytes(sum((val<<(7-j)) for j,val in enumerate(a[i:i+8])) for i in range(0,len(a),8)))
for key,args in {
    'link': (4,2,3,qr.QR8bitByte('https://example.org/qr?test=1')),
    'wifi': (5,3,4,qr.QR8bitByte('WIFI:T:WPA;S:Home Office;P:example123;;')),
    'utf8': (5,0,7,qr.QR8bitByte('Kumusta, \u4e16\u754c! \U0001f44b\nSecond line.')),
    'digits': (1,1,5,qr.QRNumber('0001234567890')),
    'binary': (2,2,1,qr.QR8bitByte(b'\x00\xab\xcd\xff')),
    'mixed': (10,1,0,qr.QRAlphaNum('ORDER '),qr.QRNumber('00123456789'),qr.QR8bitByte(' \u00b7 sample')),
}.items():
    (folder/(key+'.bin')).write_bytes(grid(*args))

