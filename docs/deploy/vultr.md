---
title: "Boot Hydaelyn on Vultr"
navbar: Vultr
description: Import a UEFI snapshot and start a Cloud Compute instance.
---

# Boot Hydaelyn on Vultr

Import a raw Hydaelyn disk as a UEFI snapshot. Start a Cloud Compute instance
from the snapshot. On first boot, the Hydaelyn provisioner reads Vultr user
data and enrolls the instance in your fleet.

## Prepare the disk and user data

Use an x86-64 Hydaelyn image with Yeet confext activation support.
[Publish your own fleet](../fleet/custom-fleet.md) with `FLEET_ACTIVATE=yes`.
Include your SSH public key in an administrator account.
Fleet administrators have passwordless root access.
Allow outbound HTTPS to the bootstrap and the signed update channel.

The [pinned bootstrap](../fleet/enrollment.md#enroll-with-a-pinned-bootstrap) supplies the public key for fleet updates.
For an older fleet that uses `fleet_url`, see [legacy enrollment](../fleet/enrollment.md#enroll-with-a-nocloud-drive).

For a published development image, download the release metadata once.
Use its URLs to get the matching disk and checksum file.

```sh
curl -fsS https://hydaelyn.xeiaso.net/img/devel/version.json -o version.json
version=$(jq -er .version version.json)
qcow2="hydaelyn_$version.qcow2"
curl -fL "$(jq -er .image_url version.json)" -o "$qcow2"
curl -fL "$(jq -er .checksums_url version.json)" -o "$qcow2.SHA256SUMS"
sha256sum -c "$qcow2.SHA256SUMS"
```

For a local build, set these variables from the repository root.

```sh
version=REPLACE_WITH_IMAGE_VERSION
qcow2="dist/$version/install/hydaelyn_$version.qcow2"
```

Convert the selected image to a raw disk.

```sh
raw="hydaelyn_$version.raw"

qemu-img convert -f qcow2 -O raw "$qcow2" "$raw"
qemu-img info "$raw"
```

Save this file as `vultr-user-data.yaml`. Replace the hostname and URL.
Use the SHA256 of your trusted local AMD64 bootstrap for `sha256`.
Omit `fleet_url`.
If you omit the hostname, Hydaelyn uses the hostname from Vultr metadata.
Existing snippets with `#cloud-config` on the first line also work.

```yaml
version: 1
hostname: hydaelyn-vultr-01
confexts:
  - url: https://updates.example.org/stable/bootstrap/fleet-example/amd64/fleet-example-updates.raw
    sha256: "REPLACE_WITH_64_HEX_DIGITS"
```

## Import a UEFI snapshot

Configure Vultr CLI credentials. Host the raw disk at a direct HTTPS URL
that Vultr can download. Use a fresh installation disk for this upload.
Vultr accepts raw disks up to 150 GB.
[Vultr image import requirements](https://docs.vultr.com/best-practices-when-migrating-to-vultr#steps-for-option-2-image-backup-and-restore)

Replace the URL with the URL of your raw disk. Hydaelyn uses an unsigned
unified kernel image and needs UEFI with Secure Boot disabled.

```sh
image_url="https://downloads.example.com/$raw"

vultr-cli snapshot create-url --url "$image_url" \
  --description "Hydaelyn $version" --uefi
```

Record the snapshot ID. Run this command until the snapshot status is
`complete`. After the import completes, you can remove the hosted copy.
[Vultr snapshot import command](https://docs.vultr.com/reference/vultr-cli/snapshot/create-url)

```sh
snapshot_id=REPLACE_WITH_SNAPSHOT_ID
vultr-cli snapshot get "$snapshot_id"
```

## Start the instance

Choose an x86-64 Cloud Compute plan. Its boot disk must be at least as large
as the virtual size from `qemu-img info`. Replace the region and plan with
values available in your account. Use a firewall group that permits inbound
TCP 22 from your SSH client.
[Vultr snapshot deployment](https://docs.vultr.com/how-to-take-a-snapshot-and-redeploy-a-vultr-compute-instance)

Toronto uses region ID `yto`. Check current capacity and plan specifications.

```sh
vultr-cli regions availability yto
vultr-cli plans list
```

For example, a 25 GB disk fits a 20.6 GiB virtual disk.
Compare the current capacity of `vc2-1c-1gb` with your image size.
Allow for the full virtual size when you upload the raw disk to object storage.

If you need a new firewall group, create one for this instance.
Use the public IPv4 address of your SSH client for the rule.

```sh
vultr-cli firewall group create --description hydaelyn-toronto-ssh
firewall_group=REPLACE_WITH_RETURNED_GROUP_ID
client_ipv4=REPLACE_WITH_CLIENT_IPV4
vultr-cli firewall rule create "$firewall_group" --ip-type v4 \
  --protocol tcp --port 22 --subnet "$client_ipv4" --size 32
```

For public SSH over both address families, use these rules instead.
Add `--ipv6` to the instance creation command to request an IPv6 address.

```sh
vultr-cli firewall rule create "$firewall_group" --ip-type v4 \
  --protocol tcp --port 22 --subnet 0.0.0.0 --size 0
vultr-cli firewall rule create "$firewall_group" --ip-type v6 \
  --protocol tcp --port 22 --subnet :: --size 0
```

```sh
region=REPLACE_WITH_REGION
plan=REPLACE_WITH_PLAN
firewall_group=REPLACE_WITH_FIREWALL_GROUP_ID

vultr-cli instance create --region "$region" --plan "$plan" \
  --snapshot "$snapshot_id" --label hydaelyn-vultr-01 \
  --firewall-group "$firewall_group" --userdata-file vultr-user-data.yaml
```

Record the instance ID. Read the public IP from the instance details once
the instance is active.
[Vultr cloud-init user data](https://docs.vultr.com/how-to-deploy-a-vultr-server-with-cloudinit-userdata)

```sh
instance_id=REPLACE_WITH_INSTANCE_ID
vultr-cli instance get "$instance_id"
```

## Connect over SSH

Replace `operator` with your fleet administrator name.
Replace `fleet-example` with your component name. Replace `INSTANCE_IP`
with the public IP from the instance details. Use the private key for that
fleet account.

```sh
ssh operator@INSTANCE_IP
run0 journalctl -b -u hydaelyn-provision.service
run0 journalctl -b -u hydaelyn-required.service -u yeet-sysupdate@fleet-example.service
run0 systemd-confext status
systemctl list-timers yeet-sysupdate@fleet-example.timer
findmnt /var
```

Vultr can report `active` while the boot disk is still locked.
Wait for power status `running` and server status `ok`.
SSH can briefly refuse connections while the guest finishes its first boot.

Check the provisioning log for `Reading provisioning data from Vultr.`
and `Provisioning complete.`
Check that `systemd-confext status` lists `fleet-example` and `fleet-example-updates`.

If SSH fails, open the web console for the instance.
If the firmware cannot find the boot disk, check that you imported the snapshot with `--uefi`.
If the provisioner cannot read user data, check that the guest can reach `169.254.169.254`.
