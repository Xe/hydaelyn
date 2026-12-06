# Local tests

Run `tests/host` for checks that do not start a VM.
Run `tests/release-smoke` for the base release tests.
The local release tests run one 768 MiB VM at a time.
The GitHub Actions workflow also runs the two-node K3s test.
The image build and VM tests put large temporary files in `mkosi.work/`.
