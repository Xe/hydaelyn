# Hydaelyn

Hydaelyn is an immutable Arch Linux distribution for x86-64 UEFI VMs.
It uses a read-only EROFS root with native Zstandard compression and dm-verity.
A separate ext4 partition stores `/var` across all OS updates.

## Build and release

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

## Enroll a VM

Create a fleet input file with one record for each user.
Replace the example key with a full OpenSSH public key.
Keep each UID stable across fleet releases.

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

Build the signed fleet bundle and enrollment disk.

```sh
scripts/build-fleet example v2026.12.06 users.json "$FLEET_FINGERPRINT" enrollment
```

### Enroll with cloud-init

Publish the versioned `fleet_*.raw`, `SHA256SUMS`, and `SHA256SUMS.gpg` from
`enrollment` in the same HTTPS directory on Tigris or another sysupdate server.
End the directory URL with the fleet name passed to `scripts/build-fleet`.
Upload the image before replacing the manifest and its signature.

Give each VM a NoCloud seed with a unique `instance-id` in `meta-data`.
On Proxmox, use a custom cloud-init user-data snippet with this content.

```yaml
#cloud-config
write_files:
  - path: /var/lib/hydaelyn/fleet-seed-url
    owner: root:root
    permissions: '0600'
    content: |
      https://BUCKET.t3.tigrisfiles.io/fleets/example
```

Hydaelyn uses cloud-init for `write_files` and systemd-networkd for networking.
On first boot, sysupdate verifies the manifest with the fleet key from the
base image. Hydaelyn activates the confext and makes its accounts and SSH
keys available. The URL and active confext persist across reboots.

Publish a higher CalVer to update the fleet. Hydaelyn checks daily. To check
immediately, run `sudo systemctl start hydaelyn-fleet-update.service`.

### Enroll with a local disk

Clone the installation QCOW2. Give each VM a unique firmware UUID and its own
writable OVMF variables disk. Attach `enrollment/enroll.img` as a read-only
drive and boot from the system disk. Remove the enrollment drive after the
first successful SSH login.

For a fleet update, copy the new `fleet_*.raw`, `SHA256SUMS`, and
`SHA256SUMS.gpg` to a directory on the VM. Run
`sudo hydaelyn-enroll DIRECTORY` from an existing admin session.
Test the new key in a second session before you close the first session.

## Update and recover

The system stages a base update each day. To stage an update immediately,
run `sudo systemctl start hydaelyn-update.service`. Reboot to use the
candidate. systemd-boot selects the previous working entry after three
failed candidate boots. The firmware boot menu also lets you select the
previous entry manually.

Keep access to the VM console. If no SSH key works, restore access through
the hypervisor with the correct signed enrollment media and a recovery
environment that can mount the VM state disk. The state stores the active
fleet, so a base rollback preserves the current fleet policy.

## K3s

Use one role configuration extension per node. Run
`scripts/build-k3s-role server server.yaml k3s-role.raw` for a server.
Use `agent` and an agent configuration with `server: https://SERVER:6443`
for a worker. The files use the native K3s YAML format.
Set a unique `node-name` in each node configuration.

Copy the role extension to `/var/lib/confexts/k3s-role.raw` as root.
Run `sudo systemctl reload-or-restart systemd-confext.service`.
On an agent, install the join token at
`/var/lib/hydaelyn/k3s/agent-token` with mode `0600`.
Then stage and activate K3s as root.

```sh
sudo hydaelyn-k3s stage
sudo hydaelyn-k3s activate
```

The server stores its generated token in `/var/lib/rancher/k3s/server`.
The server writes its admin kubeconfig to `/var/lib/rancher/k3s/k3s.yaml`.
Update servers before agents. Back up cluster state before a Kubernetes
minor-version update.

The base kernel has NFSv3 and NFSv4 modules. Host mounts and built-in Kubernetes
NFS volumes need `mount.nfs` from `nfs-utils`. Supply it through a separate
system extension on nodes that mount NFS.

## Local tests

Run `tests/host` for checks that do not start a VM.
Run `tests/release-smoke` for the base release tests.
The local release tests run one 768 MiB VM at a time.
The GitHub Actions workflow also runs the two-node K3s test.
The image build and VM tests put large temporary files in `mkosi.work/`.
