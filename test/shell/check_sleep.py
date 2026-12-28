"""check_sleep.py BEFORE.ppm AFTER.ppm PILL.pam: AFTER is BEFORE with the sleep pill over it
(spec 032): PILL.pam is glassine-sleep-pill's for the screen as the person sees it (-r 0,
-W and -H of the screenshots), so the shell's pill must lie where that one does, in its
size, and look like it (its opaque pixels; 1 % may differ: the time's digits, edges);
outside the pill's box (and a margin for its rings) nothing changed."""
import sys


def die(msg):
    sys.exit(f"{sys.argv[2]}: {msg}")


def ppm(path):
    data = open(path, "rb").read()
    f = data.split(maxsplit=4)
    if len(f) < 5 or f[0] != b"P6" or f[3] != b"255":
        die(f"{path}: not a P6 of maxval 255")
    w, h = int(f[1]), int(f[2])
    return w, h, f[4][-w * h * 3:]


W, H, a = ppm(sys.argv[1])
W2, H2, b = ppm(sys.argv[2])
if (W, H) != (W2, H2):
    die(f"{W2}x{H2}, before it {W}x{H}")
pam = open(sys.argv[3], "rb").read()
head, px = pam.split(b"ENDHDR\n", 1)
words = dict(l.split(None, 1) for l in head.decode().splitlines()[1:] if not l.startswith("#"))
w, h = int(words["WIDTH"]), int(words["HEIGHT"])
x0, y0 = map(int, head.decode().split("# at ")[1].split()[:2])

M = 12      # device px: the card's rings
out = changed = 0
for y in range(H):
    ra, rb = a[y * W * 3:(y + 1) * W * 3], b[y * W * 3:(y + 1) * W * 3]
    if ra == rb:
        continue
    for x in range(W):
        if ra[x * 3:x * 3 + 3] != rb[x * 3:x * 3 + 3]:
            changed += 1
            if not (x0 - M <= x < x0 + w + M and y0 - M <= y < y0 + h + M):
                out += 1
if out:
    die(f"{out} pixels changed outside the pill's box {w}x{h} at {x0},{y0}")
if changed < w * h // 20:
    die(f"only {changed} pixels changed: no pill")
opaque = off = 0
for j in range(h):
    for i in range(w):
        g, al = px[(j * w + i) * 2], px[(j * w + i) * 2 + 1]
        if al != 255:
            continue
        opaque += 1
        o = ((y0 + j) * W + x0 + i) * 3
        v = (b[o] * 77 + b[o + 1] * 150 + b[o + 2] * 29) >> 8
        if abs(v - g) > 8:
            off += 1
if off > opaque // 100:
    die(f"{off} of {opaque} opaque pixels are not the pill's")
