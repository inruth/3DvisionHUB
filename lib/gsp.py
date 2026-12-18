"""Helpers for entry scripts to report to the runner (docs/MODULES.md, "Reporting to the runner").

    import gsp
    gsp.stage('matching')
    for img in gsp.track(images, label='images'): ...
    gsp.metric('psnr', 27.4)

They only print `@gsp ...` lines on stdout, so any language can do the same.
"""

import time

_last = 0.0


def stage(label):
    print(f'@gsp stage {label}', flush=True)


def progress(done, total, label='', every=1.0):
    """Throttled: at most one line per `every` seconds, plus the final one."""
    global _last
    now = time.monotonic()
    if done < total and now - _last < every:
        return
    _last = now
    print(f'@gsp progress {done} {total}' + (f' {label}' if label else ''), flush=True)


def metric(key, value):
    print(f'@gsp metric {key} {value}', flush=True)


def track(iterable, total=None, label=''):
    """Yield from `iterable`, reporting progress as it goes."""
    total = len(iterable) if total is None else total
    i = 0
    for i, x in enumerate(iterable):
        progress(i, total, label)
        yield x
    progress(total, total, label)
