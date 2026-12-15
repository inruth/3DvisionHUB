"""Per-image exposure tables (model_dir/exposure.json) and how a render picks one for any camera.

exposure.json: {image name: 3x4 list}, Inria's convention: out = img @ M[:, :3] + M[:, 3] with img an
(..., 3) RGB row vector in 0..1, applied before clamping. inria3dgs writes it (--train_test_exp);
gsplat writes the same layout.

A trained exposure only exists for training images. For any other camera (a held-out view, a
new path) `for_view` borrows from the training images of the same *slot* (same folder and file
name with the capture-moment number taken out, e.g. v2/#.png = camera direction v2), linearly
interpolated between the nearest earlier and later moments. Auto-exposure changes smoothly over
time, so the neighbours' transform is a good estimate; the identity (the scene's mean colour) is
not: on an indoor LiDAR capture it cost held-out views 3.5 dB.
"""
import json
import os
import re

import numpy as np


def load(model_dir):
    """{name: 3x4 float array}, or None when the model has no exposure.json."""
    p = os.path.join(model_dir, 'exposure.json')
    if not os.path.exists(p):
        return None
    return {k: np.asarray(v, np.float64)[:3, :4] for k, v in json.load(open(p)).items()}


def save(model_dir, table):
    json.dump({k: np.asarray(v).tolist() for k, v in table.items()},
              open(os.path.join(model_dir, 'exposure.json'), 'w'))


class Borrow:
    """Picks a 3x4 exposure for any image name from a training table."""

    def __init__(self, table, moment_regex=r'(\d+)'):
        self.table, self.rx = table, re.compile(moment_regex)
        self.slots = {}
        for name, m in table.items():
            k = self._key(name)
            if k:
                self.slots.setdefault(k[0], []).append((k[1], m))
        for v in self.slots.values():
            v.sort(key=lambda x: x[0])

    def _key(self, name):
        d, b = os.path.split(name)
        m = self.rx.search(b)
        if not m:
            return None
        try:
            t = float(m.group(1))
        except ValueError:
            return None
        return (d, b[:m.start(1)] + '#' + b[m.end(1):]), t

    def for_view(self, name):
        """(3x4 array, how) with how in own / interpolated / nearest / identity."""
        if name in self.table:
            return self.table[name], 'own'
        k = self._key(name)
        seq = self.slots.get(k[0]) if k else None
        if not seq:
            return np.eye(3, 4), 'identity'
        t = k[1]
        ts = [s[0] for s in seq]
        j = int(np.searchsorted(ts, t))
        if j == 0 or j == len(seq):
            return seq[min(j, len(seq) - 1)][1], 'nearest'
        (t0, m0), (t1, m1) = seq[j - 1], seq[j]
        w = (t - t0) / (t1 - t0)
        return (1 - w) * m0 + w * m1, 'interpolated'
