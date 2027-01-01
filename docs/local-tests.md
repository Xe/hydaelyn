---
title: "Local tests"
navbar: Local tests
description: Run host checks and VM smoke tests.
---

# Local tests

[Build your own fleet confext](fleet/custom-fleet.md) covers the experimental Yeet workflow.

Run `YEET=/absolute/path/to/yeet tests/fleet-yeet` with the experimental
Yeet APIs. This builds both architectures with temporary keys, checks
signatures and compares the extracted policy with the Python builder.
It does not publish artifacts.

Run `tests/host` for checks that do not start a VM.
Install Yeet v0.16.0 on PATH before building smoke fixtures. The enrollment
scenario tests pinned bootstrap enrollment, a cached reboot without the
channel server and initial enrollment from a signed offline bundle.
Run `tests/release-smoke` for the base release tests.
The local release tests run one 768 MiB VM at a time.
In GitHub Actions, one job builds fixtures for the enrollment, rollback, and
two-node K3s smoke jobs. On release tags, the workflow builds release images
in parallel and waits for all smoke jobs to pass before it publishes.
The image build and VM tests put large temporary files in `mkosi.work/`.
