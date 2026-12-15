"""Fit 3DGUT to the memory budget (entry `main`, docs/MODULES.md "Memory").

3DGRUT keeps images as uint8 (RGB + mask, ~4 B/px) in host RAM and moves one batch at a time
to the GPU. Only max_width is changed: down the ladder until the estimate fits, and one more
step after an out-of-memory retry (RAM or VRAM; 3DGRUT has no densify knobs exposed here).
"""
import sys
import gsp_fit as F

BASE_RAM = 3000          # MiB: python, torch, CUDA context, slang JIT
BASE_VRAM = 1200
GROWTH = 3.0
BYTES_PER_GAUSSIAN = 1100

n, W, H = F.dataset_images(F.E['GSP_IN_DATASET'])
init = F.ply_points(F.E.get('GSP_IN_INIT', '')) or 100_000
mw = F.param('max_width', int)
bram, bvram = F.budget()
attempt, reason = F.attempt()


def estimate(mw):
    w, h = F.capped(W, H, mw)
    ram = BASE_RAM + n * w * h * 4 / F.MiB
    vram = BASE_VRAM + init * GROWTH * BYTES_PER_GAUSSIAN / F.MiB + w * h * 96 / F.MiB
    return ram, vram, w


if reason:
    nw = F.next_width(F.capped(W, H, mw)[0])
    if nw:
        mw = nw
ram, vram, w = estimate(mw)
while (ram > bram or vram > bvram) and F.next_width(w):
    mw = F.next_width(w)
    ram, vram, w = estimate(mw)
print(f'{n} images {W}x{H} -> train width {w}; estimate RAM {ram:.0f} MiB (budget {bram}), '
      f'VRAM {vram:.0f} MiB (budget {bvram}); attempt {attempt}{" after " + reason if reason else ""}')
if ram > bram or vram > bvram:
    print('warning: estimate over budget even at the smallest width; trying anyway', file=sys.stderr)
F.need('ram', ram)
F.need('vram', vram)
F.set_param('max_width', mw)
