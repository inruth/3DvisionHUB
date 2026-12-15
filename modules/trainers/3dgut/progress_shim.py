"""Run 3DGRUT's train.py with its rich progress bar also reported to the runner.

The rich bar draws nothing when stdout is a pipe, so the runner would see no progress. This
wraps RichLogger.start_progress / log_progress to also print `@gsp` lines, then runs train.py
unchanged. Usage (cwd = THREEDGRUT_DIR): python progress_shim.py <train.py args...>
"""
import os, runpy, sys

sys.path.insert(0, os.getcwd())          # train.py imports threedgrut from the repo folder
import gsp                               # lib/gsp.py, on PYTHONPATH via the runner
from threedgrut.utils.logger import RichLogger

_tasks = {}
_start, _log = RichLogger.start_progress, RichLogger.log_progress


def start_progress(self, task_name, total_steps, color=None, **metrics):
    _tasks[task_name] = [0, total_steps]
    gsp.stage(task_name.lower())
    gsp.progress(0, total_steps)
    return _start(self, task_name, total_steps, color, **metrics)


def log_progress(self, task_name, advance, **metrics):
    t = _tasks.get(task_name)
    if t:
        t[0] += advance
        gsp.progress(t[0], t[1])
    return _log(self, task_name, advance, **metrics)


RichLogger.start_progress, RichLogger.log_progress = start_progress, log_progress
sys.argv = ['train.py', *sys.argv[1:]]
runpy.run_path(os.path.join(os.getcwd(), 'train.py'), run_name='__main__')
