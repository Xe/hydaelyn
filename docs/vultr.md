# Boot Hydaelyn on Vultr

Import a raw Hydaelyn disk as a UEFI snapshot. Start a Cloud Compute instance
from the snapshot. On first boot, cloud-init reads Vultr user data and Hydaelyn
enrolls in your fleet.

## Prepare the disk and user data

Use an x86-64 image that includes the `Vultr` cloud-init datasource.
If you use a published release, find the disk URL in `image_url`.
[Latest release metadata](https://hydaelyn.xeiaso.net/img/devel/version.json)

If your image predates Vultr datasource support, build a new image from this
checkout.
[Build and release Hydaelyn](build-and-release.md)

Publish a signed fleet bundle at an HTTPS URL that the instance can reach.
Make sure that the base image trusts the fleet signing key.
[Publish a fleet bundle](fleet-enrollment.md#enroll-with-cloud-init)

Replace the version and path with the values for your image. The example
uses the path of a local build from the root of the checkout.

```sh
version=REPLACE_WITH_IMAGE_VERSION
qcow2="dist/$version/install/hydaelyn_$version.qcow2"
raw="hydaelyn_$version.raw"

qemu-img convert -f qcow2 -O raw "$qcow2" "$raw"
qemu-img info "$raw"
```

Save this file as `vultr-user-data.yaml`. Replace the hostname and fleet URL.
The fleet bundle supplies the login accounts and SSH keys.

```yaml
#cloud-config
hostname: hydaelyn-vultr-01
write_files:
  - path: /var/lib/hydaelyn/fleet-seed-url
    owner: root:root
    permissions: '0600'
    content: |
      https://fleet.example.com/fleets/example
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

Replace `operator` with a username from your fleet. Replace `INSTANCE_IP`
with the public IP from the instance details. Use the private key for that
fleet account.

```sh
ssh operator@INSTANCE_IP
sudo cloud-init status --long
sudo journalctl -b -u hydaelyn-fleet-update.service
findmnt /var
```

Make sure that cloud-init reports the Vultr datasource. If SSH fails, open
the web console for the instance. If the firmware cannot find the boot disk,
make sure that you imported the snapshot with `--uefi`. If cloud-init cannot
read user data, make sure that the guest can reach `169.254.169.254`.
[Vultr datasource reference](https://docs.cloud-init.io/en/latest/reference/datasources/vultr.html)
