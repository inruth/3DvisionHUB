"""lib/loom_fit.py: size cap, width ladder and the user-set params that fit scripts must keep."""

import importlib

import pytest
from PIL import Image

import loom_fit


def test_capped():
    assert loom_fit.capped(1600, 1067, 1200) == (1200, 800)
    assert loom_fit.capped(1000, 500, 1200) == (1000, 500)
    assert loom_fit.capped(1600, 1067, 0) == (1600, 1067)


def test_next_width():
    assert loom_fit.next_width(1600) == 1440
    assert loom_fit.next_width(1500) == 1440
    assert loom_fit.next_width(600) == 480
    assert loom_fit.next_width(480) is None


def test_ply_points(tmp_path):
    p = tmp_path / 'a.ply'
    p.write_bytes(b'ply\nformat binary_little_endian 1.0\nelement vertex 1234\nproperty float x\nend_header\n')
    assert loom_fit.ply_points(p) == 1234
    assert loom_fit.ply_points(tmp_path / 'missing.ply') == 0


def test_dataset_images(tmp_path):
    (tmp_path / 'images' / 'v0').mkdir(parents=True)
    for k in range(3):
        Image.new('RGB', (64, 48)).save(tmp_path / 'images' / 'v0' / f'{k}.jpg')
    assert loom_fit.dataset_images(str(tmp_path)) == (3, 64, 48)
    with pytest.raises(SystemExit):
        loom_fit.dataset_images(str(tmp_path / 'empty'))


def test_set_param_keeps_pinned(monkeypatch, capsys):
    monkeypatch.setenv('LOOM_PINNED', 'max_width')
    monkeypatch.setenv('LOOM_P_MAX_WIDTH', '1600')
    fit = importlib.reload(loom_fit)
    fit.set_param('max_width', 1200)  # set by the user: kept
    fit.set_param('batch', 2)
    out = capsys.readouterr()
    assert out.out == '@loom set batch 2\n'
    assert 'kept 1600' in out.err
    monkeypatch.delenv('LOOM_PINNED')
    importlib.reload(loom_fit)
