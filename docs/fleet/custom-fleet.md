---
title: "Build your own fleet confext"
navbar: Build a custom fleet
description: Create a signed fleet configuration from scratch, enroll Hydaelyn machines and distribute updates with Yeet.
---

# Build your own fleet confext

Use [Yeet v0.16.0](https://github.com/TecharoHQ/yeet/releases/tag/v0.16.0)
for this experimental workflow. Use a disposable
Hydaelyn VM with the new activation helper and console access. The local
image tests do not establish that first boot works on your provider.
For existing installations, see [legacy publishing](publishing.md).

## Start an independent fleet

On Linux, install Git, GnuPG, OpenSSH, Python 3, erofs-utils and Yeet.
From the Hydaelyn checkout, create a new repository.

```sh
git init ../example-fleet
cp example/fleet/{.gitignore,fleet.json,yeetfile.js} ../example-fleet/
cd ../example-fleet
python3 - <<'PY'
import json
from pathlib import Path
path = Path("fleet.json")
fleet = json.loads(path.read_text())
fleet["users"][0]["keys"] = [(Path.home()/".ssh/id_ed25519.pub").read_text().strip()]
path.write_text(json.dumps(fleet, indent=2) + "\n")
PY
```

The [complete Yeetfile](../../example/fleet/yeetfile.js) reads
[fleet.json](../../example/fleet/fleet.json). Alice has UID 20000 and a
private group with the same ID. Keep each UID stable. Allocate new IDs from
20000 through 59998. Never reuse an ID while its old files exist.

Add users to `users` with a unique name, UID and public keys. Set
`admin` to false for ordinary users. Keep at least one administrator.
The recipe grants administrators membership in `hydaelyn-admin` and
`systemd-journal`. A channel publisher can install privileged units.
Trust each publisher as a host administrator.

## Build and inspect the images

Use an OpenPGP signing key to authenticate channel manifests. Your SSH
key controls login. Keep both private keys outside the repository.

```sh
gpg --quick-generate-key 'Example fleet <fleet@example.org>' ed25519 sign 1y
gpg --list-secret-keys --with-fingerprint
export FLEET_SIGNING_FINGERPRINT='REPLACE_WITH_FULL_FINGERPRINT'
export FLEET_BASE_URL=https://updates.example.org/stable
unset FLEET_DESTINATION FLEET_ACTIVATE
yeet
```

The recipe calls `calver.now()` once for both architectures. To reproduce
a release, set `HYDAELYN_VERSION` or replace the call with
`calver.at("2026-12-31T18:42:00Z")`. This gives `v2026.12.31.1842`.
Wait for the next UTC minute before publishing changed content.

The recipe reads JSON with `file.readJSON()`. It writes home rules with
`file.write()` and creates extension markers with `file.touch()`. Both
create parent directories. Use `file.read()` for plain text.

The recipe uses the same explicit steps as this small example.

```js
const records = userdb.build({
  accounts: [{name: "alice", uid: 20000, groups: ["operators"]}],
  groups: [{name: "operators", gid: 50000}],
});
// Inside the confext build callback:
file.merge(records, out + "/etc/userdb");
```

Userdb looks up public records by name and numeric symlink. The private
record contains authorized keys and must have mode 0600. Each membership
has a file such as `alice:operators.membership`. The tmpfiles rule creates
`/var/home/alice` with mode 0700.

```sh
cd dist/sysupdate/fleet-example/amd64
gpg --verify SHA256SUMS.gpg SHA256SUMS
sha256sum -c SHA256SUMS
tree=$(mktemp -d)
fsck.erofs --extract="$tree" "$(ls fleet-example_*.raw | sort -V | tail -1)"
ls -l "$tree/etc/userdb"
cat "$tree/etc/extension-release.d/extension-release.fleet-example"
cd ../../..
```

Check the signing fingerprint. Both images need `ID=hydaelyn`,
`CONFEXT_LEVEL=1` and system scope. The default bootstrap stages updates
only. Build an activation-enabled bootstrap before enrolling a new VM.

## Enroll offline with your own key

Set `FLEET_ACTIVATE=yes` and run `yeet` with `FLEET_DESTINATION` unset.
Keep the intended HTTPS base URL for later updates. Follow the
[offline enrollment steps](enrollment.md#experimental-offline-channel-enrollment)
to create a signed bundle and an independent seed disk. You can use your
own signing key without rebuilding the OS.

## Publish and enroll

Configure a Tigris bucket with an HTTPS endpoint that serves the same prefix.
Supply credentials through the AWS SDK environment. For another compatible
store, set `AWS_ENDPOINT_URL_S3` and the provider's region.

```sh
export AWS_REGION=auto
export FLEET_DESTINATION=s3://example-bucket/stable
export FLEET_ACTIVATE=yes
yeet
bootstrap=bootstrap/fleet-example/amd64/fleet-example-updates.raw
curl -fsS "$FLEET_BASE_URL/$bootstrap" -o /tmp/example-bootstrap.raw
cmp "dist/sysupdate/$bootstrap" /tmp/example-bootstrap.raw
sha256sum "dist/sysupdate/$bootstrap"
```

Pin the digest of the locally built bootstrap in trusted provisioning data.
The bootstrap installs the channel key, so a digest obtained only from
the download server cannot authenticate that key. Authenticate a replacement
bootstrap separately when changing the source or key.

```yaml
version: 1
hostname: example-01
confexts:
  - url: https://updates.example.org/stable/bootstrap/fleet-example/amd64/fleet-example-updates.raw
    sha256: "<replace with the local digest>"
```

Supply this through [instance metadata or CIDATA](enrollment.md).
Watch the serial console for provisioning completion and then required
configuration readiness. The second step waits for the initial payload.

## Check access and publish changes

```sh
ssh alice@example-01
systemd-confext status
userdbctl user alice
id alice
stat /var/home/alice
systemctl status yeet-required.target yeet-ensure@fleet-example.service
systemctl list-timers yeet-sysupdate@fleet-example.timer
run0 id
```

Add a second administrator with a distinct UID. Run `yeet` again with
the same publication environment. Wait for the timer or request an update.

```sh
run0 systemctl start yeet-sysupdate@fleet-example.service
journalctl -u yeet-sysupdate@fleet-example.service -b
```

For key rotation, first add the new key and test a separate login.
Remove the old key in the next release. Use `ssh -o IdentitiesOnly=yes -i`
with each key to check acceptance and rejection. To remove an account,
delete its JSON entry and publish again. Existing home data remains.

## Customize and recover

Set `automatic_reboots` to true or add `tailscale`, `k3s`, `gvx` or
`gvisor` to `extensions`. Use `file.merge("./etc", out + "/etc")` inside
the callback for additional files or systemd units. Give each independent
fleet a distinct component and publication prefix. Avoid shared filenames,
UIDs and GIDs across extensions.

On failure, use the console to inspect the provisioning and update journals.
Check the bootstrap digest, manifest signer, release metadata and conflicting
identities. If a release has incorrect contents, publish a corrected higher
version. Never restore a revoked key just to recover access. A previously
activated payload remains outside the staging directory during outages.
