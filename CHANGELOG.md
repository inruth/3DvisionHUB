# Changelog

Notable changes per release. Versions follow `app/Cargo.toml`; downloads are on the
[Releases](https://github.com/inruth/3DvisionHUB/releases) page.

## Unreleased

- One runner: `bin/gsp` now runs `gsp-cli` (Rust) instead of its own Python copy of the runner;
  same commands and flags (`bin/gsp help` lists them). In a git checkout it builds or rebuilds
  `gsp-cli` when needed; `setup.sh` builds it once and installs Rust with rustup if it is missing.
  Release bundles are unchanged (`bin/gsp-cli` prebuilt).
- Python tests in `tests/` (no GPU needed): COLMAP model I/O, hold-out split, fit helpers, failure
  classification, runner progress lines.
- Code style: Rust formatted with `cargo fmt` (`app/rustfmt.toml`), Python linted and formatted
  with ruff (`ruff.toml`). CI checks formatting, lint and the Python tests.

## 0.5.0 (2026-12-18)

- `slam.loop2d`: loop matching only tries submap pairs close enough to match and correlates only
  the area a submap can move into; about 2x faster on short walks and close to linear in time
  on long ones (was quadratic).
- `eval.masked_metrics`: images are read on worker threads while the GPU scores, and the colour fit
  runs on the GPU; about 1.7x faster (208 views: 78 s -> 45 s), same scores.
- Releases: only the 3 newest app releases are kept; publishing a new one deletes older
  releases (their git tags stay). The sample dataset release is not affected.
- GSP Studio: the Runs tab refreshes every 5 s when nothing is running (every 0.5 s while a run
  is), re-reads a log only when it changed, and looks up the run's splats only on refresh.

## 0.4.0 (2026-12-16)

- Sample dataset: `scripts/get-sample.sh` downloads a small cut of the CC BY 4.0 single-tree
  dataset (photos with camera poses) into `data/in/sample-tree`.
- New pipeline `colmap_to_splat`: photos with known camera poses straight to a splat, no SfM.
- "Score on held-out views" option in the video and COLMAP pipelines (enables split, render, eval).
- `eval.masked_metrics` runs in the `gs` environment, so scores work without 3DGUT.
- Contributing guide, code of conduct, security policy, issue and pull request templates.
- README shortened to quick start, setup and links; reference material moved to `docs/GUIDE.md`.
- Sample results for the three trainers in `docs/GUIDE.md`, with a held-out photo and render in the README.
- *Open in SuperSplat* serves the file under a random token, so other web pages cannot guess its URL.

## 0.3.0 (2026-12-15)

- GSP Studio: *Choose file* / *Choose folder* for inputs, using the desktop's own dialog.
- GSP Studio: per-step settings fold into *Advanced*, so a first run fits on one screen.
- GSP Studio: *Open in SuperSplat*, *Show file* and *copy path* for every splat a run made.
- README quick start.

## 0.2.0 (2026-12-15)

- First public release: the whole repository plus prebuilt `gsp-studio` and `gsp-cli`, built on
  Ubuntu 22.04 (glibc 2.35 or newer).
- GPU profiles for 8, 12, 16 and 24 GB cards, picked automatically from the card's memory;
  `TORCH_CUDA_ARCH_LIST` from the card.
- `setup.sh`, `bin/gsp doctor` and GSP Studio's Setup tab check what is installed.
- CI builds and tests every push and checks that both runners plan the same runs.
