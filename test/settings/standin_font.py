"""standin_font.py FONT.ttf OUT.ttf: FONT's drawings under the name Autograph (a stand-in for a
font made from somebody's handwriting, which is nobody else's business)"""
import struct
import sys

d = bytearray(open(sys.argv[1], "rb").read())
for t in range(12, 12 + 16 * struct.unpack_from(">H", d, 4)[0], 16):
    if d[t:t + 4] == b"name":
        at = struct.unpack_from(">I", d, t + 8)[0]
n, strings = struct.unpack_from(">HH", d, at + 2)
for r in range(at + 6, at + 6 + 12 * n, 12):
    plat, _, _, ident, size, off = struct.unpack_from(">6H", d, r)
    if ident in (1, 3, 4, 6, 16):
        new = "Autograph".encode("utf-16-be" if plat in (0, 3) else "ascii")
        struct.pack_into(">H", d, r + 8, len(new))
        d[at + strings + off:at + strings + off + len(new)] = new
open(sys.argv[2], "wb").write(d)
