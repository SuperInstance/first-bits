"""How many bits of every number does the question need? A forecast against a count.

    python3 docs/law.py [file.bin ...]      needs numpy

A vector at distance d can be put aside when its rounded self is off by less than
d - d_k, where d_k is the distance of the k-th nearest. Rounding to b bits over the
range -m..m is off by about 2m / 2^b * sqrt(D / 12). So it takes

    b = log2( 2 m sqrt(D / 12) / (d - d_k) )

bits. The count rounds one bit at a time and looks when the vector drops out.
"""
import sys
import numpy as np


def look(name, X, Q, k=10):
    mid = X.mean(0)
    Y = X - mid
    D = X.shape[1]
    m = np.abs(Y).max(1)
    counted = forecast = 0.0
    off, far = [], []
    for q in Q - mid:
        d = np.sqrt(((Y - q) ** 2).sum(1))
        dk = np.partition(d, k - 1)[k - 1]
        out = d > dk
        b = np.log2(2 * m[out] * np.sqrt(D / 12) / (d[out] - dk))
        # It can only stop after a whole bit, and it always reads one.
        b = np.clip(np.ceil(b), 1, 32)
        need = np.zeros(out.sum())
        going = np.ones(len(need), bool)
        for bits in range(1, 25):
            step = 2 * m[out][going] / 2.0**bits
            y = Y[out][going]
            a = (np.floor(np.minimum(y / step[:, None], 2.0 ** (bits - 1) - 1)) + 0.5) * step[:, None]
            need[going] += 1
            lost = np.sqrt(((y - a) ** 2).sum(1))
            stop = np.sqrt(((a - q) ** 2).sum(1)) - lost > dk
            going[np.flatnonzero(going)[stop]] = False
            if not going.any():
                break
        counted += need.mean() / len(Q)
        forecast += b.mean() / len(Q)
        off.append(np.mean(np.abs(need - b) <= 1))
        far.append(np.median(dk / d[out]))
    print(f"{name:<24}{D:>6}{np.mean(far):>10.2f}{counted:>10.2f}{forecast:>10.2f}{100 * np.mean(off):>12.1f}%")


print(f"{'vectors':<24}{'dims':>6}{'d_k / d':>10}{'counted':>10}{'forecast':>10}{'within one':>13}")
dice = np.random.default_rng(3)
for D in (4, 16, 64, 256, 1024):
    X = dice.normal(size=(10000, D))
    look("random, bell curve", X, dice.normal(size=(8, D)))
for D in (64, 1024):
    X = dice.random((10000, D))
    look("random, even", X, dice.random((8, D)))
for path in sys.argv[1:]:
    n, D, q = np.fromfile(path, "<u4", 3)
    A = np.memmap(path, "<f4", "r", 12, (int(n) + int(q), int(D)))
    look(path.split("/")[-1], np.array(A[:20000], float), np.array(A[n : n + 8], float))
