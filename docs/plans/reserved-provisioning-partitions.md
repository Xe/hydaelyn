---
title: "Reserve provisioning partitions in Hydaelyn images"
navbar: Provisioning partitions
description: Prepare one disk image for offline enrollment, node configuration, and cloud deployments.
---

# Reserve provisioning partitions in Hydaelyn images

## Image layout

Keep the ESP and both root and verity pairs in partitions 1 through 5.
Reserve 32 MiB for fleet enrollment and 16 MiB for CIDATA before the 1 GiB state partition.
Use fixed Microsoft Basic Data partitions with GPT names and no filesystem signatures.
Exclude both from split artifacts. Check the size impact after sparse QCOW2 conversion.
The new disk saves 15 GiB of state space and adds 48 MiB of provisioning space.
Use larger virtual disks for workloads such as K3s.

## Flashing and boot

Keep the enrollment image mandatory and the hostname optional.
Validate the layout and blank slots before writing the prepared disk.
Reject old images without a fallback. Keep the existing device checks and confirmation prompt.
Use filesystem labels for discovery. Empty slots allow external media and provider metadata to work as before.
Let the first boot relocate the backup GPT and grow state into the remaining space.

## Validation and rollout

Test both hostname modes, invalid layouts, capacity limits, and GPT preservation on the host.
In CI, boot with embedded media and external media separately. Check SSH, hostname, growth, updates, and rollback.
After CI passes, check UEFI boot, eMMC growth, Ethernet, enrollment, hostname persistence, and an update on a LattePanda.
Apply the layout only to fresh installs. Existing nodes keep their partition tables through OS updates.
If a regression blocks deployment, revert the image layout and flasher together.
