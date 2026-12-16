"""How the sample dataset (scripts/get-sample.sh) was made from the Single Tree Photogrammetry
Dataset (Matthew Guertin, 2020, CC BY 4.0, https://github.com/Matt1Up/tree-photogrammetry-dataset).

Step 1 of scripts/sample/README.md: choose 160 photos of its main session (The_Tree-*.jpg) so they
cover the capture evenly (farthest-point sampling on the original camera centres, leaving out the
cameras listed in its poses/suspect_cameras.txt) and resize them to 1600 px wide (JPEG quality 92).
The two smaller sessions (Original_low, Original_mid) were shot separately; mixed in, COLMAP places
them a few metres off and the trained scene shows the tree twice.

If some chosen photos are not in <src>/images yet, their names are printed and nothing is written.

Input: a folder holding the original colmap/images.txt, suspect.txt and images/<the chosen photos>.
Output: <out>/images.

  python build_tree_sample.py <src> <out> [n_photos=160]
"""
import os, sys
import numpy as np
import cv2

src, out = sys.argv[1], sys.argv[2]
N = int(sys.argv[3]) if len(sys.argv) > 3 else 160
WIDTH, QUALITY = 1600, 92
SESSION = 'The_Tree-'


def quat_to_R(w, x, y, z):
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
                     [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
                     [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)]])


lines = [l.rstrip('\n') for l in open(f'{src}/colmap/images.txt') if not l.startswith('#')]
imgs = []                                         # (id, qvec, tvec, camera_id, name)
for i in range(0, len(lines), 2):
    t = lines[i].split()
    if len(t) >= 10:
        imgs.append((int(t[0]), list(map(float, t[1:5])), list(map(float, t[5:8])), int(t[8]), t[9]))

# ---- choose N photos spread over the capture
suspect = {l.split()[0] for l in open(f'{src}/suspect.txt') if l.strip() and not l.startswith('#')}
cand = [im for im in imgs if im[4].startswith(SESSION) and im[4] not in suspect]
C = np.array([-quat_to_R(*q).T @ np.array(tv) for _, q, tv, _, _ in cand])
pick = [int(np.argmin(np.linalg.norm(C - C.mean(0), axis=1)))]
d = np.linalg.norm(C - C[pick[0]], axis=1)
while len(pick) < N:
    k = int(np.argmax(d))
    pick.append(k)
    d = np.minimum(d, np.linalg.norm(C - C[k], axis=1))
chosen = sorted((cand[k] for k in pick), key=lambda im: im[4])

# ---- the chosen photos, resized (camera poses are solved again by COLMAP afterwards, see README.md)
missing = [im[4] for im in chosen if not os.path.exists(f'{src}/images/{im[4]}')]
if missing:
    print('\n'.join(missing))
    sys.exit(f'{len(missing)} of the chosen photos are missing from {src}/images (names above)')
os.makedirs(f'{out}/images', exist_ok=True)
for iid, q, tv, cid, name in chosen:
    img = cv2.imread(f'{src}/images/{name}')
    assert img is not None, name
    h, w = img.shape[:2]
    cv2.imwrite(f'{out}/images/{name}', cv2.resize(img, (WIDTH, round(h * WIDTH / w)), interpolation=cv2.INTER_AREA),
                [cv2.IMWRITE_JPEG_QUALITY, QUALITY])
print(f'{len(chosen)} photos at {WIDTH} px -> {out}/images')
