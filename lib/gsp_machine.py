"""Machine profile, memory budgets, peak sampling and out-of-memory classification for bin/gsp.
Same file, numbers and rules as app/core/src/machine.rs (docs/MODULES.md, "Memory")."""

import datetime
import os
import re
import subprocess
import tomllib
from pathlib import Path

RAM_START, RAM_MIN, RAM_MAX = 20.0, 12.0, 35.0
VRAM_START, VRAM_MIN, VRAM_MAX = 10.0, 5.0, 25.0
FAIL_STEP, OK_STREAK, OK_STEP = 10.0, 5, 2.0


def path():
    base = os.environ.get('XDG_CONFIG_HOME') or os.path.join(os.path.expanduser('~'), '.config')
    return Path(base) / 'gsp/machine.toml'


def meminfo():
    d = {}
    for l in open('/proc/meminfo'):
        k, v = l.split(':', 1)
        d[k] = int(v.split()[0]) // 1024
    return d.get('MemTotal', 0), d.get('MemAvailable', 0), d.get('SwapTotal', 0)


def gpu():
    try:
        o = subprocess.run(
            ['nvidia-smi', '--query-gpu=name,memory.total,memory.used,memory.free', '--format=csv,noheader,nounits'], capture_output=True, text=True
        ).stdout
        f = [x.strip() for x in o.splitlines()[0].split(',')]
        return f[0], int(f[1]), int(f[2]), int(f[3])
    except (OSError, IndexError, ValueError):
        return None


def oom_killer():
    for p in Path('/proc').iterdir():
        try:
            if (p / 'comm').read_text().strip() == 'earlyoom':
                return ' '.join(x for x in (p / 'cmdline').read_bytes().decode().split('\0') if x)
        except OSError:
            continue
    r = subprocess.run(['systemctl', 'is-active', 'systemd-oomd'], capture_output=True, text=True)
    return 'systemd-oomd' if r.stdout.strip() == 'active' else 'kernel'


class Machine:
    def __init__(self):
        p = path()
        try:
            t = tomllib.loads(p.read_text())
        except (OSError, tomllib.TOMLDecodeError):
            t = None
        if t is None:
            ram, _, swap = meminfo()
            g = gpu() or ('', 0, 0, 0)
            self.m = {
                'created': datetime.datetime.now().astimezone().isoformat(timespec='seconds'),
                'gpu': g[0],
                'vram_mib': g[1],
                'ram_mib': ram,
                'swap_mib': swap,
                'desktop_vram_mib': g[2],
                'oom_killer': oom_killer(),
            }
            self.ram, self.vram, self.ok, self.fram, self.fvram = RAM_START, VRAM_START, 0, 0, 0
            self.save()
        else:
            self.m = t.get('machine', {})
            h, l = t.get('headroom', {}), t.get('learn', {})
            self.ram = min(max(float(h.get('ram_pct', RAM_START)), RAM_MIN), RAM_MAX)
            self.vram = min(max(float(h.get('vram_pct', VRAM_START)), VRAM_MIN), VRAM_MAX)
            self.ok, self.fram, self.fvram = int(l.get('ok_streak', 0)), int(l.get('failures_ram', 0)), int(l.get('failures_vram', 0))

    def save(self):
        m = self.m
        q = lambda s: '"' + str(s).replace('\\', '\\\\').replace('"', '\\"') + '"'
        body = (
            '# GSP machine profile: measured once, headroom learned from runs (docs/MODULES.md, "Memory").\n'
            '# Delete this file to measure again.\n\n'
            f'[machine]\ncreated = {q(m.get("created", ""))}\ngpu = {q(m.get("gpu", ""))}\nvram_mib = {int(m.get("vram_mib", 0))}\n'
            f'ram_mib = {int(m.get("ram_mib", 0))}\nswap_mib = {int(m.get("swap_mib", 0))}\n'
            f'desktop_vram_mib = {int(m.get("desktop_vram_mib", 0))}\noom_killer = {q(m.get("oom_killer", ""))}\n\n'
            f'[headroom]   # % of the total kept free; budget = free now - headroom\nram_pct = {self.ram:.1f}\nvram_pct = {self.vram:.1f}\n\n'
            f'[learn]\nok_streak = {self.ok}\nfailures_ram = {self.fram}\nfailures_vram = {self.fvram}\n'
        )
        p = path()
        p.parent.mkdir(parents=True, exist_ok=True)
        tmp = p.with_suffix('.toml.tmp')
        tmp.write_text(body)
        tmp.replace(p)

    def budget(self):
        total, avail, _ = meminfo()
        g = gpu()
        return int(avail - total * self.ram / 100), (int(g[3] - g[1] * self.vram / 100) if g else 0)

    def learn_fail(self, res):
        self.__init__()
        if res == 'vram':
            self.vram, self.fvram = min(self.vram + FAIL_STEP, VRAM_MAX), self.fvram + 1
        else:
            self.ram, self.fram = min(self.ram + FAIL_STEP, RAM_MAX), self.fram + 1
        self.ok = 0
        self.save()

    def learn_ok(self):
        self.__init__()
        self.ok += 1
        if self.ok >= OK_STREAK:
            self.ram, self.vram, self.ok = max(self.ram - OK_STEP, RAM_MIN), max(self.vram - OK_STEP, VRAM_MIN), 0
        self.save()


def group_mem(pgid):
    """(MiB resident + swapped, pids) of process group pgid."""
    kib, pids = 0, []
    for p in Path('/proc').iterdir():
        if not p.name.isdigit():
            continue
        try:
            stat = (p / 'stat').read_text()
            if int(stat[stat.rindex(')') + 2 :].split()[2]) != pgid:
                continue
            pids.append(int(p.name))
            for l in (p / 'status').read_text().splitlines():
                if l.startswith(('VmRSS:', 'VmSwap:')):
                    kib += int(l.split()[1])
        except (OSError, ValueError, IndexError):
            continue
    return kib // 1024, pids


def pids_vram(pids):
    try:
        o = subprocess.run(['nvidia-smi', '--query-compute-apps=pid,used_memory', '--format=csv,noheader,nounits'], capture_output=True, text=True).stdout
    except OSError:
        return 0
    tot = 0
    for l in o.splitlines():
        try:
            p, m = l.split(',')
            if int(p) in pids:
                tot += int(m)
        except ValueError:
            pass
    return tot


CUDA_OOM = re.compile(r'(?i)cuda.{0,60}out of memory|OutOfMemoryError|cudaErrorMemoryAllocation|CUBLAS_STATUS_ALLOC_FAILED')
RAM_LOG = re.compile(r'(?i)MemoryError|Cannot allocate memory|std::bad_alloc')
OOM_JOURNAL = re.compile(r'(?i)earlyoom.*sending SIG(TERM|KILL)|sending SIG(TERM|KILL) to process|Out of memory: Killed|oom-kill|systemd-oomd.*Killed')


def classify_failure(log_tail, rc, since_epoch):
    if CUDA_OOM.search(log_tail):
        return 'vram'
    if RAM_LOG.search(log_tail):
        return 'ram'
    if rc in (137, 143, -9, -15):
        j = subprocess.run(['journalctl', '--since', f'@{since_epoch}', '--no-pager', '-q', '-o', 'cat'], capture_output=True, text=True).stdout
        if OOM_JOURNAL.search(j) or rc in (137, -9):
            return 'ram'
    return None
