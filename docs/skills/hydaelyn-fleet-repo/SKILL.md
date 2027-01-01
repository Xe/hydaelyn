---
name: hydaelyn-fleet-repo
description: Create a standalone Hydaelyn fleet repository, generate a dedicated GPG signer, build pinned Yeet confexts and set up GitHub Actions publication. Use for new fleet channels or moving publication into CI.
---

# Create a Hydaelyn fleet repository

Use [Xe/fleet](https://github.com/Xe/fleet) as a working example.
Start with the [Hydaelyn recipe](https://github.com/Xe/hydaelyn/tree/main/example/fleet).
Copying Xe's policy would give Xe administrator access to the new machines.

## Prepare the repository

- Identify the repository, fleet name, administrator SSH public keys, HTTPS base URL and matching S3 prefix.
  For a migration, keep the legacy fleet name and UID assignments.
  Use a new prefix for an independent signer.
- Copy `.gitignore`, `fleet.json` and `yeetfile.js` from `example/fleet/`.
  Change `fleet-example` to the intended component, such as `fleet-lab`.
  Use [the policy skill](../hydaelyn-fleet/SKILL.md) to replace the example account.
  Assume that anyone can read published images.
- Use Yeet v0.16.0 on Linux. Check the release checksum as in
  [install-yeet](https://github.com/Xe/fleet/blob/main/install-yeet).
  Make an initial commit before building. Check that no credentials or private keys are staged.

## Create a dedicated CI signer

Use a separate signing key for each trust boundary. Never export a personal key or the OS release key.
If a channel already exists, use its approved signer. Replacing it requires distributing a new trusted bootstrap.

For a new unattended signer, use a private directory outside the checkout.
The following Bash commands generate an unencrypted Ed25519 signing key.
Set `identity` to the operator's public name and email first.

```bash
set -euo pipefail
umask 077
: "${identity:?Set the fleet signing identity}"
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
gpg --batch --pinentry-mode loopback --passphrase '' \
  --quick-generate-key "$identity" ed25519 sign 1y
fingerprint=$(gpg --batch --with-colons --list-secret-keys |
  awk -F: '$1 == "fpr" && !seen++ {print $10}')
export FLEET_SIGNING_FINGERPRINT="${fingerprint:?Missing signing key}"
gpg --list-keys --fingerprint "$FLEET_SIGNING_FINGERPRINT"
```

Check the full fingerprint and expiry. [Back up the key and revocation certificate](../../fleet/custom-fleet.md#create-a-fleet-signing-key) in encrypted storage.
Schedule renewal before expiry. A changed public key export can change the bootstrap hash.
Keep the isolated keyring until you verify the backup and CI import.
Never print the secret key or enable shell tracing.

## Build locally

Use the same fixed Unix timestamp in local builds and CI. The release version still advances with UTC time.
Replace the example URL and component below before running the commands.
Run these commands from the fleet repository with the starter recipe.

```bash
unset FLEET_DESTINATION PUBLISH HYDAELYN_VERSION
export FLEET_BASE_URL=https://updates.example.org/stable
export FLEET_ACTIVATE=yes
component=fleet-lab
yeet -source-date-epoch 1798768106
for arch in amd64 arm64; do
  (
    cd "dist/sysupdate/$component/$arch"
    gpg --verify SHA256SUMS.gpg SHA256SUMS
    sha256sum --check SHA256SUMS
  )
  path="bootstrap/$component/$arch/$component-updates.raw"
  echo "$FLEET_BASE_URL/$path"
  sha256sum "dist/sysupdate/$path"
done
```

Check both manifests against the isolated signer.
Inspect the extracted administrator records, signing key, activation unit and timer links
as described in [the custom fleet guide](../../fleet/custom-fleet.md).
Record each architecture's bootstrap URL and SHA256 in the README.
Build again with a different release minute and check that both bootstrap hashes stay fixed.

## Set up GitHub Actions

Adapt [the workflow](https://github.com/Xe/fleet/blob/main/.github/workflows/publish.yml),
[Yeetfile](https://github.com/Xe/fleet/blob/main/yeetfile.js) and
[pin check](https://github.com/Xe/fleet/blob/main/check-bootstrap) together.

- The starter publishes immediately when `FLEET_DESTINATION` is set.
  Collect both releases first. Check both README pins before calling `sysupdate.publish`.
  Set the destination only for an explicit publish run.
  Xe's recipe uses `PUBLISH=yes` and embeds its public fingerprint and URLs.
  Replace all three values and the component in every file.
- Limit publication to the trusted default branch. Serialize writes to the same prefix.
  Give the workflow `contents: read`. Restrict workflow and recipe changes to trusted administrators.
- For an authorized deployment, set `repo` to the target owner/repository.
  Pipe only the dedicated key to the repository secret with tracing disabled.

```bash
gpg --batch --armor --export-secret-keys "$FLEET_SIGNING_FINGERPRINT" |
  gh secret set FLEET_SIGNING_KEY --repo "${repo:?Set the target repository}"
```

- Import the armored key in the signing job. Supply the public fingerprint, base URL and activation setting if using environment variables.
  Set `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` from a credential scoped to the fleet prefix.
  Configure the provider endpoint and region. Keep credentials out of pull request jobs.
- After an authorized push, verify the public bootstrap bytes against the local pins.
  Verify the public manifest signature and payload hashes for each architecture.
  Keep published versions unique. Wait for a new UTC minute before publishing changed content.

For new nodes, use one pinned bootstrap in `confexts` and omit `fleet_url`.
For existing nodes, follow [the migration procedure](../../fleet/enrollment.md#migrate-a-legacy-fleet).
Report the repository, public signing fingerprint, pins and checks performed.
Distinguish a local build from publication and a verified SSH login.
