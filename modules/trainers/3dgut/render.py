"""Render every camera of a colmap_dataset from a 3DGUT checkpoint -> renders/<image relpath>.png"""
import os, sys
import gsp
import numpy as np, torch, cv2  # noqa: E401
from threedgrut.render import Renderer
from threedgrut.utils.render import apply_background, apply_post_processing

E = os.environ
sys.path.insert(0, E['GSP_MODULE_DIR'])
from prepare import prepare

ckpt = os.path.join(E['GSP_IN_MODEL'], 'ckpt.pt')
conf = torch.load(ckpt, weights_only=False)['config']
work = os.path.join(E['GSP_OUT'], 'work')
prepare(E['GSP_IN_CAMERAS'], work, factor=int(conf.dataset.downsample_factor))   # same resolution as training
r = Renderer.from_checkpoint(checkpoint_path=ckpt, path=work, out_dir=os.path.join(work, '_tmp'),
                             save_gt=False, computes_extra_metrics=False)
out = os.path.join(E['GSP_OUT'], 'renders')
n = 0
with torch.no_grad():
    for path, batch in gsp.track(zip(r.dataset.image_paths, r.dataloader), total=len(r.dataset.image_paths), label='views'):
        rel = os.path.relpath(path, work).split(os.sep, 1)[1]          # drop images/ or images_<f>/
        gb = r.dataset.get_gpu_batch_with_intrinsics(batch)
        o = apply_background(r.model.background, r.model(gb), gb, training=False)
        if r.post_processing is not None:
            o = apply_post_processing(r.post_processing, o, gb, training=False)
        dst = os.path.join(out, os.path.splitext(rel)[0] + '.png')
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        img = o['pred_features'][-1].clamp(0, 1).cpu().numpy()
        cv2.imwrite(dst, (img[..., ::-1] * 255 + 0.5).astype(np.uint8)); n += 1
print(f'rendered {n} views from {ckpt} -> {out}')
