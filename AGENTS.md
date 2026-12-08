# Repository Guidelines

## Project structure

Hydaelyn builds a bootable Linux image with mkosi. Edit `mkosi.conf` for image settings and `mkosi.repart/` for partition definitions. Files under `mkosi.extra/` follow their installed paths. For example, edit base systemd units under `mkosi.extra/usr/lib/systemd/system/`. K3s extension files live under `extensions/k3s/`.

The Rust provisioner lives in `crates/hydaelyn-provision/`. Build and signing tools live in `scripts/`. The `tests/` directory contains executable host checks and VM smoke tests.

## Build and development commands

Run these commands from the repository root.

- `cargo build -p hydaelyn-provision` compiles the provisioner for the host.
- `scripts/build [VERSION] UPDATE_URL RELEASE_KEYRING FLEET_KEYRING` builds the base image. Supply an HTTPS update URL and both keyring paths. See [Build and release](docs/build-and-release.md) for setup.
- `tests/host` runs checks without starting a VM.
- `tests/release-smoke` runs the base release tests locally. Allow disk space in `mkosi.work/` for temporary VM and image files.

## Coding style and naming

Use four spaces for Rust and Python indentation. Follow the surrounding script’s indentation in Bash. Format Rust changes with `cargo fmt --all`. Use snake_case for Rust functions and descriptive, lowercase names for executable scripts, such as `build-fleet`.

## Testing changes

Run `cargo test -p hydaelyn-provision` for provisioner changes. Name Rust tests after the behavior they check and mark them with `#[test]`. Extend `tests/host` for command-line behavior that can run on the host. For changes that affect boot or enrollment, exercise the affected VM scenario. See [Local tests](docs/local-tests.md).

## Commits and pull requests

Follow the scoped Conventional Commit style in Git history, such as `feat(provisioning): add ec2 and vultr metadata support`. Use `!` before the colon for a breaking change. In a pull request, describe the affected component and user-visible behavior. List the checks you ran and link the related issue when applicable.
