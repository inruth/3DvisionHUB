"""lib/gsp.py: the @gsp lines entry scripts print for the runner."""

import gsp


def test_stage_and_metric(capsys):
    gsp.stage('matching')
    gsp.metric('psnr', 27.4)
    assert capsys.readouterr().out.splitlines() == ['@gsp stage matching', '@gsp metric psnr 27.4']


def test_track_reports_first_and_last(capsys):
    gsp._last = 0.0
    assert list(gsp.track([1, 2, 3], label='images')) == [1, 2, 3]
    lines = capsys.readouterr().out.splitlines()
    assert lines[0] == '@gsp progress 0 3 images'  # throttled in between
    assert lines[-1] == '@gsp progress 3 3 images'


def test_progress_throttle(capsys):
    gsp._last = 0.0
    for i in range(100):
        gsp.progress(i, 100)
    assert len(capsys.readouterr().out.splitlines()) == 1
