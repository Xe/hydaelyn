---
title: "Build and release"
navbar: Build and release
description: Build a disk image with mkosi and publish signed updates.
---

# Build and release

Install mkosi 26, pacman, the Arch keyring, erofs-utils with zstd, systemd-repart
257 or later, ukify, QEMU, OVMF, GnuPG, and mtools. The Fedora build includes
the packages listed in the GitHub Actions workflow. Install `genisoimage` to
build the QEMU smoke fixtures.

## Build Rust software into the image

Create each Rust package under `crates/`. The root Cargo workspace shares one
`Cargo.lock` and one `target/` directory across packages.

Run `cargo test --locked --workspace` from the repository root. For a local
static release build, install the `x86_64-unknown-linux-musl` Rust target
and a musl C compiler for the TLS library. Run the following command.

```sh
cargo build --locked --release --workspace --target x86_64-unknown-linux-musl
```

`scripts/build` stages the Cargo workspace for mkosi. The build hook installs
`hydaelyn-provision` from `target/x86_64-unknown-linux-musl/release/` into
`/usr/libexec/` in the image. It installs `hydaelyn-fleet` in `/usr/bin/`.
To ship another binary, add its install command
to `mkosi.build.chroot`.

## Generate production keys

These keys sign OS releases and legacy fleet bundles.
For a new Yeet channel, [create a separate fleet signing key](fleet/custom-fleet.md#create-a-fleet-signing-key).
You can enroll nodes with a pinned bootstrap without rebuilding the OS.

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
scripts/build https://hydaelyn.xeiaso.net/img/devel \
  "$keys/release.gpg" "$keys/fleet.gpg"
```

Before signing, run `scripts/unlock-fleet-key` from a terminal.
Enter the passphrase in the GPG pinentry prompt. Then build the fleet image
with the same keyring while gpg-agent has the passphrase cached.

```sh
scripts/unlock-fleet-key "$keys"
GNUPGHOME="$keys/fleet-keyring" scripts/build-fleet example users.json \
  "$(cat "$keys/fleet-fingerprint")" enrollment
```

## Build artifacts and publish

Build commands default to the current UTC minute in `vYYYY.MM.DD.HHMM`
format, such as `v2026.12.06.1623`. The build puts the installation image
and update artifacts under `dist/VERSION/`.
Set `HYDAELYN_VERSION` to use a specific version.
For separate commands that must use the same version, resolve it once with
`scripts/version` and export it as `HYDAELYN_VERSION`.
Existing date-only and sequence-number tags remain valid.
Set `Snapshot=` in `mkosi.conf` to select a dated Arch Linux Archive repository.

The release workflow uploads to the `img/devel/` prefix in the `xe-hydaelyn` bucket.
Installation disks are under `install/`. Sysupdate reads the `base/` and `k3s/` feeds.
The public URL for this prefix is `https://hydaelyn.xeiaso.net/img/devel`.

The channel's [version.json](https://hydaelyn.xeiaso.net/img/devel/version.json)
describes the latest base release. It contains `version`, `image_url`,
`image_sha256`, `checksums_url`, and `signature_url`. The `image_sha256` field
contains the SHA-256 digest of the qcow2 file at `image_url` in lowercase hexadecimal.
The publisher updates this file after
it checks the release artifacts. A K3s-only publish leaves the base release
metadata in place.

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

```sh
version=$(scripts/version)
git tag -s "$version" -m "Hydaelyn $version"
git push origin "refs/tags/$version"
```

### Run a release manually

In GitHub Actions, open **Hydaelyn**. Select **Run workflow** on `main`.
Keep **Release components** set to `full` to build and publish the base and K3s.

```sh
gh workflow run release.yml --ref main -f components=full
```

A full manual release uses the current UTC minute for its CalVer. The
workflow uses this CalVer for the build and publish steps. After the smoke
tests pass, it publishes the signed artifacts and updates `version.json`.
A manual run publishes directly from the selected commit on `main`.

To publish K3s alone, select `k3s`. For a K3s-only release, use the `version`
input or the `HYDAELYN_VERSION` repository variable to override the CalVer.
Tag-triggered runs use the tag version. The workflow publishes a signed
checksum beside each installation disk.
