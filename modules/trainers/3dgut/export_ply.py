"""Export a 3DGRUT/3DGUT checkpoint to a standard 3DGS .ply (SuperSplat, SIBR, Inria tools).

  python export_ply.py <ckpt.pt> <out.ply>
"""
import sys
import torch
from threedgrut.model.model import MixtureOfGaussians

ckpt = torch.load(sys.argv[1], weights_only=False)
model = MixtureOfGaussians(ckpt['config'])
model.init_from_checkpoint(ckpt, setup_optimizer=False)
model.export_ply(sys.argv[2])
print(f'{sys.argv[2]}: {getattr(model, "num_gaussians", "?")} Gaussians')
