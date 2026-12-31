---
title: "Replace growpart with a Rust state-partition resizer"
navbar: State partition
description: Review the plan to resize the state partition with Rust and util-linux.
---

# Replace growpart with a Rust state-partition resizer

The Rust binary uses the disk tools that Hydaelyn includes in `util-linux`.
The binary grows the GPT partition before systemd grows the ext4 filesystem.
Removing `cloud-guest-utils` saves about 83 MiB in installed packages. This estimate excludes the new binary.

## Implementation

1. Add the `hydaelyn-grow-state` package to the Cargo workspace.
   Build a static musl binary and install it at `/usr/libexec/hydaelyn-grow-state`.
   Keep the current service order before the filesystem check and mount.
2. Resolve `/dev/disk/by-label/hydaelyn-state` to its parent disk and partition number.
   Lock the disk.
   Verify that the partition label, type, and PARTUUID match one GPT entry.
3. Read the disk capacity and logical sector size.
   If the backup GPT still points to the old end of the disk, move it to the new end.
   Limit the partition to the next partition or the last usable GPT sector.
   Keep the 1 MiB alignment and minimum growth threshold.
   Use `sfdisk -N` to change the partition size with signature wiping disabled.
   Verify that the disk ID, partition identities, and all other partition entries are intact.
4. If the kernel reports a smaller partition size, run `resizepart` for the state partition.
   This command updates the size in place and keeps the device present during boot.
   Verify that the kernel reports the new size before the service exits.
   On a retry, compare the kernel size with the GPT size.
   If the kernel size is smaller, update it.
5. Remove `cloud-guest-utils` from the base package list.
   Verify that the new manifest also omits `python`, `openssl-3`, and `mpdecimal`.
   Record the installed package and compressed image size changes.

## Tests

- Run the Rust tests with 512-byte and 4096-byte sector geometry.
- Verify the growth threshold, the next-partition limit, invalid geometry, and recovery from a stale kernel size.
- Use disposable GPT images to verify that the write preserves partition identities and start sectors.
- In the VM smoke test, expand the disk by 2 GiB.
  Verify that `/var` grows, the test file survives, and the other partition entries are intact.
  Reboot again and verify that the service succeeds with the same partition and filesystem sizes.
- Run `tests/release-smoke` before the base release.

Existing installations can adopt the binary through the normal base image update.
