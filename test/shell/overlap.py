# The targets of a render (GLASSINE_SHELL_HITS, the .tap file: where taps land) must not
# overlap and must be on the screen:  overlap.py FILE W H  ->  "clean", or what is wrong
import sys

f, W, H = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
r = []
for ln in open(f):
    p = ln.split()
    if len(p) == 7:
        r.append(("%s:%s:%s" % (p[0], p[1], p[2]),) + tuple(map(float, p[3:])))
bad = []
for i, (n, x, y, w, h) in enumerate(r):
    if x < -.5 or y < -.5 or x + w > W + .5 or y + h > H + .5:
        bad.append("off screen %s %.0f,%.0f %.0fx%.0f" % (n, x, y, w, h))
    for m, a, b, c, d in r[i + 1:]:
        ox, oy = min(x + w, a + c) - max(x, a), min(y + h, b + d) - max(y, b)
        if ox > .5 and oy > .5:
            bad.append("%s over %s (%.0fx%.0f)" % (n, m, ox, oy))
if not r:
    bad.append("no targets")
print("; ".join(bad) if bad else "clean")
