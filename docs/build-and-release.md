# Build and release

Install mkosi 26, pacman, the Arch keyring, erofs-utils with zstd, systemd-repart
257 or later, ukify, QEMU, OVMF, GnuPG, and mtools. The Fedora build includes
the packages listed in the GitHub Actions workflow.

Generate a distinct OpenPGP ECDSA P-384 key for each trust domain.
Keep the fleet private key with the fleet operator.
The release job needs only the release private key.

```sh
gpg --quick-generate-key 'Hydaelyn OS Releases' nistp384 sign 2y
gpg --quick-generate-key 'Hydaelyn Fleet Access' nistp384 sign 2y
gpg --output release.gpg --export "$RELEASE_FINGERPRINT"
gpg --output fleet.gpg --export "$FLEET_FINGERPRINT"
scripts/build v2026.12.06 https://BUCKET.t3.tigrisfiles.io/stable/x86-64 release.gpg fleet.gpg
```

The build puts the installation image and update artifacts under
`dist/v2026.12.06/`. The first release of a UTC day uses `vYYYY.MM.DD`.
Additional releases on that day use `.1`, `.2`, and later numbers.
Set `Snapshot=` in `mkosi.conf` to select a dated Arch Linux Archive repository.

Create a public Tigris bucket and a release environment in GitHub Actions.
Restrict the release environment to protected tags and the default branch.
Set these repository variables.

- `TIGRIS_BUCKET` — public bucket name
- `HYDAELYN_RELEASE_PUBLIC_KEY` — base64 of the binary release key export
- `HYDAELYN_FLEET_PUBLIC_KEY` — base64 of the binary fleet key export
- `HYDAELYN_RELEASE_SIGNING_FINGERPRINT` — release signing key fingerprint

Set `TIGRIS_ACCESS_KEY_ID`, `TIGRIS_SECRET_ACCESS_KEY`, and
`HYDAELYN_RELEASE_PRIVATE_KEY` as release environment secrets.
Use a bucket-scoped Tigris write credential.
Export a dedicated CI signing key with no interactive passphrase requirement.
Encode the secret OpenPGP export with base64 before you add it to GitHub.

Push a protected CalVer tag to build and publish the base and K3s images.
Run the workflow manually on the default branch to publish K3s alone.
The workflow publishes a signed checksum beside each installation disk.
