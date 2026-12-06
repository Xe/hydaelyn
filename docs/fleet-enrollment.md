# Enroll a VM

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

To run this build from a Yeetfile, see [Build a fleet image with Yeet](fleet-image-with-yeet.md).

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
