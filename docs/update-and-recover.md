# Update and recover

The system stages a base update each day. To stage an update immediately,
run `sudo systemctl start hydaelyn-update.service`. Reboot to use the
candidate. systemd-boot selects the previous working entry after three
failed candidate boots. The firmware boot menu also lets you select the
previous entry manually.

To reboot automatically after staging a new update, set `automatic_reboots`
in the signed [fleet configuration](fleet-enrollment.md#set-reboot-and-extension-policy).

Keep access to the VM console. If no SSH key works, restore access through
the hypervisor with the correct signed enrollment media and a recovery
environment that can mount the VM state disk. The state stores the active
fleet, so a base rollback preserves the current fleet policy.

Hydaelyn boots with kernel integrity lockdown. It disables debugfs, kexec,
and console SysRq. Use a normal reboot for updates and recovery.
The stock kernel still exposes `/proc/sysrq-trigger` to privileged processes.
