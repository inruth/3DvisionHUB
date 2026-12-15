#!/usr/bin/env python3
"""Masked PSNR for a trained 3DGS model whose images carry an alpha (rig) mask.

The stock train.py report scores every pixel, including the masked rig area,
which is never trained (black in GT, arbitrary in the render). This scores
only alpha>0 pixels, for every train and test view, and writes per-view CSV.

  $GSP_PY_GS modules/trainers/inria3dgs/tools/eval_masked.py -s <work dir of a train node> -m <model dir> -r <R>
"""
import os, sys, csv
from argparse import ArgumentParser
import torch

sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', '..', '..', '..', 'vendor', 'gaussian-splatting'))
from arguments import ModelParams, PipelineParams, get_combined_args  # noqa: E402
from gaussian_renderer import render  # noqa: E402
from scene import Scene, GaussianModel  # noqa: E402

p = ArgumentParser()
mp, pp = ModelParams(p, sentinel=True), PipelineParams(p)
p.add_argument('--iteration', default=-1, type=int)
args = get_combined_args(p)
ds, pipe = mp.extract(args), pp.extract(args)

with torch.no_grad():
    g = GaussianModel(ds.sh_degree)
    scene = Scene(ds, g, load_iteration=args.iteration, shuffle=False)
    bg = torch.zeros(3, device='cuda')
    rows = []
    for split, cams in (('test', scene.getTestCameras()), ('train', scene.getTrainCameras())):
        for c in cams:
            img = render(c, g, pipe, bg)['render'].clamp(0, 1)
            gt = c.original_image.cuda().clamp(0, 1)
            m = (c.alpha_mask.cuda() > 0.5).expand_as(gt)
            mse = ((img - gt)[m] ** 2).mean()
            rows.append((split, c.image_name, float(10 * torch.log10(1 / mse)), float(m[0].float().mean())))
    out = os.path.join(args.model_path, 'masked_psnr.csv')
    with open(out, 'w', newline='') as f:
        csv.writer(f).writerows([('split', 'image', 'psnr', 'valid_frac')] + rows)
    for split in ('test', 'train'):
        v = sorted(r[2] for r in rows if r[0] == split)
        if v:
            print(f'{split:5s} n={len(v):4d}  mean {sum(v)/len(v):.2f}  median {v[len(v)//2]:.2f}  '
                  f'p5 {v[len(v)//20]:.2f}  min {v[0]:.2f} dB')
    print('per-view:', out)
