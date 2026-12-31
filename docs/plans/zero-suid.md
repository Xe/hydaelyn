---
title: "Remove SUID from Hydaelyn"
navbar: Remove SUID
description: Review the plan to remove SUID programs from Hydaelyn.
---

# Remove SUID from Hydaelyn

## Baseline and goal

The audit of mothercrystal on v2026.12.25.2246 found 14 root-owned
SUID files. The fleet admin could use run0 with no_new_privs enabled.
Keep SSH public-key access, PAM sessions, polkit and systemd elevation.
Require zero SUID files in the base image, initramfs and system extensions.

## Build policy

Remove chage, chfn, chsh, gpasswd, ksu, newgrp, passwd, pkexec, su,
dbus-daemon-launch-helper and ssh-keysign with mkosi.
Keep the packages, runuser and the sudo wrapper. This removes local
password management and SSH host-based client authentication. Keep
dbus-broker as the system bus provider.
Keep unix_chkpwd at mode 0755 for PAM account expiry checks by sshd.

Strip only the SUID bit from mount and umount before dracut copies them.
Unpack the generated initramfs and check it independently. Check the
final root after package cleanup and every system extension before EROFS
packaging. Reject forbidden paths even if they are ordinary files or
dangling symlinks. Fail on scan errors and report unexpected SUID files
with mode, owner and path. Review SGID and capability inventory separately.
Leave writable mount policy and fleet configuration unchanged.

## Verification and rollout

Run tests/host for clean and failing fixtures, including non-root owners,
missing trees and unchanged SGID bits. Run the VM smoke scenarios in CI.
Check enrollment, SSH sessions, D-Bus activation, run0 with and without
no_new_privs, sudo, non-admin denial and polkit access. Exercise root
mounts, K3s networking, persistent storage and pod replacement.

Before rollout, upgrade a disposable VM from a signed pre-change release.
The normal smoke fixtures build both versions from the same checkout.
Check the candidate after two reboots and verify rollback to the old image.
Retain console access and a known-good boot entry.

Deploy to mothercrystal only with separate authorization. Verify SSH,
run0, failed units and the live file inventory before wider rollout.
Roll back on access or service failures and investigate before adding
any exception.
