---
title: "Restore execution in /tmp and /var/home"
navbar: Executable mounts
description: Review the plan to allow programs to run in /tmp and /var/home.
---

# Restore execution in /tmp and /var/home

Development tools and installers run temporary binaries. Runtime caches
such as gvx also need to execute files in a user's home directory.

## Change the image defaults

Keep all four mounts writable with `nosuid,nodev`. Set `exec` on the
`/tmp` tmpfs and the `/var/home` bind mount. Keep `noexec` on `/var/tmp`
and `/dev/shm`. Preserve tmpfs limits, quotas, permissions and lifetimes.
Leave the read-only `/home` path and zero-SUID checks unchanged.

Keep the home bind mount separate so the [M2 experiment](m2-var.patch)
can restrict its parent. Keep that patch out of production until the K3s
canary passes. Defer service-specific restrictions to separate work.

## Verify the change

Run `tests/host` in the builder. Run the rollback and K3s scenarios in CI.
Use the hardened M1 fstab for the upgrade source. Keep the pre-M1 fixture
for historical comparisons.

As fleet-admin, create, rename and delete files on each mount. Run a
script through Bash on each. Check both executable mappings and direct
execution with the VM probe.

| Directory | Copied binary | Expected result |
| --- | --- | --- |
| /tmp | /usr/bin/true | Allow both |
| /var/home/fleet-admin | /usr/bin/true | Allow both |
| /var/tmp | /usr/bin/false | Deny both |
| /dev/shm | /usr/bin/false | Deny both |

Require mode 1777 on the three shared directories. In a private mount
namespace, reverse the execution flags on /tmp and /var/tmp. Confirm
the checker rejects each change and the host flags remain intact.

Compare the signed upgrade with two further boots. Check login, DNS,
journals and extension activation. On the M2 candidate, confirm that
home execution still works while /var blocks execution. Boot the previous
entry and compare all recorded mount flags with the M1 baseline.

## Release and recovery

Before release, boot a fresh candidate installation on a disposable VM.
Check each directory with `findmnt -T PATH -o TARGET,VFS-OPTIONS` and
repeat the table checks with the test probe. The upgrade fixture starts
with the old policy, so it cannot verify a fresh installation.

Apply the signed update to one canary and reboot. No data migration is
required. Run a binary from /tmp and start a known gvx workload with
rungvx using its default home cache. Stop rollout on any unexpected
denial or execution. Boot the previous signed entry and compare flags
with the saved baseline. See [M1 recovery](m1-host.md#recover).
