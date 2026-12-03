# popbox.py BEFORE.ppm AFTER.ppm HINTS BAR: a popup's box as the panel daemon was told it
# (popup, popup gone and shell in HINTS) against what the screen shows of it, the difference
# of the two shots around it below the bar (BAR device px). "same X Y W H" or what differs
import re
import sys


def ppm(f):
    d = open(f, "rb").read()
    m = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", d)
    return int(m[1]), int(m[2]), d[m.end():]


w, h, a = ppm(sys.argv[1])
_, _, b = ppm(sys.argv[2])
L = open(sys.argv[3]).read()


def box(k):
    return [tuple(map(int, m)) for m in re.findall(rf"^{k}(\d+) (\d+) (\d+) (\d+)$", L, re.M)]


p, g, s = box("popup "), box("popup gone "), box("shell [0-9a-f]+ ")
if len(p) != 1 or len(g) != 1:
    sys.exit(print("hints: " + L.replace("\n", "; ")))
x, y, pw, ph = p[0]
M = 30                                  # (the margin outside the card is smaller)
xs = range(max(0, x - M), min(w, x + pw + M))
ys = range(max(int(sys.argv[4]), y - M), min(h, y + ph + M))
pts = [(i, j) for j in ys for i in xs if a[3 * (j * w + i):3 * (j * w + i) + 3] != b[3 * (j * w + i):3 * (j * w + i) + 3]]
if not pts:
    sys.exit(print("nothing drawn at", p))
x0, y0 = min(i for i, _ in pts), min(j for _, j in pts)
drawn = (x0, y0, max(i for i, _ in pts) + 1 - x0, max(j for _, j in pts) + 1 - y0)
if p[0] == g[0] == drawn and drawn in s:
    print("same", *drawn)
else:
    print("popup", p, "gone", g, "shell", s, "drawn", drawn)
