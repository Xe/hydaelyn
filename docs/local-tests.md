---
title: "Local tests"
navbar: Local tests
description: Run host checks and VM smoke tests.
---

# Local tests

## Host checks

Run `cargo test --locked --workspace` for the Rust tests.
Run `tests/host` for host checks without a VM.
The host checks include failed activation, interrupted updates and the legacy rollback limit.

Use [Yeet v0.16.0](https://github.com/TecharoHQ/yeet/releases/tag/v0.16.0) for the [fleet example](fleet/custom-fleet.md).
Run `YEET=/absolute/path/to/yeet tests/fleet-yeet`.
The test builds both architectures with temporary keys and checks signatures.
It compares the extracted policy with the Python builder and checks offline bundle authentication.
It does not publish artifacts.

## VM checks

Install Yeet v0.16.0 on `PATH` before you build smoke fixtures.
The enrollment scenario covers these cases.

- First boot with a pinned bootstrap and a cached reboot without the channel server.
- Offline enrollment with an independent pinned key or the built-in key.
- Migration from a legacy fleet with a manually installed bootstrap and a cached payload.
- Rejection of an incorrect pin or signer, a fresh SSH login after migration, timer changes and rollback.

Run `tests/release-smoke` for the base release tests.
The local release tests run one 768 MiB VM at a time.
In GitHub Actions, one job builds fixtures for the enrollment, rollback, and
two-node K3s smoke jobs. On release tags, the workflow builds release images
in parallel and waits for all smoke jobs to pass before it publishes.
The image build and VM tests put large temporary files in `mkosi.work/`.
