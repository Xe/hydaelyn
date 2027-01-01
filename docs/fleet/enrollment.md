---
title: "Enroll a VM"
navbar: Enrollment
description: Enroll a VM with instance metadata or a local enrollment disk.
---

# Enroll a VM

[Build your own fleet confext](custom-fleet.md) covers the experimental Yeet workflow.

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

Setting `"admin": true` adds the account to `hydaelyn-admin` and grants
passwordless root access with `run0`, including over SSH. Members can use
`systemctl` directly to start, stop, or restart services, enable or disable
unit files where writable, reload the manager, reboot, and power off.
For commands that need root file access, use `run0`, for example
`run0 journalctl -b -u hydaelyn-provision.service`.

The image also ships a shell wrapper at `/usr/bin/sudo` for existing scripts.
For example, `sudo -nu root -- id -u` runs through `run0` without prompting.
Run `sudo --help` for supported flags. To pass environment variables, use
`sudo --preserve-env=LANG,TERM` with a command or pass an explicit assignment
such as `sudo KUBECONFIG=/path/to/config k3s kubectl get nodes`.

To use SSH public keys from GitHub, run `scripts/fleet-users-from-github`.
Replace the example logins with your users' GitHub logins.

```sh
scripts/fleet-users-from-github --admin operator=21000 --user developer=21001 > users.json
```

The script uses the lowercase GitHub login as the Linux account name.
It reads each user's keys from `https://github.com/LOGIN.keys`.
Use the same UID and role assignments each time you generate the file.
Review the keys before you sign the fleet image.

### Set reboot and extension policy

To set fleet policy, pass a JSON object to `scripts/build-fleet`. Put your
existing array of user records in `users`. Replace the example key with a
full OpenSSH public key.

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
  "automatic_reboots": true,
  "extensions": ["k3s"]
}
```

`automatic_reboots` defaults to `false`. With `true`, the VM reboots after it
successfully stages a new base update. Each VM follows its own update timer.

`extensions` accepts any combination of `tailscale`, `k3s`, `gvx`, and [`gvisor`](../extensions/runtimes.md). It defaults to
an empty list. Nodes install the selected extensions from the signed release feed.

Tailscale starts automatically. Run `run0 tailscale up` on each new node to
join your tailnet. Nodes need a base image with the Tailscale fleet installer.
K3s also requires a role configuration. Removing a name from the list leaves
the installed extension in place. See [Tailscale updates](../extensions/tailscale.md) and
[K3s configuration and updates](../extensions/k3s.md).

### Build and sign the fleet bundle

Build the signed fleet bundle and enrollment disk.

```sh
scripts/build-fleet example users.json "$FLEET_FINGERPRINT" enrollment
```

Use the fleet signing key whose public key is in the base image.
If you use a separate fleet keyring, follow the [fleet signing example](../build-and-release.md#generate-production-keys).

To run this build from a Yeetfile, see [Build a fleet image with Yeet](publishing.md).

### Enroll with a NoCloud drive

Publish the versioned `fleet_*.raw`, `SHA256SUMS`, and `SHA256SUMS.gpg` from
`enrollment` in the same HTTPS directory on Tigris or another sysupdate server.
End the directory URL with the fleet name passed to `scripts/build-fleet`.
Upload the image before replacing the manifest and its signature.

Give each VM a NoCloud seed with a unique `instance-id` in `meta-data`.
Use a VFAT or ISO9660 volume labeled `CIDATA`. Save this YAML in `user-data`.

```yaml
version: 1
hostname: hydaelyn-example-01
fleet_url: https://hydaelyn.xeiaso.net/img/devel/fleets/example
```

The native format requires `version: 1` and at least one of `hostname`,
`fleet_url`, `confexts`, or `sysexts`. Hydaelyn uses `vendor-data` as a fallback for each field.
If both files omit the hostname, Hydaelyn uses `local-hostname` from `meta-data`.
An explicit `systemd.hostname=` kernel parameter takes priority.

Hydaelyn also accepts the existing snippet below. The first line must be
exactly `#cloud-config`.

```yaml
#cloud-config
hostname: hydaelyn-example-01
write_files:
  - path: /var/lib/hydaelyn/fleet-seed-url
    owner: root:root
    permissions: '0600'
    content: |
      https://hydaelyn.xeiaso.net/img/devel/fleets/example
```

Leave the NoCloud drive attached to apply the hostname at each boot.
Systemd-networkd configures networking.
On first boot, sysupdate verifies the manifest with the fleet key from the
base image. Hydaelyn activates the confext and makes its accounts and SSH
keys available. The URL and active confext persist across reboots.

On EC2 and Vultr, supply the same YAML as instance user data.
If you attach a NoCloud drive, Hydaelyn reads the drive first.
[EC2 instructions](../deploy/aws.md) · [Vultr instructions](../deploy/vultr.md)

For provisioning errors, run
`run0 journalctl -b -u hydaelyn-provision.service` from the VM console.

Publish a higher CalVer to update the fleet. Hydaelyn checks daily. To check
immediately, run `systemctl start hydaelyn-fleet-update.service`.

### Merge extensions on first boot

Put these lists in trusted instance user data. They work with both
`#cloud-config` and native version 1 YAML. You can omit either list.
You do not need a fleet URL.

```yaml
#cloud-config
confexts:
  - https://updates.example.org/stable/bootstrap/ingressd/amd64/ingressd-updates.raw
sysexts:
  - https://updates.example.org/tools.raw
```

Use a mapping to change the installed filename or check a digest.
Both `name` and `sha256` are optional. Replace the example digest with
the SHA-256 value from a trusted source.

```yaml
#cloud-config
sysexts:
  - url: https://updates.example.org/tools_v1_amd64.raw
    name: tools
    sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
```

Without a digest, you trust the HTTPS server to supply system files and
signing keys. The Yeet channel signature does not authenticate its bootstrap.

Hydaelyn downloads all images before it merges them. It stores confexts
in `/var/lib/confexts/` and sysexts in `/var/lib/extensions/`. The
filename must match the image's extension release name. Hydaelyn reserves
`fleet.raw` for enrollment.

After a successful first run, Hydaelyn records `/var/lib/hydaelyn/extensions-provisioned`,
even if both lists were empty. Later boots use the installed images and
ignore list changes. A failed download or merge allows another attempt.

A Yeet bootstrap with a timer link schedules hourly downloads. Check the
example timer with `systemctl is-active yeet-sysupdate@ingressd.timer`.
The timer stages updates without activating them.

### Enroll with a local disk

Clone the installation QCOW2. Give each VM a unique firmware UUID and its own
writable OVMF variables disk. Attach `enrollment/enroll.img` as a read-only
drive and boot from the system disk. Remove the enrollment drive after the
first successful SSH login.

For a fleet update, copy the new `fleet_*.raw`, `SHA256SUMS`, and
`SHA256SUMS.gpg` to a directory on the VM. Run
`run0 hydaelyn-enroll DIRECTORY` from an existing admin session.
Test the new key in a second session before you close the first session.

## Experimental offline channel enrollment

Use a stock image with offline channel support. Build an activation-enabled
[custom fleet](custom-fleet.md) with your own signing key. Yeet puts the
public key in the bootstrap. Keep the private key on the signing machine.

Use two read-only disks for first boot. The `HYDAELYN` disk holds the signed
images. A separate trusted `CIDATA` disk pins the bootstrap. If your cloud
provider supplies trusted user data, you can supply the same YAML there
and omit the CIDATA disk. Control who can attach or replace seed disks.

Run these commands from Hydaelyn. Install dosfstools and mtools first.
Set the source directory and version to match your local build.

```sh
root=/path/to/example-fleet/dist/sysupdate
version=v2026.12.31.1842
bootstrap="$root/bootstrap/fleet-example/amd64/fleet-example-updates.raw"
scripts/build-fleet-channel \
  "$root/fleet-example/amd64/fleet-example_${version}_amd64.raw" \
  "$bootstrap" "$FLEET_SIGNING_FINGERPRINT" bundle
mkfs.vfat -n HYDAELYN -C channel.img 16384
mcopy -i channel.img bundle/* ::

digest=$(sha256sum < "$bootstrap")
cat > user-data <<EOF
version: 1
confexts:
  - url: https://updates.example.org/stable/bootstrap/fleet-example/amd64/fleet-example-updates.raw
    sha256: "${digest%% *}"
EOF
printf 'instance-id: example-01\n' > meta-data
mkfs.vfat -n CIDATA -C seed.img 1024
mcopy -i seed.img user-data meta-data ::
```

Use your bootstrap URL. Its filename must match the bootstrap on the
enrollment disk. Calculate the digest from your trusted local build.
Do not copy a digest supplied by the enrollment disk. Omit `fleet_url`.

With both disks attached, Hydaelyn checks the local bootstrap against
the pin without downloading it. The bootstrap key must verify the signed
manifest for both images. A failed check stops activation. The OS key
cannot override a failed signature check. Detach both disks after a
successful SSH login. Future updates use the channel in the bootstrap.

### Built-in fleet keys and migration

Without an independent seed, sign the bundle with a key in the target
OS fleet keyring. Explicit legacy migration also requires that key.

For a disposable legacy node, first check console access, both OS slots,
the old image, seed and timer state. Compare the extracted user records.
The new component must be `fleet-<old name>` with a higher version.
Run `run0 hydaelyn-fleet-channel --migrate /path/to/bundle` from the console.
Validation failure restores the legacy selection. Keep the saved image
and confirm access before removing any recovery material. This path
still needs VM testing before production use.
