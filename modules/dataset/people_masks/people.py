"""colmap_dataset -> same dataset with people cut out of masks/ (images and sparse/ symlinked).

Model: torchvision Mask R-CNN ResNet-50 FPN v2, COCO weights (BSD-3), ~/.cache/torch on first use.
Writes masks/<image>.png (255 = use, 0 = ignore) for every image; an existing mask is kept and ANDed.
"""
import json, os, shutil, sys
import gsp
import numpy as np, cv2, torch
from torchvision.models.detection import maskrcnn_resnet50_fpn_v2, MaskRCNN_ResNet50_FPN_V2_Weights

E = os.environ
SRC, OUT = E['GSP_IN_DATASET'], os.path.join(E['GSP_OUT'], 'dataset')
SCORE, DIL, MAXS = float(E['GSP_P_SCORE']), int(E['GSP_P_DILATE_PX']), int(E['GSP_P_MAX_SIDE'])
PERSON = 1                                          # COCO label

shutil.rmtree(OUT, ignore_errors=True)
os.makedirs(OUT)
for d in ('images', 'sparse'):
    os.symlink(os.path.realpath(os.path.join(SRC, d)), os.path.join(OUT, d))
img_root, msk_src = os.path.join(SRC, 'images'), os.path.join(SRC, 'masks')
names = sorted(os.path.relpath(os.path.join(r, f), img_root) for r, _, fs in os.walk(img_root, followlinks=True) for f in fs)

gsp.stage('load model')
model = maskrcnn_resnet50_fpn_v2(weights=MaskRCNN_ResNet50_FPN_V2_Weights.COCO_V1).cuda().eval().half()
kern = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * DIL + 1, 2 * DIL + 1)) if DIL > 0 else None

gsp.stage('detect')
stats, hit = {}, 0
with torch.no_grad():
    for n in gsp.track(names, label='images'):
        img = cv2.imread(os.path.join(img_root, n), cv2.IMREAD_COLOR)
        h, w = img.shape[:2]
        s = min(1.0, MAXS / max(h, w)) if MAXS else 1.0
        small = cv2.resize(img, (round(w * s), round(h * s)), interpolation=cv2.INTER_AREA) if s < 1 else img
        x = torch.from_numpy(small[..., ::-1].copy()).cuda().permute(2, 0, 1).half() / 255.0
        o = model([x])[0]
        keep = (o['labels'] == PERSON) & (o['scores'] >= SCORE)
        person = (o['masks'][keep, 0] > 0.5).any(0).cpu().numpy().astype(np.uint8) * 255 if keep.any() \
            else np.zeros(small.shape[:2], np.uint8)
        if s < 1:
            person = cv2.resize(person, (w, h), interpolation=cv2.INTER_LINEAR)
            person = np.where(person > 127, 255, 0).astype(np.uint8)
        if kern is not None and person.any():
            person = cv2.dilate(person, kern)
        mp = os.path.join(msk_src, n + '.png')
        m = cv2.imread(mp, cv2.IMREAD_GRAYSCALE) if os.path.exists(mp) else np.full((h, w), 255, np.uint8)
        m = np.where((m > 127) & (person == 0), 255, 0).astype(np.uint8)
        dst = os.path.join(OUT, 'masks', n + '.png')
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        cv2.imwrite(dst, m)
        frac = float((person > 0).mean())
        if frac > 0:
            hit += 1
            stats[n] = round(frac, 4)

json.dump(stats, open(os.path.join(E['GSP_OUT'], 'people.json'), 'w'), indent=1)
gsp.metric('images_with_people', hit)
top = sorted(stats.items(), key=lambda kv: -kv[1])[:5]
print(f'{hit}/{len(names)} images had people; largest: ' + ', '.join(f'{k} {v:.1%}' for k, v in top))
