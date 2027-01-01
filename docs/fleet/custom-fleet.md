---
title: "Build your own fleet confext"
navbar: Build a custom fleet
description: Create a signed fleet configuration from scratch, enroll Hydaelyn machines and distribute updates with Yeet.
---

# Build your own fleet confext

Use [Yeet v0.16.0](https://github.com/TecharoHQ/yeet/releases/tag/v0.16.0)
to build a signed configuration extension (confext).
Start with one test VM and keep its console available.
For an existing legacy fleet, see [migration](enrollment.md#migrate-a-legacy-fleet).
For automated releases, see [GitHub Actions](publishing.md#publish-with-github-actions).

## Start an independent fleet

On Linux, install Bash, Git, GnuPG, OpenSSH, Python 3, curl, erofs-utils and Yeet.
Run these commands in Bash from the Hydaelyn checkout.
If your public key has a different path, change it in the example.

```sh
git init -b main ../example-fleet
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
git add .gitignore fleet.json yeetfile.js
git commit -m "feat(fleet): add the initial fleet configuration"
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

## Create a fleet signing key

Use a dedicated OpenPGP key for each channel. The bootstrap carries its
public key. Your SSH key controls login. Keep all private keys outside
the repository.

The [Xe/fleet workflow](https://github.com/Xe/fleet/blob/main/.github/workflows/publish.yml)
signs releases without a passphrase prompt. Anyone with this private key
can sign fleet updates. Protect the key directory and restrict access to CI.
For manual releases, omit `--batch --pinentry-mode loopback --passphrase ''` and set a passphrase.

Choose a new directory. If the directory exists, stop and check its contents.
Replace the example identity.
Use a fresh Bash shell for the rest of this guide. The shell exits on errors.

```sh
set -euo pipefail
export GNUPGHOME="$HOME/.gnupg-fleet-example"
mkdir -m 700 "$GNUPGHOME"
gpg --batch --pinentry-mode loopback --passphrase '' --quick-generate-key \
    'Example fleet <fleet@example.org>' ed25519 sign 1y
fingerprint=$(gpg --batch --with-colons --list-secret-keys |
  awk -F: '$1 == "fpr" && !seen++ {print $10}')
export FLEET_SIGNING_FINGERPRINT="${fingerprint:?Missing signing key}"
gpg --list-keys --fingerprint "$FLEET_SIGNING_FINGERPRINT"
```

Check the full fingerprint against the key you just created.
The key expires in one year. Schedule renewal before expiry.
If the public key export changes, distribute a new bootstrap and pin.
To create a non-expiring key, replace `1y` with `0`.
Keep an encrypted backup of the key and its revocation certificate.
For example, use GnuPG with a separate backup passphrase.

```sh
set -o pipefail
gpg --batch --export-secret-keys "${FLEET_SIGNING_FINGERPRINT:?}" |
  gpg --symmetric --output "$HOME/fleet-example-key.gpg"
gpg --symmetric --output "$HOME/fleet-example-revocation.gpg" \
  "$GNUPGHOME/openpgp-revocs.d/$FLEET_SIGNING_FINGERPRINT.rev"
```

## Build and inspect the images

Replace the HTTPS URL with the public prefix that will serve your images.
Leave the destination unset to keep this build local.

```sh
export FLEET_BASE_URL=https://updates.example.org/stable
export FLEET_ACTIVATE=yes
unset FLEET_DESTINATION HYDAELYN_VERSION
yeet -source-date-epoch 1798768106
```

Use the same fixed Unix timestamp for every build, including CI.
Yeet otherwise uses the Git commit timestamp in the EROFS image.
An ordinary policy change can then change the bootstrap SHA256.
The fixed timestamp keeps the bootstrap stable across policy changes.
It does not freeze the release version.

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
(
cd dist/sysupdate/fleet-example/amd64
gpg --verify SHA256SUMS.gpg SHA256SUMS
sha256sum -c SHA256SUMS
tree=$(mktemp -d)
fsck.erofs --extract="$tree" "$(ls fleet-example_*.raw | sort -V | tail -1)"
ls -l "$tree/etc/userdb"
cat "$tree/etc/extension-release.d/extension-release.fleet-example"
boot=$(mktemp -d)
fsck.erofs --extract="$boot" ../../bootstrap/fleet-example/amd64/fleet-example-updates.raw
gpg --show-keys --fingerprint "$boot/etc/yeet/keys/fleet-example.gpg"
ls -l "$boot/etc/systemd/system/"{timers.target.wants,yeet-required.target.requires}
cat "$boot/etc/systemd/system/yeet-sysupdate@fleet-example.service.d/activation.conf"
)
```

Check the signing fingerprint. Both images need `ID=hydaelyn`,
`CONFEXT_LEVEL=1` and system scope. With `FLEET_ACTIVATE=yes`, the bootstrap requires
the fleet at boot and enables automatic activation. Without this value,
the bootstrap only stages downloads.

## Enroll offline with your own key

Use the local build from the previous step. Keep the HTTPS base URL for later updates. Follow the
[offline enrollment steps](enrollment.md#offline-channel-enrollment)
to create a signed bundle and an independent seed disk. You can use your
own signing key without rebuilding the OS.

## Publish and enroll

Configure a Tigris bucket with an HTTPS endpoint that serves the same prefix.
Supply credentials through the AWS SDK environment. Replace the bucket and prefix.
For another compatible store, use its endpoint and region.

```sh
export AWS_REGION=auto
export AWS_ENDPOINT_URL_S3=https://fly.storage.tigris.dev
FLEET_DESTINATION=s3://example-bucket/stable yeet -source-date-epoch 1798768106
bootstrap=bootstrap/fleet-example/amd64/fleet-example-updates.raw
download=$(mktemp)
curl -fsS "$FLEET_BASE_URL/$bootstrap" -o "$download"
cmp "dist/sysupdate/$bootstrap" "$download"
rm "$download"
sha256sum "dist/sysupdate/$bootstrap"
```

If the comparison fails, stop. Check the public URL and published files.
For ARM64, replace `amd64` with `arm64` in the path and user data.
Pin the digest of the locally built bootstrap in trusted provisioning data.
The bootstrap installs the channel key, so a digest obtained only from
the download server cannot authenticate that key. If the source or signing key changes, authenticate
the replacement bootstrap separately.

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

Add a second administrator with a distinct UID. On the build machine,
repeat the publication command with the same destination and fixed timestamp. Wait for the timer or request an update.

```sh
run0 systemctl start yeet-sysupdate@fleet-example.service
journalctl -u yeet-sysupdate@fleet-example.service -b
```

For SSH key rotation, first add the new key and test a separate login.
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
