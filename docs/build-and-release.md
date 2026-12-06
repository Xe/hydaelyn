# Build and release

Install mkosi 26, pacman, the Arch keyring, erofs-utils with zstd, systemd-repart
257 or later, ukify, QEMU, OVMF, GnuPG, and mtools. The Fedora build includes
the packages listed in the GitHub Actions workflow.

## Generate production keys

Run the key generator from a terminal. Choose a new directory outside the
checkout. At the prompt, enter a passphrase for the fleet key.

```sh
keys="$HOME/hydaelyn-production-keys"
scripts/generate-release-keys "$keys"
```

The script creates separate OpenPGP ECDSA P-384 signing keys with a two-year
expiry. The release key has no passphrase so GitHub Actions can sign unattended.
The passphrase protects the fleet private key in `fleet-keyring/`.
Keep the output directory and its backup private.

Use `release.gpg` and `fleet.gpg` to build a local image.

```sh
scripts/build v2026.12.06 https://hydaelyn.xeiaso.net/img/devel \
  "$keys/release.gpg" "$keys/fleet.gpg"
```

To sign a fleet image with the new key, point GnuPG at the fleet keyring.

```sh
export GPG_TTY="$(tty)"
GNUPGHOME="$keys/fleet-keyring" scripts/build-fleet example v2026.12.06 users.json \
  "$(cat "$keys/fleet-fingerprint")" enrollment
```

## Build artifacts and publish

The build puts the installation image and update artifacts under
`dist/v2026.12.06/`. The first release of a UTC day uses `vYYYY.MM.DD`.
Additional releases on that day use `.1`, `.2`, and later numbers.
Set `Snapshot=` in `mkosi.conf` to select a dated Arch Linux Archive repository.

The release workflow uploads to the `img/devel/` prefix in the `xe-hydaelyn` bucket.
Installation disks are under `install/`. Sysupdate reads the `base/` and `k3s/` feeds.
The public URL for this prefix is `https://hydaelyn.xeiaso.net/img/devel`.

Connect `hydaelyn.xeiaso.net` to the public bucket in Tigris.
The workflow downloads the published files through this domain to check them.
For a different destination, set the repository variables `TIGRIS_BUCKET`,
`HYDAELYN_PUBLIC_ORIGIN`, and `HYDAELYN_PUBLISH_PREFIX` as needed.
Use only the HTTPS origin in `HYDAELYN_PUBLIC_ORIGIN`. Put the object prefix in
`HYDAELYN_PUBLISH_PREFIX`.

Create a `release` environment in GitHub Actions.
Restrict it to protected tags and the default branch.
Set these repository variables.

- `HYDAELYN_RELEASE_PUBLIC_KEY` — base64 of the binary release key export
- `HYDAELYN_FLEET_PUBLIC_KEY` — base64 of the binary fleet key export
- `HYDAELYN_RELEASE_SIGNING_FINGERPRINT` — release signing key fingerprint

Set `TIGRIS_ACCESS_KEY_ID`, `TIGRIS_SECRET_ACCESS_KEY`, and
`HYDAELYN_RELEASE_PRIVATE_KEY` as release environment secrets.
Use a bucket-scoped Tigris write credential.
Use the contents of the matching files from the key generator for the three
`HYDAELYN_*` repository variables and the `HYDAELYN_RELEASE_PRIVATE_KEY` secret.

Push a protected CalVer tag to build and publish the base and K3s images.
Run the workflow manually on the default branch to publish K3s alone.
The workflow publishes a signed checksum beside each installation disk.
