"""Keep the sharpest frame of every N consecutive candidates (variance of the Laplacian)."""

import os
import sys
import shutil
import cv2

src, dst, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
files = sorted(f for f in os.listdir(src) if f.endswith('.jpg'))


def sharpness(path):
    g = cv2.imread(path, cv2.IMREAD_GRAYSCALE)
    g = cv2.resize(g, (g.shape[1] // 4, g.shape[0] // 4))  # faster, still ranks blur well
    return cv2.Laplacian(g, cv2.CV_64F).var()


kept = 0
for start in range(0, len(files), n):
    best = max(files[start : start + n], key=lambda f: sharpness(os.path.join(src, f)))
    kept += 1
    shutil.move(os.path.join(src, best), os.path.join(dst, f'frame_{kept:05d}.jpg'))
print(f'kept the sharpest of every {n}: {kept} of {len(files)} candidates')
