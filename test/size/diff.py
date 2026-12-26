"""Where two PNG screenshots (grim's: 8 bit RGB or RGBA) differ: diff.py BEFORE AFTER prints the
number of pixels, their box and the first one's two colours. test.sh, on a render that is not the base's."""
import struct
import sys
import zlib


def png(path):
    b = open(path, "rb").read()
    w, h, depth, kind = struct.unpack(">IIBB", b[16:26])
    n = {2: 3, 6: 4}[kind]
    assert depth == 8, depth
    i, z = 8, b""
    while i < len(b):
        size, typ = struct.unpack(">I4s", b[i:i + 8])
        if typ == b"IDAT":
            z += b[i + 8:i + 8 + size]
        i += 12 + size
    raw, rows, prev, s = zlib.decompress(z), [], bytearray(w * n), w * n
    for y in range(h):
        f, r = raw[y * (s + 1)], bytearray(raw[y * (s + 1) + 1:(y + 1) * (s + 1)])
        for x in range(s if f else 0):
            a, u, c = r[x - n] if x >= n else 0, prev[x], prev[x - n] if x >= n else 0
            if f == 1:
                p = a
            elif f == 2:
                p = u
            elif f == 3:
                p = (a + u) // 2
            else:
                pa, pb, pc = abs(u - c), abs(a - c), abs(a + u - 2 * c)
                p = a if pa <= pb and pa <= pc else u if pb <= pc else c
            r[x] = (r[x] + p) & 255
        rows.append([bytes(r[k:k + 3]) for k in range(0, s, n)])
        prev = r
    return w, h, rows


a, b = png(sys.argv[1]), png(sys.argv[2])
if a[:2] != b[:2]:
    print("     sizes %dx%d and %dx%d" % (a[:2] + b[:2]))
    sys.exit()
d = [(x, y) for y in range(a[1]) if a[2][y] != b[2][y] for x in range(a[0]) if a[2][y][x] != b[2][y][x]]
if d:
    xs, ys = [x for x, _ in d], [y for _, y in d]
    print("     %d pixels in %d,%d-%d,%d; at %d,%d %s before, %s after" % (
        len(d), min(xs), min(ys), max(xs) + 1, max(ys) + 1, *d[0], a[2][d[0][1]][d[0][0]].hex(), b[2][d[0][1]][d[0][0]].hex()))
else:
    print("     the same pixels, packed differently")
