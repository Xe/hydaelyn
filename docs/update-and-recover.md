---
title: "Update and recover"
navbar: Updates and recovery
description: Update the base OS, check SSH access after fleet migration and recover the legacy fleet.
---

# Update and recover

## Update the base OS

The base OS and [Yeet fleet](fleet/custom-fleet.md) have separate updaters.
An OS update installs the migration command and preserves the existing fleet.
Before you update a remote node, get access to its console.
If `automatic_reboots` is true, the update can reboot the node and disconnect SSH.

The system stages a base update each day. To stage an update immediately,
run `systemctl start hydaelyn-update.service`. Reboot to use the
candidate. systemd-boot selects the previous working entry after three
failed candidate boots. The firmware boot menu also lets you select the
previous entry manually.

To reboot automatically after staging a new update, set `automatic_reboots`
in the signed [fleet configuration](fleet/enrollment.md#set-reboot-and-extension-policy).

If no SSH key works, keep the console available.
If you cannot log in locally, boot a recovery environment through the hypervisor.
Use one that can mount the VM state disk.
The state disk stores the active fleet, so a base rollback preserves the current fleet policy.
After migration, Hydaelyn ignores the original enrollment disk.

Hydaelyn boots with kernel integrity lockdown. It disables debugfs, kexec,
and console SysRq. Use a normal reboot for updates and recovery.
The stock kernel still exposes `/proc/sysrq-trigger` to privileged processes.

## Inspect update output

Use `run0 dmesg` to inspect recent update output. Use
`journalctl -b -u yeet-sysupdate@fleet-example.service` for one component.
The kernel ring buffer can overwrite earlier lines. Review raw errors
for sensitive URLs and host details before sharing a log.

## Check a fleet migration

After the OS reboot, check SSH access.
Then [migrate the legacy fleet](fleet/enrollment.md#migrate-a-legacy-fleet).
Keep your original session open until the following checks pass.

From another terminal, open a separate SSH connection without connection sharing.
Replace `operator@HOST` with your administrator account and host.

```sh
ssh -o ControlPath=none operator@HOST
```

On the node, replace `fleet-lab` with your component.

```sh
run0 id -u
run0 hydaelyn-fleet status
systemd-confext status
systemctl is-active yeet-sysupdate@fleet-lab.timer
systemctl is-active hydaelyn-fleet-update.timer
```

Check that the first command prints `0`.
The status must show the managed fleet and its committed version.
The merged list must include `fleet-lab` and `fleet-lab-updates`.
Expect `active` for the Yeet timer and `inactive` for the legacy timer.
The last command returns a nonzero status for an inactive timer.

Migration takes effect without a reboot.
Before you migrate other nodes, reboot the first node and repeat these checks.

<a id="abort-an-experimental-fleet-cutover"></a>

## Recover the legacy fleet

If the new login fails, use the original administrator session or the console.
Check that the saved policy still grants access to a trusted key.
If it restores a revoked key, publish a corrected higher version instead.

Run `run0 hydaelyn-fleet status`.
If it shows `Legacy rollback: available`, restore the saved fleet.

```sh
run0 hydaelyn-fleet rollback
run0 hydaelyn-fleet status
systemd-confext status
systemctl is-active hydaelyn-fleet-update.timer
```

Rollback removes the managed bootstrap and restores `fleet.raw`.
Check that the legacy timer is active.
Check a new SSH login before you close the recovery session.

After a distinct fleet version activates, Hydaelyn refuses legacy rollback.
For a later account error, publish a corrected signed release with a higher version.
