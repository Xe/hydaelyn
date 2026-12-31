---
title: "Deploy Hydaelyn"
navbar: Deployment
description: Choose a deployment guide for AWS, Proxmox, or Vultr.
---

# Deploy Hydaelyn

- [AWS EC2](aws.md) — import a disk snapshot, register a UEFI AMI, and launch an instance.
- [Proxmox VE](proxmox.md) — create a VM and enroll it in the Xe fleet with a NoCloud drive.
- [Vultr](vultr.md) — import a snapshot and deploy a UEFI instance with fleet user data.

## Flash an SD card with offline enrollment

Use a Linux host with Python 3, qemu-img, util-linux (including sfdisk), mtools, and dosfstools.
Use a trusted Hydaelyn QCOW2 and [build a signed enrollment image](../fleet/enrollment.md#build-and-sign-the-fleet-bundle).
The base image must trust the fleet signing key.

**This command erases the selected disk.** Check the model and size.
Unmount all partitions on the card first. Replace `/dev/sdX` with the whole disk path, such as `/dev/mmcblk0`.

```sh
lsblk -o NAME,SIZE,MODEL,LOG-SEC,MOUNTPOINTS
sudo scripts/flash --hostname lattepanda-01 hydaelyn.qcow2 enrollment/enroll.img /dev/sdX
```

Use a disk with 512-byte logical sectors and at least the virtual size from `qemu-img info hydaelyn.qcow2`.
The new layout takes about 5.67 GiB. The script requires both reserved partitions to be empty.
For older images, download a newer release. Existing nodes can still receive OS updates without repartitioning.

The script prepares a sparse temporary image before it asks for the device path again.
Wait for `Card ready.` before you remove the card.
Boot in 64-bit UEFI mode with Secure Boot disabled and Ethernet connected.

### Disk layout

Partitions 1 through 5 contain the ESP and two root and verity pairs.

| Partition | GPT name | Initial size | Purpose |
|---|---|---:|---|
| 6 | `hydaelyn-enrollment` | 32 MiB | Signed fleet enrollment |
| 7 | `hydaelyn-cidata` | 16 MiB | Optional hostname |
| 8 | `hydaelyn-state` | 1 GiB | Persistent ext4 filesystem for `/var` |

On first boot, Hydaelyn moves the backup GPT and grows state into the free space.
For VMs, expand the virtual disk before boot to allow space for logs, extensions, and workload data.
For example, run `qemu-img resize -f qcow2 node.qcow2 24G` on a fresh copy of the new image.

### Populate the reserved partitions manually

Use these commands on a fresh disk that already contains the new base image.
Check the GPT names and unmount the partitions first. The commands overwrite both provisioning partitions.

```sh
lsblk -o NAME,SIZE,PARTLABEL,MOUNTPOINTS /dev/sdX
sudo dd if=enrollment/enroll.img of=/dev/sdX6 bs=1M conv=fsync
sudo mkfs.vfat -n CIDATA /dev/sdX7
printf 'version: 1\nhostname: "lattepanda-01"\n' | sudo mcopy -i /dev/sdX7 - ::/user-data
sync
```

Omit the format and copy commands to leave CIDATA empty.
Avoid duplicate filesystem labels. Disconnect external enrollment or CIDATA media when the disk supplies the same label.

To replace the hostname offline, use `mcopy -o` to overwrite `user-data`. Hydaelyn reads it on each boot.
To clear either slot offline, zero only that unmounted partition after checking its GPT name.
For example, use `sudo dd if=/dev/zero of=/dev/sdX7 bs=1M count=16 conv=fsync` for CIDATA.
For enrollment, use partition 6 and `count=32`.
Replacing or clearing the enrollment image leaves the installed fleet policy in effect.
Use a [signed fleet update](../fleet/enrollment.md#enroll-with-a-local-disk) to revoke access.
