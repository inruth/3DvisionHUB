# Contributing

Thanks for helping. Bug reports, new modules (trainers, SfM tools, dataset steps), camera presets
and fixes are all welcome.

## Before you start

- For anything bigger than a small fix, open an issue first and describe what you want to change,
  so we can agree on the approach before you spend time on it.
- Questions and ideas go to [Discussions](https://github.com/inruth/3DvisionHUB/discussions).
- Security problems: see [SECURITY.md](SECURITY.md), not a public issue.

## Set up

```bash
./setup.sh                         # Python environments (add --3dgut / --ros for those parts)
cd app && cargo build              # GSP Studio and gsp-cli (Rust stable)
scripts/get-sample.sh              # small dataset for trying changes
```

`bin/gsp doctor` shows what is installed. Your machine-specific paths go in `config/local.toml`
(git-ignored; see `config/local.example.toml`).

## How the code is laid out

- `modules/<category>/<name>/`: one step of a pipeline, described by its `module.toml`.
  `docs/MODULES.md` is the contract: entries, inputs and outputs, params, environment variables.
- `pipelines/*.toml`: which modules run in what order.
- `bin/gsp` (Python) and `app/` (Rust: `gsp-core`, `gsp-cli`, `gsp-studio`) are two runners for
  the same files. They must plan identical runs.
- `vendor/`: third-party code with our changes listed in `vendor/README.md`.

## Adding a module

1. Copy the closest existing module and change its `module.toml`.
2. Declare everything it needs in `[check]` so `gsp doctor` and the Setup tab can report it.
3. Check the wiring without a GPU: `bin/gsp pipeline <pipeline> --input ... --dry-run`.
4. Run it once for real and include the run's summary (and the GPU you used) in the pull request.

A new sensor rig goes in `local/` first (see `docs/templates/README.md`). Only generic parts
belong in this repository.

## Checks to run

```bash
cd app && cargo fmt --all && cargo test --workspace && cargo clippy --workspace && cd ..
uvx ruff@0.14.0 check && uvx ruff@0.14.0 format         # Python lint and formatting (settings in ruff.toml)
uv run --no-project --python 3.11 --with-requirements tests/requirements.txt python -m pytest -q tests
```

The Python tests in `tests/` need no GPU; add one when you change code in `lib/` or a module
step that runs without a GPU. CI runs all of the above, and also checks that `bin/gsp` and `gsp-cli` print the same plan for every pipeline. If you change
how the runner plans, resolves params or picks modules, change both runners and run a dry-run with
each.

## Pull requests

- One change per pull request, with a short description of what and why.
- Say how you tested it (dry-run, real run on which GPU, sample dataset).
- Update `docs/MODULES.md`, the README or `CHANGELOG.md` when behaviour changes.
- Changes to `vendor/` need a line in `vendor/README.md` saying what was changed and why.

By contributing you agree that your contribution is licensed under the MIT license of this
repository (code under `vendor/` keeps its own license).
