---
title: "Hydaelyn base system"
navbar: Base system
description: Review the design for the first Hydaelyn release.
---

# Hydaelyn base system

## First release

Hydaelyn is an immutable Arch Linux distribution for x86-64 UEFI VMs.
GitHub Actions builds the installation disk and update artifacts with mkosi.
Tigris serves signed releases over public HTTPS. VMs stage updates daily.
Operators decide when to reboot.

The base includes systemd, coreutils, Bash, CA certificates, OpenSSH, and the
Arch LTS kernel. Dracut builds the initramfs. Systemd-networkd configures DHCP.
The image includes run0 for fleet administrators and the tools that sysupdate
uses to fetch and verify releases.

## Build and version

- Pin mkosi 26 and use a dated Arch Linux Archive snapshot. Record the snapshot
  separately from the Hydaelyn release date.
- Use UTC CalVer tags in the form `vYYYY.MM.DD`, such as `v2026.12.06`.
  Append `.1`, `.2`, and so on for later releases on the same day.
- Use the Git tag verbatim for the mkosi build, OS metadata, and transfer
  filenames. Set `NAME=Hydaelyn`, `ID=hydaelyn`, and `ID_LIKE=arch`.
- Produce an installation QCOW2 and separate root, verity, and UKI files.
  Distribute the root as directly mountable EROFS with native zstd compression.

## Boot and update

Use systemd-boot and two GPT root and verity slots. The UKI contains the
root hash for its matching pair. A shared ext4 partition holds writable
`/var` across both slots. The firmware UUID supplies the VM machine ID.
This plan defers UEFI Secure Boot.

Publish the root, verity image, and UKI as one sysupdate release. Include
both partition UUIDs in the artifact names. Sign `SHA256SUMS` with a
detached OpenPGP ECDSA P-384 signature in `SHA256SUMS.gpg`. Ship the release
public key in the base image. Use a separate P-384 signing key for fleet
configuration.

A protected GitHub Actions job uploads immutable artifacts first. It then
publishes the checksum and signature pair. Keep the manifest cache lifetime
short. A client rejects a mismatched pair and can retry on its next poll.

Staging clears partial downloads and protects the running slot. Sysupdate
writes the matching UKI last. Each candidate has three boot attempts.
Mark a boot good after root verification, writable state, and networking
checks pass. Check SSH readiness on enrolled VMs. After three failed attempts,
systemd-boot selects the previous good release.

## Fleet access and software extensions

- Build one signed configuration extension per fleet. Put users, stable UIDs
  and GIDs, admin group membership, and SSH public keys in `/etc/userdb`.
  Keep home directories and the VM's generated host key under `/var`.
- Enroll from read-only provisioning media. Use key-only SSH for named users
  and group-scoped run0 for admins. Push signed replacement bundles over SSH.
  Check the bundle's signature, fleet name, and version before activation.
- Keep fleet policy on the shared state partition. An OS rollback preserves the
  current policy and leaves revoked keys revoked.
- Publish pinned K3s as its own signed sysupdate component. Put the server or
  agent role in a separate configuration extension. Supply join tokens as
  root-readable files. Keep the datastore, kubeconfig, and node identity under
  `/var`.
- Set explicit Hydaelyn compatibility levels for system and configuration
  extensions. Expose one active image per extension. Stage K3s separately and
  activate it manually. Update servers before agents.

## Validation and rollout

- Boot two clones and check EROFS, native zstd, dm-verity, and writable state.
  Check that their machine IDs and SSH host keys differ.
- Test named SSH access, run0, key rotation, and revocation across OS rollback.
- Stage same-day and next-day releases over HTTPS. Reject bad signatures,
  modified payloads, and missing files. Check recovery after partial transfers.
  Activate an update by reboot and force three failed boots to test fallback.
- Run a K3s server and agent. Check DNS and pod traffic across nodes. Reboot
  through a base update and check that both nodes rejoin with their state.
- Measure an unconfigured boot without enrollment media or K3s. Report
  `MemTotal - MemAvailable` from the idle guest.
- Run the full VM suite on GitHub Actions. The default local suite uses one
  768 MiB guest at a time. Store large build and test files on disk.
- Pushes to `main` run tests. Protected release tags publish the base and K3s
  artifacts. A manual K3s release can publish that component independently.

An aarch64 host can run the x86-64 guests through QEMU emulation. Native ARM
deployment needs separate ARM images and a pinned Arch Linux ARM package source.
