# Security

## Reporting a problem

Please do not open a public issue for a security problem. Report it privately through
[GitHub's private vulnerability reporting](https://github.com/inruth/sensorloom/security/advisories/new).
You should get a reply within a week.

## Supported versions

Fixes go into the next release. Only the latest release is supported.

## What to keep in mind

- Modules run code from this repository and the Python packages `setup.sh` installs, with your
  user's permissions. Review third-party modules (for example in someone else's `local/`) before
  running them.
- Sensorloom Studio's *Open in SuperSplat* serves one chosen `.ply` file on `127.0.0.1` while the app is
  open. It serves nothing else and is not reachable from other machines.
