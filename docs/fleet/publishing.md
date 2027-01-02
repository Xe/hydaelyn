---
title: "Build a Hydaelyn fleet image with Yeet"
navbar: Publish fleet policy
description: Build and publish a signed fleet image with Yeet.
---

# Build a Hydaelyn fleet image with Yeet

For a new fleet, start with [Build your own fleet confext](custom-fleet.md).
Keep `fleet.json`, the Yeet recipe and the workflow in a separate repository.
For an existing `fleet_url` installation, see [legacy fleet publishing](#legacy-fleet-publishing)
or [migrate the node](enrollment.md#migrate-a-legacy-fleet).

## Publish with GitHub Actions

[Xe/fleet](https://github.com/Xe/fleet) is a working example.
To change the Xe homelab fleet, edit `fleet.json` there and push to `main`.
The [workflow](https://github.com/Xe/fleet/blob/main/.github/workflows/publish.yml)
publishes both architectures to `s3://xedn/hydaelyn/fleet/homelab`.
The public URL is `https://files.xeiaso.net/hydaelyn/fleet/homelab`.
The [README](https://github.com/Xe/fleet#readme) lists each bootstrap URL and SHA256.
This fleet grants Xe administrator access and enables automatic reboots.

### Adapt the example to your own repository

1. [Create a dedicated signing key](custom-fleet.md#create-a-fleet-signing-key).
   Use the noninteractive key for CI. Keep the encrypted backup outside Git.
2. Review the [Xe recipe](https://github.com/Xe/fleet/blob/main/yeetfile.js).
   Replace its component, fingerprint, HTTPS base URL and S3 destination.
   Use your own `fleet.json` and SSH keys. The images are public.
3. Copy the [Yeet installer](https://github.com/Xe/fleet/blob/main/install-yeet),
   [bootstrap check](https://github.com/Xe/fleet/blob/main/check-bootstrap)
   and workflow into your repository. Keep both scripts executable.
   Change the base URL and component in the check and workflow.
   Set the workflow endpoint and region for your storage provider.
4. Run `yeet -source-date-epoch 1798768106` locally with `PUBLISH` unset.
   Use the same timestamp in CI. Check each local digest with
   `sha256sum dist/sysupdate/bootstrap/*/*/*.raw`.
5. Add your bootstrap URLs and digests to your README in the Xe example format.
   Run `./check-bootstrap`. Keep the URL and SHA256 on consecutive lines.
6. Protect the publishing branch and review changes to the recipe and workflow.
   Only trusted code can safely use the signing key.
   Limit object storage credentials to your fleet prefix.

The Xe recipe collects both builds, runs `./check-bootstrap`, then publishes
only with `PUBLISH=yes`. The Hydaelyn starter recipe uses `FLEET_DESTINATION`
instead. Use the Xe recipe and workflow together for this example.

### Configure Actions secrets

Use the GitHub CLI from your fleet repository. Replace `OWNER/REPO`.
Use the isolated `GNUPGHOME` and full fingerprint from the key setup.
Never export a personal key or a base OS release key to CI.

```sh
set -o pipefail
repo=OWNER/REPO
gpg --batch --armor --export-secret-keys "${FLEET_SIGNING_FINGERPRINT:?}" |
  gh secret set FLEET_SIGNING_KEY --repo "$repo"
gh secret set AWS_ACCESS_KEY_ID --repo "$repo"
gh secret set AWS_SECRET_ACCESS_KEY --repo "$repo"
```

Push to `main`. Check the Actions run. Compare each public bootstrap
with the [local image](custom-fleet.md#publish-and-enroll) before enrollment.
The workflow serializes publication and also supports manual runs on `main`.
If a bootstrap digest changes, investigate the key, URL, recipe and timestamp
before accepting a new pin. An existing node still trusts its installed bootstrap.

## Legacy fleet publishing

Use this section only for nodes that still use `fleet_url`.
The legacy builder produces a zstd EROFS image, a signed sysupdate manifest
and a FAT enrollment disk. The OS fleet keyring authenticates this channel.

### Publish to the legacy Xe channel

Edit `dist/fleets/xe/users.json`. From a terminal with AWS credentials for
the `xe-hydaelyn` bucket, run:

```sh
scripts/publish-xe-fleet
```

The command uses the local `tigris` AWS profile by default. To select another
profile, set `AWS_PROFILE`. The legacy Xe channel is
`https://hydaelyn.xeiaso.net/fleet/xe`.

The command prompts for the passphrase for the fleet key in `$HOME/tmp/hydaelyn`.
Set `HYDAELYN_FLEET_KEYS` to use another key directory. The command builds
a UTC CalVer release, publishes it to the existing Xe channel, and checks
the public signature and image checksum. The enrollment disk stays in
`dist/fleets/xe/VERSION/`.

To retry an interrupted publication, run `scripts/publish-xe-fleet VERSION`.
This reuses the signed files for that version. After editing the policy,
choose a fresh version.

### Prepare the build

1. Open a shell in the Hydaelyn checkout.
2. If Yeet is absent, install it. Use Go 1.26.1 or later to install the version below.
3. Install Python 3, Bash, GNU coreutils, GnuPG, OpenSSH tools, erofs-utils, dosfstools, and mtools.
4. Use the OpenPGP ECDSA P-384 signing key whose public key your Hydaelyn image trusts for fleets.

```sh
GOBIN="$(go env GOPATH)/bin" go install github.com/TecharoHQ/yeet/cmd/yeet@v0.16.0
export PATH="$(go env GOPATH)/bin:$PATH"
```

If you need a new fleet key, follow the [production key setup](../build-and-release.md#generate-production-keys). Your VMs need a base image that includes its public key.

### Set the fleet accounts

Save this example as `fleet-users.json`. Replace the placeholder with a complete line from the operator's SSH public key file.

```json
[
  {
    "name": "operator",
    "uid": 21000,
    "admin": true,
    "keys": ["ssh-ed25519 REPLACE_WITH_PUBLIC_KEY"]
  }
]
```

Give each user a unique UID between 20000 and 59998. Keep existing UIDs stable across releases. Include at least one admin.

### Run Yeet

Save this recipe as `yeetfile.fleet.js` in the checkout.

```js
const fleet = yeet.getenv("FLEET");
const version = yeet.run("./scripts/version").trim();
const fingerprint = yeet.getenv("FLEET_FINGERPRINT");

if (!fleet || !fingerprint) {
  throw new Error("Set FLEET and FLEET_FINGERPRINT.");
}

const output = `dist/fleets/${fleet}/${version}`;
const image = `fleet_${fleet}_${version}.raw`;

$`./scripts/build-fleet ${fleet} ${version} fleet-users.json ${fingerprint} ${output}`;
$`fsck.erofs ${output}/${image}`;
$`cd ${output} && sha256sum --check --strict SHA256SUMS`;
log.println(`Fleet artifacts: ${output}`);
```

Use `gpg --list-secret-keys --keyid-format long --with-subkey-fingerprint` to find the full signing fingerprint. Replace the placeholder below.

```sh
export FLEET=example
HYDAELYN_VERSION=$(scripts/version)
export HYDAELYN_VERSION
export FLEET_FINGERPRINT=REPLACE_WITH_FULL_SIGNING_FINGERPRINT
yeet -fname yeetfile.fleet.js
```

Set `HYDAELYN_VERSION` before you resolve the version to override the UTC
default. Keep the same value for both build and publish.
The output directory contains four files.

| File | Purpose |
| --- | --- |
| `fleet_example_v2026.12.06.1623.raw` | Fleet confext |
| `SHA256SUMS` | sysupdate manifest |
| `SHA256SUMS.gpg` | Detached signature for the manifest |
| `enroll.img` | FAT disk for offline enrollment |

### Publish the fleet

For NoCloud enrollment, publish the first three files to an HTTPS directory that the VM can read. Use a directory that ends in the fleet name. The example uses a public Tigris bucket and the AWS CLI. [Tigris S3 setup](https://www.tigrisdata.com/features/)

Configure AWS CLI credentials with permission to write to `xe-hydaelyn`. If you use a different bucket, set `TIGRIS_BUCKET` to its name. Run this block from the same shell as the build.

```sh
(
  set -eu
  bucket=${TIGRIS_BUCKET:-xe-hydaelyn}
  version=${HYDAELYN_VERSION:?Use the version from the build}
  output="dist/fleets/$FLEET/$version"
  image="fleet_${FLEET}_$version.raw"
  prefix="img/devel/fleets/$FLEET"
  export AWS_REGION=auto AWS_PAGER=""

  aws --endpoint-url https://t3.storage.dev s3api put-object \
    --bucket "$bucket" --key "$prefix/$image" \
    --body "$output/$image" --if-none-match '*' \
    --cache-control 'public,max-age=31536000,immutable'

  for file in SHA256SUMS.gpg SHA256SUMS; do
    aws --endpoint-url https://t3.storage.dev s3api put-object \
      --bucket "$bucket" --key "$prefix/$file" \
      --body "$output/$file" --cache-control 'no-cache,max-age=0,must-revalidate'
  done
)
```

Use `https://hydaelyn.xeiaso.net/img/devel/fleets/example` as `fleet_url` in the VM's NoCloud `user-data`.
[NoCloud example](enrollment.md#enroll-with-a-nocloud-drive)

For offline enrollment, attach `enroll.img` as described in the [local disk instructions](enrollment.md#enroll-with-a-local-disk).

### Update an existing fleet

Keep the fleet name and directory URL. Edit the accounts and choose a later
UTC minute, such as `v2026.12.06.1624`. Set `HYDAELYN_VERSION` to that
version or unset it to generate a fresh one. Run Yeet and publish the new output.

Hydaelyn checks for fleet updates daily. To check immediately, run this command on the VM.

```sh
systemctl start hydaelyn-fleet-update.service
```
