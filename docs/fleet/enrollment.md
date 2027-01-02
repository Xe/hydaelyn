---
title: "Enroll a VM"
navbar: Enrollment
description: Enroll a VM with instance metadata or a local enrollment disk.
---

# Enroll a VM

For a new VM, use a pinned Yeet bootstrap or a [signed offline bundle](#offline-channel-enrollment).
If the VM already uses `fleet.raw`, [migrate the legacy fleet](#migrate-a-legacy-fleet).

## Enroll with a pinned bootstrap

[Build and publish your fleet](custom-fleet.md) with `FLEET_ACTIVATE=yes`.
Get the bootstrap URL for your architecture and the SHA256 digest from your trusted build.
The bootstrap supplies the update URL, public key and systemd units.
Anyone who controls the bootstrap can grant administrator access.

Replace the example URL and digest in this user data.
Omit `fleet_url` from both user data and vendor data.

```yaml
version: 1
hostname: hydaelyn-example-01
confexts:
  - url: https://updates.example.org/stable/bootstrap/fleet-example/amd64/fleet-example-updates.raw
    sha256: "<replace with the local digest>"
```

Supply the YAML through [NoCloud](#enroll-with-a-nocloud-drive),
[EC2](../deploy/aws.md) or [Vultr](../deploy/vultr.md).
The node checks the digest before it merges the bootstrap.
Then it uses the bootstrap key to check the signed channel manifest.
The first boot needs access to the channel server.
Later boots can use the last committed fleet without a download.

Wait for `Hydaelyn required configuration is ready.` on the serial console.
Open a new SSH session with your administrator key.
Replace `fleet-example` with your component.

```sh
run0 id -u
systemd-confext status
systemctl is-active yeet-sysupdate@fleet-example.timer
```

Expect UID `0`, both `fleet-example` and `fleet-example-updates`, and an active timer.
On a fresh online enrollment, `hydaelyn-fleet status` can report `No legacy or migrated fleet`.
Use the [active confext and timer](yeet.md#check-a-fleet-confext) to check this enrollment.

## Accounts and policy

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

Save the policy in `fleet.json` for Yeet or `users.json` for the legacy builder.
Put the array of user records in `users`.
Replace the example key with a full OpenSSH public key.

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

## Legacy enrollment

Use this section for nodes that take a signed `fleet_*.raw` image from `fleet_url` or `enroll.img`.
For a Yeet bootstrap, skip to [NoCloud](#enroll-with-a-nocloud-drive) or [offline enrollment](#offline-channel-enrollment).

### Build and sign the fleet bundle

Build the signed fleet bundle and enrollment disk.

```sh
scripts/build-fleet example users.json "$FLEET_FINGERPRINT" enrollment
```

Use the fleet signing key whose public key is in the base image.
If you use a separate fleet keyring, follow the [fleet signing example](../build-and-release.md#generate-production-keys).

To run this build from a Yeetfile, see [legacy fleet publishing](publishing.md#legacy-fleet-publishing).

## Enroll with a NoCloud drive

Give each VM a NoCloud seed with a unique `instance-id` in `meta-data`.
Use a VFAT or ISO9660 volume labeled `CIDATA`.
Save the [pinned bootstrap YAML](#enroll-with-a-pinned-bootstrap) in `user-data`.
Leave the drive attached to apply the hostname at each boot.

The native format requires `version: 1` and at least one of `hostname`,
`fleet_url`, `confexts`, or `sysexts`. Hydaelyn uses `vendor-data` as a fallback for each field.
If both files omit the hostname, Hydaelyn uses `local-hostname` from `meta-data`.
An explicit `systemd.hostname=` kernel parameter takes priority.

If you attach a NoCloud drive, Hydaelyn reads the drive before cloud metadata.
For provisioning errors, run `run0 journalctl -b -u hydaelyn-provision.service` from the VM console.

### Legacy NoCloud user data

Publish the versioned `fleet_*.raw`, `SHA256SUMS`, and `SHA256SUMS.gpg` from
`enrollment` in the same HTTPS directory on Tigris or another sysupdate server.
End the directory URL with the fleet name passed to `scripts/build-fleet`.
Upload the image before replacing the manifest and its signature.

You can also set `fleet_url` to a file such as `https://example.com/config/latest.raw`.
Keep `SHA256SUMS` and `SHA256SUMS.gpg` beside the file.
Hydaelyn reads the fleet name and version from the signed manifest.
It sends URL query parameters only when it downloads the image.
Each update checks the same URL. To roll out a new version, replace the file and both manifest files.

For legacy enrollment, use this `user-data` file instead of the bootstrap YAML.

```yaml
version: 1
hostname: hydaelyn-example-01
fleet_url: https://hydaelyn.xeiaso.net/img/devel/fleets/example
```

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

Systemd-networkd configures networking.
On first boot, sysupdate checks the manifest with the fleet key from the
base image. Hydaelyn activates the confext and makes its accounts and SSH
keys available. The URL and active confext persist across reboots.

Publish a higher CalVer to update the fleet. Hydaelyn checks daily. To check
immediately, run `systemctl start hydaelyn-fleet-update.service`.

## Merge extensions on first boot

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
Without an activation drop-in, the service only stages updates.

### Enroll with a local disk

These steps use the legacy `enroll.img` format.
For Yeet, use [offline channel enrollment](#offline-channel-enrollment).

Clone the installation QCOW2. Give each VM a unique firmware UUID and its own
writable OVMF variables disk. Attach `enrollment/enroll.img` as a read-only
drive and boot from the system disk. Remove the enrollment drive after the
first successful SSH login.

For a fleet update, copy the new `fleet_*.raw`, `SHA256SUMS`, and
`SHA256SUMS.gpg` to a directory on the VM. Run
`run0 hydaelyn-enroll DIRECTORY` from an existing admin session.
Test the new key in a second session before you close the first session.

<a id="experimental-offline-channel-enrollment"></a>

## Offline channel enrollment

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
the pin without downloading it. Hydaelyn uses the bootstrap key to check the signed
manifest for both images. A failed check stops activation. The OS key
cannot override a failed signature check. Detach both disks after a
successful SSH login. Future updates use the channel in the bootstrap.

## Migrate a legacy fleet

Get access to the VM console.
[Upgrade the OS](../update-and-recover.md) first.
After the reboot, check that `hydaelyn-fleet --help` works.
Keep that SSH session open during migration.
Use the same fleet name and a newer calendar version.
For example, `fleet_lab_v2026.01.01.0000.raw` can migrate to `fleet-lab`.

Get the bootstrap URL for your architecture and its SHA256 from a trusted source.
The pin authorizes the bootstrap's configuration and signing key.
The new operator can use a different key from the OS fleet key.
Do not install a new bootstrap in `/var/lib/confexts` by hand.
The CLI checks it in a private mount before activation.

Set `url` and `pin` to the trusted values. Run the checks first.

```sh
run0 hydaelyn-fleet status
run0 hydaelyn-fleet migrate --dry-run --url "$url" --sha256 "$pin"
```

The dry run checks the signed manifest, image, version, account records and unit links.
It leaves the active fleet and timers unchanged.
Review the target version. Then run the migration.

```sh
run0 hydaelyn-fleet migrate --url "$url" --sha256 "$pin"
run0 hydaelyn-fleet status
```

Check for `Managed fleet` and the expected version under `Committed`.
[Check SSH access and the timers](../update-and-recover.md#check-a-fleet-migration) before you close your first session.

Update the provisioning files for replacement nodes, too.
Replace `fleet_url` with the [pinned bootstrap](#enroll-with-a-pinned-bootstrap) in `confexts`.
Keep any unrelated extensions. Check vendor data for a fallback `fleet_url`.
Review your infrastructure plan for VM replacements before applying it.
Leave the existing node's `/var/lib/hydaelyn/fleet-seed-url` in place for legacy rollback.

### Local bootstrap or offline bundle

If you already installed the bootstrap, use its path instead.
An installed bootstrap must match the pinned image.
At boot, Hydaelyn keeps the matching legacy fleet active until you migrate it.
This command still needs the online signed manifest.
It checks cached payloads against that manifest before reuse.

```sh
run0 hydaelyn-fleet migrate --file /var/lib/confexts/fleet-lab-updates.raw --sha256 "$pin"
```

For offline migration, supply the [signed bundle directory](#offline-channel-enrollment).

```sh
run0 hydaelyn-fleet migrate --bundle /mnt/bundle --sha256 "$pin"
```

Only omit `--sha256` for a bundle signed by a key in the OS fleet keyring.
The CLI ignores pins inside the bundle.
A failed pin or signature check stops migration before any timer changes.

### Recover the legacy fleet

If activation fails during cutover, Hydaelyn restores the legacy fleet.
Recovery removes the adopted bootstrap from discovery.
Keep a separate copy or use the trusted URL for another attempt.

Before rollback, check the [recovery steps](../update-and-recover.md#recover-the-legacy-fleet).
To restore the saved fleet and restart its updater, run the following command.

```sh
run0 hydaelyn-fleet rollback
```

Rollback is available only until the next distinct fleet version activates.
This limit prevents rollback from restoring access that a later update revoked.
