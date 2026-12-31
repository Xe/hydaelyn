---
title: "Local tests"
navbar: Local tests
description: Run host checks and VM smoke tests.
---

# Local tests

Run `tests/host` for checks that do not start a VM.
Run `tests/release-smoke` for the base release tests.
The local release tests run one 768 MiB VM at a time.
In GitHub Actions, one job builds fixtures for the enrollment, rollback, and
two-node K3s smoke jobs. On release tags, the workflow builds release images
in parallel and waits for all smoke jobs to pass before it publishes.
The image build and VM tests put large temporary files in `mkosi.work/`.
