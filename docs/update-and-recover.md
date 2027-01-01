---
title: "Update and recover"
navbar: Updates and recovery
description: Stage a base OS update or recover from a failed update.
---

# Update and recover

[Build your own fleet confext](fleet/custom-fleet.md) covers the experimental Yeet workflow.

The system stages a base update each day. To stage an update immediately,
run `systemctl start hydaelyn-update.service`. Reboot to use the
candidate. systemd-boot selects the previous working entry after three
failed candidate boots. The firmware boot menu also lets you select the
previous entry manually.

To reboot automatically after staging a new update, set `automatic_reboots`
in the signed [fleet configuration](fleet/enrollment.md#set-reboot-and-extension-policy).

Keep access to the VM console. If no SSH key works, boot a recovery environment through the hypervisor.
Use one that can mount the VM state disk. Restore access with the correct
signed enrollment media. The state stores the active
fleet, so a base rollback preserves the current fleet policy.

Hydaelyn boots with kernel integrity lockdown. It disables debugfs, kexec,
and console SysRq. Use a normal reboot for updates and recovery.
The stock kernel still exposes `/proc/sysrq-trigger` to privileged processes.

## Inspect update output

Use `run0 dmesg` to inspect recent update output. Use
`journalctl -b -u yeet-sysupdate@fleet-example.service` for one component.
The kernel ring buffer can overwrite earlier lines. Review raw errors
for sensitive URLs and host details before sharing a log.

## Abort an experimental fleet cutover

From a recovery console, check the saved legacy policy before restoring it.
If it grants access to revoked credentials, publish a higher corrected
version instead. Before the first subsequent channel update,
`run0 hydaelyn-fleet-channel --abort` restores the saved legacy image,
removes the channel bootstrap and restarts the legacy update timer.
Check a separate SSH session and inspect the timer before leaving the console.
The command refuses to undo later channel updates.
