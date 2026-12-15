"""Masked metrics: PSNR over mask pixels, colour-corrected PSNR (psnr_cc: per-view affine colour fit
first, so held-out exposure differences are not scored), SSIM map averaged over the mask, LPIPS (VGG) with the
masked area black in both images. GT is resized to the render size if they differ.
Per-view rows -> per_view.json; summary (+ per first sub-folder, e.g. per rig view) -> summary.json.
"""
import json, os
import gsp
import numpy as np, cv2, torch
from torchmetrics.functional.image import structural_similarity_index_measure as ssim_fn

E = os.environ
REN, TEST, OUT = E['GSP_IN_RENDERS'], E['GSP_IN_TEST'], E['GSP_OUT']
lp = None
if E['GSP_P_LPIPS'] == '1':
    from torchmetrics.image.lpip import LearnedPerceptualImagePatchSimilarity
    lp = LearnedPerceptualImagePatchSimilarity(net_type='vgg', normalize=True).cuda()
t = lambda a: torch.tensor(a, dtype=torch.float32, device='cuda').permute(2, 0, 1)[None]

img_root = os.path.join(TEST, 'images')
rows = []
n_total = sum(len(fs) for _, _, fs in os.walk(img_root, followlinks=True))
for r, _, fs in os.walk(img_root, followlinks=True):
    for f in sorted(fs):
        gsp.progress(len(rows), n_total, 'images')
        rel = os.path.relpath(os.path.join(r, f), img_root)
        pr_path = os.path.join(REN, os.path.splitext(rel)[0] + '.png')
        if not os.path.exists(pr_path):
            raise SystemExit(f'missing render for {rel}')
        pr = cv2.imread(pr_path)
        mw = int(E['GSP_P_MAX_WIDTH'])
        if mw and pr.shape[1] > mw:
            pr = cv2.resize(pr, (mw, round(pr.shape[0] * mw / pr.shape[1])), interpolation=cv2.INTER_AREA)
        pr = pr[..., ::-1] / 255.0
        h, w = pr.shape[:2]
        gt = cv2.resize(cv2.imread(os.path.join(img_root, rel)), (w, h), interpolation=cv2.INTER_AREA)[..., ::-1] / 255.0
        mp = os.path.join(TEST, 'masks', rel + '.png')
        m = (cv2.resize(cv2.imread(mp, 0), (w, h), interpolation=cv2.INTER_NEAREST) > 127
             if os.path.exists(mp) else np.ones((h, w), bool))
        pr, gt = pr * m[..., None], gt * m[..., None]
        psnr = -10 * np.log10(max(((pr - gt)[m] ** 2).mean(), 1e-10))
        # colour-corrected PSNR: best per-view affine colour map render -> GT (least squares over the
        # mask) first, so an exposure / white-balance difference of the held-out photo is not scored
        X = np.concatenate([pr[m], np.ones((int(m.sum()), 1))], 1)
        A = np.linalg.lstsq(X, gt[m], rcond=None)[0]
        psnr_cc = -10 * np.log10(max(((np.clip(X @ A, 0, 1) - gt[m]) ** 2).mean(), 1e-10))
        _, smap = ssim_fn(t(pr), t(gt), data_range=1.0, return_full_image=True)
        row = {'image': rel, 'psnr': float(psnr), 'psnr_cc': float(psnr_cc), 'ssim': float(smap.mean(1)[0].cpu().numpy()[m].mean()),
               'valid_frac': float(m.mean())}
        if lp is not None:
            with torch.no_grad():
                row['lpips'] = lp(t(pr), t(gt)).item()
        rows.append(row)


def summarize(rs):
    ps = np.array([r['psnr'] for r in rs])
    s = {'n': len(rs), 'psnr': ps.mean(), 'psnr_p5': np.percentile(ps, 5), 'psnr_min': ps.min(),
         'psnr_cc': np.mean([r['psnr_cc'] for r in rs]),
         'ssim': np.mean([r['ssim'] for r in rs])}
    if 'lpips' in rs[0]:
        s['lpips'] = np.mean([r['lpips'] for r in rs])
    return {k: (v if k == 'n' else float(v)) for k, v in s.items()}


summary = {'all': summarize(rows)}
groups = sorted({r['image'].split(os.sep)[0] for r in rows if os.sep in r['image']})
for g in groups:
    summary[g] = summarize([r for r in rows if r['image'].startswith(g + os.sep)])
json.dump(rows, open(os.path.join(OUT, 'per_view.json'), 'w'), indent=1)
json.dump({'renders': REN, 'test': TEST, **summary}, open(os.path.join(OUT, 'summary.json'), 'w'), indent=1)
for k in ('n', 'psnr', 'psnr_p5', 'psnr_cc', 'ssim', 'lpips'):
    if k in summary['all']:
        gsp.metric(k, round(summary['all'][k], 4))
print(f'{"group":<10}{"n":>6}{"PSNR":>8}{"p5":>7}{"min":>7}{"PSNRcc":>8}{"SSIM":>8}{"LPIPS":>8}')
for k, s in summary.items():
    print(f'{k:<10}{s["n"]:>6}{s["psnr"]:>8.2f}{s["psnr_p5"]:>7.2f}{s["psnr_min"]:>7.2f}{s["psnr_cc"]:>8.2f}{s["ssim"]:>8.4f}'
          f'{s.get("lpips", float("nan")):>8.4f}')
