"""lib/colmap_io.py: text model round trip through pycolmap, and camera helpers."""

import math

import numpy as np
import pytest

from colmap_io import pinhole, read_model, world_to_cam, write_text_model


def model():
    cams = {1: {'id': 1, 'model': 'PINHOLE', 'width': 640, 'height': 480, 'params': [500.0, 510.0, 320.0, 240.0]}}
    h = math.sqrt(0.5)
    imgs = [
        {'id': 1, 'camera_id': 1, 'name': 'v0/0001.jpg', 'qvec': [1.0, 0.0, 0.0, 0.0], 'tvec': [0.0, 0.0, 0.0]},
        {'id': 2, 'camera_id': 1, 'name': 'v0/0002.jpg', 'qvec': [h, 0.0, 0.0, h], 'tvec': [1.0, 2.0, 3.0]},
    ]
    pts = np.array([[0.1, 0.2, 5.0, 255, 0, 0], [1.0, -1.0, 4.0, 0, 128, 255]])
    return cams, imgs, pts


def test_round_trip(tmp_path):
    cams, imgs, pts = model()
    write_text_model(str(tmp_path), cams, imgs, pts)
    c2, i2, p2 = read_model(str(tmp_path))
    assert c2[1]['model'] == 'PINHOLE' and (c2[1]['width'], c2[1]['height']) == (640, 480)
    assert c2[1]['params'] == pytest.approx(cams[1]['params'])
    assert [i['name'] for i in i2] == ['v0/0001.jpg', 'v0/0002.jpg']
    for a, b in zip(imgs, i2):
        q = np.array(b['qvec']) * np.sign(b['qvec'][0])  # q and -q are the same rotation
        assert q == pytest.approx(a['qvec'], abs=1e-9)
        assert b['tvec'] == pytest.approx(a['tvec'])
    order = np.argsort(p2[:, 2])[::-1]  # point ids are not kept; compare sorted by z
    assert p2[order] == pytest.approx(pts)


def test_pinhole():
    assert pinhole({'model': 'SIMPLE_PINHOLE', 'params': [500, 320, 240]}) == (500, 500, 320, 240)
    assert pinhole(model()[0][1]) == (500.0, 510.0, 320.0, 240.0)
    with pytest.raises(ValueError):
        pinhole({'model': 'OPENCV', 'params': [500, 500, 320, 240, 0, 0, 0, 0]})


def test_world_to_cam():
    R, t = world_to_cam(model()[1][1])  # 90 degrees about z
    assert R == pytest.approx(np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]]), abs=1e-12)
    assert t == pytest.approx([1, 2, 3])
