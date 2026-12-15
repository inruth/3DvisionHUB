"""Fit Inria 3DGS to the memory budget (entry `main`, docs/MODULES.md "Memory").

Estimate: images are uint8 RGBA (4 B/px) in RAM with data_device=cpu, float32 (16 B/px) in VRAM
with cuda; Gaussians ~GROWTH x the init points at ~BYTES_PER_GAUSSIAN of VRAM (params, grads,
Adam state, rasterizer buffers). Order of changes: data_device cuda -> cpu, then max_width
down the ladder. After an out-of-memory retry: RAM -> one more width step; VRAM -> stop
densifying earlier, coarser threshold, continue from the newest checkpoint.
"""
import glob, os, re, sys
import gsp_fit as F

BASE_RAM = 2600          # MiB: python, torch, CUDA context, PIL while loading (measured)
BASE_VRAM = 900          # MiB: CUDA context, rasterizer workspace
GROWTH = 3.0             # final Gaussians / init points (indoor LiDAR capture: 300k -> ~750k)
BYTES_PER_GAUSSIAN = 1100

n, W, H = F.dataset_images(F.E['GSP_IN_DATASET'])
init = F.ply_points(F.E.get('GSP_IN_INIT', '')) or 100_000
mw, dev = F.param('max_width', int), F.param('data_device')
until, grad = F.param('densify_until_iter', int), F.param('densify_grad_threshold', float)
bram, bvram = F.budget()
attempt, reason = F.attempt()


def estimate(mw, dev):
    w, h = F.capped(W, H, mw)
    img = n * w * h * 4 / F.MiB if dev == 'cpu' else n * w * h * 16 / F.MiB
    ram = BASE_RAM + (img if dev == 'cpu' else 0)
    vram = BASE_VRAM + init * GROWTH * BYTES_PER_GAUSSIAN / F.MiB + (img if dev == 'cuda' else 0) + w * h * 64 / F.MiB
    return ram, vram, w


if reason == 'ram':
    w = F.capped(W, H, mw)[0]
    nw = F.next_width(w)
    if nw:
        mw = nw
elif reason == 'vram':
    if dev == 'cuda':
        dev = 'cpu'
    else:
        until = max(3000, int(until * 0.75) // 100 * 100)
        grad = round(grad * 1.5, 6)
    ckpts = sorted(glob.glob(os.path.join(F.E['GSP_OUT'], 'model', 'chkpnt*.pth')),
                   key=lambda p: int(re.findall(r'\d+', os.path.basename(p))[0]))
    if ckpts:
        F.set_param('start_checkpoint', ckpts[-1])

ram, vram, w = estimate(mw, dev)
if dev == 'cuda' and vram > bvram:
    dev = 'cpu'
    ram, vram, w = estimate(mw, dev)
while ram > bram and F.next_width(w):
    mw = F.next_width(w)
    ram, vram, w = estimate(mw, dev)

print(f'{n} images {W}x{H} -> train width {w}, data_device {dev}; estimate RAM {ram:.0f} MiB '
      f'(budget {bram}), VRAM {vram:.0f} MiB (budget {bvram}); attempt {attempt}{" after " + reason if reason else ""}')
if ram > bram:
    print(f'warning: even at {w}px the estimate is over the RAM budget; trying anyway', file=sys.stderr)
F.need('ram', ram)
F.need('vram', vram)
F.set_param('max_width', mw)
F.set_param('data_device', dev)
F.set_param('densify_until_iter', until)
F.set_param('densify_grad_threshold', grad)
