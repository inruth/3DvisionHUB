# 3dgs-pipeline

Modular 3D Gaussian Splatting pipeline: video files or ROS 2 bags in, splats (`.ply`) out.
Every step is a self-contained **module** with a `module.toml` manifest, so a runner (or the
desktop app in `app/`) can list them, let you pick one per category (CUDA version, GPU profile,
trainer, …), and run them without knowing what is inside. Swap trainers (Inria 3DGS, NVIDIA
3DGUT, gsplat) on the same data, and add your own sensor rig without touching the rest.

## Quick start

You need Linux with an NVIDIA GPU (8 GB or more works best), its driver, and the CUDA 13 toolkit. No Rust
and no 3DGS background needed.

1. Download `gsp-studio-<version>-linux-x86_64.tar.gz` from
   [Releases](https://github.com/inruth/3DvisionHUB/releases) and unpack it.
2. In that folder run `./setup.sh`. It installs the Python environments (a few GB of
   downloads the first time) and ends with a check of what is ready.
3. Start the app: `bin/gsp-studio` (or `app/desktop/install.sh` once, for an app-menu icon).
4. **New run**: From *Video file*, To *Splat*, *Choose file…* for your video, **Start run**.
   Walk slowly around the subject while filming; 1-3 minutes of video is plenty.
5. **Runs** shows each step's progress and log. When it is done, **Open in SuperSplat** shows
   the result in your browser.

The **Setup** tab says what is missing on this machine and how to fix it. The GPU profile is
picked from your card's memory; the trainer, camera preset and the options under *Advanced*
can stay as they are for a first run.

## Layout

```
3dgs-pipeline/
├── setup.sh                   creates the Python environments, then runs bin/gsp doctor
├── bin/gsp                    reference runner (list / show / run / pipeline / doctor)
├── app/                       GSP Studio (Rust desktop app) and gsp-cli (same runner in Rust)
├── config/
│   ├── runtimes.toml          Python runtimes that do not depend on CUDA (ros, system)
│   └── local.example.toml     copy to local.toml for machine-specific paths (git-ignored)
├── data/
│   ├── in/                    inputs: videos, bags, trajectories, maps (git-ignored)
│   └── out/<run>/<node>/      every node's outputs + log (git-ignored)
├── docs/MODULES.md            the module contract (manifest, env vars, data types, pipelines)
├── docs/templates/            starting point for your own rig (fusion module + pipeline)
├── lib/                       shared helpers (COLMAP / PLY I/O, progress reporting, memory)
├── local/                     YOUR rigs, pipelines, presets, notes (git-ignored, see below)
├── modules/
│   ├── platform/cuda13/       CUDA 13 toolkit + the venvs built for it          (pick one)
│   ├── profiles/              GPU profiles by memory, picked automatically      (pick one)
│   │                          8 GB (rtx4060), 12 GB (vram12), 16 GB (vram16), 24 GB+ (rtx4090)
│   ├── ingest/video/          any video -> frames (sharpest-of-N pick)          (pick one)
│   ├── ingest/ros2bag/        any rosbag2 -> sensor inventory, frames, imu.csv
│   ├── sfm/colmap/            frames -> COLMAP dataset (masks undistorted too)
│   ├── dataset/holdout_split/ train / test split by capture moment             (any)
│   ├── dataset/people_masks/  cut people out of masks (Mask R-CNN)              (any)
│   ├── dataset/lidar_depth/   depth maps from a point cloud (LiDAR map)         (any)
│   ├── trainers/inria3dgs/    Inria 3DGS (vendored, CUDA 13 patched) + render   (pick one)
│   ├── trainers/3dgut/        NVIDIA 3DGUT (external 3dgrut checkout) + render, PLY export
│   ├── trainers/gsplat/       nerfstudio gsplat (pip): own trainer, + pose refinement, render
│   ├── slam/loop2d/           2D loop closure of any LiDAR trajectory (one floor) (any)
│   ├── optimize/lidar_floater_cleanup/   LiDAR free-space floater removal      (any)
│   └── eval/                  masked PSNR / SSIM / LPIPS; off-path ghost score  (any)
├── pipelines/
│   ├── video_to_splat.toml       From "Video file"                      Setup "Generic"
│   ├── ros2bag_to_splat.toml     From "Camera + IMU + GPS bag"          Setup "Generic" (camera topic only)
│   └── presets/               camera-type param sets = more Setups of video_to_splat (GoPro, drone, phone)
└── vendor/gaussian-splatting/ Inria code, SIBR viewer removed, one CUDA 13 rasterizer copy
```

**Rule:** only `fusion/<rig>` modules may contain code or numbers for one particular sensor rig
or recording (topic names, extrinsics, IMU axis fixes, rig masks, view yaws). Everything else
must work on any input of its declared type.

## Your own rig

Rig-specific work lives in `local/`, which mirrors `modules/` and `pipelines/` and is ignored by
git. The runners and the app pick it up automatically:

```
local/
├── modules/fusion/<your rig>/   module.toml + scripts: bag -> posed COLMAP dataset + point cloud
├── pipelines/<your rig>.toml    wires it into the generic split / trainer / eval modules
└── pipelines/presets/           your own camera presets
```

Copy `docs/templates/` to get started (`docs/templates/README.md`). `local/` can be a separate
private repository, so your rig never ends up here.

## How selection works

| Category | Select | What choosing does |
|---|---|---|
| `platform` | one | exports `CUDA_HOME`/`PATH`/`LD_LIBRARY_PATH`, and provides the cu130 venvs (`gs`, `grut`) |
| `profiles` | one | overrides GPU-sensitive params of other modules (resolution, image device, densify). `auto` picks by GPU name, else by memory; only the selected profile file is read |
| `trainers` | one | fills every `slot = "trainers"` node (train **and** render) |
| `fusion` | one | fills `slot = "fusion"` nodes |
| `ingest`, `sfm` | one | fixed per pipeline today |
| `slam`, `dataset`, `optimize`, `eval` | many | optional nodes, `--enable <node>` |

Optimizations are standardized where possible: floater cleanup, the hold-out split and the
masked metrics are one module each for every trainer and profile (cleanup works on any
standard `.ply`; 3DGUT models are exported to one). What really differs per GPU (resolution,
image device, densify schedule) is expressed as profile overrides, not as copies of modules.
What differs per trainer (mask format, resolution handling, rendering) lives in that trainer's
own `prepare.py` / `render.py`.

## Usage

```bash
bin/gsp doctor                                 # is this machine ready for each module?
bin/gsp list                                   # modules by category
bin/gsp show trainers.inria3dgs --profile rtx4060   # params after the profile is applied
bin/gsp run platform.cuda13 --out data/out/check    # toolkit + venv sanity check

# any video
bin/gsp pipeline pipelines/video_to_splat.toml --input video=data/in/clip.mp4 --preset gopro-wide

# any ROS 2 bag (360 camera: cut into 4 pinhole views)
bin/gsp pipeline pipelines/ros2bag_to_splat.toml --input bag=data/in/my_bag \
    --set frames.equirect_views=4 --set sfm.camera_model=PINHOLE --select trainers=3dgut

# your rig, with LiDAR depth supervision
bin/gsp pipeline local/pipelines/myrig.toml --input bag=data/in/my_rig_bag --enable depth
```

Common flags: `--profile auto|rtx4060|vram12|vram16|rtx4090`, `--select <category>=<module>`,
`--set <node>.<param>=<value>`, `--preset <name>`, `--enable <optional node>`,
`--name <run>`, `--from <node>` (resume), `--dry-run` (print wiring and params only).

Each run writes `data/out/<run>/run.json` (exact settings, git commit, node states) and each
step `<node>/<entry>.status.json` (state, stage, progress, metrics). `bin/gsp status` shows the
newest run; Ctrl+C stops the running step cleanly. Details: `docs/MODULES.md`, "Status, run
record, stopping".

## App

`app/` is the Rust desktop app (**GSP Studio**) and a Rust runner (`gsp-cli`, same commands and
files as `bin/gsp`). The GitHub Releases have it prebuilt: download the tarball, unpack, run
`./setup.sh`, then `bin/gsp-studio`. From source: `cd app && cargo build --release &&
./target/release/gsp-studio`. See `app/README.md`.

## Setup

Needs Linux, an NVIDIA GPU with its driver, the CUDA 13 toolkit (`/usr/local/cuda-13.*`), and
[uv](https://docs.astral.sh/uv/). Also `ffmpeg` (videos) and COLMAP 3.12 or newer (camera poses)
on PATH, e.g. `sudo apt install ffmpeg colmap` if your distro's COLMAP is new enough.

```bash
./setup.sh            # torch + the Inria rasterizers + gsplat in ~/venvs/3dgs (Inria 3DGS, gsplat)
./setup.sh --3dgut    # also NVIDIA 3DGUT in ~/src/3dgrut (slow: builds kaolin)
./setup.sh --ros      # also ~/venvs/ros for ROS 2 bags (ROS 2 must be installed)
bin/gsp doctor        # what each step needs and whether this machine has it
```

`setup.sh` is safe to rerun. Other locations: `--venvs DIR`, `--3dgrut-dir DIR`, `--cuda DIR`;
it writes them to `config/local.toml` (git-ignored; see `config/local.example.toml`). The app's
**Setup** tab shows the same check as `bin/gsp doctor`, with the fix for anything missing.

See `docs/MODULES.md` before adding a module.

## License

MIT (`LICENSE`), except third-party code under `vendor/`.

`vendor/gaussian-splatting/` is Inria / MPII's Gaussian-Splatting code under its own license
(`vendor/gaussian-splatting/LICENSE.md`): research and evaluation only, no commercial use without
their consent. That applies to the `inria3dgs` trainer. 3DGUT and gsplat are installed separately
under their own licenses.
