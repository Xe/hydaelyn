---
title: Create your own fleet configuration
navbar: Create a fleet
description: Define accounts, SSH keys, reboot policy, and extensions before you sign a fleet image.
---

# Create your own fleet configuration

[Build your own fleet confext](custom-fleet.md) covers the experimental Yeet workflow.

A fleet shares one account list and update policy across its nodes.
This example creates a fleet called `lab` with one administrator.
You need Python 3, OpenSSH tools, and your SSH public key.
Run the commands from the Hydaelyn repository root.

## Create the first account

Choose a fleet name that matches `[a-z][a-z0-9_-]{0,30}`.
Use the same name for the build and the last part of the fleet URL.

Create the directory with `mkdir -p dist/fleets/lab`.
Save this example as `dist/fleets/lab/users.json`.
Git ignores `dist/`, so keep a separate backup of the configuration.

```json
{
  "users": [
    {
      "name": "operator",
      "uid": 21000,
      "admin": true,
      "keys": ["ssh-ed25519 REPLACE_WITH_PUBLIC_KEY"]
    }
  ],
  "automatic_reboots": false,
  "extensions": []
}
```

Replace the entire string inside `keys` with one line from your `.pub` file.
Use only public keys. Anyone with the matching private key can use
`run0` as this administrator to get root access without a password.

For each additional account, add an object to `users`.

- Use a unique name with the same format as the fleet name.
  Hydaelyn reserves `hydaelyn-admin` and `systemd-journal`.
- Choose a unique integer UID from 20000 through 59998.
  Keep each UID stable so that files retain the correct owner.
- Give each account at least one public key. Put each key in a separate string.
- Set `admin` to `false` for ordinary accounts. Keep at least one administrator.

## Choose the update policy

The example leaves reboots under your control and requests no extensions.
Both values match the defaults. If you have an older account array,
use it as the value of `users` to add policy fields.

- To reboot each node after it stages a base update, set `automatic_reboots` to `true`.
  Each node uses its own timer.
- To request extensions, list each name once in `extensions`.
  For example, use `["tailscale", "k3s"]`. Hydaelyn also supports `gvx` and `gvisor`.
  Removing a name does not uninstall the extension.

K3s needs a role configuration. For Tailscale, run `run0 tailscale up` on each node.
See [extension policy](enrollment.md#set-reboot-and-extension-policy) for details.

## Check the configuration locally

Run the account and policy checks from the fleet builder.
This command writes temporary files only. It needs no signing key.

```sh
PYTHONPATH=scripts python3 -B - dist/fleets/lab/users.json <<'PY'
import json
import runpy
import sys
import tempfile
from pathlib import Path

builder = runpy.run_path("scripts/build-fleet")
policy = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
with tempfile.TemporaryDirectory() as directory:
    builder["build_fleet"](Path(directory), policy)
print("Fleet configuration passed")
PY
```

If the check fails, correct the account or policy in the error message.
For a key error, check the original file with `ssh-keygen -lf ~/.ssh/id_ed25519.pub`.
Use your actual public key path. Compare the fingerprint with the one from the account owner.

## Use the configuration

1. Follow [Prepare the build](publishing.md#prepare-the-build). The base image must trust your fleet signing key.
2. Skip the sample account file. In the [Yeet recipe](publishing.md#run-yeet), replace `fleet-users.json` with `dist/fleets/lab/users.json`.
3. Set `FLEET=lab` instead of `FLEET=example`. Build the image with your fleet signing fingerprint.
4. [Enroll a test node](enrollment.md) with `dist/fleets/lab/VERSION/enroll.img` or your own HTTPS channel ending in `/lab`.
5. Connect with `ssh operator@HOST`. Check that `id -u` prints `21000` and `run0 id -u` prints `0`.

For key rotation, add the new key alongside the old key in a new release.
Test a fresh SSH connection with the new key before you remove the old key in a later release.
